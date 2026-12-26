"""The box as released (v-now) and the one that is measured (v-new), in the real shell."""
import json, os, random, re, shutil, subprocess, sys, time
from pathlib import Path
from lib import *
import lib, variants
rig = Path.home() / "rig"; src = rig / "plugin"; TODAY = rig / "base-plugin"
shutil.rmtree(TODAY / "bin", ignore_errors=True); shutil.copytree(src / "bin", TODAY / "bin")
def watch_old(name):
    f = rig / name / f"ui-{name[2:]}" / "Kept.qml"; q = f.read_text(); one = variants.one
    q = one(q, "  onAwayChanged: {\n", '  function mark(what) { console.log("MK " + what + " " + Date.now()) }\n  onRemappingChanged: if (remapping) mark("anew")\n  onAwayChanged: {\n'); f.write_text(one(q, "function onFrameSwapped() { late.stop() }", 'function onFrameSwapped() { late.stop(); window.mark("keptframe") }'))
def watch_kept(name, edit=None):
    f = rig / name / f"ui-{name[2:]}" / "Kept.qml"; q = f.read_text()
    one = variants.one
    q = one(q, "  onCoveredChanged: settle.restart()\n", '  onCoveredChanged: { settle.restart(); mark("covered-" + covered) }\n  function mark(what) { console.log("MK " + what + " " + Date.now()) }\n  onRemappingChanged: if (remapping) mark("anew")\n')
    q = one(q, "function onFrameSwapped() { late.stop() }", 'function onFrameSwapped() { late.stop(); window.mark("keptframe") }')
    q = one(q, "  onCoveredChanged: {", '  onContentRevealedChanged: mark("keptrevealed-" + contentRevealed)\n  onCoveredChanged: {')
    q = one(q, "      window.box = null\n", '      window.mark("late")\n      window.box = null\n')
    if edit: q = edit(q)
    f.write_text(q)
variants.make(TODAY, rig / "v-now", "now")
variants.make(src, rig / "v-new", "new"); watch_kept("v-new")
if (rig / "old-plugin").exists():
    shutil.rmtree(rig / "old-plugin/bin", ignore_errors=True); shutil.copytree(src / "bin", rig / "old-plugin/bin"); variants.make(rig / "old-plugin", rig / "v-old", "old"); watch_old("v-old")
def put(v): shutil.rmtree(PLUG, ignore_errors=True); PLUG.parent.mkdir(parents=True, exist_ok=True); shutil.copytree(rig / v, PLUG)
put("v-now"); sh("omarchy-shell shell rescanPlugins"); time.sleep(4); print(sh(f"omarchy plugin enable {ID} 2>&1")); time.sleep(12)
sh("hyprctl reload"); sh("hyprctl dispatch 'hl.dsp.exec_cmd(\"foot\")'"); time.sleep(3)
sh("omarchy-toggle-animations on"); time.sleep(3); sh("omarchy-shell notifications dismissAll")
print("processor:", sh("grep -m1 'model name' /proc/cpuinfo"), "| animations off:", sh("omarchy-hyprland-animations-off && echo yes || echo no"), "| windows:", sh("hyprctl -j clients | jq -c '[.[].class]'"), "| config errors:", repr(sh("hyprctl configerrors")))
keys, ev = Keys(), Events()
def look(key="m", x=320, y=300, ms=900, close=True):
    """Presses the key and watches the box's border. Returns when it began to show, when it was whole, and the marks."""
    p = subprocess.Popen(["./eye", str(x), str(y), str(ms + 150)], stdout=subprocess.PIPE, text=True); time.sleep(0.15 + random.random() * 0.013)
    t0 = keys.chord(key); s = [l.split() for l in p.communicate()[0].splitlines()]; s = [(float(a) - t0, int(r), int(g), int(b)) for a, r, g, b in s]
    base, end = next((x for x in reversed(s) if x[0] < 0), s[0]), s[-1]; far = lambda a, b: max(abs(a[i] - b[i]) for i in (1, 2, 3))
    if far(base, end) < 20: res = (None, None)
    else:
        i = max(x[0] for x in s if far(x, end) > 4); res = (next(x[0] for x in s if x[0] > 0 and far(x, base) > 4), next(x[0] for x in s if x[0] > i))
    m = marks(t0, t0 + ms)
    if close: keys.tap("ESC"); time.sleep(0.6)
    return res, m, s
def full(m):
    """The first frame with the box in it: once revealed in a window of its own, any frame in a kept one."""
    own = first(m, "revealed-true"); own = first(m, "keptrevealed-true") if own is None and first(m, "anew") is not None else own; o = own if own is not None else first(m, "opened")
    return None if o is None else first(m, "frame", o)
def where(m): return (" own" if first(m, "revealed-true") is not None else " kept" if first(m, "opened") is not None else " not opened") + (" anew" if first(m, "anew") is not None else "") + (" LATE" if first(m, "late") is not None else "")
def openings(v, n=12, settle=0.0, say=""):
    rows = []
    for _ in range(n + 1): t0 = keys.chord("m"); time.sleep(1); rows.append(marks(t0, t0 + 1000)); keys.tap("ESC"); time.sleep(.6 + settle)
    rows = rows[1:]; own = sum(first(m, "revealed-true") is not None for m in rows)
    print(f"   {v} {say:24} first full frame {med([full(m) for m in rows]):24} takes letters {med([first(m, 'active-true') for m in rows]):24} new window {own} of {n}", flush=True); return rows
def table(v, n=12, say=""):
    rows = [look() for _ in range(n + 1)][1:]
    print(f"   {v} {say:24} begins to show {med([r[0][0] for r in rows]):26} whole {med([r[0][1] for r in rows]):26} takes letters {med([first(r[1], 'active-true') for r in rows])}", flush=True); return rows
def start(v): put(v); restart(); time.sleep(2)
def each(label, f, rounds=2):
    print("==", label, flush=True)
    for r in range(rounds):
        for v in (("v-now", "v-new") if r % 2 == 0 else ("v-new", "v-now")): start(v); f(v)
def spent(): q, h = shell_pid(), pid("Hyprland"); return cpu(q), cpu(h)
def layers(): return sh("hyprctl -j layers | jq -c '[to_entries[]|.key as $m|.value.levels|to_entries[]|.key as $l|.value[]|select(.namespace|startswith(\"makase\"))|[$m,$l,.namespace,.w,.h]]'")
def shot(name): sh(f"grim out/{name}.png")
def shell_log(): sh("journalctl -t omarchy-shell --no-pager | grep -v 'MK ' | tail -n 250 > out/shell.log")
