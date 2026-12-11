"""Cuts a small model out of a larger one, as a starting point for distill.py.

    python3 train/prune_student.py --src models/SmolLM2-135M-v6144 \
        --val data/val.jsonl --out models/makase-19M-init

A model trained from random weights has to learn English before it can learn
Makase. One cut from a trained model starts with words that mean similar
things already close together, and distill.py then teaches it the answers.

The source is run over `--rows` validation prompts, and what it does there
decides what is kept:

    layers    the first, the last, and the ones in between that change their
              input the most (lowest cosine between what goes in and what
              comes out)
    width     the channels of the residual stream with the largest values
    FFN       in each kept layer, the neurons with the largest output
    heads     in each kept layer, the key/value groups whose heads write the
              most. A group that needs more query heads than the source had
              gets copies of its strongest ones, and the copies share that
              head's output weights between them, so nothing changes at first.

Every score is taken over the tokens of the request and the answer, not the
long system line in front, which is the same in every prompt. The norm weights
are rescaled for the channels that are gone.

The default shape is the 0.4 student: 7 layers, 512 wide, 1024 in the FFN,
8 heads in 2 key/value groups, 18.8M weights with a 6,144 token vocabulary.
Both 512 and 1024 are multiples of 256, which the K quantizations need.

`python3 train/prune_student.py --self-test` runs on a made-up model.
"""

import argparse
import json
import shutil
import sys
from pathlib import Path

import torch
from transformers import AutoModelForCausalLM, AutoTokenizer, LlamaConfig, LlamaForCausalLM

import finetune
import prompt


def pick_layers(cosine, keep):
    """The layers to keep, in order: the first, the last, and the interior ones that change their input most."""
    n = len(cosine)
    if keep >= n:
        return list(range(n))
    if keep < 2:
        raise SystemExit("a student needs at least two layers")
    inner = sorted(range(1, n - 1), key=lambda i: (cosine[i], i))[: keep - 2]
    return sorted([0, n - 1] + inner)


def top(scores, keep):
    """The places of the `keep` largest scores, in their old order."""
    order = sorted(range(len(scores)), key=lambda i: (-float(scores[i]), i))[:keep]
    return sorted(order)


def pick_heads(scores, groups, keep_groups, per_group):
    """Which source heads a layer of the student is made of.

    `scores` has one number per query head. The source has `groups` key/value
    groups of equal size. Gives the kept groups, and for each a list of
    `per_group` source heads, where a head named twice is a copy.
    """
    size = len(scores) // groups
    by_group = [list(range(g * size, (g + 1) * size)) for g in range(groups)]
    kept = top([sum(float(scores[h]) for h in heads) for heads in by_group], keep_groups)
    chosen = []
    for g in kept:
        ranked = sorted(by_group[g], key=lambda h: (-float(scores[h]), h))
        heads = sorted(ranked[:per_group])
        extra = 0
        while len(heads) < per_group:
            heads.append(ranked[extra % len(ranked)])
            extra += 1
        chosen.append(heads)
    return kept, chosen


