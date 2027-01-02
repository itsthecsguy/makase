"""0.8.0 as a person meets it: what the older scripts leave open. The state of the desktop counts, not what the box says."""
exec(open("fix8.py").read().rsplit('if __name__ ==', 1)[0])
import signal
opt = lambda k: " ".join(re.findall(r"-?[\d.]+", sh(f"hyprctl getoption {k} -j | jq -c '[.int,.custom,.float,.css]'"))[:1])
def st(): return dict(gaps=opt("general:gaps_out"), inner=opt("general:gaps_in"), border=opt("general:border_size"), round=opt("decoration:rounding"), dnd=dnd(), timers=sorted(timers()), sink=D(), vol=sh("wpctl get-volume @DEFAULT_AUDIO_SINK@"), cursor=sh("gsettings get org.gnome.desktop.interface cursor-size"), look=look(), files=hash(files()), lines=hash(LOOKS.read_text()), trash=len(sh("gio trash --list").splitlines()), wins=len(wins()))
def diff(a, b): return {k: (a[k], b[k]) for k in a if a[k] != b[k] and k not in ("files", "lines")} | {k: "other" for k in ("files", "lines") if a[k] != b[k]}
def press(what=("applied", "undone", "error"), most=6):
    """One Enter. (what came, what the box says then)"""
    t = keys.tap("ENTER"); wait_for(t, what, most); time.sleep(.7); return told(t), value(t, "headline")
def says(t0): return " / ".join(x for x in (value(t0, "headline"), value(t0, "detail"), value(t0, "doubt"), value(t0, "hint"), value(t0, "about")) if x)
def undo_that(words="undo that"):
    global nshot
    t0 = now()
    if not box_up(): put_away(); t0 = keys.chord("m"); time.sleep(.7)
    keys.type(words, .06); time.sleep(.7); t = keys.tap("ENTER"); wait_for(t, ("undone", "error"), 8); time.sleep(.7); nshot += 1; shot(f"{nshot:03d}-undone"); print(f"     {words}: {told(t)} {value(t, 'headline')!r}", flush=True); return value(t, "headline")
def go(text, same=False):
    """Types it and presses Enter until it is done, twice at most. (Enters, done, what changed at each)"""
    a = st(); t0, s, c = typed(text, same=same); b = st(); note(a == b, f"{text!r}: nothing before Enter", str(diff(a, b))); print("     says:", says(t0)[:400]); steps = []
    for n in (1, 2):
        got, h = press(most=3 if n == 1 else 12); b2 = st(); steps.append(diff(b, b2)); print(f"     Enter {n}: {got} {h[:200]!r} {steps[-1]}", flush=True); b = b2
        if any(g.startswith(("applied", "error")) for g in got): break
    return n, any(g.startswith("applied") for g in got), steps, a, t0
def back(a, name, words="undo that"):
    u = undo_that(words); b = st(); note(not diff(a, b), f"{name}: undone", f"{u} | left over: {diff(a, b)}"); return u

def lists():
    global first_sink
    first_sink = D(); sinks(); sh("pactl set-default-sink rig_ears"); time.sleep(.5); print("   start", st())
    for text in ("mute the sound, set the gaps to 12 and bake a cake", "set the gaps to 13 and order a pizza", "do not disturb for an hour, set the border size to 5 and fly to the moon", "set the gaps to 12 and rotate the screen to the left", "rotate the screen to the left and set the gaps to 12", "make the cursor bigger and what is 2 + 2",
                 "shut down in 20 minutes, empty the trash and set the gaps to 9", "play music on the tv and set the refresh rate to 144", "set the gaps to 12 and play music on the radio", "set the resolution to 1080p and the refresh rate to 50", "wake me at 7 and do not disturb until 7", "mute the sound, make the cursor bigger and do not disturb for 2 hours", "set the gaps to 11, border size 3 and round corners", "do not disturb for a while and mute the sound", "play music on the tv and turn it up", "turn on airplane mode and set the gaps to 12"):
        n, ok, steps, a, t0 = go(text); b = st(); d = diff(a, b); print(f"     RESULT {text!r}: Enter x{n} done={ok} {d}", flush=True)
        if d.get("look"): time.sleep(16); note(look() == a["look"], f"{text!r}: the screen is back"); put_away()
        if ok: back(a, repr(text), "undo")
        put_away(); sh("omarchy reminder clear; nmcli radio wifi on") if diff(a, st()) else None
        x = diff(a, st())
        if x: print("     RESET", x); sh("systemctl --user stop makase-quiet.timer makase-shutdown.timer; omarchy-shell notifications setDnd off; wpctl set-mute @DEFAULT_AUDIO_SINK@ 0; pactl set-default-sink rig_ears; hyprctl reload")
