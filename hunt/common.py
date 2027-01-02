"""The real box with a real keyboard on Omarchy's desktop. With NAMES, several versions of it take turns."""
import random, shutil, sys, traceback
from lib import *
import variants
RIG = HOME / "rig"; one = variants.one; begin = time.time(); out = RIG / "out"; STATE = HOME / ".local/state/makase"
def edit(q):
    q = one(q, "  property bool opened: false\n", '  property bool opened: false\n  onOpenedChanged: root.mark("box-" + (root.opened ? "in" : "out"))\n  onPhaseChanged: root.mark("phase-" + root.phase)\n')
    hear = lambda p: f'  on{p[0].upper() + p[1:]}Changed: root.mark("{p}=" + JSON.stringify(String(root.{p})).replace(/\\s/g, "_"))\n'
    for p in ("headline", "detail", "doubt", "hint", "about", "also", "keepId", "secret", "waits"):
        if re.search(rf"property \w+ {p}:", q): q = one(q, "  property bool opened: false\n", "  property bool opened: false\n" + hear(p))
    q = one(q, "  function submit() {\n", '  function submit() {\n    root.mark("enter")\n')
    for w in ("applied", "undone"): q = one(q, f'    }} else if (event.event === "{w}") {{\n', f'    }} else if (event.event === "{w}") {{\n      root.mark("{w}")\n')
    q = one(q, '    } else if (event.event === "error") {\n', '    } else if (event.event === "error") {\n      root.mark("error-" + String(event.message).replace(/\\s/g, "_"))\n')
    return q
CARD = ('root.mark("handled"); ', 'root.mark("handled"); if (root.phase === "proposal" && root.planCard !== undefined) root.mark("card-" + [root.planCard || "none", root.once, root.risky, root.leaves].join(",")); root.mark("rows-" + JSON.stringify((root.found || []).map(function(r) { return r.title })).replace(/\\s/g, "_")); ')
def prepare(n="new"):
    d = RIG / f"w-{n}"; variants.make(RIG / f"v/p-{n}", d, n, edit=edit); os.chmod(RIG / f"v/b-{n}", 0o755)
    ui = d / f"ui-{n}/Makase.qml"; q = ui.read_text()
    if "planCard" in q: ui.write_text(one(q, *CARD))
    f = d / "bin/makase"; f.write_text(f'#!/bin/sh\nexec ~/rig/v/b-{n} "$@" 2>> ~/rig/out/err-{n}.log\n'); f.chmod(0o755)
def put(n): shutil.rmtree(PLUG, ignore_errors=True); PLUG.parent.mkdir(parents=True, exist_ok=True); shutil.copytree(RIG / f"w-{n}", PLUG)
def busy(word): return sh(f"pgrep -fc 'v/b-[a-z]+ {word}'") not in ("0", "")
def calm():
    time.sleep(.5); end = time.time() + 60
    while (busy("setup") or busy("prime")) and time.time() < end: time.sleep(.2)
def use(n): put(n); restart(); calm(); keys.chord("m"); time.sleep(1.5); keys.tap("ESC"); time.sleep(1)
def plan_of(t0, last, limit):
    """Waits for the answer to the whole text. (when it was there after the last key, what it says)"""
    end = time.time() + limit
    while time.time() < end:
        m = marks(t0); asked = [t for w, t in m if w == "ask"]
        s = [(t, w) for w, t in m if w.startswith("shows-")]; done = [t for w, t in m if w == "handled"]; text = [t for w, t in m if w.startswith("text-") and w != 'text-""']
        if s and text and done and s[-1][0] >= text[-1] and (not asked or s[-1][0] >= asked[-1]) and now() - t0 - s[-1][0] > 300 and text[-1] >= last - t0 - 5:
            if s[-1][1].startswith('shows-["","","",""') and '\\"event\\"' not in s[-1][1]: time.sleep(.1); continue
            return s[-1][0] + t0 - last, s[-1][1][6:600]
        time.sleep(.1)
    return None, None
def wait_for(t, what, limit=8):
    end = time.time() + limit
    while time.time() < end:
        hit = next((x for w, x in marks(t) if w.startswith(what)), None)
        if hit is not None: return hit
        time.sleep(.08)
def told(t): return [f"{w[:160]} at {round(x)}" for w, x in marks(t) if w.startswith(("error", "applied", "undone"))]
keys = Keys(); start = now()
seen = [start, False]
def box_up():
    t = now(); m = [w for w, _ in marks(seen[0]) if w.startswith(("box-", "gone-"))]; seen[:] = [t - 1500, m[-1] == "box-in" if m else seen[1]]; return seen[1]
def put_away():
    for _ in range(2):
        if box_up(): keys.tap("ESC"); time.sleep(.4)
def first_time(names=("new",)):
    for n in names: prepare(n)
    put(names[0]); sh("omarchy-shell shell rescanPlugins"); time.sleep(4); print(sh(f"omarchy plugin enable {ID} 2>&1")); time.sleep(12); sh("omarchy-shell notifications dismissAll"); restart(); calm(); keys.chord("m"); time.sleep(1.5); keys.tap("ESC"); time.sleep(1)
    print("box in", [w for w, _ in marks(start) if w.startswith(("box-", "made"))], "| processor", sh("grep -m1 'model name' /proc/cpuinfo"), flush=True)
hj = lambda what: json.loads(sh(f"hyprctl {what} -j") or "null"); wins = lambda: hj("clients") or []; act = lambda: hj("activewindow") or {}
do = lambda lua: subprocess.run(["hyprctl", "dispatch", lua], capture_output=True, text=True).stdout.strip()
def foot(name, *a):
    subprocess.Popen(["foot", "-a", name, *(a or ("sleep", "1900"))], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    for _ in range(50):
        time.sleep(.1)
        for c in wins():
            if c["class"] == name: time.sleep(.4); return c["address"]
def focus(a): do(f'hl.dsp.focus({{window="address:{a}"}})'); time.sleep(.3)
def close_all():
    for w in wins(): do(f'hl.dsp.window.close({{window="address:{w["address"]}"}})')
    time.sleep(.8); do("o.workspaces.focus(1)"); time.sleep(.3)
def app(file, title, line, more=""): (apps / file).write_text(f"[Desktop Entry]\nType=Application\nName={title}\nExec={line}\n{more}")
apps = HOME / ".local/share/applications"; apps.mkdir(parents=True, exist_ok=True)
def ending():
    print("config errors:", repr(sh("hyprctl configerrors"))); print("stderr", sh("cat out/err-*.log | sort | uniq -c | sort -rn | head -12")); sh("cp keys.log ~/.local/state/makase/journal.jsonl out/; journalctl -t omarchy-shell --no-pager > out/shell.log; gzip -f out/shell.log")
    print("QML complaints", sh("zgrep -iE 'makase.*(error|warn|undefined)' out/shell.log.gz | grep -v 'MK ' | sort | uniq -c | head"))
    print("done", round(time.time() - begin), "s", flush=True)
