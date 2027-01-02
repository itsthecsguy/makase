"""The open cases of the first round, on the newest commit."""
exec(open("mine.py").read().rsplit('if __name__ ==', 1)[0])
def fresh():
    """An empty box that did nothing yet, and the desktop as it was."""
    put_away(); sh("systemctl --user stop makase-quiet.timer makase-shutdown.timer; omarchy reminder clear; omarchy-shell notifications setDnd off; wpctl set-mute @DEFAULT_AUDIO_SINK@ 0; wpctl set-volume @DEFAULT_AUDIO_SINK@ 0.5"); time.sleep(.5)
def tell(name, a): print(f"     RESULT {name}: {diff(a, st())}", flush=True)
def more():
    sinks(); sh("pactl set-default-sink rig_ears"); foot("two")
    for first_, then in (("make the cursor bigger", "more"), ("make the cursor bigger", "even bigger"), ("make the cursor bigger", "a bit more"), ("make the cursor bigger", "a bit less"), ("set the cursor size to 40", "make it 32"), ("play music on the tv", "the other one"), ("play music on the tv", "no, the bath speaker"), ("mute the sound", "the other way"), ("wake me at 7", "make it 8"), ("wake me at 7", "cancel it"), ("do not disturb for an hour", "more"), ("do not disturb for an hour", "longer"), ("set the gaps to 12", "the other way"), ("turn the volume up", "more"), ("set the gaps to 12", "more"), ("move the bar to the left", "the other one"), ("turn off the gaps", "undo that"), ("switch to my headphones", "the other one")):
        fresh(); a = st(); win = sorted((w["at"], w["size"]) for w in wins()); n, ok, *_ = go(first_)
        if then == "undo that": back(a, first_); continue
        n, ok2, steps, b, t0 = go(then, same=True); w2 = sorted((w["at"], w["size"]) for w in wins()); print(f"     CHAIN {first_!r} > {then!r}: done={ok2} Enter x{n} {diff(b, st())} windows moved {win != w2 and '12' not in first_ and 'bar' not in first_ and 'gaps' not in first_}", flush=True); put_away()
        if ok2: undo_that(); put_away()
        if ok: undo_that(); put_away()
        x = diff(a, st()); note(not x, f"{first_!r} > {then!r}: all of it is back", str(x))
def volume():
    for level in ("1.0", "0.98", "0.5", "0.02", "0.0"):
        for text in ("turn the volume up", "turn the volume down"):
            fresh(); sh("wpctl set-volume @DEFAULT_AUDIO_SINK@ " + level); time.sleep(.3); a = st(); n, ok, *_ = go(text); m = st()["vol"]; u = undo_that(); b = st(); note(a["vol"] == b["vol"], f"{text!r} at {level}, undone", f"{a['vol']} > {m} > {b['vol']} | {u}"); put_away()
def off_on():
    """Do not disturb with an end, turned off, and then turned on with none."""
    for name, off, on in (("off and on with Makase", lambda: go("turn off do not disturb"), lambda: go("turn on do not disturb")), ("off with Makase, on by hand", lambda: go("turn off do not disturb"), lambda: sh("omarchy-shell notifications setDnd on")), ("off and on by hand", lambda: sh("omarchy-shell notifications setDnd off"), lambda: sh("omarchy-shell notifications setDnd on"))):
        fresh(); go("do not disturb for 1 minute"); put_away(); s0 = time.time(); off(); put_away(); print("   after off:", timers(), dnd()); time.sleep(1); on(); put_away(); print("   after on:", timers(), dnd()); t0, s, c = typed("when does do not disturb end"); print(f"     WHEN {name}: {says(t0)[:200]!r}"); put_away(); t0, s, c = typed("is do not disturb on"); print(f"     IS {name}: {says(t0)[:200]!r}"); put_away(); time.sleep(max(0, 80 - (time.time() - s0))); note(dnd() == "on", f"{name}: it stays on after the old end", f"{dnd()} {timers()}")
    fresh()
