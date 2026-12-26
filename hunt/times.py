import json, os, shutil, statistics as st, subprocess, sys, tempfile, time
from pathlib import Path
sys.path.insert(0, "hunt")
from desk import env
X86 = os.uname().machine == "x86_64"
WAYS = {"0.5.1": (os.environ["BASE"], {}), "all eight": (os.environ["NEW"], {"MAKASE_MANY": "off"}), "new loop": (os.environ["NEW"], {})}
if X86: WAYS["256 bits"] = (os.environ["NEW"], {"MAKASE_MANY": "narrow"}); WAYS["avx2 before"] = (os.environ["NEW"], {"MAKASE_MANY": "off", "MAKASE_KERNEL": "avx2"}); WAYS["avx2 new"] = (os.environ["NEW"], {"MAKASE_KERNEL": "avx2"})
def state(e): return Path(e["HOME"]) / ".local/state/makase"
def ask(way, e, q="dim the screen", **more):
    b, x = WAYS[way]; a = time.perf_counter(); r = subprocess.run([b, "ask", q], env=dict(e, **x, **more), capture_output=True, text=True); return (time.perf_counter() - a) * 1000, r.stderr
def cold(label, e, reps, **more):
    got = {w: [] for w in WAYS}; names = list(WAYS)
    for i in range(reps):
        for j in range(len(names)):
            w = names[(i + j) % len(names)]; shutil.rmtree(state(e), ignore_errors=True); ask(w, e, "gaps", MAKASE_MODEL="/none"); got[w].append(ask(w, e, **more)[0])
    print(f"{label:46}", " | ".join(f"{w} {st.median(v):.0f}" for w, v in got.items()), flush=True)
def files(e): return {p.name: p.read_bytes() for p in state(e).glob("*.state")}
for label, f, t, reps in [("stock", 0, 0, 7), ("45 fonts 24 themes", 45, 24, 5), ("150 fonts 60 themes", 150, 60, 5), ("340 fonts 60 themes", 340, 60, 3)]:
    e = env(tempfile.mkdtemp(), f, t)
    for th in ["", "1", "3", "4"] if f == 150 else [""]: cold(f"{label}, threads {th or 'auto'}", e, reps, **({"MAKASE_THREADS": th} if th else {}))
    seen = {}
    for w in WAYS:
        for th in "123":
            if w == "0.5.1" and th != "1": continue
            shutil.rmtree(state(e), ignore_errors=True); ask(w, e, MAKASE_THREADS=th); seen[w, th] = hash(tuple(files(e).values()))
    print(f"{label}: saved states that differ from 0.5.1 on one thread:", [k for k, v in seen.items() if v != seen["0.5.1", "1"]], flush=True)
e = env(tempfile.mkdtemp(), 150, 60)
busy = [subprocess.Popen(["sh", "-c", "while :; do :; done"]) for _ in range(2)]
cold("150 fonts, beside two busy programs", e, 3)
for b in busy: b.kill()
# Answers, with long lists.
rows = [json.loads(x) for x in open("train/testset.jsonl")][::9]; p = Path(e["HOME"]).parent
lists = {k: (p / k).read_text().split("\n")[:-1] for k in ["themes", "fonts"]}
Path("rows.jsonl").write_text("".join(json.dumps({"request": r["request"], **lists}) + "\n" for r in rows))
def evals(w): b, x = WAYS[w]; return [{k: json.loads(l)[k] for k in ["reply", "sureness", "unsure"]} for l in subprocess.run([b, "eval", "rows.jsonl"], env=dict(e, **x, MAKASE_THREADS="2"), capture_output=True, text=True).stdout.splitlines()]
want = evals("all eight")
for w in list(WAYS)[2:]: got = evals(w); print("answers", w, len(want), "differ", sum(a != b for a, b in zip(want, got)) + abs(len(want) - len(got)), flush=True)
for many in ["off", ""]:
    shutil.rmtree(state(e), ignore_errors=True)
    subprocess.run(["perf", "record", "-q", "-F", "2000", "-o", "p.data", "bin/named", "ask", "dim the screen"], env=dict(e, MAKASE_THREADS="1", MAKASE_MANY=many), capture_output=True)
    print(f"== perf, 1 thread, many {many or 'new'}\n" + subprocess.run("perf report -i p.data --stdio --no-children -s symbol 2>/dev/null | grep -v '^#' | grep -v '^$' | head -24", shell=True, capture_output=True, text=True).stdout, flush=True)
    shutil.rmtree(state(e), ignore_errors=True); print(ask("new loop", e, MAKASE_TRACE="1", MAKASE_MANY=many or "x")[1], flush=True)
