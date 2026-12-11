"""soup.py [--greedy] <out-dir> <run-dir>...: averages the weights of several fine-tunes.

Fine-tunes of one base on the same rows with different seeds end up close
enough that their average is a model too, and it misses less than any of them.
Each run directory is one finetune.py wrote, with the model in <run-dir>/hf.

    python soup.py runs/soup runs/seed-7 runs/seed-2 runs/seed-3 runs/seed-4 runs/seed-5

Prints the same validation numbers finetune.py prints, then saves <out-dir>/hf.

With --greedy not every run goes in. The runs are scored on the validation
rows and tried best first, and one is kept only if the average with it gets at
least as many replies right as the average without it. The 0.4 model is the
five of nine runs this kept. <out-dir>/runs.json names them, in the order
they went in."""
import json, os, shutil, sys
import torch
from transformers import AutoModelForCausalLM, AutoTokenizer
import finetune
HERE = os.path.dirname(os.path.abspath(__file__))
args = sys.argv[1:]
greedy = args[:1] == ["--greedy"]
out, runs = args[greedy], args[greedy + 1:]
states = [AutoModelForCausalLM.from_pretrained(f"{run}/hf", dtype=torch.float32).state_dict() for run in runs]
model = AutoModelForCausalLM.from_pretrained(f"{runs[0]}/hf", dtype=torch.float32)
if torch.cuda.is_available(): model.cuda()
tok = AutoTokenizer.from_pretrained(f"{runs[0]}/hf")
pad = tok.pad_token_id if tok.pad_token_id is not None else tok.eos_token_id
val = os.environ.get("VAL", HERE + "/data/val.jsonl")
rows = finetune.load(val, tok, version=finetune.versions(f"{runs[0]}/hf")[0]) if os.path.exists(val) else None


def average(picked):
    """The mean of the picked runs' weights, added up in the order given."""
    first = states[picked[0]]
    return {name: sum(states[i][name] for i in picked) / len(picked) if first[name].dtype.is_floating_point else first[name] for name in first}


def score(picked):
    """(replies exactly right, loss) of the average on the validation rows."""
    model.load_state_dict(average(picked))
    loss, exact = finetune.evaluate(model, rows, 64, pad)
    return exact, loss


picked = list(range(len(runs)))
if greedy:
    assert rows is not None, f"--greedy needs the validation rows, and {val} is not there"
    single = {i: score([i]) for i in picked}
    for i in picked: print(f"{runs[i]}: val loss {single[i][1]:.4f} exact {single[i][0]:.4f}", flush=True)
    order = sorted(picked, key=lambda i: (-single[i][0], single[i][1]))
    picked, best = [order[0]], single[order[0]]
    for i in order[1:]:
        got = score(picked + [i])
        keep = got[0] >= best[0]
        print(f"  with {runs[i]}: val loss {got[1]:.4f} exact {got[0]:.4f}, {'kept' if keep else 'left out'}", flush=True)
        if keep: picked, best = picked + [i], got
model.load_state_dict(average(picked))
if rows is not None:
    loss, exact = finetune.evaluate(model, rows, 64, pad)
    print(f"== average of {len(picked)} runs: val loss {loss:.4f} exact {exact:.4f}", flush=True)
dst = f"{out}/hf"; os.makedirs(dst, exist_ok=True)
model.to(torch.bfloat16).save_pretrained(dst); tok.save_pretrained(dst)
for name in ("chat_template.jinja", "makase.json"):
    if os.path.exists(f"{runs[0]}/hf/{name}"): shutil.copy(f"{runs[0]}/hf/{name}", dst)
json.dump([runs[i] for i in picked], open(f"{out}/runs.json", "w"))
print("saved", dst)