def reload():
    a = look(); f = files()
    for answer_ in ("nothing", "Enter", "Esc", "undo"):
        t0, s, c = typed("rotate the screen to the left"); enter(t0); print("    ", look()); t1 = now(); sh("hyprctl reload"); time.sleep(1.5); print(f"     after the reload: {look()} box up {box_up()} {vals(t1, 'headline')} {vals(t1, 'hint')[-1:]} timer {unkept()}"); shot("reload-" + answer_)
        t = now()
        if answer_ == "Enter": t = keys.tap("ENTER")
        if answer_ == "Esc": t = keys.tap("ESC")
        if answer_ == "undo": keys.type("undo", .06); time.sleep(.3); t = keys.tap("ENTER")
        time.sleep(2); print(f"     RESULT reload while it asks, then {answer_}: {look()} files same {files() == f} {told(t)} {vals(t, 'headline')} {vals(t, 'hint')[-1:]} box up {box_up()}"); time.sleep(16); print(f"     and 16 s later: {look()} files same {files() == f} box up {box_up()} {value(t, 'headline')!r}"); shot("reload-later-" + answer_); put_away(); put_away()
        if look() != a: undo_that(); time.sleep(1); put_away()
        note(look() == a and files() == f, f"reload, {answer_}: as before", str(look())); t0, s, c = typed("what is 2 + 2"); note("4" in value(t0, "headline"), "the box answers", value(t0, "headline")); put_away()
def notv():
    for m in sh("pactl list short modules | grep null-sink | cut -f1").split(): sh("pactl unload-module " + m)
    time.sleep(1); print("  ", D(), sh("LC_ALL=C pactl list sinks | grep Description"))
    for text in ("play music on the tv", "switch to my headphones", "play music on the tv and set the gaps to 12", "play the sound on the speakers"): fresh(); a = st(); n, ok, *_ = go(text); tell("with no such output, " + repr(text), a); undo_that() if ok else None; put_away()
def slow():
    sinks(); sh("pactl set-default-sink rig_ears"); print("  ", sh("grep -m1 'model name' /proc/cpuinfo")); got = {}
    for r in range(8):
        for text in ("set the gaps to 12", "play music on the tv", "play music on the tv and set the gaps to 12", "set the gaps to 12 and play music on the tv", "set the gaps to 12 and mute the sound", "do not disturb for an hour and set the gaps to 12", "play music on the tv and turn off the gaps"):
            put_away(); t0 = keys.chord("m"); time.sleep(.45); last = keys.type(text, .12); plan_of(t0, last, 12); time.sleep(.4); got.setdefault(text, []).append(first_shown(t0, last))
    for t, v in got.items(): print("TIME", t, "last key to plan:", med(v), [x and round(x) for x in v], flush=True)
def said():
    sh2("notify-send -a Mail 'Bea' 'zebra crossing'"); time.sleep(6)
    for q in ("what does the last notification say", "what did the last notification say", "what's the date in tokyo", "what day is it in tokyo", "what time is it in georgia", "what time is it in portland"):
        a = st(); t0, s, c = typed(q); t = keys.tap("ENTER"); time.sleep(2); print(f"     ANSWER {q!r}: {value(t0, 'headline')[:300]!r} on Enter {vals(t, 'headline')[:4]} {[w for w, _ in marks(t0) if w.startswith('rows-')][-1:]}", flush=True); put_away()
TWO = dict(more=more, volume=volume, off_on=off_on, reload=reload, notv=notv, slow=slow, said=said, lists=lists)
if __name__ == "__main__":
    print(sh2("echo omarchy | sudo -S -p '' sh -c 'echo \"omarchy ALL=(ALL) NOPASSWD: ALL\" > /etc/sudoers.d/99-rig'")); first_time(); foot("one")
    for n in sys.argv[1:]: part(n, TWO[n])
    print("\ngood", good, "to look at", len(bad), bad); ending()
