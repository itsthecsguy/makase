"""finetune_cut.py: runs train/finetune.py with text split by the cut tokenizer.
Ids are mapped back to the full vocabulary, so the saved model converts as usual
and cut.py cuts it afterwards. CUT is the vocabulary size."""
import json, os, sys
import finetune
T = os.environ.get("MAKASE_WORK", "/data/workspace/makase-train")
HERE = os.path.dirname(os.path.abspath(__file__))
N = os.environ["CUT"]
old = json.load(open(f"{T}/small/v{N}/keep.json"))
real = finetune.AutoTokenizer
class Cut:
    def __init__(self, base):
        self.full = real.from_pretrained(base); self.cut = real.from_pretrained(f"{T}/small/v{N}/hf")
        self.pad_token_id, self.eos_token_id = self.full.pad_token_id, self.full.eos_token_id
    def encode(self, text, **kw):
        return [old[i] for i in self.cut.encode(text, **kw)]
    def save_pretrained(self, path):
        self.full.save_pretrained(path)
class Auto:
    from_pretrained = staticmethod(Cut)
finetune.AutoTokenizer = Auto
finetune.main()
