"""The cards for workspaces and screens, each once with its undo, on one screen and on two."""
exec(open("cardlib.py").read())
K.update({"-": 12, ".": 52, "'": 40})
PROBES |= {"usual": "omarchy-hyprland-workspace-layout-default 2>/dev/null", "scales": "hyprctl monitors -j | jq -c '[.[]|[.name,.scale]]'", "light": "cat /tmp/light",
  "over": "hyprctl monitors -j | jq -c '[.[]|[.name,.specialWorkspace.name]]'"}
print(sh("echo omarchy | sudo -S -p '' sh -c 'echo \"omarchy ALL=(ALL) NOPASSWD: ALL\" > /etc/sudoers.d/99-rig'"))
# This machine has no backlight, so one stands in for it. Omarchy's own script runs on top.
def stand_in(name, text): (RIG / name).write_text(text); sh(f"sudo install -m 755 {RIG / name} $(command -v {name} || echo /usr/local/bin/{name})")
stand_in("omarchy-hw-display", "#!/bin/bash\necho rig\n")
stand_in("brightnessctl", '''#!/bin/bash
n=$(cat /tmp/light); for a in "$@"; do case $a in
+[0-9]*%) a=${a#+}; n=$((n + ${a%\\%})) ;; [0-9]*%-) n=$((n - ${a%\\%-})) ;; [0-9]*%) n=${a%\\%} ;; esac; done
((n > 100)) && n=100; ((n < 1)) && n=1; echo $n > /tmp/light; echo "rig,backlight,$n,$n%,100"
''')
sh("echo 50 > /tmp/light"); first_time(); base = probe(); print("before", base, sh("omarchy version"))
V45 = "4.5" in sh("cat $OMARCHY_PATH/version")
def two(): put_away(); close_all(); foot("two"); return foot("one")
def layouts():
    two(); card("layout.which", "what layout is this workspace using", "says"); card("layout.usual", "what layout do new workspaces use", "says")
    for id, t in (("layout.float", "make this workspace floating"), ("layout.scroll", "make this workspace scrolling"), ("layout.back", "go back to the previous layout")): card(id, t)
    card("layout.tile", "tile the windows on this workspace", "says")
    card("layout.float", "make this workspace floating", "goes"); card("layout.which", "what layout is this workspace using", "says"); card("layout.tile", "tile the windows on this workspace"); card("layout.tile", "tile the windows on this workspace", "goes")
    for id, t in (("layout.usual_float", "let windows float on new workspaces"), ("layout.usual_scroll", "use the scrolling layout by default")): card(id, t)
    card("layout.usual_float", "let windows float on new workspaces", "goes"); card("layout.usual_tile", "make the default layout tiling"); card("layout.usual_tile", "make the default layout tiling", "goes")
def overs():
    two(); card("window.to_scratch", "move this window to the scratchpad"); card("window.to_scratch", "move this window to the scratchpad", "goes"); card("scratch.show", "show the scratchpad"); card("scratch.hide", "hide the scratchpad", "says")
    card("scratch.show", "show the scratchpad", "goes"); typed_into("the scratchpad"); card("scratch.show", "show the scratchpad", "says"); card("scratch.hide", "put the scratchpad away"); card("window.from_scratch", "take this out of the scratchpad"); card("window.from_scratch", "take this out of the scratchpad", "goes")
    card("ws.scratch", "toggle the scratchpad"); card("window.from_scratch", "take this out of the scratchpad", "says")
    app("catcher.desktop", "Catcher", "foot -a catcher sleep 1900"); foot("catcher"); focus(next(w["address"] for w in wins() if w["class"] == "one")); card("app.to_scratch", "move catcher to the scratchpad")
    two(); card("console.show", "open the dropdown terminal", settle=2); card("console.show", "show the quake console", "goes", settle=2); typed_into("the console"); card("console.hide", "hide the quake console", settle=1.2); card("console.hide", "hide the dropdown terminal", "goes", settle=1.2); card("console.hide", "hide the dropdown terminal", "says"); card("console.toggle", "toggle the quake terminal", settle=1.2)
    card("window.to_console", "move this window to the quake console"); card("console.show", "drop down the terminal", settle=2)
    sh("hyprctl clients -j | jq -r '.[]|select(.workspace.name|startswith(\"special\"))|.address'")
