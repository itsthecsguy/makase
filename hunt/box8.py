"""Every new card in the real box with a real keyboard, and its undo."""
exec(open("common.py").read())
import urllib.request
good = 0; bad = []; W8 = str(RIG / "v/b-new")
def sh2(c): p = subprocess.run(c, shell=True, capture_output=True, text=True, stdin=subprocess.DEVNULL); return (p.stdout + p.stderr).strip()
def note(ok, what, more=""):
    global good
    good += bool(ok); ok or bad.append(what); print("good" if ok else "LOOK", what, "|", more, flush=True)
def vals(t, name): return [json.loads(w.split("=", 1)[1]).replace("_", " ") for w, x in marks(t) if w.startswith(name + "=")]
def value(t, name): v = [x for x in vals(t, name) if x]; return v[-1] if v else ""
def phase(t): p = [w[6:] for w, _ in marks(t) if w.startswith("phase-")]; return p[-1] if p else None
def shot(n): sh(f"grim -s 0.7 out/{n}.png")
nshot = 0
def typed(text, gap=.06, same=False):
    """Types it, and waits for what the box says."""
    global nshot
    if not (same and box_up()): put_away(); t0 = keys.chord("m"); time.sleep(.7)
    else: t0 = now()
    last = keys.type(text, gap); ms, s = plan_of(t0, last, 25); time.sleep(.6)
    card = [w[5:] for w, _ in marks(t0) if w.startswith("card-")][-1:]
    got = [w for w, _ in marks(t0) if w.startswith("text-")][-1:]
    print(f"  {text!r} after {ms and round(ms)} ms {card} {s and s[:420]}", flush=True); nshot += 1; shot(f"{nshot:03d}-typed"); return t0, s or "", card[0] if card else ""
def enter(t0, most=2):
    """Presses Enter until something is done. (how often, what came, when)"""
    for n in range(1, most + 1):
        t = keys.tap("ENTER"); hit = wait_for(t, ("applied", "undone", "error"), 1.6 if n < most else 12)
        if hit is not None or phase(t0) == "busy" and (hit := wait_for(t, ("applied", "undone", "error"), 12)) is not None: break
    time.sleep(.5); print(f"     Enter x{n}: {told(t)} | {value(t, 'headline')!r} {value(t, 'detail')!r} {value(t, 'hint')!r}", flush=True); return n, t, any(w.startswith("applied") for w, _ in marks(t))
def undo(same=True):
    global nshot
    if not (same and box_up()): put_away(); keys.chord("m"); time.sleep(.7)
    keys.type("undo", .06); time.sleep(.6); t = keys.tap("ENTER"); wait_for(t, ("undone", "error"), 12); time.sleep(.6); nshot += 1; shot(f"{nshot:03d}-undone")
    print(f"     undo: {told(t)} {value(t, 'headline')!r} {value(t, 'detail')!r}", flush=True); return value(t, "headline")
def card(text, probe, want, enters, id=None, back=None, keep=False, same=True):
    """One card with its undo. `want` and `back` get what was before and what is now."""
    a = probe(); t0, s, c = typed(text); b = probe(); note(a == b, f"{text!r} changes nothing before Enter", "" if a == b else f"{a} {b}")
    if id: note(c.startswith(id + ","), f"{text!r} is {id}", c)
    n, t, ok = enter(t0); time.sleep(.5); b = probe()
    if keep:
        q = value(t, "headline"); note("Keep this?" in q, f"{text!r} asks", q); shot(f"{nshot:03d}-asks"); k = keys.tap("ENTER"); time.sleep(1.2); print("     keep:", value(k, "headline"), flush=True)
    note(ok and want(a, b), f"{text!r} works", f"{a} -> {b}"); note(n == enters, f"{text!r} takes {enters} Enter", str(n))
    if back is None: back = lambda a, b: a == b
    u = undo(same); time.sleep(.5); b = probe(); note(back(a, b), f"{text!r} undone", f"{u} | {b}"); return t
