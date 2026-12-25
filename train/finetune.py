"""Fine-tunes a small text model on request -> action pairs.

Loss is taken on the answer only. The prompt is tokenized in the same three
pieces the binary uses, see prompt.encode.

    python finetune.py --base models/SmolLM2-135M --data data/union.jsonl \
        --val data/val.jsonl --out runs/seed-7 --epochs 1 --lr 1e-4 --seed 7

Each data line: {"themes": [...], "fonts": [...], "request": "...", "answer": "..."}

The answers in a data file are in the JSON form. `--wire 2` trains on the
compact form instead, with the short prompt that goes with it. A base that
cut_vocab.py wrote says which form it was cut for in makase.json, and that is
the default for it. The saved model carries the same file, and to_gguf.py
writes it into the GGUF so the binary knows how to read the replies.
"""

import argparse
import json
import math
import random
import time
from pathlib import Path

import torch
from transformers import AutoModelForCausalLM, AutoTokenizer

import prompt
import wire


def versions(model_dir):
    """The reply form and prompt a model directory was made for. 1 and 1 unless makase.json says otherwise."""
    note = Path(model_dir) / "makase.json"
    made = json.loads(note.read_text()) if note.exists() else {}
    return made.get("wire_version", 1), made.get("prompt_version", 1)


def answer_text(answer, version):
    """An answer from a data file, in the form the model is trained to write."""
    if version == 1:
        return answer
    compact = wire.to_v2(answer)
    if compact is None:
        raise ValueError(f"this answer has no compact form: {answer}")
    return compact


def load(path, tokenizer, limit=None, version=1):
    rows = []
    for line in Path(path).read_text().splitlines():
        if not line.strip():
            continue
        row = json.loads(line)
        ids, n_prompt = prompt.encode(tokenizer, row["themes"], row["fonts"], row["request"], answer_text(row["answer"], version), version=version)
        rows.append((ids, n_prompt))
        if limit and len(rows) >= limit:
            break
    return rows


def batches(rows, size, shuffle, pad, numbered=False):
    """Batches of similar length, so little is wasted on padding.

    With `numbered`, each batch comes with the places of its rows in `rows`.
    """
    order = list(range(len(rows)))
    if shuffle:
        random.shuffle(order)
    # Sort inside large chunks: keeps lengths close without fixing the order.
    chunk = size * 50
    out = []
    for start in range(0, len(order), chunk):
        part = sorted(order[start : start + chunk], key=lambda i: len(rows[i][0]))
        out.extend(part[i : i + size] for i in range(0, len(part), size))
    if shuffle:
        random.shuffle(out)
    for group in out:
        width = max(len(rows[i][0]) for i in group)
        ids = torch.full((len(group), width), pad, dtype=torch.long)
        labels = torch.full((len(group), width), -100, dtype=torch.long)
        mask = torch.zeros((len(group), width), dtype=torch.long)
        for r, i in enumerate(group):
            tokens, n_prompt = rows[i]
            ids[r, : len(tokens)] = torch.tensor(tokens)
            labels[r, n_prompt : len(tokens)] = torch.tensor(tokens[n_prompt:])
            mask[r, : len(tokens)] = 1
        yield (ids, mask, labels, group) if numbered else (ids, mask, labels)


def answer_logits(model, ids, mask, labels):
    """Logits for the answer tokens only, and the tokens they should predict.

    A full vocabulary has up to 248k entries, so logits for every prompt
    position would take gigabytes per batch. The prompt carries no loss, so
    they are skipped.
    """
    inner = model.base_model.model if hasattr(model, "peft_config") else model
    with torch.autocast("cuda", dtype=torch.bfloat16):
        hidden = inner.model(input_ids=ids, attention_mask=mask).last_hidden_state
        keep = labels[:, 1:] != -100
        logits = inner.lm_head(hidden[:, :-1][keep])
    # Granite divides its logits by a fixed number, as its own forward pass does.
    return logits.float() / getattr(inner.config, "logits_scaling", 1.0), labels[:, 1:][keep], keep