class Scores:
    """What the source does on the calibration prompts."""

    def __init__(self, model):
        config = model.config
        self.layers = config.num_hidden_layers
        self.heads = config.num_attention_heads
        self.head_dim = model.model.layers[0].self_attn.q_proj.out_features // self.heads
        width = config.hidden_size
        self.cosine = torch.zeros(self.layers, dtype=torch.float64)
        self.stream = torch.zeros(self.layers + 1, width, dtype=torch.float64)
        self.ffn = torch.zeros(self.layers, config.intermediate_size, dtype=torch.float64)
        self.head = torch.zeros(self.layers, self.heads, dtype=torch.float64)
        self.norm_in = {}
        self.tokens = 0

    @torch.no_grad()
    def run(self, model, batches):
        """`batches` gives token ids, the attention mask, and which tokens count."""
        picked = {}
        hooks = []
        for at, layer in enumerate(model.model.layers):
            hooks.append(layer.mlp.down_proj.register_forward_pre_hook(lambda _m, args, at=at: self._add(self.ffn[at], args[0], picked)))
            hooks.append(layer.self_attn.o_proj.register_forward_pre_hook(lambda _m, args, at=at: self._heads(at, args[0], picked)))
            for name in ("input_layernorm", "post_attention_layernorm"):
                hooks.append(getattr(layer, name).register_forward_pre_hook(lambda _m, args, key=(at, name): self._norm(key, args[0], picked)))
        hooks.append(model.model.norm.register_forward_pre_hook(lambda _m, args: self._norm("final", args[0], picked)))
        try:
            for ids, mask, counted in batches:
                picked["mask"] = counted
                states = model(input_ids=ids, attention_mask=mask, output_hidden_states=True).hidden_states
                for at in range(self.layers + 1):
                    self.stream[at] += (states[at][counted].double() ** 2).sum(0).cpu()
                for at in range(self.layers):
                    cos = torch.nn.functional.cosine_similarity(states[at][counted].float(), states[at + 1][counted].float(), dim=-1)
                    self.cosine[at] += cos.double().sum().cpu()
                self.tokens += int(counted.sum())
        finally:
            for hook in hooks:
                hook.remove()
        return self

    def _add(self, total, value, picked):
        total += (value[picked["mask"]].double() ** 2).sum(0).cpu()

    def _heads(self, at, value, picked):
        per_head = value[picked["mask"]].double().reshape(-1, self.heads, self.head_dim)
        self.head[at] += (per_head**2).sum((0, 2)).cpu()

    def _norm(self, key, value, picked):
        square = (value[picked["mask"]].double() ** 2).sum(0).cpu()
        self.norm_in[key] = self.norm_in.get(key, 0) + square


