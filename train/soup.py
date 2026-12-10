"""soup.py <out-dir> <run-dir>...: averages the weights of several fine-tunes.

Fine-tunes of one base on the same rows with different seeds end up close
enough that their average is a model too, and it misses less than any of them.
Each run directory is one finetune.py wrote, with the model in <run-dir>/hf.

    python soup.py runs/soup runs/seed-7 runs/seed-2 runs/seed-3 runs/seed-4 runs/seed-5

Prints the same validation numbers finetune.py prints, then saves <out-dir>/hf."""
import os, shutil, sys
import torch
from transformers import AutoModelForCausalLM, AutoTokenizer
import finetune
HERE = os.path.dirname(os.path.abspath(__file__))
out, runs = sys.argv[1], sys.argv[2:]
models = [AutoModelForCausalLM.from_pretrained(f"{run}/hf", dtype=torch.float32) for run in runs]
state = models[0].state_dict()
for name in state:
    if state[name].dtype.is_floating_point:
        state[name] = sum(model.state_dict()[name] for model in models) / len(models)
model = models[0]; model.load_state_dict(state)
if torch.cuda.is_available(): model.cuda()
tok = AutoTokenizer.from_pretrained(f"{runs[0]}/hf")
pad = tok.pad_token_id if tok.pad_token_id is not None else tok.eos_token_id
val = os.environ.get("VAL", HERE + "/data/val.jsonl")
if os.path.exists(val):
    loss, exact = finetune.evaluate(model, finetune.load(val, tok), 64, pad)
    print(f"== average of {len(runs)} runs: val loss {loss:.4f} exact {exact:.4f}", flush=True)
dst = f"{out}/hf"; os.makedirs(dst, exist_ok=True)
model.to(torch.bfloat16).save_pretrained(dst); tok.save_pretrained(dst)
template = f"{runs[0]}/hf/chat_template.jinja"
if os.path.exists(template): shutil.copy(template, dst)
print("saved", dst)
