"""One card at a time through the box, and back with undo. What the desktop looks like is read before, between and after."""
exec(open("common.py").read())
PROBES = {"volume": "LC_ALL=C pactl get-sink-volume @DEFAULT_SINK@ | grep -o '[0-9]*%' | head -1", "muted": "LC_ALL=C pactl get-sink-mute @DEFAULT_SINK@", "sink": "pactl get-default-sink", "mic": "LC_ALL=C pactl get-source-mute @DEFAULT_SOURCE@",
  "theme": "cat ~/.local/state/omarchy/current/theme.name ~/.config/omarchy/current/theme.name 2>/dev/null", "wallpaper": "readlink ~/.local/state/omarchy/current/background ~/.config/omarchy/current/background 2>/dev/null", "text": "omarchy display text size", "font": "omarchy font current",
  "bar": "omarchy bar position", "shelljson": "sha256sum ~/.config/omarchy/shell.json | cut -c1-8", "dock": "cat ~/.config/omarchy/shell.json | jq -c .dock 2>/dev/null", "toggles": "ls ~/.local/state/omarchy/toggles ~/.local/state/omarchy/toggles/hypr 2>/dev/null | tr '\\n' ' '",
  "gaps": "hyprctl getoption general:gaps_in -j | jq -c 'del(.option,.set)'", "border": "hyprctl getoption general:border_size -j | jq -c 'del(.option,.set)'", "round": "hyprctl getoption decoration:rounding -j | jq -c 'del(.option,.set)'", "anim": "hyprctl getoption animations:enabled -j | jq -c 'del(.option,.set)'",
  "night": "omarchy toggle nightlight --status", "power": "powerprofilesctl get 2>&1 | tail -1", "layout": "omarchy-hyprland-workspace-layout-current 2>/dev/null", "player": "busctl --user --json=short get-property org.mpris.MediaPlayer2.alpha /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2.Player PlaybackStatus 2>/dev/null",
  "song": "busctl --user --json=short get-property org.mpris.MediaPlayer2.alpha /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2.Player Metadata 2>/dev/null | grep -o 'Song [0-9]*'", "wifi": "LC_ALL=C nmcli radio wifi", "vpn": "LC_ALL=C nmcli -t -f NAME connection show --active | grep -x work", "dpms": "hyprctl monitors -j | jq -c '[.[].dpmsStatus]'",
  "conf": "cat ~/.config/hypr/*.lua ~/.config/hypr/*.conf 2>/dev/null | sha256sum | cut -c1-8", "touchpad": "hyprctl getoption device:rig-touchpad:enabled 2>/dev/null | head -2 | tr '\\n' ' '", "reminders": "omarchy reminder show --json 2>/dev/null | jq -c .count", "shots": "ls ~/Pictures/Screenshots 2>/dev/null | wc -l", "locked": "omarchy-shell lock isLocked"}
def probe():
    line = "; ".join(f"(printf '%s\\t' {k}; ({c}) 2>/dev/null </dev/null | tr '\\n' ' '; echo)" for k, c in PROBES.items())
    return dict(l.split("\t", 1) for l in sh(line).splitlines() if "\t" in l)
def layers(): return sorted({l["namespace"] for m in (json.loads(sh("hyprctl layers -j") or "{}")).values() for v in m["levels"].values() for l in v if l.get("mapped", True)})
def state():
    return dict(windows={c["address"]: dict(name=c["class"], float=c["floating"], pin=c["pinned"], full=c["fullscreen"], at=c["at"], size=c["size"], ws=c["workspace"]["name"], glass=sh(f"hyprctl getprop address:{c['address']} opacity")) for c in wins() if c["mapped"]},
                screens={x["name"]: (x["activeWorkspace"]["id"], x["focused"]) for x in hj("monitors")}, active=act().get("address"), probes=probe(), layers=layers())
def differ(a, b):
    o = []
    for k in sorted(set(a["windows"]) | set(b["windows"])):
        x, y = a["windows"].get(k), b["windows"].get(k)
        if x is None or y is None: o.append(f"{(x or y)['name']} {'came' if x is None else 'went'}"); continue
        for p in x:
            if not (all(abs(i - j) <= 2 for i, j in zip(x[p], y[p])) if p in ("at", "size") else x[p] == y[p]): o.append(f"{x['name']}.{p} {x[p]}>{y[p]}")
    if a["screens"] != b["screens"]: o.append(f"screens {a['screens']}>{b['screens']}")
    n = lambda s: s["windows"].get(s["active"], {}).get("name")
    if a["active"] != b["active"]: o.append(f"keyboard {n(a)}>{n(b)}")
    if a["layers"] != b["layers"]: o.append(f"layers +{[x for x in b['layers'] if x not in a['layers']]} -{[x for x in a['layers'] if x not in b['layers']]}")
    return o + [f"{k} {v[:90]!r}>{b['probes'].get(k, '')[:90]!r}" for k, v in a["probes"].items() if v != b["probes"].get(k)]
