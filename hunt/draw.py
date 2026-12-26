"""What drawing costs while the box is open: idle, typing, and from a key to its letter on the screen."""
import os, random, shutil, subprocess, sys, time
from lib import *
import variants
rig = Path.home() / "rig"; one = variants.one
shutil.copytree(rig / "base-plugin", rig / "v/p-base"); shutil.copy(rig / "plugin/bin/x86_64/makase", rig / "v/b-base")
def high(q): return one(q, "      id: card\n", '      id: card\n      Connections { target: card; function onHeightChanged() { root.mark("high-" + card.height) } }\n')
def still(q): return one(high(q), "          id: input\n", "          id: input\n          cursorDelegate: Rectangle { width: 1; color: root.foreground }\n")
WAYS = {"0.5.1": ("base", "base", high), "all": ("all", "all", high), "two": ("two", "all", high), "two-still": ("two", "all", still)}
for n, (p, b, edit) in WAYS.items():
    d = rig / f"w-{n}"; variants.make(rig / f"v/p-{p}", d, n.replace(".", "").replace("-", ""), edit=edit); os.chmod(rig / f"v/b-{b}", 0o755)
    f = d / "bin/makase"; f.write_text(f'#!/bin/sh\nexec ~/rig/v/b-{b} "$@" 2>> ~/rig/out/err-{n}.log\n'); f.chmod(0o755)
def put(n): shutil.rmtree(PLUG, ignore_errors=True); PLUG.parent.mkdir(parents=True, exist_ok=True); shutil.copytree(rig / f"w-{n}", PLUG)
put("0.5.1"); sh("omarchy-shell shell rescanPlugins"); time.sleep(4); print(sh(f"omarchy plugin enable {ID} 2>&1")); time.sleep(12)
sh("omarchy-toggle-animations on"); time.sleep(2); sh("omarchy-shell notifications dismissAll")
print("processor:", sh("grep -m1 'model name' /proc/cpuinfo"), flush=True)
keys = Keys(); random.seed(4); got = {}; T = "/sys/kernel/tracing/"
root = lambda c: subprocess.run(["sudo", "-S", "-p", "", "sh", "-c", c], input="omarchy\n", capture_output=True, text=True).stdout
print(root(f"ls {T}events/drm {T}events/virtio_gpu; echo 1 > {T}events/drm/drm_vblank_event_delivered/enable; echo 1 > {T}events/virtio_gpu/virtio_gpu_cmd_queue/enable; echo 32768 > {T}buffer_size_kb"))
def clear(): root(f"echo > {T}trace")
def traced(): t = root(f"cat {T}trace"); return t.count("drm_vblank_event_delivered:"), t.count("RESOURCE_FLUSH") + t.count("type=0x104")
def note(what, n, v): got.setdefault(what, {}).setdefault(n, []).append(v)
def span(what, n, f):
    """Runs f and notes the processor time and the frames of the shell and of Hyprland."""
    q, h = shell_pid(), pid("Hyprland"); clear(); t0 = now(); a = cpu(q), cpu(h); r = f(); time.sleep(.3); b = cpu(q), cpu(h); fr = traced(); m = marks(t0)
    for k, v in (("shell ms", b[0] - a[0]), ("hyprland ms", b[1] - a[1]), ("shell frames", sum(w == "frame" for w, _ in m)), ("screen frames", fr[0]), ("flushes", fr[1])): note(f"{what}, {k}", n, v)
    return m, r
LONG = "gaps 12, border 3 and rounding 8"
def letters(n, w, h, s):
    """The spot of the text field, watched while single letters come, a third of a second apart."""
    lw = w // s; lh = h // s; x = lw // 2 - 300; y = round(lh * .32) + 24
    for r in range(2):
        t0 = keys.chord("m"); time.sleep(1.2); p = subprocess.Popen(["./eye", str(x), str(y), "580", "24", "6400"], stdout=subprocess.PIPE, text=True); time.sleep(.4); at = []
        for c in "zqzqzqzqzqzqzq": at.append(keys.tap(c)); time.sleep(.38 + random.random() * .03)
        s_ = [l.split() for l in p.communicate()[0].splitlines()]; s_ = [(float(a), b) for a, b in s_]; keys.tap("ESC"); time.sleep(.6)
        for a in at:
            old = next((b for t, b in reversed(s_) if t < a), None); note("a letter, key to screen, ms", n, next((t - a for t, b in s_ if t >= a and b != old and t < a + 350), None))
        note("frames the watcher saw", n, len(s_))