def answer(text, fits, on_enter=False, secret=False):
    """A question. What it says while typing, and after Enter when it waits for that."""
    global nshot
    t0, s, c = typed(text)
    if on_enter:
        early = " ".join(vals(t0, "headline")); w = value(t0, "headline"); leak = fits(early); note("Enter" in w or "enter" in w, f"{text!r} waits for Enter", w); note(not leak, f"{text!r} says nothing before")
        t = keys.tap("ENTER"); end = time.time() + 15
        while time.time() < end and not (phase(t) == "note" and value(t, "headline")): time.sleep(.1)
        time.sleep(.4); h = vals(t, "headline"); said = value(t, "headline"); print("     on Enter:", h, flush=True); nshot += 1; shot(f"{nshot:03d}-answer")
    else: said = value(t0, "headline")
    note(fits(said), f"{text!r}", said)
    if secret:
        k = keys.tap("a"); time.sleep(.5); now_ = [x for x in vals(k, "headline")]; note(vals(k, "secret")[-1:] == ["false"] and now_[:1] == [""], f"{text!r} goes with the next key", str(now_)); nshot += 1; shot(f"{nshot:03d}-gone")
    return said
def part(name, f):
    print(f"\n### {name}, {round(time.time() - begin)} s", flush=True)
    try: put_away(); f()
    except Exception: traceback.print_exc(file=sys.stdout); bad.append("part " + name); time.sleep(2)

mons = lambda: json.loads(sh("hyprctl monitors -j")); look = lambda: [(m["name"], m["width"], m["height"], round(m["refreshRate"]), m["x"], m["y"], m["scale"], m["transform"]) for m in mons()]
SET = HOME / ".local/state/omarchy/monitors/settings"; LUA = HOME / ".config/hypr/monitors.lua"; files = lambda: ((SET.read_text() if SET.exists() else "") or "", LUA.read_text() if LUA.exists() else "")
unkept = lambda: sh("systemctl --user list-timers --all --no-pager | grep -c makase-screen")
def screens():
    print("  ", look(), mons()[0]["availableModes"]); f = files()
    w = lambda i, v: lambda a, b: a != b and b[0][i] == v
    card("set the resolution to 1080p", look, w(1, 1920), 2, "screen.size", keep=True)
    note(files() == f and unkept() == "0", "no line is left", str(files() == f))
    card("rotate the screen to the left", look, w(7, 1), 2, "screen.turn", keep=True, same=False); note(files() == f, "no line is left")
    a = look(); t0, s, c = typed("1080p"); n, t, ok = enter(t0); k = keys.tap("ENTER"); time.sleep(1.2); print("  ", look(), value(k, "headline"))
    card("set the refresh rate to 50", look, w(3, 50), 2, "screen.rate", keep=True); note(look()[0][1:4] == (1920, 1080, 60), "the rate is back and the size stays", str(look()))
    undo(False); time.sleep(.5); note(look() == a and files() == f, "and the size is back", str(look()))
    t0, s, c = typed("turn my monitor upside down"); n, t, ok = enter(t0); note(look()[0][7] == 2, "upside down"); shot("upside-down"); e = keys.tap("ESC"); time.sleep(1.6); note(look() == a and unkept() == "0" and files() == f, "Escape goes back", f"{look()} {value(e, 'headline')}")
    t0, s, c = typed("switch to 800x600"); n, t, ok = enter(t0); note(look()[0][1:3] == (800, 600), "800x600", str(look())); shot("small"); sec = time.time()
    while look() != a and time.time() - sec < 25: time.sleep(.1)
    time.sleep(1); note(look() == a and files() == f and unkept() == "0", "nobody kept it", f"{time.time() - sec:.1f} s {value(t, 'headline')}"); shot("nobody"); put_away()
    t0, s, c = typed("set the refresh rate to 144"); note("can do" in s or "can do" in value(t0, "headline"), "a rate it does not have"); put_away()
