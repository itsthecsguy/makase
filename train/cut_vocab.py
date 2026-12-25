"""Cuts a model's vocabulary down to the tokens Makase uses.

    python3 train/cut_vocab.py --src models/SmolLM2-135M \
        --data train/data/union.jsonl --val train/data/val.jsonl \
        --policy train/policy.json --target-vocab 6144 --pre smollm \
        --out models/SmolLM2-135M-v6144

A general model carries tens of thousands of tokens Makase never reads or
writes. Each one costs a row of the embedding table in the file and in memory,
and a string in the tokenizer the binary builds on every start. The output is
a model directory like the source, with a smaller embedding table and a
tokenizer that numbers its tokens from 0 to the target. Fine-tuning then runs
on it as on any other model.

What is kept, in this order, until the target is reached:

1. the control tokens, and every token of one character
2. every token a string in policy.json is made of
3. the tokens the data uses, most used first
4. the earliest merges made of plain ASCII, if there is still room

A kept token keeps the two tokens it is merged from, so the tokenizer can
still reach it. Text made of dropped tokens is split into smaller kept ones,
and it decodes to the same text.

The data does not fit whole. The 0.4 training rows use 12,141 of SmolLM2's
49,152 tokens, and the answers alone use 6,798. Cut to 6,144, the kept tokens
still cover 99.90% of the tokens in those rows. The rest are rare words, which
are spelled out in pieces in 63,668 of the 501,564 rows. That costs nothing
that could be measured: with the same seed, a model trained on all 49,152
tokens got 98.76% of the validation rows exactly right, and one trained on
the 6,144 got 98.74%.

`python3 train/cut_vocab.py --self-test` checks the choosing and renumbering on
a made-up vocabulary. It needs no model and no libraries.
"""

import argparse
import collections
import json
import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def parents(merges):
    """For each merged token, the pair it is made from. The first merge that makes it wins."""
    made = {}
    for a, b in merges:
        made.setdefault(a + b, (a, b))
    return made


def with_parents(token, made, kept):
    """The tokens to add so `token` and all it is merged from are kept."""
    new, stack = [], [token]
    seen = set()
    while stack:
        t = stack.pop()
        if t in kept or t in seen:
            continue
        seen.add(t)
        new.append(t)
        if t in made:
            stack.extend(made[t])
    return new


def plain(token):
    """Printable ASCII, with the tokenizer's marks for a space, a newline and a tab."""
    return all(33 <= ord(c) <= 126 or c in "ĠĊĉ" for c in token)


def choose(vocab, merges, added, must, counts, target):
    """The ids to keep, in their old order.

    `vocab` maps a token to its id, `added` is the control tokens by id, `must`
    is a list of token ids no cut may drop, and `counts` says how often the
    data uses each id.
    """
    made = parents(merges)
    # Some tokenizers list a control token only among the added ones.
    by_id = {i: t for t, i in vocab.items()} | added
    kept = set()

    def add(token, room):
        new = with_parents(token, made, kept)
        if len(kept) + len(new) > room:
            return False
        kept.update(new)
        return True

    always = [added[i] for i in sorted(added)] + sorted((t for t in vocab if len(t) == 1), key=vocab.get)
    for token in always + [by_id[i] for i in must if i in by_id]:
        if not add(token, target):
            raise SystemExit(f"{target} tokens cannot hold the control tokens, the single characters and what the policy needs")
    needed = len(kept)
    # Most used first. A token that does not fit with its parents is passed
    # over, and a smaller one further down may still fit.
    for i in sorted(counts, key=lambda i: (-counts[i], i)):
        if len(kept) >= target:
            break
        add(by_id[i], target)
    used = len(kept)
    for i in sorted(by_id):
        if len(kept) >= target:
            break
        if plain(by_id[i]):
            add(by_id[i], target)
    for i in sorted(by_id):
        if len(kept) >= target:
            break
        add(by_id[i], target)
    if len(kept) != target:
        raise SystemExit(f"the vocabulary has {len(vocab)} tokens, fewer than the {target} asked for")
    ids = sorted({vocab[t] for t in kept if t in vocab} | set(added))
    return ids, {"needed": needed, "from_data": used - needed, "filled": len(kept) - used}


