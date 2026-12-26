"""Long use on a stand-in desktop: a session that stays, months of history, and a login on a connection that hangs."""
import glob, json, os, re, shutil, statistics, subprocess, sys, tempfile, time
from pathlib import Path
sys.path.insert(0, "hunt")
from desk import env
B = {"0.5.1": os.environ["BASE"], "all": os.environ["ALL"], "last": os.environ["LAST"]}; MODEL = os.environ["MODEL"]; NULL = subprocess.DEVNULL; med = statistics.median; T0 = time.time()
def say(*a): print(*a, flush=True)
say(subprocess.run("lscpu | grep 'Model name'", shell=True, capture_output=True, text=True).stdout.strip())
ARCH = os.uname().machine
def home(name, b, **k):
    """A home with the plugin as Omarchy clones it, and the model where setup puts it."""
    w = Path(tempfile.mkdtemp()) / name; w.mkdir(); e = env(w, **k); e.pop("MAKASE_MODEL"); h = Path(e["HOME"]); p = h / ".config/omarchy/plugins/makase"
    (p / "bin" / ARCH).mkdir(parents=True); (p / ".git").mkdir(); (p / "manifest.json").write_text("{}"); shutil.copy(B[b], p / "bin" / ARCH / "makase")
    d = h / ".local/share/makase"; d.mkdir(parents=True, exist_ok=True); d.chmod(0o700); shutil.copy(MODEL, d / "makase.gguf"); (d / "makase.gguf").chmod(0o600)
    return w, e, str(p / "bin" / ARCH / "makase"), h / ".local/state/makase"
