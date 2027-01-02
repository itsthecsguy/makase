"""The update as a person does it: the released plugin from a repository, changes, the update, more changes, and undo back over it."""
exec(open("box8.py").read().split('PARTS = ')[0])
repo = RIG / "repo"; g = f"git -C {repo} -c user.name=rig -c user.email=rig@localhost -c commit.gpgsign=false"; run = lambda c: print("$", c, "\n  " + (sh2(c) or "said nothing").replace("\n", "\n  ")[-900:], flush=True)
def commit(which):
    sh(f"mkdir -p {repo}; git init -q -b main {repo}; cd {repo} && git rm -rq --ignore-unmatch . ; cp -r {RIG}/v/d-{which}/. {repo}/")
    q = next(repo.glob("ui-*/Makase.qml")); t = variants.instrument(edit(q.read_text())).replace("-NAME\")", f"-{which}\")"); q.write_text(one(t, *CARD) if "planCard" in t else t); print(which, "is in", q.parent.name, sh(f"{g} add -A; {g} commit -qm {which}; {g} log --oneline | head -1"))
version = lambda: (sh(f"{PLUG}/bin/makase --version"), sh(f"git -C {PLUG} log --oneline | head -1"), [w for w, _ in marks(start) if w.startswith("made-")][-1:])
num = lambda k: (re.findall(r"\d+", sh(f"hyprctl getoption {k} -j")) or [None])[0]; conf = lambda: sh("cat ~/.config/hypr/*.lua | sha256sum")[:10]
bar = lambda: re.findall(r'"position": *"(\w+)"', (HOME / ".config/omarchy/shell.json").read_text())[:1] if (HOME / ".config/omarchy/shell.json").exists() else None
volume = lambda: sh("wpctl get-volume @DEFAULT_AUDIO_SINK@"); everything = lambda: dict(border=num("general:border_size"), gaps=num("general:gaps_out"), round=num("decoration:rounding"), bar=bar(), dnd=dnd(), look=look(), timers=sorted(timers()), cursor=sh("gsettings get org.gnome.desktop.interface cursor-size"), conf=conf(), files=files())
def differs(a, b): return {k: (a[k], b[k]) for k in a if a[k] != b[k]}
def change(text, keep=False):
    a = everything(); t0, s, c = typed(text); n, t, ok = enter(t0)
    if keep: k = keys.tap("ENTER"); time.sleep(1.2); print("     keep:", value(k, "headline"))
    time.sleep(.5); b = everything(); note(ok and a != b, text, f"Enter x{n} {differs(a, b)}"); put_away(); return a
commit("old"); run(f"omarchy plugin add file://{repo} --enable --yes"); time.sleep(20); calm(); foot("one"); sh("omarchy-shell notifications dismissAll"); print(version())
stack = [("0.6.1 " + t, change(t)) for t in ("border 6", "gaps 22", "bar on the left", "do not disturb", "rounding 9")]
held = sorted(p.name for p in STATE.iterdir()); print("Makase's files before", held); sh("cp ~/.local/state/makase/journal.jsonl out/journal-before.jsonl")
commit("new"); run(f"omarchy plugin update {ID} --yes"); time.sleep(1); t0 = keys.chord("m"); time.sleep(1.2); print("first box right after the update", [w for w, _ in marks(t0) if w.startswith(("box-", "made"))]); keys.tap("ESC"); time.sleep(12); calm(); print("without a restart:", version()); note("0.8.0" in version()[0] and version()[2] == ["made-new"], "the new one is there without a restart of the shell")
run(f"omarchy plugin list | grep -i makase")
sh("omarchy-shell notifications setDnd off")
stack += [("0.8.0 " + t, change(t, k)) for t, k in (("do not disturb for an hour", False), ("set the resolution to 1080p", True), ("make the cursor bigger", False), ("shut down in 20 minutes", False), ("border 9", False), ("set the gaps to 9 and wake me up at 7", False))]
names = [n for n, _ in stack]
def unwind(items):
    for n, was in reversed(items):
        u = undo(False); time.sleep(.6); b = everything(); d = differs(was, b); note(not d or n == "0.6.1 do not disturb" and set(d) <= {"dnd"}, "undo of " + n, f"{u} {d}")
unwind(stack); print("once more:", undo(False))
print("### the old one again, over what the new one wrote"); x = everything(); change("do not disturb for an hour"); change("border 7"); old = str(RIG / "v/d-old/bin/x86_64/makase"); sh(f"chmod +x {old}")
print("  0.6.1 undo:", sh2(f"{old} undo")[-300:], num("general:border_size")); print("  0.6.1 undo of a new kind:", sh2(f"{old} undo")[-400:], dnd(), timers()); print("  0.8.0 after that:", undo(False), dnd(), timers()); print("  ", differs(x, everything()))
sh("omarchy-shell notifications setDnd off; systemctl --user stop makase-quiet.timer"); restart(); calm(); seen[:] = [now(), False]; print("after a restart of the shell:", version()); change("border 5"); undo(False); run(f"{PLUG}/bin/makase doctor"); print("good", good, "to look at", len(bad), bad); ending()
