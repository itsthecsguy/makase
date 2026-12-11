"""Trains a small model to answer as a large one does.

    python3 train/distill.py --student models/makase-19M-init --cache cache/union \
        --data data/union.jsonl --val data/val.jsonl --out runs/student-1 --seed 1

The small model learns from two things at once. One is the answer in the data,
as in finetune.py. The other is the odds the teacher gave each of its 32 most
likely tokens at every answer token, which cache_logits.py saved. The odds say
more than the answer alone: which other replies were nearly right, and how
sure the teacher was.

    loss = (1 - alpha) * CE(student, answer)
         + alpha * T^2 * KL(teacher's odds at T || student's odds at T, over the teacher's 32 tokens)

The loss is taken on answer tokens only. The weights stay in float32 and the
forward pass runs in bfloat16, as in finetune.py. The output is a run directory
like the ones finetune.py writes, so soup.py and to_gguf.py take it as it is.

`python3 train/distill.py --self-test` runs on a made-up model.
"""

import argparse
import json
import math
import random
import sys
import time
from pathlib import Path

import numpy as np
import torch
from transformers import AutoModelForCausalLM, AutoTokenizer

import cache_logits
import finetune


def loss_for(logits, target, top_ids, top_scores, alpha, temperature):
    """The loss for one batch of answer tokens, with its two parts."""
    ce = torch.nn.functional.cross_entropy(logits, target)
    student = torch.log_softmax(logits.gather(1, top_ids) / temperature, dim=-1)
    teacher = torch.softmax(top_scores / temperature, dim=-1)
    kl = torch.nn.functional.kl_div(student, teacher, reduction="batchmean")
    return (1 - alpha) * ce + alpha * temperature**2 * kl, ce, kl


def cached(cache, group):
    """The teacher's ids and scores for the answer tokens of a batch, in the order answer_logits gives them."""
    ids, scores, offsets = cache
    spans = [slice(int(offsets[row]), int(offsets[row + 1])) for row in group]
    top_ids = torch.from_numpy(np.concatenate([ids[span] for span in spans]).astype(np.int64))
    top_scores = torch.from_numpy(np.concatenate([scores[span] for span in spans]).astype(np.float32))
    return top_ids, top_scores


def rate(step, total, warmup):
    """A linear warm-up, then a cosine down to a twentieth of the peak."""
    if step < warmup:
        return (step + 1) / warmup
    done = (step - warmup) / max(1, total - warmup)
    return 0.05 + 0.95 * 0.5 * (1 + math.cos(math.pi * done))


