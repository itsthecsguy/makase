import json, os, pathlib, random, shutil, socket, statistics, subprocess, sys, threading, time
base, new, out = sys.argv[1:4]; B = {"0.5.1": base, "new": new}; med = statistics.median
W = pathlib.Path(sys.argv[4] if len(sys.argv) > 4 else "/tmp/w").resolve(); shutil.rmtree(W, ignore_errors=True); H = W / "home"; C = H / ".config/hypr"; F = W / "bin"; R = W / "run"; S = R / "hypr/sig"
for d in (C, H / ".config/omarchy", F, S): d.mkdir(parents=True)
(H / ".config/omarchy/shell.json").write_text("{}"); L = C / "looknfeel.lua"
for n in ("hyprland", "looknfeel", "input", "bindings", "autostart"): (C / f"{n}.lua").write_text("-- mine\n")
subprocess.run(["cc", "-O2", "-o", F / "hyprctl", "hunt/hyprctl.c"], check=True)
(F / "omarchy").write_text(f"""#!/bin/sh
case "$*" in "commands --all --json") cat {os.getcwd()}/tests/fixtures/commands-4.6.0.json ;; "menu keybindings --print") printf 'SUPER + B  \\342\\206\\222 Browser\\tbrowser\\t0\\n' ;; version) echo 4.6.3 ;; esac
"""); (F / "omarchy").chmod(0o755)
E = {**{k: v for k, v in os.environ.items() if not k.startswith("XDG_")}, "HOME": str(H), "PATH": f"{F}:{os.environ['PATH']}", "XDG_RUNTIME_DIR": str(R), "HYPRLAND_INSTANCE_SIGNATURE": "sig", "HYPRLAND_REAL": "sig"}
srv = subprocess.Popen([sys.executable, "hunt/hyprland.py", C, S], stdout=subprocess.PIPE, text=True); srv.stdout.readline()
def hypr(q):
    k = socket.socket(socket.AF_UNIX); k.connect(str(S / ".socket.sock")); k.sendall(q.encode()); o = b""
    while d := k.recv(65536): o += d
    return o.decode()
def run(m, *a, env=E):
    z = time.perf_counter(); r = subprocess.run([m, *a], env=env, capture_output=True, text=True, stdin=subprocess.DEVNULL); ms = (time.perf_counter() - z) * 1000
    try: return ms, json.loads(r.stdout.strip().splitlines()[-1])
    except Exception: return ms, {"event": "none " + r.stdout + r.stderr}
def put(p, t): q = p.with_suffix(".n"); q.write_text(t); os.rename(q, p)
def turn(name, to=lambda i: 3 + i % 4, rounds=40, env=lambda: E, start="-- mine\n", only=B):
    rows = {}
    for i in range(rounds):
        for w in only:
            put(L, start); time.sleep(.08); q = run(B[w], "propose", json.dumps([{"type": "set", "key": "general.border_size", "to": str(to(i))}]))[1]; c = int(hypr("/count"))
            ms, j = run(B[w], "apply", q.get("id", "x"), env=env()); time.sleep(.08); n = int(hypr("/count")) - c; text = L.read_text(); there = f"border_size = {to(i)} " in text
            rows.setdefault(w, []).append((ms, n, (j["event"], "line in the file" if there else "file as before" if text == start else "?", (j.get("note") or j.get("message") or "")[:60])))
            if there:
                c = int(hypr("/count")); ms, j = run(B[w], "undo", env=env()); time.sleep(.08); rows.setdefault(w + " undo", []).append((ms, int(hypr("/count")) - c, (j["event"], "file as before" if L.read_text() == start else "?", "")))
    for w, v in rows.items():
        t = {}
        for x in v: t[x[2]] = t.get(x[2], 0) + 1
        print("%-34s %-10s median %7.1f worst %7.1f ms  reloads %.2f  %s" % (name, w, med(x[0] for x in v), max(x[0] for x in v), statistics.mean(x[1] for x in v), t), flush=True)

