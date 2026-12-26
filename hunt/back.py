from common import *
"""The only monitor goes and comes back, many times. When does the box come up after that?"""
def monitor(off): sh("hyprctl eval 'hl.monitor({ output = \"Virtual-1\", disabled = %s, mode = \"preferred\", position = \"auto\", scale = 1 })'" % ("true" if off else "false"))
def types(): sh("rm -f ~/typed"); keys.tap("BKSP"); keys.type("touch typed", .04); keys.tap("ENTER"); time.sleep(.7); return (Path.home() / "typed").exists()
def show(t0, ms): m = marks(t0, t0 + ms); return "%s/%s %s%s%s" % (*("%.0f" % x if x is not None else "never" for x in (full(m), first(m, "active-true"))), where(m).strip(), "", " typed" if 'text-"ab"' in [a for a, _ in m] else " NOT TYPED")
for wait in (.5, 1.5, 3):
    for r in range(2):
        for v in (("v-now", "v-new") if r % 2 == 0 else ("v-new", "v-now")):
            start(v); out = []
            for _ in range(5):
                monitor(True); time.sleep(3); monitor(False); time.sleep(wait)
                t0 = keys.chord("m"); time.sleep(4); keys.type("ab", .05); time.sleep(.2); one = show(t0, 4400); keys.tap("ESC"); time.sleep(.6)
                t0 = keys.chord("m"); time.sleep(1.2); keys.type("ab", .05); time.sleep(.2); two = show(t0, 1600); keys.tap("ESC"); time.sleep(.6)
                out.append(f"{one}, then {two}, terminal {types()}")
            print("==", v, f"key {wait} s after the monitor is back"); print("   " + "\n   ".join(out), flush=True)
print("late:", sh("journalctl -t omarchy-shell --no-pager | grep -c 'MK late'")); shell_log()
