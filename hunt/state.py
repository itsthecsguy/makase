from common import *
import traceback
# The kept window without its two guards, to see what they are for.
variants.make(src, rig / "v-bare", "bare")
def never(q): a = q.index("  readonly property bool covered: {"); b = q.index("  }\n", a) + 4; return q[:a] + "  readonly property bool covered: false\n" + q[b:]
watch_kept("v-bare", lambda q: variants.one(never(q), "    if (!box || contentRevealed) late.restart()\n    else late.stop()\n", ""))
variants.make(src, rig / "v-late", "late"); watch_kept("v-late", never)
def opens(say, v="v-new", n=4, gap=.6, ms=1200):
    """Opens n times and says for each: when the first full frame came, when letters, and in which window."""
    r = []
    for _ in range(n):
        t0 = keys.chord("m"); time.sleep(ms / 1000); keys.type("ab", .05); time.sleep(.15); m = marks(t0, t0 + ms + 400)
        r.append("%s/%s%s%s%s" % (*("%.0f" % x if x is not None else "never" for x in (full(m), first(m, "active-true"))), where(m), "", "" if 'text-"ab"' in [a for a, _ in m] else " NOT TYPED"))
        keys.tap("ESC"); time.sleep(gap)
    print(f"   {v} {say:44}", " | ".join(r), "| layers", layers(), flush=True)
def part(name):
    def deco(f):
        print("==", name, flush=True)
        try: f()
        except Exception: traceback.print_exc()
    return deco
def terminal_types(say):
    sh("rm -f ~/typed"); keys.tap("BKSP"); keys.type("touch typed", .04); keys.tap("ENTER"); time.sleep(.7); print("  ", say, "keys reach the terminal:", (Path.home() / "typed").exists(), flush=True)
def dispatch(x): return sh(f"hyprctl dispatch '{x}'")
def monitors(f="{name,width,scale,focused}"): return sh(f"hyprctl -j monitors | jq -c '[.[]|{f}]'")
def frames(t0): return sum(1 for n, t in marks(t0) if n == "keptframe")
print("windows and room, today and with the kept window")
@part("closed: room, keys, clicks, frames")
def _():
    for v in ("v-now", "v-new"):
        start(v); print("  ", v, "terminal", sh("hyprctl -j clients | jq -c '[.[]|{at,size}]'"), "reserved", sh("hyprctl -j monitors | jq -c '[.[].reserved]'"), "layers", layers(), "active", sh("hyprctl -j activewindow | jq -r .class")); terminal_types(v)
        keys.chord("m"); time.sleep(.6); keys.tap("ESC"); time.sleep(.3); terminal_types(v + " after closing")
    time.sleep(1.5)
    for v in ("v-now", "v-new", "v-now", "v-new"):
        start(v); t0 = now(); a = spent()
        for i in range(20): dispatch('hl.dsp.focus({ workspace = "%d" })' % (2 - i % 2)); time.sleep(.6)
        b = spent(); print("  ", v, "20 changes of workspace: shell %d ms, hyprland %d ms, frames of the kept window %d" % (b[0] - a[0], b[1] - a[1], frames(t0)))
    t0 = now(); [sh("omarchy-shell osd show volume 30 2>/dev/null; notify-send rig rig") or time.sleep(.7) for _ in range(4)]; print("   during notifications:", frames(t0)); sh("omarchy-shell notifications dismissAll")
    t0 = now(); sh("omarchy theme set gruvbox"); time.sleep(5); print("   during a change of theme:", frames(t0)); opens("a new theme"); keys.chord("m"); time.sleep(.8); shot("theme"); keys.tap("ESC"); time.sleep(.5)
@part("30 quick presses")
def _():
    for _ in range(30): keys.chord("m"); time.sleep(.03)
    time.sleep(1.5); m = marks(now() - 1500); 
    if sh("omarchy-shell shell ping") and "Overlay" in layers(): pass
    print("  ", layers()); keys.tap("ESC"); time.sleep(.6); print("  ", layers()); terminal_types("after them"); opens("after them")