def cut_tokenizer(tj, ids):
    """tokenizer.json with only the kept tokens, numbered from 0 in their old order."""
    new = {old: n for n, old in enumerate(ids)}
    out = json.loads(json.dumps(tj))
    vocab = tj["model"]["vocab"]
    out["model"]["vocab"] = {t: new[i] for t, i in sorted(vocab.items(), key=lambda item: item[1]) if i in new}
    kept = set(out["model"]["vocab"])
    pairs = [m.split(" ") if isinstance(m, str) else list(m) for m in tj["model"]["merges"]]
    out["model"]["merges"] = [m for m, (a, b) in zip(tj["model"]["merges"], pairs) if a in kept and b in kept and a + b in kept]
    for token in out["added_tokens"]:
        token["id"] = new[token["id"]]
    return out, new


def self_test():
    letters = "abcdefghijĠ"
    merges = [("a", "b"), ("ab", "c"), ("d", "e"), ("Ġ", "ab"), ("abc", "de"), ("f", "g"), ("h", "i"), ("fg", "hi"), ("é", "é")]
    tokens = ["<end>", "<start>"] + list(letters) + ["é"] + [a + b for a, b in merges]
    vocab = {t: i for i, t in enumerate(tokens)}
    added = {0: "<end>", 1: "<start>"}
    tj = {"added_tokens": [{"id": 0, "content": "<end>"}, {"id": 1, "content": "<start>"}], "model": {"vocab": vocab, "merges": [f"{a} {b}" for a, b in merges]}}
    singles = 2 + len(letters) + 1

    # `abcde` is used and brings `abc`, `ab` and `de` with it.
    ids, how = choose(vocab, merges, added, [], {vocab["abcde"]: 5, vocab["fghi"]: 1}, singles + 4)
    assert [tokens[i] for i in ids][singles:] == ["ab", "abc", "de", "abcde"], [tokens[i] for i in ids]
    assert how == {"needed": singles, "from_data": 4, "filled": 0}, how
    # One slot left: `fghi` needs three, so it is passed over and the earliest plain merge takes the slot.
    ids, how = choose(vocab, merges, added, [], {vocab["abcde"]: 5, vocab["fghi"]: 1}, singles + 5)
    assert [tokens[i] for i in ids][singles:] == ["ab", "abc", "de", "Ġab", "abcde"] and how["filled"] == 1, [tokens[i] for i in ids]
    # What must be kept comes before what is merely used a lot.
    ids, _ = choose(vocab, merges, added, [vocab["fghi"]], {vocab["abcde"]: 50}, singles + 3)
    assert [tokens[i] for i in ids][singles:] == ["fg", "hi", "fghi"]
    # With room to spare, a token that is not plain ASCII comes last.
    ids, how = choose(vocab, merges, added, [], {}, len(tokens))
    assert ids == list(range(len(tokens))) and how["filled"] == len(merges)
    try:
        choose(vocab, merges, added, [], {}, singles - 1)
        raise AssertionError("a target below the single characters must be refused")
    except SystemExit:
        pass
    try:
        choose(vocab, merges, added, [], {}, len(tokens) + 1)
        raise AssertionError("a target above the vocabulary must be refused")
    except SystemExit:
        pass

    ids, _ = choose(vocab, merges, added, [], {vocab["abcde"]: 5}, singles + 4)
    out, new = cut_tokenizer(tj, ids)
    cut = out["model"]["vocab"]
    assert sorted(cut.values()) == list(range(len(ids))) and cut["<end>"] == 0 and cut["<start>"] == 1
    assert [t["id"] for t in out["added_tokens"]] == [0, 1]
    assert out["model"]["merges"] == ["a b", "ab c", "d e", "abc de"], out["model"]["merges"]
    assert all(new[vocab[t]] == n for t, n in cut.items())
    # Order is kept, so a control token keeps its id and the cut is the same on every run.
    assert [t for t, _ in sorted(cut.items(), key=lambda item: item[1])] == [tokens[i] for i in ids]
    for a, b in (m.split(" ") for m in out["model"]["merges"]):
        assert a in cut and b in cut and a + b in cut
    assert tj["model"]["vocab"] is vocab and len(tj["model"]["merges"]) == len(merges), "the source must not change"
    print("cut_vocab.py passes its self-test")