@torch.no_grad()
def evaluate(model, rows, size, pad):
    """Mean answer loss, and the share of answers predicted exactly under teacher forcing."""
    model.eval()
    loss_sum, token_count, exact, total = 0.0, 0, 0, 0
    for ids, mask, labels in batches(rows, size, False, pad):
        # soup.py also runs where there is no GPU.
        device = next(model.parameters()).device
        ids, mask, labels = ids.to(device), mask.to(device), labels.to(device)
        logits, target, keep = answer_logits(model, ids, mask, labels)
        loss_sum += torch.nn.functional.cross_entropy(logits, target, reduction="sum").item()
        token_count += int(keep.sum())
        right = torch.ones_like(keep)
        right[keep] = logits.argmax(-1) == target
        exact += int(right.all(dim=1).sum())
        total += ids.shape[0]
    model.train()
    return loss_sum / max(token_count, 1), exact / max(total, 1)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", required=True)
    ap.add_argument("--data", required=True)
    ap.add_argument("--val", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--epochs", type=float, default=3)
    ap.add_argument("--batch", type=int, default=32, help="rows per optimizer step")
    ap.add_argument("--chunk", type=int, default=32, help="rows per forward pass. Lower it if the GPU runs out of memory")
    ap.add_argument("--lr", type=float, default=None)
    ap.add_argument("--lora", type=int, default=0, help="LoRA rank. 0 trains every weight")
    ap.add_argument("--limit", type=int, default=None)
    ap.add_argument("--seed", type=int, default=7)
    ap.add_argument("--wire", type=int, choices=prompt.VERSIONS, default=None, help="the reply form to train on. Default: what the base was made for")
    args = ap.parse_args()
    made = dict(json.loads((Path(args.base) / "makase.json").read_text())) if (Path(args.base) / "makase.json").exists() else {}
    version = args.wire or versions(args.base)[0]
    made.update(wire_version=version, prompt_version=version)

    random.seed(args.seed)
    torch.manual_seed(args.seed)
    tokenizer = AutoTokenizer.from_pretrained(args.base)
    pad = tokenizer.pad_token_id if tokenizer.pad_token_id is not None else tokenizer.eos_token_id
    train = load(args.data, tokenizer, args.limit, version)
    val = load(args.val, tokenizer, version=version)
    longest = max(len(r[0]) - r[1] for r in train)
    print(f"{len(train)} training rows, {len(val)} validation rows, longest {max(len(r[0]) for r in train)} tokens, longest answer {longest}, {prompt.style(tokenizer)} turns, reply form {version}", flush=True)

    # Text weights only. The vision tower is left out of the fine-tune and the release.
    # A full fine-tune keeps the weights in float32: a 2e-5 step is smaller than
    # bfloat16 can add to a weight, so half-precision weights would barely move.
    # With LoRA the base is frozen, so it can stay in bfloat16.
    model = AutoModelForCausalLM.from_pretrained(args.base, dtype=torch.bfloat16 if args.lora else torch.float32).cuda()
    if args.lora:
        from peft import LoraConfig, get_peft_model

        config = LoraConfig(r=args.lora, lora_alpha=2 * args.lora, lora_dropout=0.05, target_modules="all-linear", task_type="CAUSAL_LM")
        model = get_peft_model(model, config)
        model.print_trainable_parameters()
    lr = args.lr or (2e-4 if args.lora else 2e-5)
    params = [p for p in model.parameters() if p.requires_grad]
    optimizer = torch.optim.AdamW(params, lr=lr, weight_decay=0.01, betas=(0.9, 0.99))

    steps_per_epoch = math.ceil(len(train) / args.batch)
    total = int(steps_per_epoch * args.epochs)
    warmup = max(20, total // 20)

    def rate(step):
        if step < warmup:
            return (step + 1) / warmup
        done = (step - warmup) / max(1, total - warmup)
        return 0.05 + 0.95 * 0.5 * (1 + math.cos(math.pi * done))

    schedule = torch.optim.lr_scheduler.LambdaLR(optimizer, rate)
    model.train()
    step, started, log = 0, time.time(), []
    while step < total:
        for ids, mask, labels in batches(train, args.batch, True, pad):
            # One optimizer step over the whole batch, a few rows at a time.
            # Each piece is weighted by its answer tokens, so the gradient is
            # the same as one large forward pass.
            answer_tokens = int((labels[:, 1:] != -100).sum())
            loss_sum = 0.0
            for at in range(0, ids.shape[0], args.chunk):
                part = slice(at, at + args.chunk)
                part_ids, part_mask, part_labels = ids[part].cuda(), mask[part].cuda(), labels[part].cuda()
                logits, target, _ = answer_logits(model, part_ids, part_mask, part_labels)
                piece = torch.nn.functional.cross_entropy(logits, target, reduction="sum") / answer_tokens
                piece.backward()
                loss_sum += piece.item()
            loss = torch.tensor(loss_sum)
            torch.nn.utils.clip_grad_norm_(params, 1.0)
            optimizer.step()
            schedule.step()
            optimizer.zero_grad(set_to_none=True)
            step += 1
            if step % 50 == 0:
                print(f"step {step}/{total} loss {loss.item():.4f} {time.time() - started:.0f}s", flush=True)
            if step % steps_per_epoch == 0 or step == total:
                val_loss, val_exact = evaluate(model, val, args.chunk * 2, pad)
                log.append({"step": step, "val_loss": val_loss, "val_exact": val_exact})
                print(f"== step {step} val loss {val_loss:.4f} exact {val_exact:.4f}", flush=True)
            if step >= total:
                break

    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    if args.lora:
        model = model.merge_and_unload()
    model.to(torch.bfloat16).save_pretrained(out / "hf")
    tokenizer.save_pretrained(out / "hf")
    template = Path(args.base) / "chat_template.jinja"
    if template.exists():
        (out / "hf" / "chat_template.jinja").write_text(template.read_text())
    if version != 1 or made:
        (out / "hf" / "makase.json").write_text(json.dumps(made, indent=2) + "\n")
    (out / "train_log.json").write_text(json.dumps({"args": vars(args), "lr": lr, "log": log, "seconds": time.time() - started}, indent=2))
    print("saved", out / "hf")


if __name__ == "__main__":
    main()