LOOKS = HOME / ".config/hypr/looknfeel.lua"
def cursor():
    env = lambda: sh("hyprctl eval 'error(\"=\" .. tostring(os.getenv(\"XCURSOR_SIZE\")))' 2>&1")[-4:]
    probe = lambda: (sh("gsettings get org.gnome.desktop.interface cursor-size"), LOOKS.read_text()); size = lambda p: int(p[0].split()[-1]); print("  ", probe()[0], env())
    for text, want, id in (("make the cursor bigger", lambda a, b: size(b) > size(a), "cursor.bigger"), ("make the mouse pointer smaller", lambda a, b: size(b) < size(a), "cursor.smaller"), ("set the cursor size to 48", lambda a, b: size(b) == 48, "cursor.set")): card(text, lambda: probe(), want, 1, id)
def sinks():
    for n, d in (("rig_ears", "Rig Headphones"), ("rig_tv", "HDMI TV"), ("rig_box", "Kitchen Speaker"), ("rig_box2", "Bath Speaker")): print("  ", sh2(f"pactl load-module module-null-sink sink_name={n} sink_properties=\"device.description='{d}'\"")); time.sleep(.3)
    sh("pactl set-default-sink " + first_sink) if first_sink else None; time.sleep(.5)
first_sink = ""
D = lambda: sh("pactl get-default-sink")
def sound():
    global first_sink
    first_sink = D(); sinks(); first_sink or sh("pactl set-default-sink rig_box"); time.sleep(.5); print("  ", D(), sh("LC_ALL=C pactl list sinks | grep Description"))
    card("play music on the tv", D, lambda a, b: b == "rig_tv", 1, "sound.output"); card("switch to my headphones", D, lambda a, b: b == "rig_ears", 1, "sound.output")
    t0, s, c = typed("switch the sound to the speakers"); t = keys.tap("ENTER"); time.sleep(.8); nowq = value(t0, "headline"); note("Kitchen" in s + nowq and "Bath" in s + nowq, "two speakers are asked about", nowq); shot("which-speaker")
    a = D(); t0, s, c = typed("bath speaker", same=True); n, t, ok = enter(t0); time.sleep(.4); note(D() == "rig_box2", "the answer picks one", D()); u = undo(); note(D() == a, "undone", u)

