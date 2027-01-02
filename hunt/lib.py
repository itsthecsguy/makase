import fcntl, json, os, re, socket, statistics, struct, subprocess, threading, time
from pathlib import Path
ID = "io.github.itsthecsguy.makase"
HOME = Path.home(); PLUG = HOME / ".config/omarchy/plugins" / ID
K = dict(zip("qwertyuiop", range(16, 26))) | dict(zip("asdfghjkl", range(30, 39))) | dict(zip("zxcvbnm", range(44, 51))) | dict(zip("1234567890", range(2, 12)))
K |= {" ": 57, ",": 51, "ESC": 1, "ENTER": 28, "SUPER": 125, "CTRL": 29, "F12": 88, "BKSP": 14, ".": 52, "'": 40, "-": 12, "/": 53, "DOWN": 108, "UP": 103, "TAB": 15}
K["="] = 13; SHIFT = {"%": 6, "*": 9, "(": 10, ")": 11, "+": 13, "?": 53, ":": 39, '"': 40}
now = lambda: time.time() * 1000

class Keys:
    """A real keyboard as far as the kernel, libinput and Hyprland can tell."""
    def __init__(s):
        s.f = os.open("/dev/uinput", os.O_WRONLY | os.O_NONBLOCK)
        fcntl.ioctl(s.f, 0x40045564, 1)
        for c in range(1, 128): fcntl.ioctl(s.f, 0x40045565, c)
        fcntl.ioctl(s.f, 0x405c5503, struct.pack("HHHH80sI", 3, 0x1234, 0x5678, 1, b"rig keyboard", 0))
        fcntl.ioctl(s.f, 0x5501); time.sleep(1.5)
    def ev(s, code, down):
        os.write(s.f, struct.pack("llHHi", 0, 0, 1, code, down) + struct.pack("llHHi", 0, 0, 0, 0, 0))
    def tap(s, k, hold=0.012):
        t = now(); s.ev(K[k], 1); time.sleep(hold); s.ev(K[k], 0); return t
    def chord(s, k):
        """Returns when the last key of the chord went down."""
        for m in ("SUPER", "CTRL"): s.ev(K[m], 1); time.sleep(0.02)
        t = now(); s.ev(K[k], 1); time.sleep(0.012)
        for c in (k, "CTRL", "SUPER"): s.ev(K[c], 0)
        return t
    def type(s, text, gap=0.1):
        for i, c in enumerate(text):
            if i: time.sleep(max(0, gap - 0.012))
            t = s.tap(c) if c in K else s.shifted(c)
        return t
    def shifted(s, c):
        k = SHIFT[c]; s.ev(42, 1); time.sleep(.008); t = now(); s.ev(k, 1); time.sleep(.01); s.ev(k, 0); time.sleep(.004); s.ev(42, 0); return t

class Events(threading.Thread):
    """Hyprland's own word on when a layer opens."""
    def __init__(s):
        super().__init__(daemon=True); s.got = []; s.c = socket.socket(socket.AF_UNIX)
        s.c.connect(f"{os.environ['XDG_RUNTIME_DIR']}/hypr/{os.environ['HYPRLAND_INSTANCE_SIGNATURE']}/.socket2.sock"); s.start()
    def run(s):
        b = b""
        while True:
            d = s.c.recv(65536)
            if not d: return
            t = now(); b += d
            while b"\n" in b: l, b = b.split(b"\n", 1); s.got.append((t, l.decode(errors="replace")))
    def after(s, t0, what): return next((t - t0 for t, l in list(s.got) if t >= t0 and l == what), None)

def sh(c, **k): return subprocess.run(c, shell=True, capture_output=True, text=True, **k).stdout.strip()

def log_since(t):
    o = subprocess.run(["journalctl", "-t", "omarchy-shell", "--since", "@%d" % (t / 1000 - 1), "-o", "cat", "--no-pager"], capture_output=True, text=True).stdout
    return o.splitlines()
def marks(t0, t1=1e18):
    r = []
    for l in log_since(t0):
        m = re.search(r"MK (\S+) (\d+)$", re.sub(r"\x1b\[[0-9;]*m", "", l).strip())
        if m and t0 - 1 <= int(m[2]) <= t1: r.append((m[1], int(m[2]) - t0))
    return r
def first(ms, what, after=-1e9): return next((t for n, t in ms if n == what and t >= after), None)
def pid(name): return next((int(p) for p in sh(f"pgrep -x {name}").split()), None)
def shell_pid():
    for p in sh("pgrep -f 'quickshell -n -p .*/shell$'").split():
        if os.path.basename(os.readlink(f"/proc/{p}/exe")) in ("quickshell", "qs"): return int(p)
def cpu(p):
    f = open(f"/proc/{p}/stat").read().rsplit(")", 1)[1].split(); return (int(f[11]) + int(f[12])) * 10
def pss(p): return int(re.search(r"^Pss:\s+(\d+)", open(f"/proc/{p}/smaps_rollup").read(), re.M)[1]) / 1024
def restart():
    sh("omarchy-restart-shell"); 
    for _ in range(100):
        if sh("omarchy-shell shell ping") : break
        time.sleep(0.3)
    time.sleep(6)
def med(v):
    v = [x for x in v if x is not None]
    return "none" if not v else "%.0f (%.0f to %.0f, n %d)" % (statistics.median(v), min(v), max(v), len(v))
