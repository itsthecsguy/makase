"""A stand-in for Hyprland where the real one cannot run. It watches its files as 0.57.2 does, one event loop for all,
takes 25 ms to read them, and forgets its errors when the stand-in shell sends an eval 3 ms after each reload."""
import ctypes, os, re, select, socket, struct, sys, time
conf, run = sys.argv[1:3]; libc = ctypes.CDLL(None, use_errno=True); ino = libc.inotify_init1(0o4000)
names = ["hyprland.lua", "looknfeel.lua", "input.lua", "bindings.lua", "autostart.lua"]; watch = {}; errors = []; opts = {}; count = 0; evals = []
def reload():
    global errors, opts, count
    end = time.perf_counter() + .025; count += 1; text = "".join(open(f"{conf}/{n}").read() for n in names)
    opts = {k: v for k, v in re.findall(r"(\w+) = (-?[\w.]+) }", text)}
    errors = [f"{conf}/hyprland.lua:3: unknown config key 'general.old'"] * ("OLD" in text) + [f"{conf}/looknfeel.lua:{n}: bad border"
              for n, l in enumerate(open(f"{conf}/looknfeel.lua"), 1) if "border_size = 7 " in l]
    while time.perf_counter() < end: pass
    evals.append(time.perf_counter() + .003)
def rewatch():
    for wd in watch: libc.inotify_rm_watch(ino, wd)
    watch.clear()
    for n in names: watch[libc.inotify_add_watch(ino, f"{conf}/{n}".encode(), 0x8 | 0x02000000)] = n
def answer(q):
    if q.startswith("[[BATCH]]"): return "\n\n\n".join(answer(p.strip()) for p in q[9:].split(";"))
    q = q.split("/", 1)[-1]
    if q == "reload": reload(); return "ok"
    if q == "configerrors": return "\n".join(errors) + "\n"
    if q == "count": return str(count)
    if q.startswith("getoption"):
        o = q.split()[1]; return '{"option": "%s", "int": %s, "set": true}\n' % (o, opts.get(o.split(":")[-1], "2"))
    return "unknown request"
s = socket.socket(socket.AF_UNIX); s.bind(run + "/.socket.sock"); s.listen(50); reload(); rewatch(); print("up", flush=True)
while True:
    now = time.perf_counter(); wait = max(0, min(evals) - now) if evals else None
    r = select.select([ino, s], [], [], wait)[0]; before = count
    if evals and min(evals) <= time.perf_counter(): evals.remove(min(evals)); errors = []
    if ino in r:
        buf = os.read(ino, 272); at = 0
        while at < len(buf):
            wd, mask, _, n = struct.unpack_from("iIII", buf, at); at += 16 + n
            if wd in watch: reload()
    if s in r:
        c, _ = s.accept(); c.settimeout(5)
        try: c.sendall(answer(c.recv(65536).decode()).encode())
        except OSError: pass
        c.close()
    if count != before: rewatch()
