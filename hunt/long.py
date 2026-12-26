import json
from ways import *
enable(); keys = Keys(); begin = time.time(); names = ["0.5.1", "all", "mask"]
def eye():
    p = subprocess.Popen(["./eye", "320", "300", "1050"], stdout=subprocess.PIPE, text=True); time.sleep(.15 + random.random() * .013)
    t0 = keys.chord("m"); s = [l.split() for l in p.communicate()[0].splitlines()]; s = [(float(a) - t0, int(r), int(g), int(b)) for a, r, g, b in s]
    base = next((x for x in reversed(s) if x[0] < 0), s[0]); end = s[-1]; far = lambda a, b: max(abs(a[i] - b[i]) for i in (1, 2, 3))
    if far(base, end) < 20: return None, marks(t0)
    last = max(x[0] for x in s if far(x, end) > 4); return next(x[0] for x in s if x[0] > last), marks(t0)
def openings(n, reps):
    w, l = [], []
    for i in range(reps + 1):
        a, m = eye(); keys.tap("ESC"); time.sleep(.7)
        if i: w.append(a); l.append(first(m, "active-true"))
    return "whole " + med(w) + "  letters " + med(l)
def fds(p): return len(os.listdir(f"/proc/{p}/fd")), len(os.listdir(f"/proc/{p}/task"))
def logbytes(): return int(sh("journalctl -t omarchy-shell --no-pager | grep -v 'MK ' | wc -c") or 0)
# 1. What setup costs when the service starts, by what changed.
say("== makase setup --auto, by what changed: seconds, processor time of it and all it starts, programs started, KB written")
def setup(b):
    n0 = int(re.search(r"^processes (\d+)", open("/proc/stat").read(), re.M)[1]); os.sync(); w0 = machine()[2]
    r0 = os.times(); t = time.time(); subprocess.run([str(rig / f"v/b-{b}"), "setup", "--auto", "--json"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); s = time.time() - t; r1 = os.times()
    n1 = int(re.search(r"^processes (\d+)", open("/proc/stat").read(), re.M)[1]); os.sync(); return s * 1000, (r1[2] + r1[3] - r0[2] - r0[3]) * 1000, n1 - n0, machine()[2] - w0
themes = HOME / ".config/omarchy/themes"; themes.mkdir(parents=True, exist_ok=True); stock = sorted(Path(os.environ["OMARCHY_PATH"], "themes").iterdir())[0]; k = 0
def table(reps):
    global k; rows = {}
    for r in range(reps):
        for b in ("base", "all") if r % 2 else ("all", "base"):
            setup(b)
            rows.setdefault((b, "nothing changed"), []).append(setup(b))
            [f.unlink() for f in STATE.glob("prefix2-*")]; rows.setdefault((b, "no saved state"), []).append(setup(b))
            k += 1; subprocess.run(["cp", "-r", str(stock), str(themes / f"zz{k}")]); rows.setdefault((b, "a new theme"), []).append(setup(b))
            k += 1; subprocess.run(["cp", "-r", str(stock), str(themes / f"aa{k}")]); rows.setdefault((b, "a new theme, first by name"), []).append(setup(b)); sh(f"rm -rf {themes}/zz* {themes}/aa*"); setup(b)
    for (b, w), v in sorted(rows.items(), key=lambda i: i[0][1]): say(f"   {b:5} {w:28}", "  ".join("%8.0f" % statistics.median(c) for c in zip(*v)), " n", len(v))
setup('all')
say("state folder:", sh(f"ls -l {STATE}"))
# 2. A file changes in another plugin, and Omarchy loads every plugin again.
other = PLUG.parent / "rig.other"
def second():
    other.mkdir(exist_ok=True); (other / "manifest.json").write_text(json.dumps({**json.loads((rig / "w-0.5.1-plain/manifest.json").read_text()), "id": "rig.other", "name": "Other", "kinds": ["service"], "entryPoints": {"service": "Service.qml"}})); (other / "Service.qml").write_text("import QtQuick\nItem { property var shell: null; property var manifest: null }\n")
second(); sh("omarchy-shell shell rescanPlugins"); time.sleep(3); say(sh("omarchy plugin enable rig.other 2>&1"), (other / "manifest.json").read_text()[:300])
def reload(n):
    put(n); restart(); time.sleep(6)
    def touch(): (other / "notes.txt").write_text(str(time.time())); time.sleep(8)
    return over(0, touch)
for r in range(3):
    for n in ["none"] + names: note("a file changes in another plugin that is on, over 8 s", n, reload(n))
show(); sh("omarchy plugin disable rig.other"); shutil.rmtree(other, ignore_errors=True)
say(round(time.time() - begin), "s")
# 3. 500 openings.
def picture(n, k): sh(f"grim out/{k}-{n}.png")
for n in names:
    put(n, True); restart(); time.sleep(8); q, h = shell_pid(), pid("Hyprland"); picture(n, "closed")
    say("==", n, "fresh      ", openings(n, 12), "| files, threads", fds(q), "memory %.0f and %.0f" % (pss(q), pss(h)))
    keys.chord("m"); time.sleep(.8); keys.type("bar left", .05); time.sleep(1); picture(n, "open"); keys.tap("ESC"); time.sleep(.8); picture(n, "closed-again")
    log0 = logbytes()
    for half in (1, 2):
        c = used(q)[0], used(h)[0], machine()[0], time.time()
        for i in range(250):
            keys.chord("m"); time.sleep(.3)
            if i % 5 == 0: keys.type("bar left", .03); time.sleep(.25)
            keys.tap("ESC"); time.sleep(.2)
        d = used(q)[0], used(h)[0], machine()[0], time.time(); time.sleep(3)
        say("   openings", (half - 1) * 250 + 1, "to", half * 250, "each: shell %.0f Hyprland %.0f machine %.0f ms of processor" % tuple((y - x) / 250 for x, y in zip(c[:3], d[:3])), "in %.0f s" % (d[3] - c[3]), "| files, threads", fds(q), "memory %.0f and %.0f" % (pss(q), pss(h)), "sessions left", sh("pgrep -fc 'b-[a-z]* session'"), "log bytes an opening %.0f" % ((logbytes() - log0) / (250 * half)))
    say("  ", n, "after 500  ", openings(n, 12), "opened", sum(w == "open" for w, _ in marks(now() - 1000 * (time.time() - begin))))
    a = over(20); say("   then nothing for 20 s:", [round(x, 2) for x in a])
    keys.chord("m"); time.sleep(1); a = over(15); say("   the box open and nobody types:", [round(x, 2) for x in a]); 
    if n != "0.5.1": time.sleep(50); a = over(15); say("   the same after a minute, sessions", sh("pgrep -fc 'b-[a-z]* session'"), [round(x, 2) for x in a])
    keys.tap("ESC"); time.sleep(1); say(round(time.time() - begin), "s")
for k in ("closed", "open", "closed-again"): say("pixels that differ,", k, "all against mask:", sh(f"magick compare -metric AE out/{k}-all.png out/{k}-mask.png null: 2>&1"), "0.5.1 against mask:", sh(f"magick compare -metric AE out/{k}-0.5.1.png out/{k}-mask.png null: 2>&1"))
sh("journalctl -t omarchy-shell --no-pager | grep -v 'MK ' | tail -n 300 > out/shell.log")
