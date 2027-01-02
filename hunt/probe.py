import json, subprocess, time
run = lambda *a: subprocess.run(a, capture_output=True, text=True).stdout.strip()
hj = lambda what: json.loads(run("hyprctl", what, "-j") or "null")
do = lambda lua: run("hyprctl", "dispatch", lua)
def foot(name):
    subprocess.Popen(["foot", "-a", name, "sleep", "1900"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    for _ in range(50):
        time.sleep(.1)
        for c in hj("clients"):
            if c["class"] == name: time.sleep(.4); return c["address"]
N = {}
def show(say=""):
    time.sleep(.4); act = (hj("activewindow") or {}).get("address")
    for c in sorted(hj("clients"), key=lambda c: c["class"]):
        print("   ", "*" if c["address"] == act else " ", c["class"], "at", c["at"], c["size"], "ws", c["workspace"]["id"], "float", c["floating"], "pin", c["pinned"], "full", c["fullscreen"], c["fullscreenClient"], "hidden", c["hidden"], "group", [N.get(a, a) for a in c["grouped"]], "tags", c["tags"], "hist", c["focusHistoryID"])
def try_(lua): print(">", lua.replace("address:", "@"), "->", do(lua)); show()
print(run("hyprctl", "version")[:300])
names = "one two three four".split(); A = {}
for n in names: A[n] = foot(n); N[A[n]] = n
w = lambda n: f'window="address:{A[n]}"'
do(f'hl.dsp.focus({{{w("one")}}})'); show()
print(json.dumps(hj("activewindow")))
try_(f'hl.dsp.group.toggle({{{w("one")}}})')
for n in ("two", "three"):
    for d in "lrud":
        print(">> into", n, d); try_(f'hl.dsp.window.move({{into_group="{d}",{w(n)}}})')
        if len(next(c for c in hj("clients") if c["class"] == n)["grouped"]) > 1: break
try_(f'hl.dsp.window.move({{into_group="address:{A["one"]}",{w("four")}}})')
try_(f'hl.dsp.group.next({{{w("one")}}})'); try_('hl.dsp.group.next()'); try_('hl.dsp.group.prev()')
for i in (1, 2, 3, 9): try_(f'hl.dsp.group.active({{index={i},{w("one")}}})')
try_(f'hl.dsp.focus({{{w("three")}}})')
try_(f'hl.dsp.focus({{{w("one")}}})')
try_(f'hl.dsp.window.move({{out_of_group=true,{w("two")}}})')
try_(f'hl.dsp.window.move({{out_of_group="l",{w("three")}}})')
try_(f'hl.dsp.group.toggle({{{w("one")}}})')
try_(f'hl.dsp.group.toggle({{{w("one")}}})')
print("== another gets focus first, then a toggle of one that is not in use")
do(f'hl.dsp.focus({{{w("four")}}})'); try_(f'hl.dsp.group.toggle({{{w("two")}}})'); try_(f'hl.dsp.group.toggle({{{w("two")}}})')
print("== tiled full screen")
try_(f'hl.dsp.window.fullscreen_state({{internal=0,client=2,{w("one")}}})'); try_(f'hl.dsp.window.fullscreen_state({{internal=0,client=2,{w("one")}}})'); try_(f'hl.dsp.window.fullscreen_state({{internal=0,client=0,{w("one")}}})')
print("== a real full screen and the client"); try_(f'hl.dsp.window.fullscreen({{mode="fullscreen",action="set",{w("one")}}})'); try_(f'hl.dsp.window.fullscreen({{mode="fullscreen",action="unset",{w("one")}}})')
print("== pop")
try_(f'hl.dsp.window.float({{action="enable",{w("one")}}})'); try_(f'hl.dsp.window.resize({{x=1300,y=900,{w("one")}}})'); try_(f'hl.dsp.window.center({{{w("one")}}})'); try_(f'hl.dsp.window.pin({{action="enable",{w("one")}}})'); try_(f'hl.dsp.window.alter_zorder({{mode="top",{w("one")}}})'); try_(f'hl.dsp.window.tag({{tag="+pop",{w("one")}}})'); try_(f'hl.dsp.window.tag({{tag="-pop",{w("one")}}})'); try_(f'hl.dsp.window.float({{action="disable",{w("one")}}})')
print("== cycle")
do(f'hl.dsp.focus({{{w("one")}}})'); try_('hl.dsp.window.cycle_next()'); try_('hl.dsp.window.cycle_next({next=false})')
print("== width"); print(run("omarchy-hyprland-window-width", "save")); print(run("sh", "-c", "ls ~/.local/state/omarchy/windows; head ~/.local/state/omarchy/windows/*"))
do(f'hl.dsp.window.resize({{x=100,y=0,relative=true,{w("one")}}})'); show(); print(run("omarchy-hyprland-window-width", "restore")); show()
print("== a group on a floating workspace and joins by direction from the far side")
print(json.dumps(hj("monitors"))[:900])
print("== z order of floats")
for n in ("one", "two"): do(f'hl.dsp.window.float({{action="enable",{w(n)}}})')
try_(f'hl.dsp.window.alter_zorder({{mode="bottom",{w("one")}}})'); try_('hl.dsp.window.bring_to_top()')