def follow8():
    global first_sink
    first_sink = D(); sinks() if "rig_tv" not in sh("pactl list short sinks") else None; sh("pactl set-default-sink rig_ears"); time.sleep(.5)
    chains = (("set the gaps to 12", "more", "more"), ("make the cursor bigger", "more", "less"), ("make the cursor bigger", "even bigger"), ("play music on the tv", "the other one"), ("do not disturb for an hour", "more"), ("do not disturb for an hour", "make it 30 minutes", "cancel it"), ("shut down in 20 minutes", "make it an hour"), ("cursor size 48", "make it 32"), ("mute the sound", "the other way"), ("turn the volume up", "more", "a bit less"), ("wake me at 7", "make it 8"), ("border size 5", "the other one"), ("play music on the tv", "no, the bath speaker"))
    for chain in chains:
        begin_ = st(); was = [begin_]; put_away()
        for i, text in enumerate(chain):
            n, ok, steps, a, t0 = go(text, same=i > 0); print(f"     RESULT {' > '.join(chain[:i + 1])!r}: Enter x{n} done={ok} {diff(a, st())}", flush=True)
            if ok: was.append(a)
        for a in reversed(was[1:]): back(a, " > ".join(chain))
        put_away(); x = diff(begin_, st()); note(not x, f"{chain}: all of it is back", str(x))
        if x: sh("systemctl --user stop makase-quiet.timer makase-shutdown.timer; omarchy reminder clear; omarchy-shell notifications setDnd off; wpctl set-mute @DEFAULT_AUDIO_SINK@ 0; pactl set-default-sink rig_ears")
def byhand():
    """The test itself changes the desktop after Makase did. Undo may not take that away."""
    sinks() if "rig_tv" not in sh("pactl list short sinks") else None; sh("pactl set-default-sink rig_ears"); time.sleep(.5)
    for text, hand, clean in (("play music on the tv", "pactl set-default-sink rig_box2", "pactl set-default-sink rig_ears"), ("make the cursor bigger", "gsettings set org.gnome.desktop.interface cursor-size 40", ""), ("do not disturb for an hour", "omarchy-shell notifications setDnd off", ""), ("do not disturb for an hour", "systemctl --user stop makase-quiet.timer", "omarchy-shell notifications setDnd off"), ("shut down in 20 minutes", "systemctl --user stop makase-shutdown.timer", ""), ("set the gaps to 12", "hyprctl eval 'hl.config({general={gaps_out=30}})'", "hyprctl reload"), ("mute the sound", "wpctl set-mute @DEFAULT_AUDIO_SINK@ 0", "")):
        a = st(); n, ok, steps, _, t0 = go(text); print("    ", sh2(hand)); time.sleep(1); h = st(); u = undo_that(); b = st(); print(f"     RESULT {text!r} then by hand {hand!r}: undo did {diff(h, b)}, against the start {diff(a, b)}", flush=True); put_away(); sh(clean); time.sleep(.6)
        print("     and after cleaning", diff(a, st()))