def timers(): return {r["unit"]: round((r["next"] or 0) / 1e6 - time.time()) for r in json.loads(sh("systemctl --user list-timers --all --output=json") or "[]") if "makase" in r["unit"] or "reminder" in r["unit"]}
dnd = lambda: sh("omarchy-shell notifications isDnd"); clock = lambda h: time.strftime("%H:%M", time.localtime(time.time() + h * 3600))
Q, P = "makase-quiet.timer", "makase-shutdown.timer"
def timed():
    state = lambda: (dnd(), sorted(timers())); near = lambda u, s, by=70: abs(timers().get(u, 1e9) - s) < by; same = lambda a, b: a == b
    card("do not disturb for an hour", state, lambda a, b: b == ("on", [Q]) and near(Q, 3600), 1, "quiet.for")
    card("do not disturb until " + clock(2), state, lambda a, b: b == ("on", [Q]) and near(Q, 7200), 1, "quiet.for_until", same=False)
    card("shut down in 20 minutes", state, lambda a, b: b[1] == [P] and near(P, 1200), 2, "power.later")
    card("shut down at " + clock(3), state, lambda a, b: b[1] == [P] and near(P, 10800), 2, "power.later_at")
    at = clock(3)
    for words, id in (("don't shut down", "power.keep"), ("don't shut down in 20 minutes", "power.keep_in"), ("cancel the shutdown at " + at, "power.keep_at")):
        t0, s, c = typed("shut down in 20 minutes"); enter(t0); note(P in timers(), "a shutdown is set", str(timers()))
        card(words, state, lambda a, b: b[1] == [], 1, id, back=lambda a, b: b[1] == [], same=id != "power.keep"); u = undo(False); note(timers() == {}, "one more undo sets no shutdown", u)
    t0, s, c = typed("don't shut down"); note("No shutdown" in s, "none is set", s[:200])
    card("wake me up at 7", state, lambda a, b: len(b[1]) == 1 and "reminder" in b[1][0], 1, "wake.at"); print("  ", timers())
    for text, ans, want in (("do not disturb for a while", "two hours", lambda: dnd() == "on" and near(Q, 7200)), ("shut down later", "10 minutes", lambda: near(P, 600)), ("wake me up", "6:30", lambda: len(timers()) == 1)):
        t0, s, c = typed(text); t = keys.tap("ENTER"); time.sleep(.9); q = value(t0, "headline"); note(q.endswith("?"), f"{text!r} asks", q); shot("asks-" + text.replace(" ", "-")); t0, s, c = typed(ans, same=True); words = [w[5:] for w, _ in marks(t0) if w.startswith("text-")][-1:]; note(words == [json.dumps(ans).replace(" ", "_")], "the answer took the place of the words", str(words)); n, t, ok = enter(t0); time.sleep(.4); note(ok and want(), f"{text!r}, {ans!r}", f"{dnd()} {timers()} Enter x{n}"); undo(); note(dnd() == "off" and timers() == {}, "undone", f"{dnd()} {timers()}")
def plane():
    print("  ", sh2("sudo modprobe mac80211_hwsim radios=2; sudo modprobe hci_vhci; sudo systemctl start bluetooth")); globals()["V"] = subprocess.Popen(["sudo", "python3", "vhci.py"], stdout=open("out/vhci.txt", "w"), stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL); time.sleep(6)
    both = lambda: (sh("nmcli radio wifi"), subprocess.run(["omarchy", "bluetooth", "power", "is-on"], capture_output=True).returncode == 0)
    sh2("sudo nmcli radio wifi on; omarchy bluetooth power on"); time.sleep(2); print("  ", both(), sh("ls /sys/class/bluetooth /sys/class/net | tr '\\n' ' '"))
    print("  ", both()); card("airplane mode on", both, lambda a, b: b == ("disabled", False), 2, "plane.on"); a = both()
    t0, s, c = typed("turn on airplane mode"); enter(t0); print("  ", both()); card("turn off airplane mode", both, lambda x, b: b == a, 1, "plane.off"); undo(False); note(both() == a, "both undone", str(both()))
def trash():
    n = lambda: len(sh("gio trash --list").splitlines()); sh("gio trash --empty"); t0, s, c = typed("empty the trash"); note("The trash is empty" in s, "nothing in it", s[:200])
    d = RIG / "t"; d.mkdir(exist_ok=True)
    for x in ("a.txt", "b c.txt", "d.txt"): (d / x).write_text("x"); sh(f"gio trash '{d / x}'")
    print("  ", n()); t0, s, c = typed("set the gaps to 17"); enter(t0); g = sh("hyprctl getoption general:gaps_out -j | tr -d '\\n '"); t0, s, c = typed("empty the trash"); note("3 files and folders" in s + value(t0, "about"), "it says how many", s[:300]); k, t, ok = enter(t0); note(ok and n() == 0 and k == 2, "the trash is empty", f"{n()} Enter x{k}")
    u = undo(); note(sh("hyprctl getoption general:gaps_out -j | tr -d '\\n '") == g, "undo after it does not take back the change before", u); print("   once more:", undo(False), sh("hyprctl getoption general:gaps_out -j | tr -d '\\n '"))