def typed_into(what):
    a = act(); print("   the keyboard is in", what, ":", a.get("class"), (a.get("workspace") or {}).get("name"), flush=True)
def screens():
    print("  ", sh("hyprctl output create headless DP-2")); time.sleep(3); print("  ", sh("hyprctl monitors -j | jq -c '[.[]|[.name,.x,.y,.width,.scale]]'"), sh("cat ~/.local/state/omarchy/monitors/workspaces")); do("o.workspaces.focus(2)")
    do('hl.dsp.focus({monitor="Virtual-1"})'); time.sleep(.5); two()
    for id, t in (("space.to_screen", "move this workspace to the other monitor"), ("space.to_side", "move this workspace to the right screen"), ("space.to_named", "move this workspace to dp-2"), ("space.to_screen", "send everything here to the other screen")): card(id, t, settle=1.2)
    card("space.to_side", "move this workspace to the left screen", "says")
    do("o.workspaces.focus(3)"); time.sleep(.3); foot("three"); do("o.workspaces.focus(1)"); time.sleep(.4); card("space.other_to_screen", "move workspace 3 to the other monitor", settle=1.2)
    card("space.other_to_screen", "move workspace 3 to the other monitor", "goes", settle=1.2); print("  ", state()["screens"]); card(None, "undo", "says"); put_away(); do("o.workspaces.focus(1)"); time.sleep(.4)
    focus(next(w["address"] for w in wins() if w["class"] == "one")); card("window.to_named", "move this window to dp-2"); app("catcher.desktop", "Catcher", "foot -a catcher sleep 1900"); foot("catcher"); focus(next(w["address"] for w in wins() if w["class"] == "one")); card("app.to_named", "move catcher to dp-2"); card("screen.go", "go to the dp-2 screen")
    for id, t in (("scaled.up", "make everything on dp-2 bigger"), ("scaled.set", "set the scale of dp-2 to 1.5"), ("scaled.set", "set the scale of dp-2 to 2"), ("scaled.down", "make everything on dp-2 smaller")): card(id, t, "says" if V45 or id == "scaled.down" else "undo", settle=1.5)
    for t, i in (("what is the scale of dp-2", "screen.scale"), ("is dp-2 rotated", "screen.turned"), ("what resolution is dp-2", "screen.picture"), ("which workspace is on dp-2", "screen.shows"), ("how bright is dp-2", "screen.light")): card(i, t, "says")
    card("bright.up", "make dp-2 brighter", "goes", settle=2)
    print("  ", sh("hyprctl output remove DP-2")); time.sleep(2)
def light():
    print("  ", sh("hyprctl output create headless eDP-1")); time.sleep(3); do('hl.dsp.focus({monitor="Virtual-1"})'); time.sleep(.5); two()
    for id, t in (("bright.up", "make the laptop screen brighter"), ("bright.down", "dim edp-1"), ("bright.set", "set the brightness of edp-1 to 80")): card(id, t)
    card("screen.light", "how bright is edp-1", "says"); sh("echo 100 > /tmp/light"); card("bright.up", "make edp-1 brighter", "says"); sh("echo 50 > /tmp/light")
    do('hl.dsp.focus({monitor="eDP-1"})'); time.sleep(.5); foot("here"); card("light.set", "brightness all the way up"); card("light.set", "as dim as it goes"); card("light.up", "make the screen brighter")
    print("  ", sh("hyprctl output remove eDP-1")); time.sleep(2); do('hl.dsp.focus({monitor="Virtual-1"})')
def scales():
    two(); card("scale.set", "set the scale to 1.5", settle=1.5); card("scale.set", "scale the screen to 200 percent", settle=1.5); card("scale.up", "turn the scaling up one step", settle=1.5); card("night.on", "toggle night light"); card("screen.turn", "rotate the screen to portrait", "plan")
for n, f in (("layouts", layouts), ("over the workspace", overs), ("two screens", screens), ("brightness of a screen", light), ("scale", scales)): part(n, f)
b = probe(); print("not as before:", {k: (v, b.get(k)) for k, v in base.items() if v != b.get(k)}); finish()
