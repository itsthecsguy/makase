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

T = lambda w: [t for t in w["tags"] if t.rstrip("*") == "pop" or "minimized" in t]
def snap(): return {w["class"]: (w["floating"], w["pinned"], w["fullscreen"], w["fullscreenClient"], w["workspace"]["name"], [next((o["class"] for o in wins() if o["address"] == g), g) for g in w["grouped"]], w["at"], w["size"], T(w)) for w in wins()}
def near(a, b):
    """The same but for a few pixels."""
    if a.keys() != b.keys(): return False
    return all(a[k][:6] == b[k][:6] and a[k][8] == b[k][8] and all(abs(x - y) <= 6 for x, y in zip(a[k][6] + a[k][7], b[k][6] + b[k][7])) for k in a)
F, P, FULL, CLIENT, WS, G, AT, SIZE, TAGS = range(9)
def fresh(*names):
    close_all(); a = {n: foot(n) for n in names}; focus(a[names[0]]); time.sleep(.3); return a
def one_card(text, id, want, enters=1, back=near):
    try: put_away(); card(text, snap, want, enters, id, back=back, same=False)
    except Exception: traceback.print_exc(file=sys.stdout); bad.append("card " + text); time.sleep(1)
def groups():
    w = fresh("wa", "wb", "wc"); print("  ", snap())
    three = lambda a, b: all(len(b[k][G]) == 3 for k in b)
    one_card("group the windows here", "window.tabs", three)
    print("   after", snap()); typed("group the windows here"); enter(0 + now()); time.sleep(.6); print("   kept", snap())
    for text, id in (("next tab in the group", "window.tab_next"), ("previous tab in the group", "window.tab_prev"), ("go to tab 3 of this group", "window.tab_go")):
        put_away(); a = act().get("class"); t0, s, c = typed(text); enter(t0); time.sleep(.6); b = act().get("class"); note(a != b and c.startswith(id), text, f"{a} -> {b} {c}"); undo(False); put_away(); time.sleep(.8); note(act().get("class") == a, text + " undone", str(act().get("class")))
    answer("is this window in a group", lambda s: "tab" in s and "of 3" in s)
    one_card("take this window out of the group", "window.leave_group", lambda a, b: sorted(len(b[k][G]) for k in b) == [0, 2, 2], back=lambda a, b: all(a[k][G] == b[k][G] for k in b))
    do(f'hl.dsp.focus({{window="address:{w["wc"]}"}})'); time.sleep(.4)
    one_card("take this window out of the group", "window.leave_group", lambda a, b: sorted(len(b[k][G]) for k in b) == [0, 2, 2], back=lambda a, b: all(a[k][G] == b[k][G] for k in b))
    one_card("ungroup the windows", "window.ungroup", lambda a, b: all(not b[k][G] for k in b), back=lambda a, b: all(a[k][G] == b[k][G] for k in b))
    one_card("toggle window grouping", "window.group_flip", lambda a, b: all(not b[k][G] for k in b), back=lambda a, b: all(a[k][G] == b[k][G] for k in b))
    w = fresh("wa", "wb"); one_card("group these windows", "window.tabs", lambda a, b: all(len(b[k][G]) == 2 for k in b))
    one_card("turn this window into a group", "window.group_on", lambda a, b: b["wa"][G] == ["wa"])
    one_card("make this window a tab of the right one", "window.join_side", lambda a, b: len(b["wa"][G]) == 2)
    do(f'hl.dsp.group.toggle({{window="address:{w["wb"]}"}})'); focus(w["wa"]); time.sleep(.4)
    one_card("move this window into the group", "window.join", lambda a, b: len(b["wa"][G]) == 2)