def train(model, rows, cache, pad, steps, batch, lr, alpha, temperature, device="cuda", report=None):
    params = [p for p in model.parameters() if p.requires_grad]
    optimizer = torch.optim.AdamW(params, lr=lr, weight_decay=0.01, betas=(0.9, 0.99))
    warmup = max(1, steps // 20)
    schedule = torch.optim.lr_scheduler.LambdaLR(optimizer, lambda step: rate(step, steps, warmup))
    model.train()
    step, history = 0, []
    while step < steps:
        for ids, mask, labels, group in finetune.batches(rows, batch, True, pad, numbered=True):
            logits, target, _ = finetune.answer_logits(model, ids.to(device), mask.to(device), labels.to(device))
            top_ids, top_scores = cached(cache, group)
            assert top_ids.shape[0] == target.shape[0], "the cache does not line up with the rows"
            loss, ce, kl = loss_for(logits, target, top_ids.to(device), top_scores.to(device), alpha, temperature)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(params, 1.0)
            optimizer.step()
            schedule.step()
            optimizer.zero_grad(set_to_none=True)
            step += 1
            history.append((loss.item(), ce.item(), kl.item()))
            if report:
                report(step, history)
            if step >= steps:
                break
    return history


def self_test():
    from transformers import LlamaConfig, LlamaForCausalLM

    torch.manual_seed(0)
    random.seed(0)
    logits = torch.randn(7, 20)
    target = torch.randint(0, 20, (7,))
    scores, ids = torch.log_softmax(torch.randn(7, 20), -1).topk(5)
    # With alpha 0 only the answers count, and with alpha 1 only the teacher.
    loss, ce, kl = loss_for(logits, target, ids, scores, 0.0, 2.0)
    assert torch.isclose(loss, torch.nn.functional.cross_entropy(logits, target)) and torch.isclose(loss, ce)
    loss, _, kl = loss_for(logits, target, ids, scores, 1.0, 2.0)
    assert torch.isclose(loss, 4.0 * kl) and kl > 0
    loss, ce, kl = loss_for(logits, target, ids, scores, 0.7, 2.0)
    assert torch.isclose(loss, 0.3 * ce + 0.7 * 4.0 * kl)
    # A student that gives the teacher's own scores has nothing left to learn from it.
    # A shift of every score by the same amount changes no odds.
    same = torch.full((7, 20), -30.0).scatter(1, ids, scores)
    _, _, kl = loss_for(same + 3.0, target, ids, scores, 0.7, 2.0)
    assert abs(kl.item()) < 1e-6, kl
    # The loss is worked out by hand for one token.
    one_logits = torch.tensor([[2.0, 0.0, -1.0]])
    one_ids, one_scores = torch.tensor([[0, 2]]), torch.log(torch.tensor([[0.75, 0.25]]))
    _, _, kl = loss_for(one_logits, torch.tensor([0]), one_ids, one_scores, 0.5, 1.0)
    q = torch.softmax(torch.tensor([2.0, -1.0]), -1)
    want = 0.75 * math.log(0.75 / q[0]) + 0.25 * math.log(0.25 / q[1])
    assert abs(kl.item() - want) < 1e-6, (kl.item(), want)

    assert rate(0, 100, 5) == 0.2 and rate(4, 100, 5) == 1.0 and abs(rate(100, 100, 5) - 0.05) < 1e-9
    assert all(rate(s, 100, 5) >= rate(s + 1, 100, 5) for s in range(5, 100))

    config = LlamaConfig(vocab_size=96, hidden_size=32, intermediate_size=48, num_hidden_layers=2, num_attention_heads=4, num_key_value_heads=2, tie_word_embeddings=True)
    teacher = LlamaForCausalLM(config).eval()
    # A made-up model is unsure of everything. Larger output weights give it
    # tokens it prefers, so a student has something to learn.
    with torch.no_grad():
        teacher.model.embed_tokens.weight.mul_(12.0)
    rows = [([random.randrange(3, 96) for _ in range(n)], n - k) for n, k in ((9, 2), (5, 1), (12, 4), (7, 3), (6, 2), (10, 5), (8, 1), (11, 3))]
    ids_c, scores_c, offsets, _ = cache_logits.cache([teacher], rows, pad=0, top=32, size=3, device="cpu")
    cache = (ids_c, scores_c, offsets)
    # The cache lines up with the batches: a copy of the teacher starts with no distance to it.
    student = LlamaForCausalLM(config)
    student.load_state_dict(teacher.state_dict())
    history = train(student, rows, cache, 0, steps=1, batch=3, lr=0.0, alpha=1.0, temperature=2.0, device="cpu")
    assert history[0][2] < 1e-4, history
    # The same copy against a cache shifted by one row is far from it.
    shifted = (np.roll(ids_c, 1, axis=0), np.roll(scores_c, 1, axis=0), offsets)
    student.load_state_dict(teacher.state_dict())
    history = train(student, rows, shifted, 0, steps=1, batch=3, lr=0.0, alpha=1.0, temperature=2.0, device="cpu")
    assert history[0][2] > 1e-3, history
    # A fresh student gets closer to the teacher.
    torch.manual_seed(1)
    student = LlamaForCausalLM(config)
    history = train(student, rows, cache, 0, steps=200, batch=4, lr=1e-3, alpha=0.7, temperature=2.0, device="cpu")
    first, last = sum(h[2] for h in history[:10]) / 10, sum(h[2] for h in history[-10:]) / 10
    assert first > 0.05 and last < first * 0.7, (first, last)
    print("distill.py passes its self-test")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--student", help="the model directory to start from, such as one prune_student.py wrote")
    ap.add_argument("--cache", help="the directory cache_logits.py wrote for --data")
    ap.add_argument("--data")
    ap.add_argument("--val")
    ap.add_argument("--out")
    ap.add_argument("--epochs", type=float, default=3)
    ap.add_argument("--batch", type=int, default=64)
    ap.add_argument("--lr", type=float, default=3e-4)
    ap.add_argument("--alpha", type=float, default=0.7, help="the weight of the teacher's odds. The answers get the rest")
    ap.add_argument("--temperature", type=float, default=2.0)
    ap.add_argument("--limit", type=int, default=None)
    ap.add_argument("--seed", type=int, default=7)
    args = ap.parse_args()
    if args.self_test:
        return self_test()
    if not (args.student and args.cache and args.data and args.val and args.out):
        ap.error("--student, --cache, --data, --val and --out are required")

    random.seed(args.seed)
    torch.manual_seed(args.seed)
    tokenizer = AutoTokenizer.from_pretrained(args.student)
    pad = tokenizer.pad_token_id if tokenizer.pad_token_id is not None else tokenizer.eos_token_id
    version = finetune.versions(args.student)[0]
    rows = finetune.load(args.data, tokenizer, args.limit, version)
    val = finetune.load(args.val, tokenizer, version=version)
    ids, scores, offsets, meta = cache_logits.read(args.cache, rows)
    assert meta["vocab"] == len(tokenizer), "the cache was made with another tokenizer"
    model = AutoModelForCausalLM.from_pretrained(args.student, dtype=torch.float32).cuda()
    steps = int(math.ceil(len(rows) / args.batch) * args.epochs)
    per_epoch = math.ceil(len(rows) / args.batch)
    print(f"{len(rows)} training rows, {len(val)} validation rows, {sum(p.numel() for p in model.parameters()) / 1e6:.2f}M weights, {steps} steps, reply form {version}", flush=True)
    started, log = time.time(), []

    def report(step, history):
        if step % 200 == 0:
            recent = history[-200:]
            mean = [sum(h[i] for h in recent) / len(recent) for i in range(3)]
            print(f"step {step}/{steps} loss {mean[0]:.4f} ce {mean[1]:.4f} kl {mean[2]:.4f} {time.time() - started:.0f}s", flush=True)
        if step % per_epoch == 0 or step == steps:
            val_loss, val_exact = finetune.evaluate(model, val, 256, pad)
            log.append({"step": step, "val_loss": val_loss, "val_exact": val_exact})
            print(f"== step {step} val loss {val_loss:.4f} exact {val_exact:.4f}", flush=True)

    train(model, rows, (ids, scores, offsets), pad, steps, args.batch, args.lr, args.alpha, args.temperature, report=report)

    out = Path(args.out)
    (out / "hf").mkdir(parents=True, exist_ok=True)
    model.to(torch.bfloat16).save_pretrained(out / "hf")
    tokenizer.save_pretrained(out / "hf")
    for name in ("chat_template.jinja", "makase.json"):
        if (Path(args.student) / name).exists():
            (out / "hf" / name).write_text((Path(args.student) / name).read_text())
    (out / "train_log.json").write_text(json.dumps({"args": vars(args), "log": log, "seconds": time.time() - started}, indent=2))
    print("saved", out / "hf")


if __name__ == "__main__":
    sys.exit(main())
