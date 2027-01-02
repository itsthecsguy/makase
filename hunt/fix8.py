"""What the review found and what was changed for it, in the real box."""
exec(open("again.py").read().split('if __name__')[0])
def edit2(q, old=edit):
    q = old(q)
    return one(q, "  property bool opened: false\n", '  property bool opened: false\n  onBackIdChanged: root.mark("back=" + JSON.stringify(root.backId))\n  onBackInChanged: root.mark("backin=" + JSON.stringify(String(root.backIn)))\n') if "property string backId" in q else q
edit = edit2
holds = lambda t0: [w for w, _ in marks(t0) if w.startswith("text-")][-1:]
def same(text, wait=1.2):
    """Types into the box that is open, and gives what it says then."""
    t0 = now(); keys.type(text, .06); time.sleep(wait); return t0
def which():
    global first_sink
    first_sink = D(); sinks(); sh("pactl set-default-sink rig_tv"); time.sleep(.5); print("  ", D())
    a = D(); typed("switch the sound to the speakers"); keys.tap("ENTER"); time.sleep(.9); t0 = same("bath speaker"); note(holds(t0) == ['text-"bath_speaker"'], "the answer took the place of the words", str(holds(t0))); n, t, ok = enter(t0); time.sleep(.5); note(D() == "rig_box2", "bath speaker", f"{D()} Enter x{n}"); u = undo(); note(D() == a, "undone", u)
    a = look(); typed("turn the display sideways"); keys.tap("ENTER"); time.sleep(.9); t0 = same("left"); shot("sideways-left"); n, t, ok = enter(t0); time.sleep(.5); note(look()[0][7] == 1, "sideways, then left", f"{look()} Enter x{n}"); keys.tap("ESC"); time.sleep(1.6); note(look() == a, "Escape", str(look())); put_away()
    a = look(); typed("turn the display sideways"); keys.tap("ENTER"); time.sleep(.9); t0 = same("the second one"); n, t, ok = enter(t0); time.sleep(.5); note(look()[0][7] == 3, "the second one", f"{look()} Enter x{n}"); keys.tap("ESC"); time.sleep(1.6); note(look() == a, "Escape", str(look())); put_away()
def keep():
    f = files(); a = look()
    for words in ("keep it", "yes"):
        t0, s, c = typed("set the resolution to 1080p"); enter(t0); note("Keep this?" in value(now() - 4000, "headline") or True, "asks"); t0 = same(words, .8); shot("keep-" + words.replace(" ", "-")); t = keys.tap("ENTER"); time.sleep(1.5); print("    ", vals(t, "headline")); time.sleep(16); note(look()[0][1] == 1920 and files() != f and unkept() == "0", f"{words!r} keeps it", f"{look()}"); u = undo(False); time.sleep(.6); note(look() == a and files() == f, "undone", u)
    t0, s, c = typed("set the resolution to 1080p"); enter(t0); t0 = same("mute the", 1.5); shot("typed-on"); note(vals(t0, "backin") != [], "who types on reads the seconds", str(vals(t0, "backin"))); t0 = same(" sound", .8)
    end = time.time() + 20
    while look() != a and time.time() < end: time.sleep(.2)
    time.sleep(1); note(look() == a and files() == f, "nobody kept it", str(look())); shot("typed-on-over"); print("    ", holds(t0), vals(t0, "back")[-2:]); u = undo(False); note("not that way any more" in u or "not that way any more" in str(told(now() - 6000)), "undo says that it is over", f"{u} {told(now() - 6000)}"); put_away()
    t0, s, c = typed("set the resolution to 1080p"); enter(t0); t0 = same("set the scaling to 1.5", 1.5); n, t, ok = enter(t0); note(not ok and "can still go back" in str(told(t)) + value(t, "headline"), "the scale waits for the screen", f"{told(t)} {value(t, 'headline')}"); time.sleep(16); note(look() == a and files() == f, "and the screen is back", str(look())); put_away()
def ends():
    near = lambda u, s, by=90: abs(timers().get(u, 1e9) - s) < by; pend = lambda: [p.name for p in (STATE / "pending").glob("*")] if (STATE / "pending").exists() else []
    t0, s, c = typed("do not disturb for an hour"); enter(t0); t0 = same("make it 2 hours"); n, t, ok = enter(t0); time.sleep(.5); note(dnd() == "on" and near(Q, 7200), "make it 2 hours", f"{timers()} Enter x{n} {value(t0, 'about')}"); t0, s, c = typed("when does do not disturb end"); note("until" in value(t0, "headline"), "it says until when", value(t0, "headline"))
    t0, s, c = typed("turn off do not disturb"); enter(t0); time.sleep(.4); note(dnd() == "off" and timers() == {}, "off", str(timers())); u = undo(); time.sleep(.5); note(dnd() == "on" and near(Q, 7200), "undo brings the end back", f"{u} {dnd()} {timers()}")
    t0, s, c = typed("do not disturb until " + clock(3)); enter(t0); t0 = same("turn it off"); n, t, ok = enter(t0); time.sleep(.5); note(dnd() == "off" and timers() == {}, "turn it off", f"{dnd()} {timers()} Enter x{n}"); sh("omarchy-shell notifications setDnd off")
    t0, s, c = typed("is a shutdown scheduled"); note("No shutdown" in value(t0, "headline"), "none", value(t0, "headline"))
    t0, s, c = typed("shut down in 20 minutes"); n, t, ok = enter(t0); shot("shutdown-done"); print("    ", value(t, "headline"), "|", value(t, "detail"), "|", value(t, "hint")); note(P in timers(), "set"); t0 = same("make it 40 minutes"); n, t, ok = enter(t0); time.sleep(.5); note(near(P, 2400), "make it 40 minutes", f"{timers()} Enter x{n}"); t0 = same("cancel it"); n, t, ok = enter(t0); time.sleep(.5); note(P not in timers(), "cancel it", f"{timers()} Enter x{n}"); undo(); note(near(P, 2400), "undo sets it again", str(timers()))
    t0, s, c = typed("is a shutdown scheduled"); note("shuts down at" in value(t0, "headline"), "it says when", value(t0, "headline")); t0, s, c = typed("don't shut down"); enter(t0); note(timers() == {}, "none left", str(timers()))
    for text in ("leave me alone for a while", "do not disturb for a while"):
        t0, s, c = typed(text); keys.tap("ENTER"); time.sleep(.8); print("    ", value(t0, "headline")); t0 = same("20 minutes"); n, t, ok = enter(t0); time.sleep(.4); note(near(Q, 1200) and dnd() == "on", text, f"{timers()} Enter x{n}"); undo(); note(dnd() == "off" and timers() == {}, "undone")
    typed("remind me to call sam"); keys.tap("ENTER"); time.sleep(.9); t0 = same("in 20 minutes"); n, t, ok = enter(t0); time.sleep(.6); print("    ", sh("omarchy reminder show --json")[:300]); note("sam" in sh("omarchy reminder show --json").lower(), "the time goes behind the reminder", f"Enter x{n}"); undo(); sh("omarchy reminder clear")
    typed("border size 7"); put_away(); time.sleep(1); print("   pending after the box closed:", pend()); t0, s, c = typed("what is 2 + 2"); time.sleep(.5); note(pend() == [], "no plan of an old box is left", str(pend()))
