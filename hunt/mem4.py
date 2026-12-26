"""Where the memory of a session is, what it grows to, and what happens when there is too little."""
import ctypes, json, os, re, statistics, subprocess, sys, tempfile, time, traceback, glob, threading
from pathlib import Path
sys.path.insert(0, "hunt")
from desk import env
BIN = {"0.5.1": os.environ["BASE"], "all": os.environ["NEW"]}; MODEL = os.environ["MODEL"]; NULL = subprocess.DEVNULL
now = time.perf_counter; med = statistics.median; T0 = now()
LISTS = {"stock": {}, "150 fonts": dict(fonts=150, themes=60), "340 fonts": dict(fonts=340, themes=60)}
def say(*a): print(*a, flush=True)
def sudo(c): return subprocess.run(["sudo", "sh", "-c", c], capture_output=True, text=True)
def rows():
    r = []
    for f in ["testset", "testset2", "testset3", "testset4", "testset5"]: r += [json.loads(l)["request"].strip() for l in open(f"train/{f}.jsonl")]
    return list(dict.fromkeys(r))
ROWS = rows()
SEQ = ["bar on the left", "make the window borders 4 pixels wide", "turn on night light", "set the volume to 40", "super shift b opens firefox", "no rounded corners", "mute the mic", "open the calculator", "turn off animations", "gaps 7", "brightness 60", "lock the screen in a bit", "blur off", "switch to workspace 3", "remind me in 20 minutes to stretch", "bar to the bottom"]
class Session:
    def __init__(s, b, e, scope=None, err=NULL):
        pre = []
        if scope is not None: pre = ["sudo", "-E", "systemd-run", "--quiet", "--scope", f"--uid={os.getuid()}", f"--gid={os.getgid()}", *sum((["-p", x] for x in scope), []), "env", f"PATH={e['PATH']}", f"HOME={e['HOME']}"]
        s.t = now(); s.p = subprocess.Popen([*pre, b, "session", "--idle-secs", "7200"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=err, text=True, env=e, bufsize=1); s.n = 0; s.b = b; s._pid = None if pre else s.p.pid
    @property
    def pid(s):
        if s._pid is None:
            for p in glob.glob("/proc/[0-9]*"):
                try:
                    if open(p + "/cmdline").read().split("\0")[:2] == [s.b, "session"]: s._pid = int(p[6:])
                except OSError: pass
        return s._pid
    def ask(s, q):
        s.n += 1; a = now(); s.p.stdin.write(json.dumps({"op": "ask", "seq": s.n, "text": q}) + "\n"); l = s.p.stdout.readline()
        if not l: raise RuntimeError(f"session ended with {s.p.wait()}")
        r = json.loads(l); r.pop("id", None); r.pop("seq", None); s.last = r; return (now() - a) * 1000
    def end(s):
        try: s.p.stdin.write('{"op":"quit"}\n'); s.p.wait(20)
        except Exception: s.p.kill(); s.p.wait()
    def cg(s): return "/sys/fs/cgroup" + open(f"/proc/{s.pid}/cgroup").read().strip().split("::")[1]
def smaps(pid):
    """KB by what it is: resident, proportional, private dirty, swapped."""
    r = {}; kind = None
    for l in open(f"/proc/{pid}/smaps"):
        m = re.match(r"([0-9a-f]+)-([0-9a-f]+) (\S+) \S+ \S+ \S+\s*(.*)", l)
        if m:
            size = (int(m[2], 16) - int(m[1], 16)) >> 10; n = m[4]
            kind = "model" if n.endswith(".gguf") else "program" if "/bin/" in n and ("base" in n or "new" in n) else "libraries" if n.startswith("/") else "heap" if n == "[heap]" else "stack" if n == "[stack]" else "kernel" if n.startswith("[v") else "large blocks" if size >= 1024 else "small blocks"
            r.setdefault(kind, dict(Map=0, Rss=0, Pss=0, Private_Dirty=0, Swap=0, Referenced=0))["Map"] += size; continue
        k, v = l.split(":")[0], l.split()
        if k in r[kind]: r[kind][k] += int(v[1])
    return r
def status(pid, *k): t = open(f"/proc/{pid}/status").read(); return [int(re.search(rf"^{x}:\s+(\d+)", t, re.M)[1]) / 1024 for x in k]
def faults(pid): f = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split(); return int(f[7]), int(f[9])
def show(pid, title):
    r = smaps(pid); say(f"  {title}: resident {status(pid, 'VmRSS')[0]:.1f} MB, peak {status(pid, 'VmHWM')[0]:.1f}, private written {sum(x['Private_Dirty'] for x in r.values())/1024:.1f}")
    return r
def table(r):
    for k, x in sorted(r.items(), key=lambda i: -i[1]["Rss"]): say(f"      {k:14} mapped {x['Map']/1024:7.1f}  resident {x['Rss']/1024:6.1f}  written by us {x['Private_Dirty']/1024:6.1f}  used since the mark {x['Referenced']/1024:6.1f}  swapped {x['Swap']/1024:6.1f}")
def drop(path):
    fd = os.open(path, os.O_RDONLY); os.fsync(fd) if False else None; os.posix_fadvise(fd, 0, 0, os.POSIX_FADV_DONTNEED); os.close(fd)
def cached(path):
    libc = ctypes.CDLL(None, use_errno=True); size = os.path.getsize(path); fd = os.open(path, os.O_RDONLY); libc.mmap.restype = ctypes.c_void_p
    libc.mmap.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_long]; a = libc.mmap(None, size, 1, 1, fd, 0); n = (size + 4095) // 4096; v = (ctypes.c_ubyte * n)()
    libc.mincore(ctypes.c_void_p(a), ctypes.c_size_t(size), v); libc.munmap(ctypes.c_void_p(a), ctypes.c_size_t(size)); os.close(fd); return sum(x & 1 for x in v) * 4096 / 1e6
