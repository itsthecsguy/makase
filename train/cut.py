"""cut.py <N>: cuts the vocabulary of the v7 model to about N tokens.

Keeps every token the training prompts use, the 256 byte tokens, the control
tokens, and then the earliest ASCII merges until N. A kept token keeps the two
tokens it is merged from, so the tokenizer can still reach it.
Writes small/v<N>/keep.json, small/v<N>/hf (tokenizer) and gguf/makase-0.8B-v7-v<N>-f16.gguf.
"""
import collections, json, os, shutil, sys
import numpy as np
T = os.environ.get("MAKASE_WORK", "/data/workspace/makase-train")
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.environ.get("MAKASE_GGUF_PY", os.path.expanduser("~/llama.cpp/gguf-py")))
import gguf, prompt
from transformers import AutoTokenizer

N = int(sys.argv[1])
TAG = os.environ.get("SRC_TAG", "0.8B-v7")
SRC = T + f"/runs/{TAG}/hf"
OUT = f"{T}/small/v{N}"
os.makedirs(OUT + "/hf", exist_ok=True)
tj = json.load(open(SRC + "/tokenizer.json"))
vocab = tj["model"]["vocab"]
inv = {i: t for t, i in vocab.items()}
merges = [tuple(m) for m in tj["model"]["merges"]]
added = {a["id"]: a["content"] for a in tj["added_tokens"]}

counts_path = T + "/small/train_counts.json"
if os.path.exists(counts_path):
    used = {int(k): v for k, v in json.load(open(counts_path)).items()}
else:
    tok = AutoTokenizer.from_pretrained(SRC)
    used = collections.Counter()
    for line in open(HERE + "/data/train.jsonl"):
        row = json.loads(line)
        ids, _ = prompt.encode(tok, row["themes"], row["fonts"], row["request"], row["answer"])
        used.update(ids)
    json.dump(used, open(counts_path, "w"))
print("training prompts use", len(used), "tokens")

made = {}
for a, b in merges:
    made.setdefault(a + b, (a, b))
keep = set()
orphans = 0
def add(i):
    global orphans
    stack = [i]
    while stack:
        i = stack.pop()
        if i in keep:
            continue
        keep.add(i)
        t = inv.get(i)
        if t is None or len(t) == 1:
            continue
        if t in made:
            stack.extend(vocab[p] for p in made[t])
        else:
            orphans += 1
for i in used: add(i)
for t, i in vocab.items():
    if len(t) == 1: add(i)
for i in added: add(i)
base = len(keep)
def plain(t):
    return all(33 <= ord(c) <= 126 or c in "ĠĊĉ" for c in t)
for i in sorted(inv):
    if len(keep) >= N: break
    if i not in keep and plain(inv[i]): add(i)
order = sorted(keep)
new = {old: n for n, old in enumerate(order)}
print(f"kept {len(order)}: {base} from data, bytes and control tokens, {len(order) - base} filled. {orphans} kept tokens have no merge")
if os.path.exists(OUT + "/keep.json"): assert json.load(open(OUT + "/keep.json")) == order, "keep list changed"
json.dump(order, open(OUT + "/keep.json", "w"))

kept_text = {inv[i] for i in order if i in inv}
tj["model"]["vocab"] = {inv[i]: new[i] for i in order if i in inv}
tj["model"]["merges"] = [list(m) for m in merges if m[0] in kept_text and m[1] in kept_text and m[0] + m[1] in kept_text]
for a in tj["added_tokens"]: a["id"] = new[a["id"]]
for name in os.listdir(SRC):
    if name not in ("model.safetensors", "tokenizer.json"): shutil.copy(f"{SRC}/{name}", f"{OUT}/hf/{name}")
json.dump(tj, open(OUT + "/hf/tokenizer.json", "w"), ensure_ascii=False)
print("merges kept", len(tj["model"]["merges"]), "of", len(merges))

reader = gguf.GGUFReader(T + f"/gguf/makase-{TAG}-f16.gguf")
old_tokens = reader.fields["tokenizer.ggml.tokens"].contents()
for i in order:
    assert old_tokens[i] == (inv.get(i) or added[i]), (i, old_tokens[i])
keys = {"tokenizer.ggml.tokens": [old_tokens[i] for i in order]}
types = reader.fields["tokenizer.ggml.token_type"].contents()
keys["tokenizer.ggml.token_type"] = [types[i] for i in order]
old_merges = reader.fields["tokenizer.ggml.merges"].contents()
assert len(old_merges) == len(merges) and old_merges[5] == " ".join(merges[5])
keys["tokenizer.ggml.merges"] = [" ".join(m) for m in tj["model"]["merges"]]
out = f"{T}/gguf/makase-{TAG}-v{N}-f16.gguf"
writer = gguf.GGUFWriter(out, arch=reader.fields["general.architecture"].contents(), endianess=reader.endianess)
for field in reader.fields.values():
    if field.name == "general.architecture" or field.name.startswith("GGUF."): continue
    kind = field.types[0]
    sub = field.types[-1] if kind == gguf.GGUFValueType.ARRAY else None
    value = keys.get(field.name, field.contents())
    if field.name.startswith("tokenizer.ggml.") and field.name.endswith("_token_id"):
        print(field.name, value, "->", new[value]); value = new[value]
    writer.add_key_value(field.name, value, kind, sub_type=sub)
data = {}
for tensor in reader.tensors:
    d = tensor.data
    if tensor.name == "token_embd.weight":
        assert d.shape[0] == len(old_tokens), d.shape
        d = np.ascontiguousarray(d[order])
        print("token_embd", tensor.data.shape, "->", d.shape)
    data[tensor.name] = d
    writer.add_tensor_info(tensor.name, d.shape, d.dtype, d.nbytes, tensor.tensor_type)
writer.write_header_to_file(); writer.write_kv_data_to_file(); writer.write_ti_data_to_file()
for tensor in reader.tensors:
    writer.write_tensor_data(data[tensor.name], tensor_endianess=reader.endianess)
writer.close()
print("wrote", out, os.path.getsize(out))

# The cut tokenizer must split text made of kept tokens exactly as before, and decode back to the same text.
full = AutoTokenizer.from_pretrained(SRC); cut = AutoTokenizer.from_pretrained(OUT + "/hf")
same = changed = 0
for n, line in enumerate(open(HERE + "/data/val.jsonl")):
    row = json.loads(line)
    a, _ = prompt.encode(full, row["themes"], row["fonts"], row["request"], row["answer"])
    b, _ = prompt.encode(cut, row["themes"], row["fonts"], row["request"], row["answer"])
    assert cut.decode(b) == full.decode(a), row["request"]
    if all(i in new for i in a):
        assert [new[i] for i in a] == b, row["request"]; same += 1
    else:
        changed += 1
print(f"val rows: {same} split as before, {changed} split differently, all decode to the same text")