@part("fullscreen, a window that is all Hyprland draws")
def _():
    B = Path.home() / ".config/hypr/bindings.lua"; keep = B.read_text(); B.write_text(keep + '\nhl.window_rule({ match = { class = "full" }, opacity = "1.0 override 1.0 override 1.0 override" })\n'); sh("hyprctl reload"); time.sleep(2); print("   errors:", repr(sh("hyprctl configerrors")))
    f = subprocess.Popen(["foot", "-a", "full", "-o", "colors-dark.alpha=1", "-o", "colors.alpha=1", "-F", "sh", "-c", "while :; do date +%N; sleep .01; done"], stderr=subprocess.DEVNULL); time.sleep(2)
    why = lambda: sh("hyprctl -j monitors | jq -c '[.[]|{solitary,solitaryBlockedBy,directScanoutBlockedBy}]'")
    for v in ("v-now", "v-bare", "v-late"):
        start(v); dispatch("hl.dsp.focus({ window = \"class:full\" })"); time.sleep(1.5); sh("omarchy-shell notifications dismissAll"); time.sleep(1); print("  ", v, sh("hyprctl -j clients | jq -c '[.[]|{class,fullscreen}]'")); print("      never opened:", why()); opens("over it", v, 6); time.sleep(1); print("      closed again:", why(), flush=True)
        a = spent(); time.sleep(5); b = spent(); print("      closed, a second costs: shell %.0f hyprland %.0f ms" % tuple((y - x) / 5 for x, y in zip(a, b)), flush=True)
    f.terminate(); time.sleep(2.5); opens("after leaving fullscreen", "v-late")
    for v in ("v-now", "v-new"):
        start(v); opens("before", v, 2); f = subprocess.Popen(["foot", "-a", "full", "-o", "colors-dark.alpha=1", "-o", "colors.alpha=1", "-F", "sh", "-c", "while :; do date +%N; sleep .01; done"], stderr=subprocess.DEVNULL); time.sleep(3)
        print("     ", v, "fullscreen, not opened:", why(), layers()); opens("over it", v, 8); time.sleep(1.5); print("      closed again:", why()); a = spent(); time.sleep(5); b = spent(); print("      closed, a second costs: shell %.0f hyprland %.0f ms" % tuple((y - x) / 5 for x, y in zip(a, b)), flush=True)
        f.terminate(); time.sleep(2.5); opens("after leaving fullscreen", v)
    B.write_text(keep); sh("hyprctl reload"); time.sleep(2)
@part("screen off and on")
def _():
    start("v-new"); dispatch('hl.dsp.dpms({ action = "off" })'); time.sleep(3); print("  ", monitors("{name,dpmsStatus}")); dispatch('hl.dsp.dpms({ action = "on" })'); time.sleep(.3); opens("right after"); time.sleep(1); opens("later")
    keys.chord("m"); time.sleep(.6); dispatch('hl.dsp.dpms({ action = "off" })'); time.sleep(3); keys.tap("ESC"); time.sleep(1); dispatch('hl.dsp.dpms({ action = "on" })'); time.sleep(2); print("  ", layers()); terminal_types("closed while the screen was off,"); opens("after that")
@part("scale")
def _():
    for v, s in [(v, s) for v in ("v-now", "v-new") for s in ("1.25", "1.6", "2", "1")]:
        if s == "1.25": start(v)
        sh("hyprctl eval 'hl.monitor({ output = \"Virtual-1\", mode = \"preferred\", position = \"auto\", scale = %s })'" % s); opens(f"scale {s} at once", v, n=2); time.sleep(2.5); opens(f"scale {s} later", v, n=2)
        if v == "v-new" and s in ("1.6", "2"): keys.chord("m"); time.sleep(.8); shot("scale" + s); keys.tap("ESC"); time.sleep(.6)
@part("a second monitor")
def _():
    sh("hyprctl output create headless SIDE"); time.sleep(1); sh("hyprctl eval 'hl.monitor({ output = \"SIDE\", mode = \"1920x1080\", position = \"auto\", scale = 1 })'"); time.sleep(3); print("  ", monitors()); go = lambda m: dispatch('hl.dsp.focus({ monitor = "%s" })' % m)
    for m in ("SIDE", "Virtual-1", "SIDE"): go(m); opens("at once on " + m, n=2); time.sleep(2.2); opens("later on " + m, n=2)
    print("   pulled out while closed, the window on it"); sh("hyprctl output remove SIDE"); opens("at once", n=2); time.sleep(2.5); opens("later", n=2)
    sh("hyprctl output create headless SIDE"); time.sleep(3); go("SIDE"); time.sleep(1); opens("on SIDE again", n=2); time.sleep(2.2); keys.chord("m"); time.sleep(.8); print("   pulled out while the box is open on it", layers()); sh("hyprctl output remove SIDE"); time.sleep(1.5); print("  ", layers(), "focused", monitors()); keys.type("xy", .05); time.sleep(.3); print("   typed on:", [n for n, _ in marks(now() - 900) if n.startswith("text")]); keys.tap("ESC"); time.sleep(.8); print("  ", layers()); terminal_types("after it"); time.sleep(1.5); opens("after it")
@part("the only monitor goes and comes back")
def _():
    for v, how in (("v-now", "closed"), ("v-now", "open"), ("v-new", "closed"), ("v-new", "open")):
        if how == "closed": start(v)
        if how == "open": keys.chord("m"); time.sleep(.6)
        print("  ", v); sh("hyprctl eval 'hl.monitor({ output = \"Virtual-1\", disabled = true })'"); time.sleep(3); print("   gone, box", how, monitors(), layers()); sh("hyprctl eval 'hl.monitor({ output = \"Virtual-1\", disabled = false, mode = \"preferred\", position = \"auto\", scale = 1 })'"); time.sleep(.5)
        if how == "open": time.sleep(1); keys.tap("ESC"); time.sleep(.6)
        opens("back, at once", v, n=2); time.sleep(2.5); opens("back, later", v); terminal_types("then")