def fake(w, name, text): f = w / "fakebin" / name; f.write_text("#!/bin/sh\n" + text + "\n"); f.chmod(0o755)
def setup(b, e): t = time.time(); r0 = os.times(); subprocess.run([b, "setup", "--auto", "--json"], env=e, stdout=NULL, stderr=NULL); r1 = os.times(); return (time.time() - t) * 1000, (r1[2] + r1[3] - r0[2] - r0[3]) * 1000
class Session:
    def __init__(s, b, e): s.t = time.time(); s.p = subprocess.Popen([b, "session"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=NULL, text=True, env=e, bufsize=1); s.n = 0
    def ask(s, q):
        s.n += 1; t = time.time(); s.p.stdin.write(json.dumps({"op": "ask", "seq": s.n, "text": q}) + "\n"); r = json.loads(s.p.stdout.readline()); return (time.time() - t) * 1000, r
    def end(s): s.p.stdin.write('{"op":"quit"}\n'); s.p.wait()
def rss(p): return int(re.search(r"VmRSS:\s+(\d+)", open(f"/proc/{p}/status").read())[1]) / 1024
def io(p): return int(re.search(r"^write_bytes: (\d+)", open(f"/proc/{p}/io").read(), re.M)[1]) / 1024
def used(p):
    ns = sw = 0
    for t in os.listdir(f"/proc/{p}/task"): ns += int(open(f"/proc/{p}/task/{t}/schedstat").read().split()[0]); sw += int(re.search(r"^voluntary_ctxt_switches:\s+(\d+)", open(f"/proc/{p}/task/{t}/status").read(), re.M)[1])
    return ns / 1e6, sw
rows = list(dict.fromkeys(json.loads(l)["request"].strip() for l in open("train/testset2.jsonl")))[:120]
say("\n== one session, 3,000 requests: ms for each request, memory, open files, files kept, KB written")
for b in ("0.5.1", "all"):
    w, e, x, st = home("a", b); fake(w, "git", "exit 1"); setup(x, e); s = Session(x, e); P = s.p.pid; s.ask("bar left")
    a = used(P); time.sleep(15); c = used(P); say(f"  {b:6} open and idle for 15 s: {c[0]-a[0]:.2f} ms of processor, woken {c[1]-a[1]} times, threads {len(os.listdir(f'/proc/{P}/task'))}")
    for part in range(5):
        t = [s.ask(rows[(part * 600 + i) % len(rows)] + (f" {i}" if i % 3 == 0 else ""))[0] for i in range(600)]
        say(f"  {b:6} {part*600+1:5} to {part*600+600:5}: median {med(t):6.1f} mean {sum(t)/600:6.1f}  memory {rss(P):6.1f} MB  files {len(os.listdir(f'/proc/{P}/fd'))}  in the state folder {sum(1 for _ in st.rglob('*'))}  written {io(P):.0f} KB  {time.time()-T0:.0f} s")
    s.end()
say("\n== months of history: ms of setup --auto, of an ask with no model, of an undo that finds nothing to reverse")
line = lambda i: json.dumps({"record": "applied", "id": f"{i:x}", "at": 1700000000 + i, "summary": f"Window border: {i % 9} px", "undo": [{"kind": "run", "argv": ["bar", "position", "top"]}]})
for b in ("0.5.1", "all"):
    w, e, x, st = home("b", b); fake(w, "git", "exit 1"); setup(x, e)
    for n in (0, 1000, 5000, 40000):
        (st / "journal.jsonl").write_text("".join(line(i) + "\n" for i in range(n))); r = [setup(x, e) for _ in range(5)]; q = []
        for _ in range(5): t = time.time(); subprocess.run([x, "ask", "nord"], env=e, stdout=NULL, stderr=NULL); q.append((time.time() - t) * 1000)
        say(f"  {b:6} {n:6} changes: setup {med(a for a, _ in r):6.1f} ask {med(q):6.1f}  file {(st/'journal.jsonl').stat().st_size/1e6:.1f} MB")
say("\n== a login on a connection that hangs, box opened later: ms from the request to the answer. The model is not in memory, as after a start")
def cold(): subprocess.run("sync; echo 3 | sudo tee /proc/sys/vm/drop_caches", shell=True, stdout=NULL)
def login(b, wait, hang, fonts, new, k):
    w, e, x, st = H[b, fonts]; fake(w, "git", f"sleep {hang}; exit 1"); (st / "updates.json").unlink(missing_ok=True)
    if new:  # A theme that sorts first came with an update before the restart.
        t = w / "themes"; t.write_text(f"Aa {k} Dusk\n" + "".join(l for l in open(t) if not l.startswith("Aa ")))
    [os.close(os.open(x, os.O_RDONLY))]; cold(); p = subprocess.Popen([x, "setup", "--auto", "--json"], env=e, stdout=NULL, stderr=NULL); t = time.time(); time.sleep(wait)
    s = Session(x, e); a, r = s.ask("bar on the left"); s.end(); p.wait(); return a, time.time() - t
H = {}
for fonts in (0, 150):
    for b in B: H[b, fonts] = home("c", b, fonts=fonts, themes=60) if fonts else home("c", b, themes=23); setup(H[b, fonts][2], H[b, fonts][1])
k = 0; names = list(B)
for fonts, new, hangs, waits in ((0, False, (0, 1, 25), (1, 5)), (150, True, (0, 3, 25), (5, 15))):
    for hang in hangs:
        for wait in waits:
            got = {b: [] for b in names}
            for r in range(3):
                for b in names[r % 3:] + names[:r % 3]: k += 1; got[b].append(login(b, wait, hang, fonts, new, k))
            say(f"  {fonts or 10:3} fonts, {'a new theme' if new else 'nothing new':11}, the network takes {hang:2} s, box opened after {wait:2} s: ", "  ".join(f"{b} {med(a for a, _ in v):6.0f} ({min(a for a, _ in v):.0f}-{max(a for a, _ in v):.0f}) setup {med(t for _, t in v):4.1f} s" for b, v in got.items()), f" [{time.time()-T0:.0f} s]")
    if time.time() - T0 > 1500: break
say("\n== a first install: s until the download of the model starts")
for b in names:
    for hang in (0.5, 25):
        w, e, x, st = home("d", b); [f.unlink() for f in Path(e["HOME"], ".local/share/makase").iterdir()]; mark = w / "curl"; fake(w, "git", f"sleep {hang}; exit 1"); fake(w, "curl", f"[ -e {mark} ] || date +%s.%N > {mark}; exit 23")
        t = time.time(); subprocess.run([x, "setup", "--auto", "--json"], env=e, stdout=NULL, stderr=NULL); say(f"  {b:6} the look takes {hang} s: {float(mark.read_text()) - t if mark.exists() else None}")
