"""Saves what a teacher model would write at every answer token of a data file.

    python3 train/cache_logits.py --teacher runs/soup/hf --data data/union.jsonl --out cache/union

distill.py trains a small model to give the same odds as a large one. The
large one never changes, so its numbers are worked out once here and read from
disk after that.

For each answer token of each row, in the order of the file, the cache holds
the teacher's 32 most likely tokens and their scores:

    ids.u16      one row of 32 token ids per answer token
    scores.f16   their log-probabilities, most likely first
    offsets.i64  where each data row starts in the two files above, and the end
    meta.json    what was cached, from which teachers and which rows

With more than one `--teacher` the odds are averaged over them, which is what
asking all of them and taking the mean would give. They must share a tokenizer.

`python3 train/cache_logits.py --self-test` runs on a made-up model.
"""

import argparse
import hashlib
import json
import sys
from pathlib import Path

import numpy as np
import torch
from transformers import AutoModelForCausalLM, AutoTokenizer

import finetune

TOP = 32


def fingerprint(rows):
    """A short hash of the token ids of every row, to tell one set of rows from another."""
    h = hashlib.sha256()
    for ids, n_prompt in rows:
        h.update(np.asarray(ids + [-1, n_prompt], dtype=np.int64).tobytes())
    return h.hexdigest()[:16]


def offsets_of(rows):
    """Where each row's answer tokens start in the cache. One longer than `rows`."""
    counts = [len(ids) - n_prompt for ids, n_prompt in rows]
    return np.concatenate([[0], np.cumsum(counts)]).astype(np.int64)


@torch.no_grad()
def cache(teachers, rows, pad, top=TOP, size=256, device="cuda"):
    """The top ids and log-probabilities for every answer token, as two arrays."""
    offsets = offsets_of(rows)
    ids_out = np.zeros((int(offsets[-1]), top), dtype=np.uint16)
    scores_out = np.zeros((int(offsets[-1]), top), dtype=np.float16)
    for model in teachers:
        model.eval()
    agree, total = 0, 0
    for ids, mask, labels, group in finetune.batches(rows, size, False, pad, numbered=True):
        ids, mask, labels = ids.to(device), mask.to(device), labels.to(device)
        mean = None
        for model in teachers:
            logits, target, _ = finetune.answer_logits(model, ids, mask, labels)
            probs = torch.softmax(logits.float(), dim=-1)
            mean = probs if mean is None else mean + probs
        scores, best = torch.log(mean / len(teachers)).topk(top, dim=-1)
        agree += int((best[:, 0] == target).sum())
        total += int(target.numel())
        scores, best = scores.cpu().numpy(), best.cpu().numpy()
        at = 0
        for row in group:
            n = int(offsets[row + 1] - offsets[row])
            ids_out[offsets[row] : offsets[row + 1]] = best[at : at + n]
            scores_out[offsets[row] : offsets[row + 1]] = scores[at : at + n]
            at += n
        assert at == len(best), (at, len(best))
    return ids_out, scores_out, offsets, agree / max(total, 1)


def write(out, ids, scores, offsets, meta):
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    ids.tofile(out / "ids.u16")
    scores.tofile(out / "scores.f16")
    offsets.tofile(out / "offsets.i64")
    (out / "meta.json").write_text(json.dumps(meta, indent=2) + "\n")


def read(path, rows=None):
    """The cache as memory-mapped arrays. With `rows`, it must have been made from exactly those rows."""
    path = Path(path)
    meta = json.loads((path / "meta.json").read_text())
    offsets = np.fromfile(path / "offsets.i64", dtype=np.int64)
    shape = (int(offsets[-1]), meta["top"])
    ids = np.memmap(path / "ids.u16", dtype=np.uint16, mode="r", shape=shape)
    scores = np.memmap(path / "scores.f16", dtype=np.float16, mode="r", shape=shape)
    if rows is not None:
        if len(offsets) != len(rows) + 1 or not np.array_equal(offsets, offsets_of(rows)) or meta["rows_hash"] != fingerprint(rows):
            raise SystemExit(f"{path} was not made from these rows. Run cache_logits.py again")
    return ids, scores, offsets, meta