@part("lock screen")
def _():
    start("v-new")
    for how in ("closed", "open"):
        if how == "open": keys.chord("m"); time.sleep(.6)
        sh("omarchy-shell lock lock"); time.sleep(3); print("   box", how, "locked:", sh("omarchy-hyprland-session-locked && echo yes || echo no")); shot("lock-" + how); keys.chord("m"); time.sleep(.5); keys.type("omarchy", .06); keys.tap("ENTER"); time.sleep(4); print("   unlocked:", sh("omarchy-hyprland-session-locked && echo no || echo yes"), layers())
        if how == "open": keys.tap("ESC"); time.sleep(.6)
        terminal_types("then"); opens("after unlocking")
@part("rules a user may have for the box's layer")
def _():
    B = Path.home() / ".config/hypr/bindings.lua"; keep = B.read_text(); dispatch('hl.dsp.focus({ workspace = "3" })'); start("v-new"); shot("rule-none")
    for name, rule in (("blur", 'hl.config({ decoration = { blur = { enabled = true } } })\nhl.layer_rule({ match = { namespace = "makase" }, blur = true })'), ("dim", 'hl.layer_rule({ match = { namespace = "makase" }, dim_around = true })')):
        B.write_text(keep + "\n" + rule + "\n"); sh("hyprctl reload"); time.sleep(3); print("  ", name, repr(sh("hyprctl configerrors"))); shot("rule-" + name); keys.chord("m"); time.sleep(.8); print("  ", layers()); shot("rule-" + name + "-open"); keys.tap("ESC"); time.sleep(.6)
    B.write_text(keep); sh("hyprctl reload"); time.sleep(1); dispatch('hl.dsp.focus({ workspace = "1" })'); time.sleep(1)
@part("turned off with a file")
def _():
    f = Path.home() / ".local/state/makase/no-kept-window"; f.parent.mkdir(parents=True, exist_ok=True); f.touch(); start("v-new"); print("   file there, layers", layers()); opens("turned off"); print("   memory %.0f and %.0f MB" % (pss(shell_pid()), pss(pid("Hyprland"))))
    f.unlink(); restart(); print("   file gone, layers", layers()); opens("turned on again"); print("   memory %.0f and %.0f MB" % (pss(shell_pid()), pss(pid("Hyprland"))), "said about it:", repr(sh("journalctl -t omarchy-shell --no-pager | grep -c no-kept-window")))
@part("an update and a broken kept window")
def _():
    variants.make(src, rig / "v-newer", "newer"); watch_kept("v-newer"); variants.make(TODAY, rig / "v-older", "older")
    for v, w in (("v-now", "v-older"), ("v-new", "v-newer")):
        start(v); keys.chord("m"); time.sleep(.6); put(w); time.sleep(6); print("  ", v, "updated while the box was open:", layers(), "active", sh("hyprctl -j activewindow | jq -r .class")); terminal_types("then"); keys.tap("ESC"); time.sleep(.5); terminal_types("after Esc"); opens("new version", w)
    variants.make(src, rig / "v-broken", "broken"); f = rig / "v-broken/ui-broken/Kept.qml"; f.write_text(f.read_text().replace("shownLayer:", "noSuchThing:")); start("v-broken"); opens("Kept.qml does not load", "v-broken"); print("   setup ran:", sh("journalctl -t omarchy-shell --since -20s -o cat | grep -c 'noSuchThing'"), sh("pgrep -fc 'makase setup'"))
@part("the OverlayWindow of Omarchy 4.5")
def _():
    f = sh("echo $OMARCHY_PATH") + "/shell/Ui/OverlayWindow.qml"; sh(f"cp {f} ~/keep.qml; echo omarchy | sudo -S cp ~/rig/overlay-4.5.0.qml {f}"); print("   has remap:", sh(f"grep -c 'function remap' {f}"))
    for v in ("v-now", "v-new"):
        w = rig / (v + "45"); shutil.rmtree(w, ignore_errors=True); shutil.copytree(rig / v, w); (w / f"ui-{v[2:]}").rename(w / f"ui-{v[2:]}45"); m = w / "manifest.json"; m.write_text(m.read_text().replace(f"ui-{v[2:]}/", f"ui-{v[2:]}45/"))
        for q in (w / f"ui-{v[2:]}45").glob("*.qml"): q.write_text("".join(l for l in q.read_text().splitlines(True) if not re.match(r"\s*on(Remapping|StrictReady|RevealFallbackReady)Changed: ", l)))
        start(v + "45"); opens("4.5", v + "45")
    sh(f"echo omarchy | sudo -S cp ~/keep.qml {f}")
print("late:", sh("journalctl -t omarchy-shell --no-pager | grep -c 'MK late'")); shell_log()
