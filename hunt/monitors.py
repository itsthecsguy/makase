from common import *
"""What a second monitor costs, with the box opened there and with only a glance at it."""
def go(m): sh("hyprctl dispatch 'hl.dsp.focus({ monitor = \"%s\" })'" % m)
def side(mode, scale): sh("hyprctl output create headless SIDE"); time.sleep(1); sh("hyprctl eval 'hl.monitor({ output = \"SIDE\", mode = \"%s\", position = \"auto\", scale = %d })'" % (mode, scale)); time.sleep(3)
def anew(t0): return sum(1 for n, t in marks(t0) if n == "anew")
def one(ms=1300): t0 = keys.chord("m"); time.sleep(ms / 1000); m = marks(t0, t0 + ms); keys.tap("ESC"); return "%s/%s%s" % (*("%.0f" % x if x is not None else "never" for x in (full(m), first(m, "active-true"))), where(m))
def cost(f): t0 = now(); a = spent(); r = f(); b = spent(); return f"shell {b[0] - a[0]} ms, hyprland {b[1] - a[1]} ms, made anew {anew(t0)}", r
def glances(n, s): [(go("Virtual-1" if i % 2 else "SIDE"), time.sleep(s)) for i in range(n)]
for mode, scale, rounds in [("3840x2160", 2, 1), ("3840x2160", 1, 2), ("1920x1080", 1, 2)]:
    side(mode, scale)
    for v in ["v-now", "v-new"] * rounds:
        go("Virtual-1"); start(v); time.sleep(2); print("==", mode, "scale", scale, v)
        print("   12 glances 3 s apart, box never opened there:", cost(lambda: glances(12, 3))[0], layers(), flush=True)
        go("SIDE"); time.sleep(2.5); [print("  ", say, "opening there and the 6 s after it:", *cost(lambda: (one(), time.sleep(6))[0]), layers(), flush=True) for say in ("first", "second")]
        print("   next 4 openings there:", *cost(lambda: [(one(), time.sleep(1.5))[0] for _ in range(4)]), flush=True)
        print("   12 glances 3 s apart after that, ending there:", cost(lambda: (go("Virtual-1"), time.sleep(3), glances(11, 3)))[0], flush=True)
        for w in (0.3, 2.5):
            r = []
            def f():
                for i in range(6): go("Virtual-1" if i % 2 else "SIDE"); time.sleep(w); t0 = keys.chord("m"); time.sleep(1.5); m = marks(t0, t0 + 1500); r.append((full(m), first(m, "active-true"))); keys.tap("ESC"); time.sleep(3)
            c = cost(f)[0]
            for k, m in ((0, "SIDE"), (1, "Virtual-1")): print("   in turns, opened %.1f s after going to %s: first full frame %s, takes letters %s" % (w, m, med([a for a, _ in r[k::2]]), med([a for _, a in r[k::2]])))
            print("     ", c, flush=True)
        go("Virtual-1"); time.sleep(1); one(); time.sleep(5); print("   back on the first monitor:", [(one(), time.sleep(1))[0] for _ in range(2)], "memory %.0f and %.0f MB" % (pss(shell_pid()), pss(pid("Hyprland"))), layers(), flush=True)
    sh("hyprctl output remove SIDE"); time.sleep(2)
print("late:", sh("journalctl -t omarchy-shell --no-pager | grep -c 'MK late'"), "| qml errors:", sh("journalctl -t omarchy-shell --no-pager | grep -E 'TypeError|ReferenceError|binding loop' | grep -i makase | sort | uniq -c | head")); shell_log()
