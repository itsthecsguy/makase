"""fresh.py: two tests written after the last change to the training data.

names-d.jsonl: the frames of names-a to names-c on 420 Debian package names that no
training file and no earlier test contains.
reminders.jsonl: 120 reminders whose task starts with a verb no training
reminder uses, about one of those names or a plain noun.

Run it before union.py adds more data, never after: a test built from names the
training set already holds tests nothing. rare.py and remind.py keep the names
in both files out of what they write."""
import json, os, random, re, sys
HERE = os.path.dirname(os.path.abspath(__file__)) + "/"
import hints, prompt, spec, wire as W
rng = random.Random(77)
seen = set()
for f in [HERE + "data/union.jsonl", HERE + "data/val.jsonl"] + [HERE + f"names-{x}.jsonl" for x in "abc"] + [HERE + f"testset{n}.jsonl" for n in ("", 2, 3, 4, 5)]:
    for line in open(f):
        seen.update(re.findall(r"[a-z0-9]+", json.loads(line)["request"].lower()))
skip = ("lib", "python", "ruby", "node", "golang", "fonts", "php", "perl", "linux", "gir1", "texlive", "language", "firmware")
names = [n for n in sorted(os.popen("apt-cache pkgnames").read().split())
         if re.fullmatch(r"[a-z][a-z0-9]{3,11}(-[a-z0-9]{2,8})?", n) and not n.startswith(skip) and not any(p in seen for p in n.split("-"))]
rng.shuffle(names)
print(len(names), "unseen names")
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
def row(request, answer):
    answer = W.render(answer)
    try:
        if not hints.reachable(prompt.request(request), answer): return None
    except Exception: return None
    return {"themes": spec.STOCK_THEMES, "fonts": spec.STOCK_FONTS, "request": request, "answer": answer}
out, used = [], 0
for k, n in enumerate(names):
    if len(out) >= 420: break
    used = k + 1
    kind, make = FRAMES[k % len(FRAMES)]
    if kind == "bind" and "-" in n: continue
    request, answer = make(n)
    if answer is None:
        answer = W.bind("SUPER + SHIFT + G" if "shift" in request else "SUPER + ALT + P", n.capitalize(), "launch", n)
    r = row(request, answer)
    if r: out.append(r)
VERBS = "flash compile benchmark audit tune glaze season marinate defrag recalibrate sharpen polish unclog descale notarize laminate".split()
NOUNS = "steak brisket sourdough skillet gutters chimney violin aquarium compost telescope canoe trellis beehive kiln".split()
FR = ["remind me in {m} minutes to {t}", "in {m} minutes remind me to {t}", "set a reminder for {m} minutes: {t}", "reminder in {m} min to {t}", "{m} minute reminder to {t}"]
rem = []
rest = names[used:]
while len(rem) < 120:
    m = rng.choice([5, 10, 15, 20, 30, 40, 45, 50])
    t = f"{rng.choice(VERBS)} {rest.pop()}" if len(rem) % 2 else f"{rng.choice(VERBS)} the {rng.choice(NOUNS)}"
    r = row(rng.choice(FR).format(m=m, t=t), C("reminder", str(m), t))
    if r and r["request"] not in {x["request"] for x in rem}: rem.append(r)
for name, rows in (("names-d", out), ("reminders", rem)):
    with open(f"{HERE}{name}.jsonl", "w") as f:
        for r in rows: f.write(json.dumps(r, ensure_ascii=False) + "\n")
    print(name, len(rows), [r["request"] for r in rows[:3]])
