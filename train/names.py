"""names.py: a stress test of names the model has never seen.

Three files of requests built on Debian package names that no training request
contains. a: the 32k vocabulary splits the request differently. b: only the 16k
one does. c: neither does.
"""
import json, os, random, re, sys
T = os.environ.get("MAKASE_WORK", "/data/workspace/makase-train")
HERE = os.path.dirname(os.path.abspath(__file__))
import hints, prompt, spec, wire as W
from transformers import AutoTokenizer
rng = random.Random(5)
full = AutoTokenizer.from_pretrained(T + "/runs/0.8B-v7/hf")
keep = {n: set(json.load(open(f"{T}/small/v{n}/keep.json"))) for n in (32000, 16000)}
seen = set()
for line in open(HERE + "/data/train.jsonl"):
    seen.update(re.findall(r"[a-z0-9]+", json.loads(line)["request"].lower()))
skip = ("lib", "python", "ruby", "node", "golang", "fonts", "php", "perl", "linux", "gir1", "texlive", "language", "firmware")
names = []
for n in sorted(os.popen("apt-cache pkgnames").read().split()):
    if not re.fullmatch(r"[a-z][a-z0-9]{3,11}(-[a-z0-9]{2,8})?", n) or n.startswith(skip): continue
    if any(p in seen for p in n.split("-")): continue
    names.append(n)
rng.shuffle(names)
print(len(names), "candidate names")
C = W.cmd
FRAMES = [
    ("start", lambda n: (rng.choice(["start {} when I log in", "{} should open at startup", "autostart {}"]).format(n), W.start(n))),
    ("pin", lambda n: (rng.choice(["pin {} to the dock", "put {} on my dock"]).format(n), C("dock", "pin", n))),
    ("unpin", lambda n: (rng.choice(["unpin {} from the dock", "take {} off the dock"]).format(n), C("dock", "unpin", n))),
    ("bg", lambda n: rng.choice([("set the wallpaper to ~/Pictures/{0}.png".format(n), C("theme", "bg", "set", f"~/Pictures/{n}.png")), ("use {0}.jpg as my background".format(n), C("theme", "bg", "set", f"{n}.jpg"))])),
    ("theme", lambda n: ("install the theme from https://github.com/{1}/{0}".format(n, n.split("-")[0][:5] + "dev"), C("theme", "install", "https://github.com/{1}/{0}".format(n, n.split("-")[0][:5] + "dev")))),
    ("remind", lambda n: ("remind me in 25 minutes to update {}".format(n), C("reminder", "25", "update " + n))),
    ("bind", lambda n: (rng.choice(["bind super+shift+g to {}", "super+alt+p opens {}"]).format(n), None)),
]
def bind(request, n):
    keys = "SUPER + SHIFT + G" if "shift" in request else "SUPER + ALT + P"
    return W.bind(keys, n.capitalize(), "launch", n)
out = {"a": [], "b": [], "c": []}
want = 140
for k, n in enumerate(names):
    if all(len(v) >= want for v in out.values()): break
    kind, make = FRAMES[k % len(FRAMES)]
    if kind == "bind" and "-" in n: continue
    request, answer = make(n)
    if answer is None: answer = bind(request, n)
    answer = W.render(answer)
    try:
        if not hints.reachable(prompt.request(request), answer): continue
    except Exception: continue
    ids = full.encode(prompt.request(request), add_special_tokens=False, split_special_tokens=True)
    bucket = "a" if any(i not in keep[32000] for i in ids) else "b" if any(i not in keep[16000] for i in ids) else "c"
    if len(out[bucket]) < want:
        out[bucket].append({"themes": spec.STOCK_THEMES, "fonts": spec.STOCK_FONTS, "request": request, "answer": answer})
for b, rows in out.items():
    with open(f"{HERE}/names-{b}.jsonl", "w") as f:
        for r in rows: f.write(json.dumps(r, ensure_ascii=False) + "\n")
    print(b, len(rows), [r["request"] for r in rows[:4]])
