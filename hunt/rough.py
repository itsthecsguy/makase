"""A new name with the names after it only moved, against a full read. How many replies differ, and how long the first one takes."""
import concurrent.futures, json, os, random, shutil, statistics as st, subprocess, sys, tempfile, time
from pathlib import Path
sys.path.insert(0, "hunt"); sys.path.insert(0, "train")
from desk import env
import spec
sets = ["testset", "testset2", "testset3", "testset4", "testset5", "names-a", "names-b", "names-c", "names-d", "reminders", "typos"]
rows = [json.loads(l)["request"] for s in sets for l in open(f"train/{s}.jsonl") if l.strip()]
D = env(tempfile.mkdtemp(), fonts=145, themes=60)
themes = sorted(spec.STOCK_THEMES + spec.EXTRA_THEMES[:36], key=str.lower); fonts = sorted(spec.STOCK_FONTS + (Path(D["HOME"]).parent / "fonts").read_text().split("\n")[:-1], key=str.lower)
def put(names, x): return sorted(names + [x], key=str.lower)
CASES = [("a theme early", "themes", "Azure Reef"), ("a theme in the middle", "themes", "Moss Garden"), ("a font early", "fonts", "Comic Code"), ("a font in the middle", "fonts", "Monaspace Neon")]
def go(job):
    first, new, reqs, rough = job; t = tempfile.mktemp()
    lines = [{"request": "dim the screen", **first}] * rough + [{"request": q, **new} for q in reqs]
    open(t, "w").write("".join(json.dumps(x) + "\n" for x in lines))
    r = subprocess.run([os.environ["NEW"], "eval", t], env=dict(os.environ, MAKASE_MODEL=os.environ["MODEL"], MAKASE_THREADS="1", MAKASE_TRACE="1", **({"MAKASE_ROUGH": "1"} if rough else {})), capture_output=True, text=True)
    assert r.returncode == 0, r.stderr[-500:]
    if rough: assert r.stderr.count("mend") == 1, r.stderr[-500:]
    return [json.loads(x) for x in r.stdout.splitlines()][rough:]
def run(first, new, reqs, rough):
    out = [None] * len(reqs)
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for n, r in enumerate(pool.map(go, [(first, new, reqs[n::4], rough) for n in range(4)])): out[n::4] = r
    return out
def compare(label, reqs, a, b):
    d = [i for i in range(len(reqs)) if a[i]["reply"] != b[i]["reply"]]; m = [i for i in range(len(reqs)) if i not in d and a[i]["unsure"] != b[i]["unsure"]]
    gap = sorted(abs(x["sureness"] - y["sureness"]) for x, y in zip(a, b))
    print(f"{label}: {len(d)} of {len(reqs)} replies differ, {sum(b[i]['sureness'] >= 0.9 for i in d)} of them at least 0.9 sure, {len(m)} doubt marks. sureness moves by {gap[len(gap)//2]:.4f} in the middle, {gap[len(gap)*99//100]:.3f} in 1 of 100", flush=True)
    for i in d[:12]: print("   ", repr(reqs[i]), "|", a[i]["reply"][:70], round(a[i]["sureness"], 2), "|", b[i]["reply"][:70], round(b[i]["sureness"], 2), flush=True)
def state(e): return Path(e["HOME"]) / ".local/state/makase"
def ask(e, q, **x): a = time.perf_counter(); r = subprocess.run([os.environ["NEW"], "ask", q], env=dict(e, **x), capture_output=True, text=True); return (time.perf_counter() - a) * 1000, r.stderr.strip().replace("\n", ", ")
p = Path(D["HOME"]).parent
for case, kind, name in CASES:
    old = {"themes": themes, "fonts": fonts}
    (p / "themes").write_text("\n".join(themes) + "\n"); (p / "fonts").write_text("\n".join(fonts) + "\n"); shutil.rmtree(state(D), ignore_errors=True); ask(D, "dim the screen"); keep = tempfile.mkdtemp() + "/k"; shutil.copytree(state(D), keep)
    (p / kind).write_text("\n".join(put(old[kind], name)) + "\n")
    for way, x in [("full", {}), ("moved", {"MAKASE_ROUGH": "1"})]:
        t = []
        for _ in range(5): shutil.rmtree(state(D)); shutil.copytree(keep, state(D)); (state(D) / "lists.json").unlink(); ms, err = ask(D, "dim the screen", MAKASE_TRACE="1", **x); t.append(ms)
        print(f"{case}, first request, {way}: {st.median(t):.0f} ms | {err}", flush=True)
for case, kind, name in CASES:
    old = {"themes": themes, "fonts": fonts}; new = dict(old, **{kind: put(old[kind], name)}); near = new[kind].index(name)
    reqs = rows + [f"{a}{n}{b}" for n in [name, name.split()[0], name.lower(), new[kind][near + 1], new[kind][near + 2], new[kind][near - 1]] for a, b in [("", ""), ("use ", ""), ("switch to ", " please"), ("i want ", ""), ("gaps 12 and ", ""), ("change the font to ", ""), ("", " theme")]]
    a, b = run(old, new, reqs, False), run(old, new, reqs, True); k = len(rows)
    compare(case + ", test sets", reqs[:k], a[:k], b[:k]); compare(case + ", about the new name", reqs[k:], a[k:], b[k:])
