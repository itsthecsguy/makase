import json, os, re, socket, statistics, subprocess, threading, time
H = os.path.expanduser("~"); RT = os.environ["XDG_RUNTIME_DIR"]; SIG = os.environ["HYPRLAND_INSTANCE_SIGNATURE"]
STEPS = open(H + "/res/steps.txt", "a")
def step(*x): STEPS.write("%.3f %s\n" % (time.time() % 10000, " ".join(map(str, x))[:200])); STEPS.flush(); os.fsync(STEPS.fileno())
def sh(c, **k): step("run", c); return subprocess.run(c, shell=isinstance(c, str), stdin=subprocess.DEVNULL, capture_output=True, text=True, **k)
def forks(): return int(re.search(r"^processes (\d+)", open("/proc/stat").read(), re.M)[1])
def one(c, env=None):
    f = forks(); a = time.perf_counter(); r = sh(c, env=env); return (time.perf_counter() - a) * 1000, forks() - f - 1, r
def t(name, c, n=9, before=None, quiet=False, env=None):
    v = []; p = []
    for i in range(n):
        if before: before(i)
        cc = c(i) if callable(c) else c
        ms, k, r = one(cc, env); v.append(ms); p.append(k)
    m = statistics.median(v)
    print("%-52s median %8.1f  best %8.1f  worst %8.1f ms  processes %5d  rc %d %s" % (name, m, min(v), max(v), statistics.median(p), r.returncode, "" if r.returncode == 0 else (r.stderr + r.stdout)[:120].replace("\n", " ")))
    return m, r
class Events:
    """Hyprland's own events with the time each came."""
    def __init__(s):
        s.got = []; s.k = socket.socket(socket.AF_UNIX); s.k.connect(f"{RT}/hypr/{SIG}/.socket2.sock"); threading.Thread(target=s.read, daemon=True).start()
    def read(s):
        b = b""
        while d := s.k.recv(65536):
            now = time.perf_counter(); b += d; *l, b = b.split(b"\n")
            s.got += [(now, x.decode(errors="replace")) for x in l]
    def since(s, a, what="configreloaded"): return [(x - a) * 1000 for x, l in list(s.got) if x >= a and l.startswith(what)]
def hypr(req):
    step("ask", req)
    k = socket.socket(socket.AF_UNIX); k.connect(f"{RT}/hypr/{SIG}/.socket.sock"); k.sendall(req.encode()); o = b""
    while d := k.recv(65536): o += d
    k.close(); return o.decode(errors="replace")
