import glob, json, os, re, statistics, subprocess, sys, tempfile, time
sys.path.insert(0, "hunt")
from desk import env
med = statistics.median
def states(e): return glob.glob(e["HOME"] + "/.local/state/makase/prefix2-*")
def forget(e, lists=False):
    for f in states(e) + (glob.glob(e["HOME"] + "/.local/state/makase/lists.json") if lists else []): os.remove(f)
def drop(): subprocess.run("sync; echo 3 | sudo tee /proc/sys/vm/drop_caches >/dev/null", shell=True)
def ask(b, e, q, **x):
    a = time.perf_counter(); r = subprocess.run([b, "ask", q], env=dict(e, MAKASE_TIMING="1", **x), capture_output=True, text=True)
    ms = (time.perf_counter() - a) * 1000; m = re.search(r"prompt (\d+) tokens \((\d+) cached\) in (\d+) ms", r.stderr); l = re.search(r"lists ([\d.]+) ms.*model load ([\d.]+) ms", r.stderr)
    j = json.loads(r.stdout or "{}"); j.pop("id", None); return ms, m and [int(v) for v in m.groups()], l and [float(v) for v in l.groups()], json.dumps(j, sort_keys=True)
class Session:
    def __init__(s, b, e):
        s.p = subprocess.Popen([b, "session"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, env=e, bufsize=1); s.n = 0
    def ask(s, q):
        s.n += 1; a = time.perf_counter(); s.p.stdin.write(json.dumps({"op": "ask", "seq": s.n, "text": q}) + "\n"); r = json.loads(s.p.stdout.readline())
        r.pop("id", None); r.pop("seq", None); return (time.perf_counter() - a) * 1000, json.dumps(r, sort_keys=True)
    def end(s): s.p.stdin.write('{"op":"quit"}\n'); s.p.wait(60)
def add_theme(e, w, name):
    """As `omarchy theme install` leaves it: a folder, and a longer list."""
    p = w + "/fakebin/omarchy"; t = open(p).read(); f = w + "/themes"
    if '"theme list") cat' not in t:
        k = t.index('"theme list") printf'); names = re.search(r"printf '(.*?)'", t[k:]).group(1).replace("\\n", "\n"); open(f, "w").write(names)
        open(p, "w").write(t.replace('"theme list") printf', '"theme list") cat "%s" ;;\n  "old") printf' % f, 1))
    n = sorted(set(open(f).read().split("\n")) - {""} | {name}); open(f, "w").write("\n".join(n) + "\n"); os.makedirs(e["HOME"] + "/.config/omarchy/themes/" + name.lower().replace(" ", "-"), exist_ok=True)
def state_of(e): return [f for f in states(e) if f.endswith(".state") and not f.endswith(".stock.state")]