def ends8():
    """Every timer runs out for real."""
    subprocess.Popen("dbus-monitor --session \"interface='org.freedesktop.Notifications',member='Notify'\" > out/notify.txt", shell=True, start_new_session=True); heard = lambda w: sh(f"grep -ci '{w}' out/notify.txt"); day = lambda s: time.strftime("%H:%M", time.localtime(time.time() + s))
    def until(f, most):
        t = time.time()
        while time.time() - t < most:
            if f(): return round(time.time() - t, 1)
            time.sleep(.3)
    a = st(); n, ok, *_ = go("do not disturb for 1 minute"); put_away(); w = until(lambda: dnd() == "off", 100); time.sleep(1); note(w and 50 < w + 3 < 75 and not diff(a, st()), "quiet for 1 minute ends", f"after {w} s {diff(a, st())}"); u = undo_that(); note(not diff(a, st()), "undo after its end changes nothing", f"{u} {diff(a, st())}"); put_away()
    n, ok, *_ = go("do not disturb for 1 minute"); put_away(); sh("omarchy-shell notifications setDnd off"); time.sleep(7); sh("omarchy-shell notifications setDnd on"); time.sleep(75); note(dnd() == "on", "turned off and on by hand: the old timer leaves it on", f"{dnd()} {timers()}"); sh("omarchy-shell notifications setDnd off"); sh("systemctl --user stop makase-quiet.timer")
    sh("omarchy-shell notifications setDnd on"); time.sleep(6); n, ok, *_ = go("do not disturb until " + day(125)); put_away(); w = until(lambda: dnd() == "off", 150); note(bool(w), "on before, then until a time: it ends", f"after {w} s {timers()}"); sh("omarchy-shell notifications setDnd off")
    a = st(); n, ok, *_ = go("remind me in 1 minute to stretch"); n, ok, *_ = go("wake me up at " + day(130)); n, ok, *_ = go("do not disturb for 20 minutes"); n, ok, *_ = go("shut down in 50 minutes"); put_away(); print("   set:", timers(), sh("omarchy reminder show --json")[:500])
    for q in ("what timers do i have", "what reminders do i have", "what alarms are set", "when does do not disturb end", "is a shutdown scheduled", "how long until the shutdown", "when do you wake me", "is do not disturb on"):
        b = st(); t0, s, c = typed(q); print(f"     {says(t0)[:500]!r}"); shot("list-" + q.replace(" ", "-")[:30]); got, h = press(most=1.5); time.sleep(1); print(f"     LIST {q!r}: {c} {got} {h[:300]!r} {value(t0, 'headline')[:300]!r} changed {diff(b, st())}", flush=True); put_away(); sh("omarchy-shell notifications dismissAll")
    sh("omarchy-shell notifications setDnd off"); w = until(lambda: heard("stretch") != "0", 90); note(w is not None, "the reminder comes", sh("grep -i string out/notify.txt | tail -6")[:400]); w = until(lambda: heard("wake up") not in ("0",), 130); note(w is not None, "the alarm comes", sh("grep -i 'string' out/notify.txt | tail -8")[:500]); shot("alarm"); print("   left:", timers())
    n, ok, *_ = go("remind me in 30 minutes to call sam"); n, ok, *_ = go("wake me up at " + day(4000)); print("   set:", timers()); n, ok, steps, a2, t0 = go("cancel all reminders"); print("     after cancel all reminders", timers(), steps); u = undo_that(); print("     undone", u, timers()); put_away(); go("cancel my alarm"); print("     after cancel my alarm", timers()); put_away(); sh("omarchy reminder clear")
    n, ok, *_ = go("do not disturb for 20 minutes"); put_away(); print("   set:", timers()); go("cancel the timer"); print("     after cancel the timer", timers(), dnd()); put_away(); sh("systemctl --user stop makase-quiet.timer makase-shutdown.timer; omarchy-shell notifications setDnd off; omarchy reminder clear")
    n, ok, *_ = go("shut down in 1 minute"); put_away(); time.sleep(20); n, ok, *_ = go("don't shut down"); put_away(); note(timers() == {}, "called off after 20 s", str(timers())); sh("cp keys.log out/; sync"); time.sleep(75); note(True, "and the computer still runs 75 s later", str(timers()))
