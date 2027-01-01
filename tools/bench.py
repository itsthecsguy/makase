#!/usr/bin/env python3
"""Times a makase binary on this machine and reads its peak memory.

    tools/bench.py <binary> [<model.gguf>] [--runs N] [--json out.json]

Builds a throwaway home with stand-ins for `omarchy` and `hyprctl`, the way
tools/update-rehearsal.sh does, so it runs on any Linux machine. The model is
the one named, or the one tools/model-check.py keeps in dist/model.

It measures two things. A cold request is one `makase ask` process per
request, with the model file already in the page cache, which is what the
text box did through 0.3.2. A live request goes down the pipe of one
`makase session` process, which is what the text box does when the binary
has that subcommand. Memory is the kernel's own peak for the process, from
`/usr/bin/time -v`. Where that program is not installed the peak comes from
what the binary prints under MAKASE_TIMING, which is the same count read from
/proc, and a binary too old to print it gets 0.
"""
import json
import os
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

root = Path(__file__).resolve().parent.parent

# All but the theme are for the model. A card answers "move the bar to the bottom".
REQUESTS = [
    "have the bar sit along the bottom edge",
    "tokyo night",
    "use the night light from now on",
    "remind me in 10 min to call mom",
    "make the window borders 4 pixels wide",
    "super shift y opens youtube",
]
# What a stock Omarchy 4.5 lists.
THEMES = [
    "Catppuccin", "Catppuccin Latte", "Ethereal", "Everforest", "Flexoki Light", "Gruvbox", "Hackerman", "Kanagawa",
    "Matte Black", "Nord", "Osaka Jade", "Ristretto", "Rose Pine", "Tokyo Night", "White", "Miasma", "Retro 82", "Lumon", "Vantablack",
]
FONTS = [
    "Adwaita Mono", "CaskaydiaMono Nerd Font", "FiraCode Nerd Font", "Hack Nerd Font", "JetBrainsMono Nerd Font",
    "Liberation Mono", "MesloLGS Nerd Font", "Noto Sans Mono", "Victor Mono", "Iosevka Nerd Font",
]


def desktop(work):
    """A home directory and a PATH with stand-in desktop commands."""
    home = work / "home"
    fake = work / "fakebin"
    for folder in [home / ".config/hypr", home / ".config/omarchy", home / ".local/share/makase", fake]:
        folder.mkdir(parents=True)
    for name in ["bindings.lua", "input.lua", "looknfeel.lua", "autostart.lua"]:
        (home / ".config/hypr" / name).write_text("")
    (home / ".config/omarchy/shell.json").write_text("{}")
    (work / "keys").write_text("SUPER + B  → Browser\tbrowser\t0\n")
    commands = root / "tests/fixtures/commands-4.5.0.json"
    themes = "\\n".join(THEMES)
    fonts = "\\n".join(FONTS)
    (fake / "omarchy").write_text(
        f"""#!/usr/bin/env bash
case "$*" in
  "commands --all --json") cat "{commands}" ;;
  "theme list") printf '{themes}\\n' ;;
  "font list") printf '{fonts}\\n' ;;
  "menu keybindings --print") cat "{work}/keys" ;;
  "version") echo 4.5.0 ;;
  "bar position") echo top ;;
esac
"""
    )
    for name in ["hyprctl", "omarchy-shell", "notify-send"]:
        (fake / name).write_text("#!/usr/bin/env bash\nexit 0\n")
    for file in fake.iterdir():
        file.chmod(0o755)
    env = {k: v for k, v in os.environ.items() if not k.startswith("XDG_")}
    env.update(HOME=str(home), PATH=f"{fake}:{os.environ['PATH']}", MAKASE_TIMING="1")
    return env


TIME = ["/usr/bin/time", "-v"] if os.access("/usr/bin/time", os.X_OK) else []


def peak_of(stderr):
    """Peak RSS in MB from what a process and /usr/bin/time wrote to standard error."""
    by_time = re.search(r"Maximum resident set size \(kbytes\): (\d+)", stderr)
    if by_time:
        return int(by_time.group(1)) / 1024
    own = re.findall(r"^peak memory ([0-9.]+) MB", stderr, re.M)
    return float(own[-1]) if own else 0.0


def timed(command, env, stdin):
    """Runs one process, under /usr/bin/time where there is one. Returns wall ms, peak RSS in MB, stdout and stderr."""
    started = time.perf_counter()
    run = subprocess.run(TIME + command, input=stdin, capture_output=True, text=True, env=env)
    wall = (time.perf_counter() - started) * 1000
    return wall, peak_of(run.stderr), run.stdout, run.stderr


def spread(values):
    values = sorted(values)
    return {"p50": round(statistics.median(values), 1), "min": round(values[0], 1), "max": round(values[-1], 1)}


