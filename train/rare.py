"""rare.py: copies training rows that carry an app or file name, with the name
swapped for a rare one, so the model practises copying names that the cut
vocabulary splits into small pieces. Frames come from the training data.
Names used by the names-*.jsonl and reminders.jsonl tests are kept out."""
import json, os, random, re, sys
import hints, prompt
D = os.path.dirname(os.path.abspath(__file__)) + "/"
rng = random.Random(int(os.environ.get("BUILD_SEED", 11)))
# Keybindings keep the two-to-one split of apps to terminal programs that the training data has.
CAPS = {"bind.launch": 800, "bind.tui": 400}
held = set()
for f in ["names-a.jsonl", "names-b.jsonl", "names-c.jsonl", "names-d.jsonl", "reminders.jsonl"] + [f"testset{n}.jsonl" for n in ("", 2, 3, 4, 5)]:
    for line in open(D + f):
        held.update(re.findall(r"[a-z0-9]+", json.loads(line)["request"].lower()))
skip = ("lib", "python", "ruby", "node", "golang", "fonts", "php", "perl", "linux", "gir1", "texlive", "language", "firmware")
pool = [n for n in sorted(os.popen("apt-cache pkgnames").read().split())
        if re.fullmatch(r"[a-z][a-z0-9]{2,13}(-[a-z0-9]{2,8})?", n) and not n.startswith(skip) and not any(p in held for p in n.split("-"))]
plain = [n for n in pool if "-" not in n]
print(len(pool), "names,", len(plain), "without a hyphen")
dump = lambda a: json.dumps(a, separators=(",", ":"), ensure_ascii=False)
def once(request, x):
    return len(re.findall(r"(?<![A-Za-z0-9.-])" + re.escape(x) + r"(?![A-Za-z0-9-])", request)) == 1
def swap(request, x, y):
    return re.sub(r"(?<![A-Za-z0-9.-])" + re.escape(x) + r"(?![A-Za-z0-9-])", lambda m: y, request)
rows = [json.loads(l) for l in open(D + "data/train.jsonl")]
rng.shuffle(rows)
out, kinds = [], {}
for row in rows:
    if len(out) >= 12000: break
    a = row["answer"]
    if "\n" in a: continue
    try: ans = json.loads(a)
    except ValueError: continue
    if dump(ans) != a: continue
    req, kind, new = row["request"], None, None
    name = lambda x: isinstance(x, str) and re.fullmatch(r"[a-z][a-z0-9-]{2,}", x) and once(req, x)
    if isinstance(ans, dict) and name(ans.get("start")):
        n = rng.choice(pool); kind = "start"; new = (swap(req, ans["start"], n), {**ans, "start": n})
    elif isinstance(ans, list) and len(ans) == 3 and ans[0] == "dock" and ans[1] in ("pin", "unpin") and name(ans[2]):
        n = rng.choice(pool); kind = "dock"; new = (swap(req, ans[2], n), ans[:2] + [n])
    elif isinstance(ans, dict) and "bind" in ans and (name(ans.get("launch")) or name(ans.get("tui"))):
        key = "launch" if "launch" in ans else "tui"; x = ans[key]; n = rng.choice(plain)
        label = n if ans["label"] == x else n.capitalize() if ans["label"] == x.capitalize() else None
        if label: kind = "bind." + key; new = (swap(req, x, n), {**ans, "label": label, key: n})
    elif isinstance(ans, list) and ans[:3] == ["theme", "bg", "set"] and len(ans) == 4:
        m = re.fullmatch(r"((?:~|/)?[\w/.-]*/)?([a-z0-9_-]{3,})\.(png|jpg|jpeg|webp)", ans[3])
        if m and req.count(ans[3]) == 1:
            n = rng.choice(pool); y = f"{m.group(1) or ''}{n}.{m.group(3)}"; kind = "bg"; new = (req.replace(ans[3], y), ans[:3] + [y])
    if not new or kinds.get(kind, 0) >= CAPS.get(kind, 1200): continue
    request, answer = new[0], dump(new[1])
    try:
        if not hints.reachable(prompt.request(request), answer): continue
    except Exception: continue
    kinds[kind] = kinds.get(kind, 0) + 1
    out.append({"themes": row["themes"], "fonts": row["fonts"], "request": request, "answer": answer})
print(len(out), "new rows", kinds)
for r in out[:6]: print("  ", r["request"], "=>", r["answer"])
with open(D + "data/train-aug.jsonl", "w") as f:
    for r in rows + out: f.write(json.dumps(r, ensure_ascii=False) + "\n")