def sizes():
    w = fresh("wa", "wb"); wide = lambda n: lambda a, b: abs(b["wa"][SIZE][0] - n) <= 6; W = snap()["wa"][SIZE][0]; print("   width", W)
    one_card("make this window 800 pixels wide", "window.width", wide(800))
    one_card("make this window 100 pixels wider", "window.wider_by", wide(W + 100)); one_card("make this window 100 pixels narrower", "window.narrower_by", wide(W - 100))
    one_card("make this window 150 pixels bigger", "window.bigger_by", lambda a, b: b["wa"][SIZE][0] > a["wa"][SIZE][0] + 50); one_card("make this window 150 pixels smaller", "window.smaller_by", lambda a, b: b["wa"][SIZE][0] < a["wa"][SIZE][0] - 50)
    one_card("make this window 30 percent of the screen", "window.share", lambda a, b: b["wa"][SIZE][0] < W - 100)
    one_card("resize this window to 700 by 500", "window.sized", lambda a, b: b["wa"][F] and b["wa"][SIZE] == [700, 500])
    d = HOME / ".local/state/omarchy/windows"; kept = lambda: sorted((f.name, f.read_text().strip()) for f in d.glob("*.width")) if d.exists() else []
    put_away(); card("save the width of this window", kept, lambda a, b: len(b) == 1, 1, "window.width_save", same=False)
    t0, s, c = typed("save this window width"); enter(t0); print("   ", kept()); put_away(); do(f'hl.dsp.window.resize({{x=-200,y=0,relative=true,window="address:{w["wa"]}"}})'); time.sleep(.5)
    one_card("restore the saved width", "window.width_back", wide(W)); answer("how wide is this window", lambda s: str(snap()["wa"][SIZE][0]) in s)
    w = fresh("wa", "wb"); t0, s, c = typed("turn the split the other way"); enter(t0); put_away(); time.sleep(.5); H = snap()["wa"][SIZE][1]; print("   height", H, snap()); tall = lambda n: lambda a, b: abs(b["wa"][SIZE][1] - n) <= 6
    one_card("make this window 250 pixels tall", "window.height", tall(250)); one_card("make this window 60 pixels taller", "window.taller_by", tall(H + 60)); one_card("make this window 60 pixels shorter", "window.shorter_by", tall(H - 60))
def forms():
    w = fresh("wa", "wb")
    one_card("pop this window out", "window.pop", lambda a, b: b["wa"][F] and b["wa"][P] and b["wa"][TAGS])
    sh("omarchy-hyprland-window-pop"); time.sleep(.8); print("   Omarchy popped", snap()); one_card("put the popped out window back", "window.unpop", lambda a, b: not b["wa"][F] and not b["wa"][P] and not b["wa"][TAGS])
    sh("omarchy-hyprland-window-pop"); time.sleep(.8); print("   and back", snap())
    one_card("toggle floating for this window", "window.float_flip", lambda a, b: b["wa"][F]); answer("is this window floating", lambda s: s.startswith("No"))
    one_card("tiled full screen", "window.tiled_full", lambda a, b: b["wa"][FULL] == 0 and b["wa"][CLIENT] == 2)
    t0, s, c = typed("tiled full screen"); enter(t0); one_card("leave tiled full screen", "window.tiled_unfull", lambda a, b: b["wa"][CLIENT] == 0); answer("is this window full screen", lambda s: s.startswith("No"))
    put_away(); a = act()["class"]; t0, s, c = typed("go one window back"); enter(t0); time.sleep(.5); note(act()["class"] != a and c.startswith("window.prev"), "window.prev", act()["class"]); undo(False); put_away(); time.sleep(.8); note(act()["class"] == a, "window.prev undone", act()["class"])
    lone = lambda: sh("omarchy-hyprland-toggle-enabled single-window-aspect-ratio; echo $?")
    put_away(); card("make single windows square", lone, lambda a, b: a != b, 1, "square.on", same=False); t0, s, c = typed("make single windows square"); enter(t0); put_away(); card("stop making single windows square", lone, lambda a, b: a != b, 1, "square.off", same=False); sh("omarchy-hyprland-window-single-square-aspect-toggle")
def dock():
    w = fresh("wa", "wb", "wc"); print("   dock", sh("omarchy config get dock.position 2>&1 | head -2"))
    for n in ("wb", "wc"): sh(f"omarchy-hyprland-window-minimize {w[n]}"); time.sleep(.6)
    print("   minimized", snap()); there = [k for k, v in snap().items() if v[WS].startswith("special")]
    if there:
        answer("which windows are minimized", lambda s: "wb" in s)
        one_card("bring back all minimized windows", "all.restore", lambda a, b: all(not v[WS].startswith("special") for v in b.values()), back=lambda a, b: {k for k, v in b.items() if v[WS].startswith("special")} == set(there))
    else: print("   this version minimizes nothing here")
first_time()
for name, f in (("groups", groups), ("sizes", sizes), ("forms", forms), ("dock", dock)): part(name, f)
print("\nGOOD", good, "LOOK", len(bad)); [print("  LOOK", b) for b in bad]
ending()