def one_round(n, w, h, s):
    put(n); restart(); time.sleep(1); keys.chord("m"); time.sleep(1); keys.tap("ESC"); time.sleep(1.5)
    span("closed 4 s", n, lambda: time.sleep(4))
    keys.chord("m"); time.sleep(1.5); span("open and empty 8 s", n, lambda: time.sleep(8)); keys.tap("ESC"); time.sleep(.8)
    for i in range(3):
        keys.chord("m"); time.sleep(1.2); m, _ = span("32 keys", n, lambda: (keys.type(LONG, .12), time.sleep(.4)))
        if i == 0 and (w, n) not in seen: seen.add((w, n)); print("  ", n, "steps of the last 6 keys:", " ".join("%s@%d" % x for x in m if x[0] == "frame" or x[0].startswith(("text", "high", "handled", "ask")))[-900:], flush=True)
        if i == 0: sh(f"grim out/{w}-{n}.png")
        span("open with a plan 4 s", n, lambda: time.sleep(4)); keys.tap("ESC"); time.sleep(.8)
    letters(n, w, h, s); note("memory of the shell, MB", n, pss(shell_pid())); note("memory of Hyprland, MB", n, pss(pid("Hyprland")))
seen = set()
def table(title):
    print("=====", title)
    for what, v in got.items(): print(what); [print(f"    {n:11} {med(x)}", f"none {sum(y is None for y in x)}" if None in x else "", flush=True) for n, x in v.items()]
    got.clear()
def attribute():
    print(sh("echo omarchy | sudo -S -p '' pacman -Sy --noconfirm perf 2>&1 | tail -2")); root("sysctl kernel.perf_event_paranoid=-1 kernel.kptr_restrict=0")
    for n in ("all", "two"):
        put(n); restart(); keys.chord("m"); time.sleep(1.5); p = subprocess.Popen(f"perf record -q -F 999 -g -p {pid('Hyprland')},{shell_pid()} -o p.data -- sleep 6", shell=True); time.sleep(.5); keys.type(LONG, .12); p.wait(); keys.tap("ESC")
        for by in ("comm,dso", "comm,dso,symbol"): print(n, by, sh(f"perf report -i p.data --no-children -g none --sort {by} --stdio 2>/dev/null | grep -v '^#' | grep . | head -24"), sep="\n", flush=True)
modes = [(1280, 800, 1), (1920, 1080, 1), (3840, 2160, 2)]; start = time.time(); names = list(WAYS)
for w, h, s in modes:
    sh("hyprctl eval 'hl.monitor({ output = \"Virtual-1\", mode = \"%dx%d@60\", position = \"auto\", scale = %d })'" % (w, h, s)) if w > 1280 else None; time.sleep(4)
    print(sh("hyprctl -j monitors | jq -c '.[]|[.name,.width,.height,.scale,.refreshRate]'"), flush=True)
    for r in range(2):
        if time.time() - start > 1500: break
        for n in names if r == 0 else names[::-1]: one_round(n, w, h, s)
    table(f"{w}x{h} scale {s}, {round(time.time() - start)} s")
if time.time() - start < 1650: attribute()
print("config errors:", repr(sh("hyprctl configerrors"))); print("stderr", sh("cat out/err-*.log | sort | uniq -c | sort -rn | head -5")); sh("journalctl -t omarchy-shell --no-pager | grep -v 'MK ' | tail -n 150 > out/shell.log"); print(sh("grep -iE 'error|warn|loop' out/shell.log | grep -i makase | sort | uniq -c | head"))