SSID, PW, MSG = "Rig: Net", 'green "door" & 7', "the code word is marzipan"
def questions():
    root = lambda c: sh2("sudo " + c); q = lambda s: "'" + s + "'"; wl = [l.split(":")[0] for l in sh("nmcli -t -f DEVICE,TYPE device").splitlines() if l.endswith(":wifi")]; print("  ", wl)
    for name, dev, mode, ip in (("rig-ap", wl[1], "ap", "10.9.0.1"), ("rig-client", wl[0], "infrastructure", "10.9.0.2")): print("  ", root(f"nmcli connection add type wifi ifname {dev} con-name {name} autoconnect no ssid {q(SSID)} 802-11-wireless.mode {mode} wifi-sec.key-mgmt wpa-psk wifi-sec.psk {q(PW)} ipv4.method manual ipv4.addresses {ip}/24 ipv6.method disabled"))
    print("  ", root("nmcli connection up rig-ap")); time.sleep(3); root(f"nmcli device wifi rescan ifname {wl[0]}"); time.sleep(4); print("  ", root("nmcli connection up rig-client")); time.sleep(3)
    free, total = [int(re.search(rf"{k}:\s+(\d+)", Path("/proc/meminfo").read_text()).group(1)) / 2**20 for k in ("MemAvailable", "MemTotal")]; d = shutil.disk_usage("/"); mine = json.loads(sh("ip -4 -j route get 1.1.1.1"))[0]["prefsrc"]; print("  ", free, total, d, mine, sh("lspci | grep -i vga"), repr(sh("omarchy-weather-status")))
    num = lambda p, s: float((re.search(p, s) or [0, "-99"])[1])
    answer("what's the weather like", lambda s: "wttr.in" in s and bool(re.search(r"\d+ ?\u00b0", s)), on_enter=True)
    answer("how much disk space is left", lambda s: abs(num(r"([\d.]+) GB of", s) - d.free / 1e9) < 1.5); answer("how much memory is free", lambda s: abs(num(r"of ([\d.]+) GB", s) - total) < .6 and abs(num(r"([\d.]+) GB", s) - free) < .8)
    answer("what graphics card do i have", lambda s: "graphics chip is" in s); answer("what's my ip address", lambda s: mine in s); answer("what wifi am i on", lambda s: SSID in s)
    answer("what's the wifi password", lambda s: PW in s, on_enter=True, secret=True); tokyo = lambda: sh("TZ=Asia/Tokyo date +%H:%M"); b = tokyo(); answer("what time is it in tokyo", lambda s: b in s or tokyo() in s)
    sh2(f"notify-send -a Mail 'Ada' '{MSG}'"); time.sleep(7); answer("tell me the last notification", lambda s: MSG in s, on_enter=True, secret=True); answer("what is 15% of 80", lambda s: "12" in s); answer("(3 + 4) * 2", lambda s: "14" in s)
    # A secret, and then the box closes and opens again.
    t0, s, c = typed("what's the wifi password"); t = keys.tap("ENTER"); time.sleep(3); note(PW in value(t, "headline"), "the password is there"); keys.tap("ESC"); time.sleep(.6); t = keys.chord("m"); time.sleep(1); shot("after-secret"); note(PW not in " ".join(vals(t, "headline")), "it is gone in the next box"); put_away()
    held = [str(p) for p in STATE.rglob("*") if p.is_file() and any(x.encode() in p.read_bytes() for x in (PW, json.dumps(PW)[1:-1], MSG))]; note(not held, "no secret in Makase's files", str(held))