INP = C / "input.lua"; MAIN = C / "hyprland.lua"; ST = H / ".local/state/makase"; JOUR = ST / "journal.jsonl"; MARK = ST / "config-has-errors"
TWO = [{"type": "set", "key": "general.border_size", "to": "6"}, {"type": "set", "key": "input.sensitivity", "to": "0.4"}]; ONE = TWO[:1]; BAD = [{"type": "set", "key": "general.border_size", "to": "7"}]
CALLS = ["rename", "renameat", "renameat2", "write", "unlink", "unlinkat", "fsync", "connect", "sendto", "recvfrom", "read", "wait4", "waitid", "clone3", "clone", "vfork", "fchmod", "poll", "ppoll", "close", "openat"]
if os.uname().machine == "aarch64": CALLS = [c for c in CALLS if c not in ("rename", "unlink", "vfork", "poll")]
def stopped(m, args, call, n):
    r = subprocess.run(["strace", "-f", "-b", "execve", "-qq", "-o", "/dev/null", "-e", "trace=" + call, "-e", "inject=%s:signal=KILL:when=%d" % (call, n), m, *args], env=E, stdin=subprocess.DEVNULL, capture_output=True, text=True)
    return r.returncode in (-9, 137)
def start(): 
    for p in (JOUR, MARK): p.unlink(missing_ok=True)
    put(L, "-- mine\n"); put(INP, "-- mine\n"); time.sleep(.075)
start(); q = run(new, "propose", json.dumps(TWO))[1]
r = subprocess.run(["strace", "-f", "-b", "execve", "-o", out + "/calls.txt", "-e", "trace=" + ",".join(CALLS + ["execve"]), new, "apply", q["id"]], env=E, capture_output=True, text=True); print(r.returncode, r.stdout, r.stderr[-300:]); print(sum(1 for _ in open(out + "/calls.txt")), "calls, of them:", subprocess.run("grep -E 'rename|unlink|connect|fsync|journal' %s/calls.txt | cut -c1-170" % out, shell=True, capture_output=True, text=True).stdout, flush=True)
known = {f.name for f in C.iterdir()}
def at_every_step(name, acts, old="", what="apply"):
    """Killed right after each system call in turn, until it gets to its end."""
    put(MAIN, "-- mine\n" + old); time.sleep(.2)
    for w, m in B.items():
        t = {}; z = time.time(); bad = []; steps = 0
        for call in CALLS:
            n = 0; misses = 0
            while misses < 2:
                n += 1; start(); q = run(m, "propose", json.dumps(acts))[1]
                if what == "undo": run(m, "apply", q["id"]); time.sleep(.04)
                if not stopped(m, ["apply", q["id"]] if what == "apply" else ["undo"], call, n): misses += 1; continue
                misses = 0; steps += 1; time.sleep(.04); now = lambda: (L.read_text(), INP.read_text()); was = ("-- mine\n",) * 2; stayed = now() != was; u = [run(m, "undo")[1] for _ in range(2)]; clean = now() == was; k = [x.get("event") == "undone" for x in u]
                s = ("change stayed" if stayed else "files as before") + (", undo takes it back" if stayed and clean else ", UNDO DOES NOT KNOW" if stayed and not k[0] else ", FILES NOT AS BEFORE AFTER UNDO" if not clean else ", an entry for it that changes nothing" if k[0] else "") + (", TWO ENTRIES" if k[1] else "")
                t[s] = t.get(s, 0) + 1
                if any(c in s for c in ("UNDO", "TWO", "NOT AS")): bad.append("%s %d" % (call, n))
                left = [f for f in C.iterdir() if f.name not in known]; t["stray file"] = t.get("stray file", 0) + bool(left); [f.unlink() for f in left]
        print("killed at every step, %s:" % name, w, "%d steps" % steps, t, "at", bad[:14], "%.0f s" % (time.time() - z), flush=True)
OLD = "-- OLD\n"
at_every_step("border", ONE); at_every_step("border, older error", ONE, OLD); at_every_step("border and mouse speed", TWO); at_every_step("border and mouse speed, older error", TWO, OLD); at_every_step("refused, older error", BAD, OLD); at_every_step("undo of border and mouse speed, older error", TWO, OLD, "undo")
srv.kill()