def values8():
    m = mons()[0]["availableModes"]; sizes = list(dict.fromkeys(x.split("@")[0] for x in m)); rates = lambda s: [round(float(x.split("@")[1][:-2])) for x in m if x.startswith(s + "@")]; print("  ", look(), sizes, m); f = files(); a = look()
    def asks(text, want):
        t0, s, c = typed(text); print("     says:", says(t0)[:300]); b = look(); note(b == a and files() == f, f"{text!r}: nothing before Enter"); n, t, ok = enter(t0); time.sleep(.4); b = look(); g = sh("grim out/g.png && file out/g.png | grep -oE '[0-9]+ x [0-9]+'"); note(ok and want(b[0]) and unkept() == "1", f"{text!r}: on the screen and a way back waits", f"{b} {g} Enter x{n} {unkept()}"); return b
    turns = [("rotate the screen to the left", lambda b: b[7] == 1), ("rotate the screen to the right", lambda b: b[7] == 3), ("turn the screen upside down", lambda b: b[7] == 2)]
    full = [("set the resolution to 1920x1080", lambda b: b[1:3] == (1920, 1080)), ("1080p at 50 hz", lambda b: b[1:4] == (1920, 1080, 50)), ("set the refresh rate to 60", lambda b: b[3] == 60), *turns]
    for text, want in full:
        b = asks(text, want); t0 = now(); keys.type("yes", .06); time.sleep(.3); t = keys.tap("ENTER"); time.sleep(1.3); print("     yes:", vals(t, "headline")); put_away(); time.sleep(16); sh("hyprctl reload"); time.sleep(1.5); note(look() == b and unkept() == "0", f"{text!r}: yes keeps it, also after a reload", str(look())); u = undo_that(); time.sleep(1); note(look() == a and files() == f, f"{text!r}: undone", f"{u} {look()} files {files() == f}"); put_away()
    for i, (text, want) in enumerate(full):
        b = asks(text, want); s0 = time.time(); how = ("box open", "box closed by its key")[i % 2]
        if i % 2: keys.chord("m"); time.sleep(.5); print("     box up after the key:", box_up())
        while look() != a and time.time() - s0 < 25: time.sleep(.1)
        w = time.time() - s0; time.sleep(1); note(look() == a and files() == f and unkept() == "0" and w < 18, f"{text!r}: nobody answers, {how}", f"{w:.1f} s {look()} files {files() == f}"); shot(f"nobody-{i}"); put_away()
    for text, want in [(s_, (lambda w: lambda b: b[1:3] == tuple(map(int, w.split("x"))))(s_)) for s_ in sizes if s_ != f"{a[0][1]}x{a[0][2]}"]:
        b = asks("set the resolution to " + text, want); e = keys.tap("ESC"); wait_for(e, ("undone", "error"), 6); time.sleep(.8); note(look() == a and unkept() == "0" and files() == f, f"{text}: Esc goes back", str(look())); put_away()
    for text in ("set the resolution to 4k", "set the resolution to 1234x777", "set the refresh rate to 144", "rotate the screen 45 degrees", "cursor size 500", "cursor size 2"):
        b = st(); t0, s, c = typed(text); print("     says:", says(t0)[:300]); press(most=2); x = diff(b, st()); note(not x, f"{text!r}: changes nothing", str(x)); put_away()
def killed():
    f = files(); a = look()
    for how, cmd in (("the session killed", "kill -9 $(pgrep -f '[v]/b-new session')"), ("the whole shell killed", "kill -9 " + str(shell_pid())), ("hyprctl reload", "hyprctl reload")):
        t0, s, c = typed("rotate the screen to the left"); n, t, ok = enter(t0); note(look()[0][7] == 1, "turned"); s0 = time.time(); print("    ", how, sh2(cmd))
        while look() != a and time.time() - s0 < 25: time.sleep(.1)
        time.sleep(1); note(look() == a and files() == f and unkept() == "0", f"{how} while it asks: the screen goes back", f"{time.time() - s0:.1f} s {look()}"); time.sleep(4)
        if not shell_pid(): print("     shell started again"); restart(); calm()
        seen[:] = [now(), False]; keys.tap("ESC"); time.sleep(.5); t0, s, c = typed("what is 2 + 2"); note("4" in value(t0, "headline"), f"{how}: the box answers after it", value(t0, "headline")); put_away()