def part(name):
    def deco(f):
        say(f"\n== {name}   [{now()-T0:.0f} s]")
        try: f()
        except Exception: traceback.print_exc(file=sys.stdout)
        sys.stdout.flush(); return f
    return deco
W = tempfile.mkdtemp()
E = {}
for l, k in LISTS.items():
    for b in BIN: d = f"{W}/{b}-{l}".replace(" ", "_"); os.mkdir(d); E[b, l] = env(d, **k); subprocess.run([BIN[b], "ask", "bar on the left"], env=E[b, l], stdout=NULL, stderr=NULL)
def state(b, l): return glob.glob(E[b, l]["HOME"] + "/.local/state/makase/prefix2-*.state")

def limits(title, props, ls, sizes, prep=None):
    for l in ls:
        for mb in sizes:
            for b in BIN:
                try:
                    drop(MODEL); [drop(x) for x in state(b, l)]
                    s = Session(BIN[b], E[b, l], [f"MemoryMax={mb}M", *props]); first = s.ask("nord") * 0 + s.ask("bar on the left"); up = (now() - s.t) * 1000; cg = s.cg(); io = lambda: int((re.search(r"rbytes=(\d+)", open(cg + "/io.stat").read()) or [0, 0])[1]); a = io(); f = faults(s.pid)
                    v = [s.ask(q) for q in SEQ[1:]]; g = faults(s.pid); st = dict(x.split() for x in open(cg + "/memory.stat")); ev = open(cg + "/memory.events").read().split()
                    say(f"  {title}, {l:9} {mb:4} MB {b:6} start to first answer {up:6.0f} ms, later {med(v):6.0f} (worst {max(v):5.0f}), read {(io()-a)/1e6/len(v):6.1f} MB a request, big faults {(g[1]-f[1])/len(v):6.0f} | own {int(st['anon'])/1e6:.0f} file {int(st['file'])/1e6:.0f} swap {int(open(cg+'/memory.swap.current').read())/1e6:.0f}"); s.end()
                except Exception as e: say(f"  {title}, {l} {mb} MB {b}: {type(e).__name__} {e}"); s.p.kill(); s.p.wait()
                sudo(f"pkill -9 -f '{BIN[b]} session'")

@part("getting ready at login, peak memory")
def _():
    code = "import resource,subprocess,sys,time;a=time.perf_counter();c=subprocess.run(sys.argv[1:],stdout=-3,stderr=-3).returncode;t=time.perf_counter()-a;r=resource.getrusage(resource.RUSAGE_CHILDREN);print(r.ru_maxrss//1024,round(t*1000),c)"
    for l in LISTS:
        for what in ("nothing kept", "all kept"):
            for b in BIN:
                v = []
                for _ in range(3):
                    if what == "nothing kept": [os.remove(x) for x in state(b, l)]
                    v.append(list(map(int, subprocess.run([sys.executable, "-c", code, BIN[b], "setup", "--auto", "--json"], env=E[b, l], capture_output=True, text=True).stdout.split())))
                say(f"  {l:10} {what:13} {b:6} peak %d MB, %d ms, ended with %d" % tuple(med(x) for x in zip(*v)), "state files", len(state(b, l)))

@part("far too little memory")
def _():
    sudo("swapoff -a"); limits("no swap", ["MemorySwapMax=0"], ["stock"], [88, 86, 84, 82, 80, 78, 30, 24, 20, 16])

@part("pushed out while the box is open, slow disks")
def _():
    libc = ctypes.CDLL(None)
    for speed in ("2000M", "500M", "100M"):
        for l in ("stock", "150 fonts"):
            v = {b: [] for b in BIN}; new = {b: [] for b in BIN}; info = {}
            for r in range(3):
                for b in BIN:
                    drop(MODEL); s = Session(BIN[b], E[b, l], [f"IOReadBandwidthMax=/ {speed}"]); s.ask("bar on the left"); new[b].append((now() - s.t) * 1000); s.ask(SEQ[1]); cg = s.cg(); time.sleep(.5)
                    for _ in range(12): sudo(f"echo '40M swappiness=0' > {cg}/memory.reclaim")
                    left = cached(MODEL); time.sleep(.5); a = int(re.search(r"rbytes=(\d+)", open(cg + "/io.stat").read())[1]); f = faults(s.pid); v[b].append(s.ask(SEQ[2])); info[b] = f"left {left:.0f} MB, big faults {faults(s.pid)[1]-f[1]}, read {(int(re.search(r'rbytes=(\d+)', open(cg + '/io.stat').read())[1])-a)/1e6:.0f} MB"; s.end()
            for b in BIN: say(f"  {speed:6} {l:9} {b:6} new session, cold, start to first answer {med(new[b]):5.0f} | open session pushed out, next request {med(v[b]):5.0f} ms {[round(x) for x in v[b]]} | {info[b]}")
say(f"done after {now()-T0:.0f} s")
