from common import *
each("nobody watching", openings, 4)
each("watched", table, 4)
print("== one opening and closing, processor time and memory")
for v in ["v-now", "v-new"] * 3:
    start(v); a = spent()
    for _ in range(10): keys.chord("m"); time.sleep(1); keys.tap("ESC"); time.sleep(.8)
    b = spent(); print("  ", v, "shell %.0f ms, hyprland %.0f ms, memory %.0f and %.0f MB" % ((b[0] - a[0]) / 10, (b[1] - a[1]) / 10, pss(shell_pid()), pss(pid("Hyprland"))), flush=True)
def letters(v):
    for wait in [0, 25, 50, 75, 100, 150]:
        got = []
        for _ in range(8):
            t0 = keys.chord("m"); time.sleep(wait / 1000); keys.type("bar left", .09); time.sleep(.6); ms = [n for n, t in marks(t0) if n.startswith("text-") and n != 'text-""']; got.append(ms[-1][6:-1] if ms else "nothing"); keys.tap("ESC"); time.sleep(.5)
        print("  ", v, "typing starts after", wait, "ms: whole", sum(g == "bar_left" for g in got), "of 8", sorted(set(got)), flush=True)
each("letters right after the key", letters, 1)
print("== the same words"); said = {}
ASK = ["gaps 12", "bar at the bottom", "tokyo night", "is bluetooth on", "turn off blur", "super shift y opens youtube", "border 3 and rounding 8", "how do i lock the screen", "make it nicer", "undo", "mute", "shut down"]
for v in ("v-now", "v-new"):
    start(v); said[v] = []
    for a in ASK: t0 = keys.chord("m"); time.sleep(.6); keys.type(a, .03); time.sleep(1.6); x = [n for n, t in marks(t0) if n.startswith("shows-")]; said[v].append(x[-1] if x else "nothing"); keys.tap("ESC"); time.sleep(.6)
print("   same:", sum(a == b for a, b in zip(*said.values())), "of", len(ASK), [x for x in zip(*said.values()) if x[0] != x[1]][:2], flush=True)
sh("omarchy-toggle-animations off"); time.sleep(2); sh("omarchy-shell notifications dismissAll")
each("watched, animations off", table, 2)
each("every core busy", lambda v: (lambda p: (time.sleep(1), table(v, 8), [x.kill() for x in p]))([subprocess.Popen(["sh", "-c", "while :; do :; done"]) for _ in range(os.cpu_count())]), 2)
print("late:", sh("journalctl -t omarchy-shell --no-pager | grep -c 'MK late'")); shell_log()