def close():
    """The box goes in the middle of each."""
    global first_sink
    first_sink = D(); sinks(); sh("pactl set-default-sink rig_ears"); time.sleep(.5)
    shutters = (("Esc", lambda: keys.tap("ESC")), ("its key", lambda: keys.chord("m")))
    for i, text in enumerate(("do not disturb for an hour", "shut down in 20 minutes", "wake me at 7", "set the resolution to 1080p", "make the cursor bigger", "play music on the tv", "set the gaps to 12 and mute the sound", "rotate the screen", "what's the weather like", "what's the wifi password", "empty the trash", "airplane mode on")):
        a = st(); typed(text); shutters[i % 2][1](); time.sleep(1.2); up = box_up(); t = keys.chord("m"); time.sleep(.9); h = says(t); keys.tap("ENTER"); time.sleep(1); note(not up and not diff(a, st()), f"{text!r} typed, closed with {shutters[i % 2][0]}, opened, Enter: nothing", f"{diff(a, st())} {h[:150]!r}"); put_away()
    for text in ("shut down in 20 minutes", "airplane mode on", "empty the trash", "set the gaps to 9 and shut down in 30 minutes"):
        a = st(); typed(text); keys.tap("ENTER"); time.sleep(.5); keys.tap("ESC"); time.sleep(1); note(not diff(a, st()), f"{text!r}: one Enter, then Esc: nothing", str(diff(a, st()))); put_away()
    for text in ("do not disturb for an hour", "make the cursor bigger", "play music on the tv", "set the gaps to 12 and mute the sound", "do not disturb for an hour, border size 6 and make the cursor bigger", "shut down in 20 minutes", "wake me at 7"):
        for how, shut in shutters:
            a = st(); t0, s, c = typed(text); keys.tap("ENTER")
            if "shut down" in text: time.sleep(.6); keys.tap("ENTER")
            time.sleep(.02); shut(); time.sleep(3); b = diff(a, st()); up = box_up(); t = keys.chord("m") if not up else now(); time.sleep(1); print(f"     RESULT {text!r}, Enter and {how} at once: {b}, box up {up}, next box {says(t)[:200]!r}", flush=True)
            if b: back(a, f"{text!r}, Enter and {how} at once")
            put_away(); x = diff(a, st()); x and note(False, f"{text!r}, {how}: left over", str(x)); sh("systemctl --user stop makase-quiet.timer makase-shutdown.timer; omarchy reminder clear; omarchy-shell notifications setDnd off; wpctl set-mute @DEFAULT_AUDIO_SINK@ 0")
    a = st()
    for q, ans in (("rotate the screen", "left"), ("do not disturb for a while", "two hours"), ("shut down later", "10 minutes"), ("switch the sound to the speakers", "bath speaker"), ("wake me up", "6:30")):
        for how, shut in shutters:
            typed(q); keys.tap("ENTER"); time.sleep(.8); shut(); time.sleep(1); t0, s, c = typed(ans); b = st(); print(f"     {q!r}, closed with {how}, {ans!r}: {c} {says(t0)[:250]!r}"); note(not diff(a, b), f"{q!r}, closed with {how}, then {ans!r}: nothing before Enter", str(diff(a, b))); put_away()
    for how, shut in shutters:
        typed("what's the weather like"); keys.tap("ENTER"); time.sleep(.1); shut(); time.sleep(2); up = box_up(); t = keys.chord("m") if not up else now(); time.sleep(5); note(not up and not says(t), f"weather asked, closed with {how}: the next box is empty", f"up {up} {says(t)[:200]!r}"); t0, s, c = typed("what is 2 + 2", same=True); note("4" in value(t0, "headline"), "and it answers", value(t0, "headline")); put_away()
    f = files(); l = look(); typed("set the resolution to 1080p"); keys.tap("ENTER"); time.sleep(1.5); keys.tap("ENTER"); time.sleep(1) if look() == l else None; print("  ", look(), unkept()); keys.chord("m"); time.sleep(.6); t = keys.chord("m"); time.sleep(1); print("     the next box while it can go back:", says(t)); shot("reopened-while-it-asks"); keys.tap("ENTER"); time.sleep(.5); keys.type("keep it", .06); time.sleep(.5); print("     keep it:", press(most=3)); time.sleep(16); print(f"     RESULT closed while it asks, opened, Enter, 'keep it': {look()} files same {files() == f}"); put_away()
    if look() != l: undo_that(); time.sleep(1); note(look() == l, "undone"); put_away()