def self_test():
    import tempfile

    from transformers import LlamaConfig, LlamaForCausalLM

    torch.manual_seed(0)
    config = LlamaConfig(vocab_size=96, hidden_size=32, intermediate_size=48, num_hidden_layers=2, num_attention_heads=4, num_key_value_heads=2, tie_word_embeddings=True)
    a, b = LlamaForCausalLM(config).eval(), LlamaForCausalLM(config).eval()
    rows = [(list(range(3, 3 + n)), n - k) for n, k in ((9, 2), (5, 1), (12, 4), (7, 3), (6, 2))]
    ids, scores, offsets, _ = cache([a, b], rows, pad=0, top=8, size=2, device="cpu")
    assert offsets.tolist() == [0, 2, 3, 7, 10, 12], offsets
    assert ids.shape == (12, 8) and scores.dtype == np.float16
    # Each cached row is the mean of the two teachers' odds at that answer token, most likely first.
    for row, (tokens, n_prompt) in enumerate(rows):
        x = torch.tensor([tokens])
        with torch.no_grad():
            probs = (torch.softmax(a(x).logits[0].float(), -1) + torch.softmax(b(x).logits[0].float(), -1)) / 2
        for k in range(len(tokens) - n_prompt):
            want_scores, want_ids = torch.log(probs[n_prompt - 1 + k]).topk(8)
            at = offsets[row] + k
            assert ids[at].tolist() == want_ids.tolist(), (row, k)
            assert np.allclose(scores[at].astype(np.float32), want_scores.numpy(), atol=2e-3), (row, k)
            assert all(scores[at][i] >= scores[at][i + 1] for i in range(7))
    # One teacher alone gives its own odds, and the order of the batches does not matter.
    one, _, _, _ = cache([a], rows, pad=0, top=8, size=5, device="cpu")
    again, _, _, _ = cache([a], rows, pad=0, top=8, size=1, device="cpu")
    assert np.array_equal(one, again)
    with tempfile.TemporaryDirectory() as tmp:
        write(tmp, ids, scores, offsets, {"top": 8, "rows": len(rows), "rows_hash": fingerprint(rows)})
        got_ids, got_scores, got_offsets, meta = read(tmp, rows)
        assert np.array_equal(got_ids, ids) and np.array_equal(got_scores, scores) and np.array_equal(got_offsets, offsets) and meta["top"] == 8
        for other in (rows[:-1], rows[:-1] + [(rows[-1][0], rows[-1][1] + 1)], rows[:-1] + [([9] + rows[-1][0][1:], rows[-1][1])]):
            try:
                read(tmp, other)
                raise AssertionError("a cache made from other rows must be refused")
            except SystemExit:
                pass
    print("cache_logits.py passes its self-test")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--teacher", action="append", default=[], help="a model directory. May be given more than once")
    ap.add_argument("--data")
    ap.add_argument("--out")
    ap.add_argument("--top", type=int, default=TOP)
    ap.add_argument("--batch", type=int, default=256)
    ap.add_argument("--limit", type=int, default=None)
    args = ap.parse_args()
    if args.self_test:
        return self_test()
    if not (args.teacher and args.data and args.out):
        ap.error("--teacher, --data and --out are required")

    tokenizer = AutoTokenizer.from_pretrained(args.teacher[0])
    for other in args.teacher[1:]:
        assert AutoTokenizer.from_pretrained(other).get_vocab() == tokenizer.get_vocab(), f"{other} has another tokenizer"
    assert len(tokenizer) <= 65536, "token ids are stored in 16 bits"
    version = finetune.versions(args.teacher[0])[0]
    pad = tokenizer.pad_token_id if tokenizer.pad_token_id is not None else tokenizer.eos_token_id
    rows = finetune.load(args.data, tokenizer, args.limit, version)
    teachers = [AutoModelForCausalLM.from_pretrained(path, dtype=torch.float32).cuda() for path in args.teacher]
    ids, scores, offsets, agree = cache(teachers, rows, pad, args.top, args.batch)
    meta = {"top": args.top, "rows": len(rows), "rows_hash": fingerprint(rows), "tokens": int(offsets[-1]), "teachers": args.teacher, "data": args.data, "wire_version": version, "vocab": len(tokenizer), "teacher_top1": agree}
    write(args.out, ids, scores, offsets, meta)
    print(f"{len(rows)} rows, {int(offsets[-1])} answer tokens, the teacher's first choice is the answer's token {agree:.4%} of the time")
    print("wrote", args.out)


if __name__ == "__main__":
    sys.exit(main())
