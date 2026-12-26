"""Applies the same changes with several builds in turns on a real Omarchy desktop and compares time, reloads and outcome."""
import random, sys
from lib import *
P = H + "/hunt/"; os.environ["MAKASE_MODEL"] = P + "model.gguf"; SLOW = os.path.exists(P + "slow")
B = {n: P + f for n, f in (("0.5.1", "makase"), ("fix", "fix"), ("one", "one"), ("new", "new")) if os.path.exists(P + f)}
ev = Events(); med = statistics.median; HD = H + "/.config/hypr/"; L = HD + "looknfeel.lua"; K = HD + "bindings.lua"
print("== cores", os.cpu_count(), "slow" if SLOW else "", sh("hyprctl version | head -1; findmnt -no FSTYPE -T ~; pacman -Q omarchy hyprland; which luac luajit").stdout.replace("\n", " | "))
def put(p, t): open(p + ".n", "w").write(t); os.rename(p + ".n", p)
def rd(p): return open(p).read()
main, look, keys, auto = rd(HD + "hyprland.lua"), rd(L), rd(K), rd(HD + "autostart.lua")
def settle(): time.sleep(.5); hypr("/reload"); time.sleep(.5)
E = lambda to, key="general.border_size": [{"type": "set", "key": key, "to": str(to)}]
def prop(m, acts, env=None):
    r = sh([m, "propose", json.dumps(acts)], env=env)
    try: return json.loads(r.stdout.strip().splitlines()[-1])
    except Exception: return {"event": "none", "said": r.stdout + r.stderr}
def opt(o="general:border_size"): return hypr("j/getoption " + o)
def done(r):
    try: return json.loads(r.stdout.strip().splitlines()[-1])
    except Exception: return {"event": "?" + r.stdout[-200:] + r.stderr[-200:]}
def turn(name, acts=lambda i: E(3 + i % 5), rounds=6, builds=None, before=None, check=None, env=None, undo=False, pause=.7):
    """One change per build and round. check(i) gives what counts as the outcome beside the reply."""
    rows = {}; n = 0
    for r in range(rounds):
        for w in (builds or B):
            n += 1; m = B[w]
            if before: before(n)
            act = acts(n); q = prop(m, act); f = forks(); z = time.perf_counter(); e = env(n) if env else None
            j = done(sh([m, "apply", q.get("id", "x")], env=e)); ms = (time.perf_counter() - z) * 1000; k = forks() - f; time.sleep(pause)
            note = re.sub(r"\d+", "#", str(j.get("note") or j.get("message") or ""))[:170] if "id" in q else str(q)[:200]
            row = rows.setdefault(w, []); row.append((ms, len(ev.since(z)), k, (j.get("event"), note, check(n, act) if check else str(act[0].get("to")) in opt())))
            if undo:
                z = time.perf_counter(); u = done(sh([m, "undo"], env=e)); ms = (time.perf_counter() - z) * 1000; time.sleep(pause)
                rows.setdefault(w + " undo", []).append((ms, len(ev.since(z)), 0, (u.get("event"), "", True)))
    for w, v in rows.items():
        t = {}
        for x in v: t[x[3]] = t.get(x[3], 0) + 1
        print("%-46s %-10s median %7.1f  worst %7.1f ms  reloads %.1f  processes %4d  %s" % (name, w, med(x[0] for x in v), max(x[0] for x in v), statistics.mean(x[1] for x in v), med(x[2] for x in v), t), flush=True)
def section(f):
    try: f()
    except Exception as e: import traceback; traceback.print_exc(file=sys.stdout)
    put(HD + "hyprland.lua", main); put(L, look); put(K, keys); put(HD + "autostart.lua", auto); settle()

web = lambda i: [{"type": "bind", "keys": "SUPER + ALT + F%d" % (1 + i % 12), "label": "Probe", "target": {"kind": "webapp", "value": "https://github.com"}}]
MARK = H + "/.local/state/makase/config-has-errors"; JOUR = H + "/.local/state/makase/journal.jsonl"
OLD = "\nhl.config({ decoration = { not_a_thing = 1 } })\n"
def clear(n): os.path.exists(MARK) and os.unlink(MARK)
print("raw answers:", repr(hypr("/configerrors")), repr(hypr("[[BATCH]]reload ; configerrors")))

REF = "\nlocal f = io.open(os.getenv('HOME') .. '/.config/hypr/looknfeel.lua'); local t = f:read('a'); f:close(); if t:find('rounding = 13', 1, true) then hl.config({ decoration = { rounding = 'thirteen' } }) end\n"
INP = HD + "input.lua"; inp = rd(INP); ST = H + "/.local/state/makase"

print("configerrors at the start:", repr(hypr("/configerrors"))[:600]); put(HD + "hyprland.lua", main + OLD); settle()
r = hypr("[[BATCH]]reload ; configerrors"); print("one request, error in the config:", repr(r)[:300])
got = {}
for i in range(10):
    hypr("/reload"); time.sleep(.1); a = hypr("/configerrors"); got[repr(a)[:120]] = got.get(repr(a)[:120], 0) + 1
