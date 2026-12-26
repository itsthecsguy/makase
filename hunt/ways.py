"""The same desktop without the plugin, with 0.5.1, with the eight branches, and with the empty window masked."""
import os, random, re, shutil, subprocess, time, statistics
from lib import *
import variants
rig = Path.home() / "rig"; one = variants.one; STATE = HOME / ".local/state/makase"
shutil.copy(rig / "plugin/bin/x86_64/makase", rig / "v/b-base"); shutil.copytree(rig / "base-plugin", rig / "v/p-base")
WAYS = {"none": None, "0.5.1": ("base", "base"), "all": ("all", "all"), "mask": ("mask", "all")}
for n, w in WAYS.items():
    if not w: continue
    for m in (True, False):
        d = rig / f"w-{n}-{'marks' if m else 'plain'}"; variants.make(rig / f"v/p-{w[0]}", d, n.replace(".", "") + ("m" if m else ""), marks=m); os.chmod(rig / f"v/b-{w[1]}", 0o755)
        f = d / "bin/makase"; f.write_text(f'#!/bin/sh\nexec ~/rig/v/b-{w[1]} "$@"\n'); f.chmod(0o755)
def say(*a): print(*a, flush=True)
def put(n, marks=False):
    shutil.rmtree(PLUG, ignore_errors=True); PLUG.parent.mkdir(parents=True, exist_ok=True)
    if WAYS[n]: shutil.copytree(rig / f"w-{n}-{'marks' if marks else 'plain'}", PLUG)
def enable():
    put("0.5.1"); sh("omarchy-shell shell rescanPlugins"); time.sleep(4); say(sh(f"omarchy plugin enable {ID} 2>&1")); time.sleep(12)
    sh("omarchy-toggle-animations on"); time.sleep(2); sh("omarchy-shell notifications dismissAll")
    say("processor:", sh("grep -m1 'model name' /proc/cpuinfo"), "| config errors:", repr(sh("hyprctl configerrors")))
def used(p):
    """Time on a processor in ms and how often its threads went to sleep and were woken."""
    ns = sw = 0
    for t in os.listdir(f"/proc/{p}/task"):
        try: ns += int(open(f"/proc/{p}/task/{t}/schedstat").read().split()[0]); sw += int(re.search(r"^voluntary_ctxt_switches:\s+(\d+)", open(f"/proc/{p}/task/{t}/status").read(), re.M)[1])
        except OSError: pass
    return ns / 1e6, sw
def machine():
    s = open("/proc/stat").read(); f = [int(x) for x in s.splitlines()[0].split()[1:9]]
    d = sum(int(l.split()[9]) for l in open("/proc/diskstats") if l.split()[2] == "vda")
    return (sum(f) - f[3] - f[4]) * 10, int(re.search(r"^ctxt (\d+)", s, re.M)[1]), d / 2
def over(seconds, work=None):
    q, h = shell_pid(), pid("Hyprland"); a = used(q) + used(h) + machine(); t = time.time()
    work() if work else time.sleep(seconds)
    s = time.time() - t; b = used(q) + used(h) + machine(); return [(y - x) / s for x, y in zip(a, b)]
NAMES = ["shell ms/s", "shell wakes/s", "Hyprland ms/s", "Hyprland wakes/s", "machine ms/s", "machine switches/s", "KB written/s"]
got = {}
def note(what, n, row): got.setdefault(what, {}).setdefault(n, []).append(row)
def show():
    for what, v in got.items():
        say("==", what); say(" " * 10, *(f"{x:>20}" for x in NAMES))
        for n, rows in v.items(): say(f"   {n:7}", *(f"{statistics.median(c):8.2f} ({min(c):.1f}-{max(c):.1f})".rjust(20) for c in zip(*rows)), " n", len(rows))
    got.clear()