def plan(scores, layers, width, ffn, heads, groups, source_groups):
    """What to keep, from the scores."""
    cosine = (scores.cosine / max(scores.tokens, 1)).tolist()
    kept_layers = pick_layers(cosine, layers)
    # Each kept layer has the same say, whatever the size of its values.
    channel = torch.zeros(scores.stream.shape[1], dtype=torch.float64)
    for at in kept_layers:
        rms = (scores.stream[at + 1] / max(scores.tokens, 1)).sqrt()
        channel += rms / rms.mean().clamp_min(1e-12)
    channels = top(channel, width)
    per_layer = []
    for at in kept_layers:
        kept_groups, chosen = pick_heads(scores.head[at], source_groups, groups, heads // groups)
        per_layer.append({"layer": at, "neurons": top(scores.ffn[at], ffn), "groups": kept_groups, "heads": chosen})
    return {"layers": kept_layers, "cosine": cosine, "channels": channels, "per_layer": per_layer}


def norm_scale(square, channels):
    """How much larger the root mean square of a norm's input is once only `channels` are left."""
    if square is None:
        return 1.0
    all_mean = float(square.sum()) / len(square)
    kept_mean = float(square[channels].sum()) / len(channels)
    return (kept_mean / all_mean) ** 0.5 if all_mean > 0 and kept_mean > 0 else 1.0


def build(source, scores, kept, heads, groups, noise=0.0, seed=0):
    """The student, with weights sliced from the source."""
    old = source.config
    head_dim = scores.head_dim
    channels = torch.tensor(kept["channels"])
    width, ffn = len(kept["channels"]), len(kept["per_layer"][0]["neurons"])
    # Everything the student does not change is the source's: the vocabulary,
    # the rotary positions, the longest context and the control tokens.
    fields = old.to_dict()
    for key in ("architectures", "model_type", "transformers_version", "_name_or_path", "dtype", "torch_dtype", "head_dim"):
        fields.pop(key, None)
    fields.update(hidden_size=width, intermediate_size=ffn, num_hidden_layers=len(kept["layers"]), num_attention_heads=heads, num_key_value_heads=groups, tie_word_embeddings=True)
    if heads * head_dim != width:
        fields["head_dim"] = head_dim
    student = LlamaForCausalLM(LlamaConfig(**fields))
    generator = torch.Generator().manual_seed(seed)

    def rows_of(heads_or_groups):
        return torch.tensor([h * head_dim + d for h in heads_or_groups for d in range(head_dim)])

    with torch.no_grad():
        student.model.embed_tokens.weight.copy_(source.model.embed_tokens.weight[:, channels])
        student.model.norm.weight.copy_(source.model.norm.weight[channels] * norm_scale(scores.norm_in.get("final"), channels))
        for new, layer in zip(student.model.layers, kept["per_layer"]):
            src = source.model.layers[layer["layer"]]
            flat = [h for group in layer["heads"] for h in group]
            q_rows, kv_rows = rows_of(flat), rows_of(layer["groups"])
            q = src.self_attn.q_proj.weight[q_rows][:, channels].clone()
            o = src.self_attn.o_proj.weight[channels][:, q_rows].clone()
            # A head that appears more than once shares its output weights between
            # the copies. Each copy after the first gets a little noise in its
            # query weights, or the copies would stay the same for ever.
            seen = {}
            for place, head in enumerate(flat):
                span = slice(place * head_dim, (place + 1) * head_dim)
                o[:, span] /= flat.count(head)
                if head in seen and noise:
                    q[span] += noise * q[span].std() * torch.randn(q[span].shape, generator=generator)
                seen[head] = True
            new.self_attn.q_proj.weight.copy_(q)
            new.self_attn.o_proj.weight.copy_(o)
            new.self_attn.k_proj.weight.copy_(src.self_attn.k_proj.weight[kv_rows][:, channels])
            new.self_attn.v_proj.weight.copy_(src.self_attn.v_proj.weight[kv_rows][:, channels])
            neurons = torch.tensor(layer["neurons"])
            new.mlp.gate_proj.weight.copy_(src.mlp.gate_proj.weight[neurons][:, channels])
            new.mlp.up_proj.weight.copy_(src.mlp.up_proj.weight[neurons][:, channels])
            new.mlp.down_proj.weight.copy_(src.mlp.down_proj.weight[channels][:, neurons])
            for name in ("input_layernorm", "post_attention_layernorm"):
                scale = norm_scale(scores.norm_in.get((layer["layer"], name)), channels)
                getattr(new, name).weight.copy_(getattr(src, name).weight[channels] * scale)
    student.tie_weights()
    return student


def calibration(tokenizer, path, rows, version, size=32, device="cuda"):
    """Batches of validation prompts, with the request and the answer marked as the tokens that count."""
    name = prompt.style(tokenizer)
    pad = tokenizer.pad_token_id if tokenizer.pad_token_id is not None else tokenizer.eos_token_id
    loaded = []
    for line in Path(path).read_text().splitlines():
        if not line.strip():
            continue
        row = json.loads(line)
        ids, _ = prompt.encode(tokenizer, row["themes"], row["fonts"], row["request"], finetune.answer_text(row["answer"], version), version=version)
        head = len(tokenizer.encode(prompt.prefix(row["themes"], row["fonts"], name, version), add_special_tokens=False))
        loaded.append((ids, head))
        if len(loaded) >= rows:
            break
    for start in range(0, len(loaded), size):
        group = loaded[start : start + size]
        longest = max(len(ids) for ids, _ in group)
        ids = torch.full((len(group), longest), pad, dtype=torch.long)
        mask = torch.zeros((len(group), longest), dtype=torch.long)
        counted = torch.zeros((len(group), longest), dtype=torch.bool)
        for r, (tokens, head) in enumerate(group):
            ids[r, : len(tokens)] = torch.tensor(tokens)
            mask[r, : len(tokens)] = 1
            counted[r, head : len(tokens)] = True
        yield ids.to(device), mask.to(device), counted.to(device)


def self_test():
    torch.manual_seed(0)
    assert pick_layers([0.9, 0.5, 0.99, 0.2, 0.7, 0.1], 4) == [0, 1, 3, 5]
    assert pick_layers([0.1, 0.9, 0.8, 0.95], 3) == [0, 2, 3]
    assert pick_layers([0.5, 0.5], 7) == [0, 1]
    assert top([3, 9, 1, 9, 5], 3) == [1, 3, 4] and top([1, 1, 1], 2) == [0, 1]
    # Nine heads in three groups, down to two groups of four: the weakest group goes, and each kept group copies its strongest head.
    assert pick_heads([1, 5, 2, 9, 9, 9, 4, 3, 8], 3, 2, 4) == ([1, 2], [[3, 4, 5, 3], [6, 7, 8, 8]])
    assert pick_heads([1, 5, 2, 9, 9, 9, 4, 3, 8], 3, 2, 2) == ([1, 2], [[3, 4], [6, 8]])
    assert pick_heads([1, 5, 2, 9], 2, 2, 2) == ([0, 1], [[0, 1], [2, 3]])
    square = torch.tensor([4.0, 0.0, 4.0, 0.0])
    assert abs(norm_scale(square, torch.tensor([0, 2])) - 2**0.5) < 1e-9 and norm_scale(None, None) == 1.0

    config = LlamaConfig(vocab_size=64, hidden_size=24, intermediate_size=40, num_hidden_layers=4, num_attention_heads=6, num_key_value_heads=2, tie_word_embeddings=True, max_position_embeddings=128)
    source = LlamaForCausalLM(config).eval()
    ids = torch.randint(3, 64, (5, 12))
    mask = torch.ones_like(ids)
    counted = torch.zeros_like(ids, dtype=torch.bool)
    counted[:, 4:] = True
    scores = Scores(source).run(source, [(ids, mask, counted)])
    assert scores.tokens == 40 and scores.head_dim == 4
    assert scores.stream.shape == (5, 24) and bool((scores.ffn > 0).all()) and bool((scores.head > 0).all())
    assert set(scores.norm_in) == {(at, name) for at in range(4) for name in ("input_layernorm", "post_attention_layernorm")} | {"final"}
    # Only the counted tokens are scored.
    alone = Scores(source).run(source, [(ids, mask, torch.ones_like(counted))])
    assert alone.tokens == 60 and not torch.allclose(alone.stream, scores.stream)

    with torch.no_grad():
        want = source(ids).logits
        # Keeping everything changes nothing.
        kept = plan(scores, 4, 24, 40, 6, 2, 2)
        assert kept["layers"] == [0, 1, 2, 3] and kept["channels"] == list(range(24))
        same = build(source, scores, kept, 6, 2).eval()
        assert torch.allclose(same(ids).logits, want, atol=1e-5), float((same(ids).logits - want).abs().max())
        # Two more heads, as copies with shared output weights, change nothing either.
        kept = plan(scores, 4, 24, 40, 8, 2, 2)
        assert all(len(group) == 4 and len(set(group)) == 3 for layer in kept["per_layer"] for group in layer["heads"])
        wider = build(source, scores, kept, 8, 2).eval()
        assert wider.config.num_attention_heads == 8 and wider.model.layers[0].self_attn.q_proj.out_features == 32
        assert torch.allclose(wider(ids).logits, want, atol=1e-5), float((wider(ids).logits - want).abs().max())
        # With noise the copies differ from the heads they came from.
        noisy = build(source, scores, kept, 8, 2, noise=0.05).eval()
        assert not torch.allclose(noisy(ids).logits, want, atol=1e-5)
        # A real cut has the shape asked for, and still runs.
        kept = plan(scores, 3, 16, 24, 4, 1, 2)
        small = build(source, scores, kept, 4, 1).eval()
        layer = small.model.layers[0]
        assert len(small.model.layers) == 3 and kept["layers"][0] == 0 and kept["layers"][-1] == 3
        assert small.model.embed_tokens.weight.shape == (64, 16) and layer.mlp.gate_proj.weight.shape == (24, 16) and layer.mlp.down_proj.weight.shape == (16, 24)
        assert layer.self_attn.q_proj.weight.shape == (16, 16) and layer.self_attn.k_proj.weight.shape == (4, 16) and layer.self_attn.o_proj.weight.shape == (16, 16)
        assert small.lm_head.weight is small.model.embed_tokens.weight
        assert torch.isfinite(small(ids).logits).all()
        assert torch.equal(small.model.embed_tokens.weight, source.model.embed_tokens.weight[:, torch.tensor(kept["channels"])])
    # The 0.4 student has the size the plan gives.
    shape = LlamaConfig(vocab_size=6144, hidden_size=512, intermediate_size=1024, num_hidden_layers=7, num_attention_heads=8, num_key_value_heads=2, tie_word_embeddings=True)
    count = sum(p.numel() for p in LlamaForCausalLM(shape).parameters())
    assert count == 6144 * 512 + 7 * (2 * 512 * 512 + 2 * 128 * 512 + 3 * 512 * 1024 + 2 * 512) + 512, count
    assert 18.7e6 < count < 18.8e6
    print(f"prune_student.py passes its self-test. The 0.4 student has {count / 1e6:.2f}M weights")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--src", help="the model directory to cut from")
    ap.add_argument("--val", help="rows to run the source over")
    ap.add_argument("--out")
    ap.add_argument("--rows", type=int, default=4096)
    ap.add_argument("--layers", type=int, default=7)
    ap.add_argument("--hidden", type=int, default=512)
    ap.add_argument("--ffn", type=int, default=1024)
    ap.add_argument("--heads", type=int, default=8)
    ap.add_argument("--kv-heads", type=int, default=2)
    ap.add_argument("--noise", type=float, default=0.02, help="how far a copied head's query weights are moved, as a share of their spread")
    ap.add_argument("--seed", type=int, default=0)
    args = ap.parse_args()
    if args.self_test:
        return self_test()
    if not (args.src and args.val and args.out):
        ap.error("--src, --val and --out are required")
    if args.heads % args.kv_heads:
        ap.error("--heads must be a multiple of --kv-heads")

    tokenizer = AutoTokenizer.from_pretrained(args.src)
    version = finetune.versions(args.src)[0]
    source = AutoModelForCausalLM.from_pretrained(args.src, dtype=torch.float32).cuda().eval()
    scores = Scores(source).run(source, calibration(tokenizer, args.val, args.rows, version))
    if args.heads * scores.head_dim != args.hidden:
        print(f"note: {args.heads} heads of {scores.head_dim} do not make {args.hidden}, so the student names its head size in config.json")
    kept = plan(scores, args.layers, args.hidden, args.ffn, args.heads, args.kv_heads, source.config.num_key_value_heads)
    print(f"scored {scores.tokens} tokens of the request and the answer")
    print("cosine by layer:", " ".join(f"{c:.3f}" for c in kept["cosine"]))
    print("layers kept:", kept["layers"])
    for layer in kept["per_layer"]:
        print(f"  layer {layer['layer']}: key/value groups {layer['groups']}, heads {layer['heads']}")
    student = build(source.cpu(), scores, kept, args.heads, args.kv_heads, args.noise, args.seed)
    count = sum(p.numel() for p in student.parameters())
    print(f"{count / 1e6:.2f}M weights, from {sum(p.numel() for p in source.parameters()) / 1e6:.2f}M")

    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    student.to(torch.bfloat16).save_pretrained(out)
    tokenizer.save_pretrained(out)
    for name in ("chat_template.jinja", "makase.json", "keep.json"):
        if (Path(args.src) / name).exists():
            shutil.copy(Path(args.src) / name, out / name)
    (out / "prune.json").write_text(json.dumps({"args": vars(args), "kept": kept, "weights": count}, indent=1) + "\n")
    pad = tokenizer.pad_token_id if tokenizer.pad_token_id is not None else tokenizer.eos_token_id
    val = finetune.load(args.val, tokenizer, args.rows, version)
    for name, model in (("the source", source.cuda()), ("the cut", student.float().cuda())):
        loss, exact = finetune.evaluate(model, val, 64, pad)
        print(f"== {name}: val loss {loss:.4f} exact {exact:.4f}", flush=True)
    print("wrote", out)


if __name__ == "__main__":
    sys.exit(main())