def strings(value):
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict):
        for item in value.values():
            yield from strings(item)
    elif isinstance(value, list):
        for item in value:
            yield from strings(item)


def rows(paths):
    for path in paths:
        with open(path) as lines:
            for line in lines:
                if line.strip():
                    yield json.loads(line)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--src", help="the model directory to cut")
    ap.add_argument("--data", action="append", default=[], help="training rows. May be given more than once")
    ap.add_argument("--val", action="append", default=[], help="validation rows. May be given more than once")
    ap.add_argument("--policy", default=str(HERE / "policy.json"))
    ap.add_argument("--target-vocab", type=int, default=6144)
    ap.add_argument("--wire", type=int, default=2, help="the reply form the model will be trained on")
    ap.add_argument("--pre", default=None, help="llama.cpp's name for the source tokenizer's pre-tokenizer, such as smollm. to_gguf.py reads it")
    ap.add_argument("--out")
    args = ap.parse_args()
    if args.self_test:
        return self_test()
    if not (args.src and args.out and args.data and args.val):
        ap.error("--src, --data, --val and --out are required")

    import torch
    from safetensors.torch import load_file, save_file
    from transformers import AutoModelForCausalLM, AutoTokenizer

    import prompt
    import wire

    src, out = Path(args.src), Path(args.out)
    tj = json.loads((src / "tokenizer.json").read_text())
    if tj["model"]["type"] != "BPE":
        raise SystemExit("cut_vocab.py cuts BPE tokenizers only")
    vocab = tj["model"]["vocab"]
    merges = [tuple(m.split(" ")) if isinstance(m, str) else tuple(m) for m in tj["model"]["merges"]]
    added = {a["id"]: a["content"] for a in tj["added_tokens"]}
    full = AutoTokenizer.from_pretrained(src)
    name = prompt.style(full)

    def answer(row):
        if args.wire == 1:
            return row["answer"]
        text = wire.to_v2(row["answer"])
        if text is None:
            raise SystemExit(f"this answer has no compact form: {row['answer']}")
        return text

    def encode(tokenizer, row):
        return prompt.encode(tokenizer, row["themes"], row["fonts"], row["request"], answer(row), version=args.wire)

    counts, written, seen = collections.Counter(), set(), 0
    for row in rows(args.data + args.val):
        ids, n_prompt = encode(full, row)
        counts.update(ids)
        written.update(ids[n_prompt:])
        seen += 1
    must = set()
    for text in strings(json.loads(Path(args.policy).read_text())):
        for form in (text, " " + text):
            must.update(full.encode(form, add_special_tokens=False))
    for marks in prompt.STYLES[name].values():
        must.update(full.encode(marks, add_special_tokens=False))
    print(f"{seen} rows use {len(counts)} of {len(vocab)} tokens, {len(written)} of them in answers. The policy needs {len(must)}", flush=True)

    ids, how = choose(vocab, merges, added, sorted(must), counts, args.target_vocab)
    assert len(ids) == args.target_vocab, (len(ids), args.target_vocab)
    new_tj, new = cut_tokenizer(tj, ids)
    total = sum(counts.values())
    covered = sum(n for i, n in counts.items() if i in new)
    print(f"kept {len(ids)}: {how['needed']} needed, {how['from_data']} more from the data, {how['filled']} filled in")
    print(f"the kept tokens cover {covered / total:.4%} of the tokens in the data, {sum(1 for i in counts if i in new)} of the {len(counts)} it uses and {sum(1 for i in written if i in new)} of the {len(written)} in answers")
    print(f"merges kept: {len(new_tj['model']['merges'])} of {len(merges)}")

    out.mkdir(parents=True, exist_ok=True)
    skip = {"model.safetensors", "tokenizer.json", "vocab.json", "merges.txt", "config.json", "generation_config.json", "tokenizer_config.json"}
    for item in src.iterdir():
        if item.is_file() and item.name not in skip:
            shutil.copy(item, out / item.name)
    (out / "tokenizer.json").write_text(json.dumps(new_tj, ensure_ascii=False))
    (out / "vocab.json").write_text(json.dumps(new_tj["model"]["vocab"], ensure_ascii=False))
    (out / "merges.txt").write_text("#version: 0.2\n" + "".join((m if isinstance(m, str) else " ".join(m)) + "\n" for m in new_tj["model"]["merges"]))

    def renumber(config):
        for key, value in config.items():
            if key.endswith("_token_id") and isinstance(value, int):
                config[key] = new[value]
        return config

    config = renumber(json.loads((src / "config.json").read_text()))
    config["vocab_size"] = len(ids)
    (out / "config.json").write_text(json.dumps(config, indent=2) + "\n")
    if (src / "generation_config.json").exists():
        (out / "generation_config.json").write_text(json.dumps(renumber(json.loads((src / "generation_config.json").read_text())), indent=2) + "\n")
    if (src / "tokenizer_config.json").exists():
        tc = json.loads((src / "tokenizer_config.json").read_text())
        if "added_tokens_decoder" in tc:
            tc["added_tokens_decoder"] = {str(new[int(i)]): token for i, token in tc["added_tokens_decoder"].items()}
        (out / "tokenizer_config.json").write_text(json.dumps(tc, indent=2, ensure_ascii=False) + "\n")

    state = load_file(src / "model.safetensors")
    rows_kept = torch.tensor(ids)
    tables = [key for key, tensor in state.items() if tensor.ndim == 2 and tensor.shape[0] == len(vocab)]
    if not tables:
        raise SystemExit("found no table with one row per token")
    for key in tables:
        print(f"{key}: {tuple(state[key].shape)} -> ", end="")
        state[key] = state[key][rows_kept].contiguous()
        print(tuple(state[key].shape))
    save_file(state, out / "model.safetensors", metadata={"format": "pt"})
    (out / "makase.json").write_text(json.dumps({"wire_version": args.wire, "prompt_version": args.wire, "vocab": len(ids), "source": src.name, "pre": args.pre}, indent=2) + "\n")
    (out / "keep.json").write_text(json.dumps(ids))

    # The cut tokenizer must give back the same text for every row, and the
    # same tokens wherever the full one used only kept tokens.
    cut = AutoTokenizer.from_pretrained(out)
    assert len(cut) == len(ids), (len(cut), len(ids))
    same = split = 0
    for row in rows(args.val + args.data):
        a, a_prompt = encode(full, row)
        b, b_prompt = encode(cut, row)
        assert cut.decode(b) == full.decode(a), row["request"]
        assert cut.decode(b[b_prompt:]) == answer(row) + prompt.STYLES[name]["end"], row["request"]
        if all(i in new for i in a):
            assert [new[i] for i in a] == b and a_prompt == b_prompt, row["request"]
            same += 1
        else:
            split += 1
    print(f"{same + split} rows decode to the same text: {same} split as before, {split} split into smaller tokens")

    # The cut model must give the same numbers as the full one for the tokens it kept.
    big = AutoModelForCausalLM.from_pretrained(src, dtype=torch.float32).eval()
    small = AutoModelForCausalLM.from_pretrained(out, dtype=torch.float32).eval()
    assert small.get_input_embeddings().weight.shape[0] == len(ids)
    checked, worst = 0, 0.0
    with torch.no_grad():
        for row in rows(args.val):
            a, _ = encode(full, row)
            if not all(i in new for i in a):
                continue
            want = big(torch.tensor([a])).logits[0][:, rows_kept]
            got = small(torch.tensor([[new[i] for i in a]])).logits[0]
            worst = max(worst, float((want - got).abs().max()))
            assert bool((want.argmax(-1) == got.argmax(-1)).all()), row["request"]
            checked += 1
            if checked == 32:
                break
    assert checked and worst < 1e-3, (checked, worst)
    print(f"the cut model matches the full one on {checked} rows, largest difference {worst:.2e}")
    print("wrote", out)


if __name__ == "__main__":
    sys.exit(main())
