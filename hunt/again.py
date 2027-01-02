"""What the first run left open: outputs with real names, and the keys right after the screen went back."""
exec(open("box8.py").read().split('PARTS = ')[0])
def sinks():
    for n, d in (("rig_ears", "Rig Headphones"), ("rig_tv", "HDMI TV"), ("rig_box", "Kitchen Speaker"), ("rig_box2", "Bath Speaker")):
        for form in (f"sink_properties=\"device.description='{d}'\"", f"sink_properties='device.description=\"{d}\"'", "sink_properties=device.description=" + d.replace(" ", "\\ ")):
            m = subprocess.run(["pactl", "load-module", "module-null-sink", "sink_name=" + n, form], capture_output=True, text=True).stdout.strip(); time.sleep(.4)
            if f"Description: {d}" in sh("LC_ALL=C pactl list sinks"): print("  ", n, d); break
            sh("pactl unload-module " + m)
    if first_sink: sh("pactl set-default-sink " + first_sink)
    time.sleep(.5)
lat = []
def keys_after(text, how, n):
    """Changes the screen, lets it go back, and then asks every half second whether the box still takes a key."""
    for i in range(n):
        a = look(); t0, s, c = typed(text); k, t, ok = enter(t0)
        if how == "escape": e = keys.tap("ESC"); u = wait_for(e, ("undone", "error"), 8)
        elif how == "undo": e = now(); keys.type("undo", .06); time.sleep(.4); e = keys.tap("ENTER"); u = wait_for(e, ("undone", "error"), 8)
        else:
            keys.tap("ENTER"); time.sleep(1.3); keys.type("undo", .06); time.sleep(.4); e = keys.tap("ENTER"); u = wait_for(e, ("undone", "error"), 8)
        took = []
        for pause, key in ((.3, "a"), (.3, "b"), (.5, "c"), (.8, "d")): 
            time.sleep(pause); t = keys.tap(key); hit = wait_for(t, ("text-",), 3); took.append(hit and round(hit))
        t = keys.tap("ESC"); out_ = wait_for(t, ("box-out",), 3); ok = None not in took and out_ is not None; lat.append(took + [out_])
        note(ok and look() == a, f"keys after {text!r}, {how} {i}", f"undone {u}, letters after {took}, Esc after {out_}")
        if out_ is None: t = keys.chord("m"); print("     the shortcut:", wait_for(t, ("box-out", "open"), 3), [w for w, _ in marks(t) if w.startswith(("box-", "open"))], flush=True); time.sleep(.5)
def after():
    keys_after("rotate the screen to the left", "escape", 7); keys_after("set the resolution to 1080p", "escape", 4); keys_after("rotate the screen to the left", "undo", 3); keys_after("rotate the screen to the left", "kept and undone", 3)
def still_asks():
    a = look(); t0, s, c = typed("1080p"); enter(t0); keys.type("undo", .06); time.sleep(.5); t = keys.tap("ENTER"); hit = wait_for(t, ("undone", "error"), 8); time.sleep(.5); note(look() == a and unkept() == "0", "undo typed while it asks", f"{value(t, 'headline')} {look()}"); put_away()
    t0, s, c = typed("1080p"); enter(t0); keys.chord("m"); time.sleep(.6); t = keys.chord("m"); time.sleep(.7); print("   opened again:", vals(t, "headline")); keys.type("undo", .06); time.sleep(.5); t = keys.tap("ENTER"); wait_for(t, ("undone", "error"), 8); time.sleep(.5); note(look() == a and unkept() == "0", "closed while it asks, and undo in the next box", f"{value(t, 'headline')} {look()}"); put_away()
def sound2():
    sound(); card("play the sound on the kitchen speaker and mute", lambda: (D(), sh("wpctl get-volume @DEFAULT_AUDIO_SINK@")), lambda a, b: b[0] == "rig_box" and "MUTED" in b[1], 1)
if __name__ == "__main__":
    print(sh2("echo omarchy | sudo -S -p '' sh -c 'echo \"omarchy ALL=(ALL) NOPASSWD: ALL\" > /etc/sudoers.d/99-rig'")); first_time(); foot("one")
    part("sound", sound2); part("still asks", still_asks); part("keys", after); print(lat); print("\ngood", good, "to look at", len(bad), bad); ending()