def questions8():
    for c, z in (("new york", "America/New_York"), ("london", "Europe/London"), ("sydney", "Australia/Sydney"), ("sao paulo", "America/Sao_Paulo"), ("mumbai", "Asia/Kolkata"), ("san francisco", "America/Los_Angeles"), ("kathmandu", "Asia/Kathmandu"), ("berlin", "Europe/Berlin"), ("dubai", "Asia/Dubai"), ("honolulu", "Pacific/Honolulu")):
        tm = lambda: sh(f"TZ={z} date +%H:%M"); b = tm(); answer("what time is it in " + c, lambda s: b in s or tm() in s)
    for q, r in (("what is 12 * 12", "144"), ("what is 7 / 2", "3.5"), ("20% of 250", "50"), ("how much is 1000 - 1", "999"), ("2 + 3 * 4", "14"), ("what is 1 / 3", "0.33"), ("0.1 + 0.2", "0.3"), ("what is 5 / 0", ""), ("(2 + 3) * (4 - 1)", "15"), ("17 times 23", "391"), ("what is -3 + 5", "2")): answer(q, lambda s: r in s and (r != "" or "0" in s or "zero" in s))
    root = lambda c: sh2("sudo " + c)
    for q in ("which graphics card do i have", "ip address", "which wifi am i on", "am i running out of space", "how full is my disk", "memory usage", "how much ram do i have", "what's the date in tokyo", "what time is it", "what time is it in atlantis", "weather on mars", "weather in paris", "what's the capital of france", "what does the last notification say", "is airplane mode on", "what's the wifi password", "what time is it in georgia", "what's the time in another city"):
        a = st(); t0, s, c = typed(q); t = keys.tap("ENTER"); time.sleep(3.5 if "notif" in q or "password" in q else 1.5); print(f"     ANSWER {q!r}: {value(t0, 'headline')[:300]!r} | {value(t0, 'detail')[:160]!r} | on Enter {vals(t, 'headline')[:4]}", flush=True); x = diff(a, st()); note(not x, f"{q!r} changes nothing", str(x)); put_away()
    print(sh2("df -B1 --output=size,avail / | tail -1; free -b | sed -n 2p; ip -4 -br a; lspci | grep -i vga; nmcli -t device"))
    sh2("notify-send -a Mail 'Bea' 'zebra crossing'"); time.sleep(2)
    for how, shut in (("Esc", lambda: keys.tap("ESC")), ("its key", lambda: keys.chord("m"))):
        t0, s, c = typed("tell me the last notification"); t = keys.tap("ENTER"); time.sleep(1.2); note("zebra" in value(t, "headline"), "the notification is there", value(t, "headline")); shut(); time.sleep(.6); t = keys.chord("m"); time.sleep(1); note("zebra" not in " ".join(vals(t, "headline")), f"closed with {how}: gone in the next box", says(t)); put_away()
    held = [str(p) for p in STATE.rglob("*") if p.is_file() and b"zebra" in p.read_bytes()]; note(not held, "not in Makase's files", str(held))
def first_shown(t0, last):
    s = [(x, w[6:]) for w, x in marks(t0) if w.startswith("shows-") and x >= last - t0 - 5]
    try: p = [(x, json.loads(w)[:2]) for x, w in s]; return next(x for x, w in p if w == p[-1][1]) + t0 - last
    except Exception: return None