def follow():
    a = look(); t0, s, c = typed("rotate the screen"); t = keys.tap("ENTER"); time.sleep(.9); q = value(t0, "headline"); note("way" in q, "it asks which way", q); shot("which-way")
    t0, s, c = typed("left", same=True); words = [w[5:] for w, _ in marks(t0) if w.startswith("text-")][-1:]; note(words == ['"left"'], "left took the place of the words", str(words)); n, t, ok = enter(t0); note(look()[0][7] == 1, "turned left", f"{look()} Enter x{n}"); keys.tap("ESC"); time.sleep(1.6); note(look() == a, "Escape")
    t0, s, c = typed("change the refresh rate"); t = keys.tap("ENTER"); time.sleep(.9); print("  ", value(t0, "headline"))
    gaps = lambda: re.findall(r"\d+", sh("hyprctl getoption general:gaps_out -j"))[:1]; bor = lambda: re.findall(r"\d+", sh("hyprctl getoption general:border_size -j"))[:1]; all_ = lambda: (gaps(), bor(), dnd(), sorted(timers()), D(), sh("gsettings get org.gnome.desktop.interface cursor-size"))
    for text, want in (("play music on the tv and set the gaps to 12", lambda b: b[0] == ["12"] and b[4] == "rig_tv"), ("do not disturb for an hour, border size 6 and make the cursor bigger", lambda b: b[2] == "on" and b[1] == ["6"] and b[3] == [Q]), ("set the gaps to 9 and shut down in 30 minutes", lambda b: b[0] == ["9"] and b[3] == [P])):
        x = all_(); t0, s, c = typed(text); n, t, ok = enter(t0); time.sleep(.6); b = all_(); note(ok and want(b), text, f"{b} Enter x{n}"); u = undo(); time.sleep(.5); note(all_() == x, "undone", f"{u} {all_()}")
    t0, s, c = typed("do not disturb for a while and set the gaps to 8"); print("  ", value(t0, "doubt")); note("for a while" in value(t0, "doubt") + s, "the part is named")
    t0, s, c = typed("rotate the screen left and mute"); put_away()
    t0, s, c = typed("set the gaps to 21"); enter(t0); t0, s, c = typed("that's not what i wanted", same=True); t = keys.tap("ENTER"); time.sleep(.8); note("undo" in s + value(t0, "headline"), "it says how to go back", value(t0, "headline")); shot("not-wanted"); undo(False)
    for text in ("my computer is slow", "there is no sound"):
        t0, s, c = typed(text); t = keys.tap("ENTER"); time.sleep(.9); rows = [w for w, _ in marks(t0) if w.startswith("rows-")][-1:]; note(rows and rows[0] != "rows-[]", text, f"{rows} {value(t0, 'headline')}"); shot(text.replace(" ", "-"))
def lost():
    t0, s, c = typed("do not disturb for an hour"); enter(t0); put_away(); sh("systemctl --user stop makase-quiet.timer"); time.sleep(12); restart(); calm(); seen[:] = [now(), False]
    t0, s, c = typed("what is 2 + 2"); time.sleep(.5); al = value(t0, "also"); note("still on" in al, "it says that do not disturb is still on", al); shot("also"); undo(False); note(dnd() == "off", "undone", dnd()); sh("omarchy-shell notifications setDnd off")
    t0, s, c = typed("do not disturb for an hour"); enter(t0); put_away(); sh("systemctl --user stop makase-quiet.timer"); time.sleep(12); keys.chord("m"); time.sleep(1.5); keys.tap("ESC"); time.sleep(1); t0, s, c = typed("what is 2 + 3"); time.sleep(.5); al = value(t0, "also"); note("still on" in al, "the same after a box that was closed without a word", al); sh("omarchy-shell notifications setDnd off"); put_away()
PARTS = dict(screens=screens, cursor=cursor, sound=sound, timed=timed, plane=plane, trash=trash, questions=questions, follow=follow, lost=lost)
if __name__ == "__main__":
    print(sh2("echo omarchy | sudo -S -p '' sh -c 'echo \"omarchy ALL=(ALL) NOPASSWD: ALL\" > /etc/sudoers.d/99-rig'")); first_time(); foot("one"); errs = sh("hyprctl configerrors")
    for n in sys.argv[1:]: part(n, PARTS[n])
    print("\ngood", good, "to look at", len(bad), bad); ending()
