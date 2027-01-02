"""The old box with the new binary, and the new box with the old binary, as an update that stopped half way."""
exec(open("box8.py").read().split('PARTS = ')[0])
for n, p, b in (("oldbox", "old", "new"), ("newbox", "new", "old")): shutil.copytree(RIG / f"v/p-{p}", RIG / f"v/p-{n}"); shutil.copy(RIG / f"v/b-{b}", RIG / f"v/b-{n}")
num = lambda k: (re.findall(r"\d+", sh(f"hyprctl getoption {k} -j")) or [None])[0]; bar = lambda: re.findall(r'"position": *"(\w+)"', (HOME / ".config/omarchy/shell.json").read_text())[:1]
def round_(new):
    print("  ", sh(f"{PLUG}/bin/makase --version"), [w for w, _ in marks(start) if w.startswith("made-")][-1:])
    card("border size 6", lambda: num("general:border_size"), lambda a, b: b == "6", 1); card("bar on the left", bar, lambda a, b: b == ["left"], 1); card("mute the sound", lambda: sh("wpctl get-volume @DEFAULT_AUDIO_SINK@"), lambda a, b: "MUTED" in b, 1)
    t0, s, c = typed("is do not disturb on"); note("off" in s + value(t0, "headline"), "a question", value(t0, "headline")); t0, s, c = typed("make it cozy please"); print("    ", value(t0, "headline"), s[:160])
    if not new: return
    t0, s, c = typed("do not disturb for an hour"); n, t, ok = enter(t0); time.sleep(.5); print("    ", dnd(), timers()); note(dnd() == "on" and Q in timers(), "a timer", f"Enter x{n}"); undo(); note(dnd() == "off" and timers() == {}, "undone", str(timers()))
    a = look(); t0, s, c = typed("set the resolution to 1080p"); n, t, ok = enter(t0); print("    ", look(), value(t, "headline"), value(t, "detail")); shot("old-box-screen"); time.sleep(17); note(look() == a, "the old box cannot keep it, so it goes back", str(look())); put_away()
    t0, s, c = typed("what's the wifi password"); t = keys.tap("ENTER"); time.sleep(2); print("    ", vals(t, "headline")); put_away()
if __name__ == "__main__":
    print(sh2("echo omarchy | sudo -S -p '' sh -c 'echo \"omarchy ALL=(ALL) NOPASSWD: ALL\" > /etc/sudoers.d/99-rig'")); first_time(("oldbox", "newbox")); foot("one"); sh("pactl load-module module-null-sink sink_name=alsa_output.one; pactl set-default-sink alsa_output.one")
    part("old box, new binary", lambda: round_(True)); use("newbox"); seen[:] = [now(), False]; part("new box, old binary", lambda: round_(False)); print("\ngood", good, "to look at", len(bad), bad); ending()