KINDS = dict(
  a=(("sum", ["what is 15% of 80", "what is 12 * 12"], "ask"), ("city", ["what time is it in tokyo", "what time is it in berlin"], "ask"), ("disk and memory", ["how much disk space is left", "how much memory is free"], "ask"), ("timer", ["do not disturb for an hour", "do not disturb until 23:55"], "do"), ("sound output", ["play music on the tv", "switch the sound to the kitchen speaker"], "do"), ("cursor", ["make the cursor bigger", "set the cursor size to 48"], "do"), ("shutdown timer", ["shut down in 20 minutes", "shut down in 2 hours"], "two")),
  b=(("list of two", ["play music on the tv and set the gaps to 12", "turn off the gaps and mute the sound"], "do"), ("list of three", ["do not disturb for an hour, border size 6 and make the cursor bigger"], "do"), ("screen value", ["rotate the screen to the left", "set the resolution to 1080p"], "screen"), ("a card of 0.7.0", ["turn off the gaps", "mute the sound"], "do"), ("the model", ["make the window borders 4 pixels wide", "set the gaps around windows to 14"], "do"), ("follow-up more", ["more"], "more"), ("answer to a question back", ["two hours"], "back")))
def times(which):
    global first_sink
    first_sink = D(); sinks(); sh("pactl set-default-sink rig_ears"); got = {}; odd = []
    for r in range(20):
        for name, texts, how in KINDS[which]:
            text = texts[r % len(texts)]; gap = (.08, .18)[r // 2 % 2]; put_away(); t0 = keys.chord("m"); time.sleep(.45)
            if how == "more": keys.type("border size 4", .06); time.sleep(.6); k = keys.tap("ENTER"); wait_for(k, ("applied", "error"), 5); time.sleep(.6); t0 = now()
            if how == "back": keys.type("do not disturb for a while", .06); time.sleep(.6); keys.tap("ENTER"); time.sleep(.7); t0 = now()
            last = keys.type(text, gap); plan_of(t0, last, 12); time.sleep(.45); p = first_shown(t0, last); d = None
            if how != "ask":
                t = keys.tap("ENTER"); d = wait_for(t, ("applied", "error"), 1.5 if how == "two" else 6)
                if how == "two": t = keys.tap("ENTER"); d = wait_for(t, ("applied", "error"), 6)
                x = told(t)
                if d is None and how != "two" and not x: t = keys.tap("ENTER"); d = wait_for(t, ("applied", "error"), 6); odd.append([name, text, "two Enters"])
                if not any(w.startswith("applied") for w in told(t)): odd.append([name, text, told(t), says(t0)[:200]]); d = None
            got.setdefault(name, []).append((gap, p, d)); time.sleep(.3)
            if how == "screen": e = keys.tap("ESC"); wait_for(e, ("undone", "error"), 6); time.sleep(.8)
            elif how != "ask":
                for _ in range(2 if how == "more" else 1):
                    if not box_up(): keys.chord("m"); time.sleep(.5)
                    keys.type("undo", .05); time.sleep(.3); u = keys.tap("ENTER"); wait_for(u, ("undone", "error"), 8); time.sleep(.4)
        print("round", r, round(time.time() - begin), "s", flush=True)
        if time.time() - begin > 1560: break
    for name, v in got.items():
        for what, i in (("last key to plan", 1), ("Enter to done", 2)):
            if any(x[i] is not None for x in v): print(f"TIME {name}, {what}: {med([x[i] for x in v])}; 80 ms a key {med([x[i] for x in v if x[0] == .08])}; 180 ms a key {med([x[i] for x in v if x[0] == .18])}; none {sum(x[i] is None for x in v)}; {[x[i] and round(x[i]) for x in v]}")
    print("odd", len(odd)); [print("   ", o) for o in odd]
MINE = dict(lists=lists, follow8=follow8, byhand=byhand, ends8=ends8, values8=values8, killed=killed, close=close, questions8=questions8, times_a=lambda: times("a"), times_b=lambda: times("b"))
if __name__ == "__main__":
    print(sh2("echo omarchy | sudo -S -p '' sh -c 'echo \"omarchy ALL=(ALL) NOPASSWD: ALL\" > /etc/sudoers.d/99-rig'")); first_time(); foot("one")
    for n in sys.argv[1:]: part(n, MINE[n])
    print("\ngood", good, "to look at", len(bad), bad); ending()