good = 0; bad = []; tried = {}
def ask(text, gap=.05):
    t0 = keys.chord("m"); time.sleep(.45); last = keys.type(text, gap); p, said = plan_of(t0, last, 15); time.sleep(.35)
    m = marks(t0); card = [w[5:] for w, _ in m if w.startswith("card-")]; rows = [w[5:] for w, _ in m if w.startswith("rows-")]
    return p and round(p), said, (card[-1].split(",") if card and said and not said.startswith('["",') else None), (rows[-1] if rows else None)
def enter(risky, limit=8):
    """Enter as often as the plan asks for. (how often, when the last one was, whether the first did nothing)"""
    t = keys.tap("ENTER")
    if risky:
        time.sleep(.6); early = [w for w, _ in marks(t) if w in ("phase-busy", "applied", "box-out")]
        t = keys.tap("ENTER"); wait_for(t, ("applied", "undone", "error", "box-out"), limit); return 2, t, not early
    wait_for(t, ("applied", "undone", "error", "box-out", "phase-busy"), limit); wait_for(t, ("applied", "undone", "error", "box-out"), limit); return 1, t, True
def undo(settle):
    t0 = keys.chord("m"); time.sleep(.45); keys.type("undo", .05); time.sleep(.3); t = keys.tap("ENTER"); wait_for(t, ("undone", "error", "phase-note", "phase-proposal"), 12); time.sleep(.15); note = [w for w, _ in marks(t) if w.startswith("shows-")]; x = told(t); time.sleep(settle); put_away(); time.sleep(.25); return x
def leave():
    """Takes away what a card put up: a menu, a panel, a picture tool."""
    for _ in range(2): keys.tap("ESC"); time.sleep(.25)
    sh("omarchy menu close; pkill -x omasnap; pkill -x slurp; pkill -x hyprpicker; pkill -f omarchy-screensaver"); time.sleep(.4)
def card(id, text, want="undo", settle=.8, clean=False, limit=8):
    """want: undo (changes and comes back), goes (changes, is left that way), opens (something comes up, and undo says it has no way back), says (an answer, no plan), plan (look at the plan, do not run it)."""
    global good
    try:
        put_away(); a = state(); p, said, got, rows = ask(text); d = left = u = x = None; n = 0; still = True; once = risky = None; gone = None
        if got:
            once, risky = got[1] == "true", got[2] == "true"
            if want == "plan": t = keys.tap("ENTER"); time.sleep(.5); still = not [w for w, _ in marks(t) if w in ("phase-busy", "applied", "box-out")]; put_away()
            else:
                n, t, still = enter(risky, limit); time.sleep(settle); gone = not box_up(); put_away(); time.sleep(.2); b = state(); d = differ(a, b); x = told(t)
                if clean: leave()
                if want in ("undo", "opens"): u = undo(settle); left = differ(a, state())
        else: put_away()
        ran = bool(x) and x[0].startswith("applied")
        ok = {"undo": ran and bool(d) and left == [] and bool(u) and u[0].startswith("undone"), "goes": ran and bool(d), "opens": (ran or gone) and bool(d), "says": not got and bool(said), "plan": bool(got)}[want] and still and (not got or not id or got[0] == id)
        good += bool(ok); ok or bad.append(f"{id}: {text}"); tried[id] = ok
        print(f"{'good' if ok else 'LOOK'} {id} {text!r} [{want}] plan {p} ms, card {got}, {n} Enter{'' if still else ' FIRST ENTER RAN IT'}, {x}, box gone {gone}\n     did {d}\n     undo {u} left {left}\n     {(said or 'nothing')[:420]}\n     rows {(rows or '')[:200]}", flush=True)
    except Exception: traceback.print_exc(file=sys.stdout); bad.append(f"{id}: {text}"); put_away()
def part(name, f):
    print(f"\n### {name}, {round(time.time() - begin)} s", flush=True); put_away(); close_all(); foot("one")
    try: f()
    except Exception: traceback.print_exc(file=sys.stdout); bad.append("part " + name)
def pair(a, x, b, y, **k): card(a, x, **k); card(a, x, "goes", **k); card(b, y, **k); card(b, y, "goes", **k)
def finish():
    close_all(); ids = [json.loads(l) for l in sh("v/b-new cards").splitlines() if l.startswith("{")]; print("cards in the program", len(ids), "never tried here", [c["id"] for c in ids if c["id"] not in tried]); print("good", good, "to look at", len(bad), *bad, sep="\n  "); ending()