print("two requests 0.1 s apart, error in the config:", got); put(HD + "hyprland.lua", main); settle(); print("one request, no error added:", repr(hypr("[[BATCH]]reload ; configerrors"))[:300])
def numbers():
    turn("border", rounds=8, undo=True)
    turn("mouse speed, border and a gap", lambda i: E("0.%d" % (1 + i % 8), "input.sensitivity") + E(2 + i % 6) + E(4 + i % 6, "general.gaps_in"), rounds=4, check=lambda i, a: "0.%d" % (1 + i % 8) in opt("input:sensitivity") and str(a[2]["to"]) in opt("general:gaps_in"), undo=True)
    turn("a website on a key", web, rounds=4, check=lambda i, a: "Probe" in hypr("/binds"), undo=True)
section(numbers)
def refused():
    put(HD + "hyprland.lua", main + REF); settle(); was = {}
    def start(n): put(L, look + "-- mine %d\n" % n); time.sleep(.5); was[0] = rd(L)
    turn("a radius that is refused", lambda i: E(13, "decoration.rounding"), rounds=6, before=start, check=lambda n, a: "file as before" if rd(L) == was[0] else "line is in the file")
section(refused)
def older():
    put(HD + "hyprland.lua", main + OLD); settle(); turn("an older error, first time", rounds=5, before=clear); turn("an older error, known", rounds=5)
section(older)
def saved():
    rnd = random.Random(5)
    for old, n in ((False, 40), (True, 40)):
        put(HD + "hyprland.lua", main + (OLD if old else "")); settle(); lost = {w: [0, 0, 0] for w in B}
        for i in range(n):
            for w, m in B.items():
                clear(0); put(L, look); time.sleep(.12); to = 3 + i % 5; q = prop(m, E(to)); mark = "-- by hand %d %s" % (i, w); at = rnd.uniform(0, .2)
                def save(): time.sleep(at); put(L, rd(L) + mark + "\n")
                t = threading.Thread(target=save); t.start(); j = done(sh([m, "apply", q.get("id", "x")])); t.join(); time.sleep(.15); text = rd(L); lost[w][0] += mark not in text; lost[w][1] += j.get("event") == "applied" and "border_size = %d" % to not in text; lost[w][2] += j.get("event") != "applied"
        print("the same file is saved at a random moment", "with an older error" if old else "", "[save lost, change lost, not applied] of %d" % n, lost, flush=True)
section(saved)

CALLS = ["rename", "write", "unlink", "fsync", "connect", "sendto", "recvfrom", "read", "wait4", "waitid", "clone3", "clone", "vfork", "fchmod", "poll"]
def stopped(m, args, call, n):
    r = subprocess.run(["strace", "-f", "-b", "execve", "-qq", "-o", "/dev/null", "-e", "trace=" + call, "-e", "inject=%s:signal=KILL:when=%d" % (call, n), m, *args], stdin=subprocess.DEVNULL, capture_output=True, text=True)
    return r.returncode in (-9, 137)
QUICK = os.path.exists(P + "quick"); known = set(os.listdir(HD))
def at_every_step(name, acts, old="", ref=False, what="apply"):
    """Killed right after each system call in turn, until it gets to its end."""
    put(HD + "hyprland.lua", main + old + (REF if ref else "")); settle()
    for w, m in B.items():
        t = {}; n = 1; z = time.time(); bad = []; calls = list(CALLS[:2] + CALLS[4:5] if QUICK else CALLS); steps = 0
        while calls:
            clear(0); os.path.exists(JOUR) and os.unlink(JOUR); put(L, look); put(INP, inp); time.sleep(.09); q = prop(m, acts)
            if what == "undo": sh([m, "apply", q["id"]]); time.sleep(.05)
            if not stopped(m, ["apply", q["id"]] if what == "apply" else ["undo"], calls[0], n): calls.pop(0); n = 1; continue
            steps += 1
            time.sleep(.05); was = (look, inp); stayed = (rd(L), rd(INP)) != was; u = [done(sh([m, "undo"])) for _ in range(2)]; clean = (rd(L), rd(INP)) == was; k = [x.get("event") == "undone" for x in u]
            s = ("change stayed" if stayed else "files as before") + (", undo takes it back" if stayed and clean else ", UNDO DOES NOT KNOW" if stayed and not k[0] else ", FILES NOT AS BEFORE AFTER UNDO" if not clean else ", an entry for it that changes nothing" if k[0] else "") + (", TWO ENTRIES" if k[1] else "")
            t[s] = t.get(s, 0) + 1; (s.isupper() or any(c in s for c in ("UNDO", "TWO", "NOT AS"))) and bad.append("%s %d" % (calls[0], n)); left = [f for f in os.listdir(HD) if f not in known]; [os.unlink(HD + f) for f in left]; t["stray file"] = t.get("stray file", 0) + bool(left); n += 1
        print("killed at every step, %s:" % name, w, "%d steps" % steps, t, "at", bad[:12], "%.0f s" % (time.time() - z), flush=True)
def sweeps():
    print(sh("strace -V | head -1").stdout.strip()); two = E(6) + E("0.4", "input.sensitivity")
    at_every_step("border", E(6)); at_every_step("border, older error", E(6), OLD)
    if not QUICK:
        at_every_step("border and mouse speed", two); at_every_step("border and mouse speed, older error", two, OLD); at_every_step("refused, older error", E(13, "decoration.rounding"), OLD, True); at_every_step("undo of border and mouse speed, older error", two, OLD, what="undo")
    put(INP, inp)
section(sweeps)
print("files as at the start:", rd(L) == look, rd(K) == keys, rd(HD + "hyprland.lua") == main, rd(INP) == inp)