def kind_of(line):
    try:
        return json.loads(line).get("event", "?")
    except ValueError:
        return "?"


def cold(binary, env, runs):
    """One `makase ask` process per request, the request on standard input."""
    timed([binary, "ask"], env, REQUESTS[0] + "\n")  # Keeps the lists and the prompt state, as the service does at login.
    rows, peaks = {}, []
    for request in REQUESTS:
        walls, inner = [], ""
        for _ in range(runs):
            wall, peak, out, err = timed([binary, "ask"], env, request + "\n")
            walls.append(wall)
            peaks.append(peak)
            inner = " | ".join(line for line in err.splitlines() if line.startswith(("prompt ", "lists ")))
            event = kind_of(out.strip().splitlines()[-1] if out.strip() else "")
        rows[request] = dict(spread(walls), event=event, timing=inner)
    every = [row["p50"] for row in rows.values()]
    return {"requests": rows, "p50_ms": round(statistics.median(every), 1), "peak_rss_mb": round(max(peaks), 1)}


def has_session(binary, env):
    run = subprocess.run([binary, "session", "--idle-secs", "1"], input='{"op":"quit"}\n', capture_output=True, text=True, env=env)
    return run.returncode == 0


def live(binary, env, runs):
    """Every request down the pipe of one `makase session` process."""
    # A file, because a pipe that nobody reads until the end fills up and
    # stops the session.
    errors = tempfile.TemporaryFile("w+")
    child = subprocess.Popen(
        TIME + [binary, "session"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=errors, text=True, env=env, bufsize=1
    )
    seq, rows = 0, {}

    def ask(request):
        nonlocal seq
        seq += 1
        started = time.perf_counter()
        child.stdin.write(json.dumps({"op": "ask", "seq": seq, "text": request}) + "\n")
        child.stdin.flush()
        line = child.stdout.readline()
        wall = (time.perf_counter() - started) * 1000
        reply = json.loads(line)
        assert reply.get("seq") == seq, line
        return wall, reply.get("event", "?")

    first, _ = ask(REQUESTS[0])
    for request in REQUESTS:
        walls = []
        for _ in range(runs):
            wall, event = ask(request)
            walls.append(wall)
        rows[request] = dict(spread(walls), event=event)
    child.stdin.write('{"op":"quit"}\n')
    child.stdin.flush()
    child.communicate(timeout=30)
    with errors:
        errors.seek(0)
        err = errors.read()
    every = [row["p50"] for row in rows.values()]
    return {
        "requests": rows,
        "first_ms": round(first, 1),
        "p50_ms": round(statistics.median(every), 1),
        "peak_rss_mb": round(peak_of(err), 1),
    }


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    flags = sys.argv[1:]
    runs = int(flags[flags.index("--runs") + 1]) if "--runs" in flags else 10
    if "--runs" in flags:
        args.remove(str(runs))
    out = flags[flags.index("--json") + 1] if "--json" in flags else None
    if out:
        args.remove(out)
    binary = str(Path(args[0]).resolve())
    if len(args) > 1:
        model = Path(args[1]).resolve()
    else:
        kept = sorted((root / "dist/model").glob("*.gguf"))
        if not kept:
            sys.exit("no model named and none in dist/model. Run tools/model-check.py first, or name a .gguf file")
        model = kept[0]
    with tempfile.TemporaryDirectory() as work:
        env = desktop(Path(work))
        env["MAKASE_MODEL"] = str(model)
        result = {
            "binary": subprocess.run([binary, "--version"], capture_output=True, text=True).stdout.strip(),
            "model": model.name,
            "model_mb": round(model.stat().st_size / 1e6, 1),
            "runs": runs,
            "cold": cold(binary, env, runs),
        }
        if has_session(binary, env):
            result["session"] = live(binary, env, runs)
    print(f"{result['binary']}, {result['model']} ({result['model_mb']} MB), {runs} runs per request")
    for name in ["cold", "session"]:
        if name not in result:
            print("session: this binary has no `makase session`")
            continue
        part = result[name]
        what = "one process per request" if name == "cold" else "one process for all of them"
        print(f"{name}, {what}: p50 {part['p50_ms']} ms, peak RSS {part['peak_rss_mb']} MB" + (f", first request {part['first_ms']} ms" if "first_ms" in part else ""))
        for request, row in part["requests"].items():
            print(f"  {row['p50']:7.1f} ms ({row['min']:.1f} to {row['max']:.1f})  {row['event']:9}  {request}" + (f"  [{row['timing']}]" if row.get("timing") else ""))
    if out:
        Path(out).write_text(json.dumps(result, indent=1) + "\n")


if __name__ == "__main__":
    main()