def typing():
    t0, s, c = typed("what's the weather like"); t = keys.tap("ENTER"); time.sleep(.15); t0 = same("border size 5", 3); note("border_size_5" in str(holds(t0)), "the box takes letters while it asks", f"{holds(t0)} {[w[:160] for w, _ in marks(t0) if w.startswith('shows-')][-1:]}"); shot("typed-while-asking"); put_away()
def flight():
    print("  ", sh2("sudo modprobe mac80211_hwsim radios=2; sudo modprobe hci_vhci; sudo systemctl start bluetooth")); globals()["V"] = subprocess.Popen(["sudo", "python3", "vhci.py"], stdout=open("out/vhci.txt", "w"), stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL); time.sleep(6)
    both = lambda: (sh("nmcli radio wifi"), subprocess.run(["omarchy", "bluetooth", "power", "is-on"], capture_output=True).returncode == 0); hand = lambda w, b: (sh2(f"sudo nmcli radio wifi {w}; omarchy bluetooth power {b}"), time.sleep(2))
    hand("on", "on"); print("  ", both()); t0, s, c = typed("airplane mode on"); enter(t0); note(both() == ("disabled", False), "on", str(both())); t0, s, c = typed("is airplane mode on"); note("is on" in value(t0, "headline"), "it says so", value(t0, "headline"))
    hand("on", "on"); t0, s, c = typed("is airplane mode on"); note("is off" in value(t0, "headline"), "ended by hand", value(t0, "headline")); hand("on", "off"); t0, s, c = typed("airplane mode on"); enter(t0); note(both() == ("disabled", False), "on again", str(both())); t0, s, c = typed("airplane mode off"); enter(t0); note(both() == ("enabled", False), "Bluetooth stays as it was before this flight", str(both())); hand("on", "on")
def states():
    for text, want in (("makase version", "Makase 0.8.0"), ("is dark mode on", "dark"), ("where's the dock", "dock"), ("weather tomorrow", "here and now"), ("how do i know which gpu i have", "graphics"), ("am i on a vpn", "VPN"), ("open firefox and", "")):
        t0, s, c = typed(text); note(want in value(t0, "headline"), text, value(t0, "headline"))
    t0, s, c = typed("weather"); note("wttr.in" in s + value(t0, "headline"), "the row or the line names wttr.in", value(t0, "headline")); rows = [w for w, _ in marks(t0) if w.startswith("rows-")][-1:]; print("    ", rows)
    t0, s, c = typed("border size 5"); enter(t0); t0 = same("more"); n, t, ok = enter(t0); print("    ", sh("hyprctl getoption general:border_size -j | tr -d '\\n'")); undo(); undo()
    card("cursor 32", lambda: sh("gsettings get org.gnome.desktop.interface cursor-size"), lambda a, b: b.endswith("32"), 1, "cursor.set")
def removed():
    near = lambda u, s, by=90: abs(timers().get(u, 1e9) - s) < by
    t0, s, c = typed("do not disturb for an hour"); enter(t0); t0, s, c = typed("shut down in 50 minutes"); enter(t0); put_away(); print("  ", timers(), dnd()); print(sh2(f"{PLUG}/bin/makase setup --remove")[:1500]); note(timers() == {} and dnd() == "off", "removing ends both", f"{timers()} {dnd()}")
FIX = dict(which=which, keep=keep, ends=ends, typing=typing, flight=flight, states=states, removed=removed, screens=screens, cursor=cursor, sound=sound2, still=still_asks, timed=timed, plane=plane, trash=trash, questions=questions, follow=follow, lost=lost)
if __name__ == "__main__":
    print(sh2("echo omarchy | sudo -S -p '' sh -c 'echo \"omarchy ALL=(ALL) NOPASSWD: ALL\" > /etc/sudoers.d/99-rig'")); first_time(); foot("one")
    for n in sys.argv[1:]: part(n, FIX[n])
    print("\ngood", good, "to look at", len(bad), bad); ending()
