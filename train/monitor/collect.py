"""Runs on the training box. Prints one JSON line describing every training run and the machine.

server.py sends this file over `instabox exec` and never writes it to the box. It only reads.
"""
import ast, glob, json, os, re, shutil, subprocess, sys, time

ROOT = sys.argv[1] if len(sys.argv) > 1 else "/data/workspace/makase-train"
# distill.py puts the two parts of its loss before the time.
STEP = re.compile(r"^step (\d+)/(\d+) loss ([\d.eE+-]+|nan|inf)(?: ce \S+ kl \S+)? (\d+)s")
VAL = re.compile(r"^== step (\d+) val loss ([\d.eE+-]+|nan|inf) exact ([\d.]+)")
ROWS = re.compile(r"^(\d+) training rows, (\d+) validation rows, longest (\d+) tokens")
BARS = re.compile(r"^(Loading|Fetching|Writing model shards|Map|Generating)|it/s\]|\d+%\|")


def number(text):
    try:
        value = float(text)
    except ValueError:
        return None
    return value if value == value and abs(value) != float("inf") else None


def sh(command):
    try:
        return subprocess.run(command, capture_output=True, text=True, timeout=10).stdout
    except Exception:
        return ""


def processes():
    found = []
    for line in sh(["ps", "-eo", "pid,etimes,args"]).splitlines()[1:]:
        parts = line.split(None, 2)
        if len(parts) == 3 and ROOT in parts[2] and "collect" not in parts[2] and "http.server" not in parts[2]:
            found.append({"pid": int(parts[0]), "seconds": int(parts[1]), "cmd": parts[2][:400]})
    return found


def flags(cmd):
    """Turns `--epochs 3 --lr 3e-5` into a dict."""
    words, out = cmd.split(), {}
    for i, word in enumerate(words[:-1]):
        if word.startswith("--") and not words[i + 1].startswith("--"):
            value = number(words[i + 1])
            out[word[2:]] = value if value is not None else words[i + 1]
    return out


def read_run(path, procs):
    tag = os.path.basename(path)[len("train-"):-len(".log")]
    text = open(path, errors="replace").read().replace("\r", "\n")
    run = {"tag": tag, "mtime": os.path.getmtime(path), "steps": [], "val": [], "evals": [], "total": None,
           "rows": None, "saved": False, "done": False, "error": None, "trainable": None, "args": {}, "seconds": None}
    lines = [line for line in text.split("\n") if line.strip()]
    pending = None
    for i, line in enumerate(lines):
        m = STEP.match(line)
        if m:
            run["total"] = int(m.group(2))
            run["steps"].append([int(m.group(1)), number(m.group(3)), int(m.group(4))])
            continue
        m = VAL.match(line)
        if m:
            run["val"].append([int(m.group(1)), number(m.group(2)), number(m.group(3))])
            continue
        m = ROWS.match(line)
        if m:
            run["rows"] = {"train": int(m.group(1)), "val": int(m.group(2)), "longest": int(m.group(3))}
        elif line.startswith("trainable params:"):
            run["trainable"] = line[:200]
        elif line.startswith("saved "):
            run["saved"] = True
        elif line.startswith("TRAIN_DONE"):
            run["done"] = True
        elif line.startswith("== " + tag + " "):
            pending = line[len("== " + tag + " "):].strip()
        elif pending and line.startswith("{"):
            try:
                # eval.py spreads its score over many lines. An older one wrote
                # it on one, with the kinds behind it.
                text = "\n".join(lines[i:])
                score, end = json.JSONDecoder().raw_decode(text)
                kinds = ast.literal_eval(text[end:].split("\n")[0].strip() or "{}")
                score["by_kind"] = {
                    **{k: [v["rows"], v["exact"]] for k, v in score.get("by_kind", {}).items()},
                    **{k: (list(v) if isinstance(v, tuple) else [None, v]) for k, v in kinds.items()},
                }
                score["name"] = pending
                run["evals"].append(score)
            except Exception:
                pass
            pending = None
        elif line.startswith("Traceback") or "CUDA out of memory" in line or re.match(r"^\w*Error\b", line):
            run["error"] = " | ".join(l[:200] for l in lines[i:][-4:]) if line.startswith("Traceback") else line[:300]
    run["tail"] = [l[:240] for l in lines if not BARS.search(l)][-14:]
    mine = [p for p in procs if re.search(r"(/runs/|\.sh )" + re.escape(tag) + r"(\s|$)", p["cmd"])]
    run["procs"] = mine
    run["running"] = bool(mine)
    trainer = next((p for p in mine if "finetune.py" in p["cmd"]), None)
    run["training"] = bool(trainer)
    if trainer:
        run["args"] = flags(trainer["cmd"])
    try:
        saved = json.load(open(os.path.join(ROOT, "runs", tag, "train_log.json")))
        run["args"] = {**saved.get("args", {}), "lr": saved.get("lr")}
        run["seconds"] = saved.get("seconds")
    except Exception:
        pass
    for key in ("base", "out", "data", "val"):
        if isinstance(run["args"].get(key), str):
            run["args"][key] = os.path.basename(run["args"][key])
    return run


def machine():
    out = {"gpus": [], "load": list(os.getloadavg()), "cpus": os.cpu_count()}
    query = "name,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw,power.limit"
    for line in sh(["nvidia-smi", "--query-gpu=" + query, "--format=csv,noheader,nounits"]).splitlines():
        cells = [c.strip() for c in line.split(",")]
        if len(cells) == 7:
            out["gpus"].append({"name": cells[0], "util": number(cells[1]), "mem_used": number(cells[2]), "mem_total": number(cells[3]),
                                "temp": number(cells[4]), "power": number(cells[5]), "power_limit": number(cells[6])})
    try:
        info = dict(line.split(":") for line in open("/proc/meminfo"))
        out["ram_total"] = int(info["MemTotal"].split()[0]) * 1024
        out["ram_free"] = int(info["MemAvailable"].split()[0]) * 1024
    except Exception:
        pass
    try:
        disk = shutil.disk_usage(ROOT)
        out["disk_total"], out["disk_free"] = disk.total, disk.free
    except Exception:
        pass
    return out


procs = processes()
runs = []
for path in sorted(glob.glob(os.path.join(ROOT, "logs", "train-*.log")), key=os.path.getmtime):
    try:
        runs.append(read_run(path, procs))
    except Exception as error:
        runs.append({"tag": os.path.basename(path), "error": "could not read the log: %s" % error, "steps": [], "val": [], "evals": []})
print("MAKASE_JSON " + json.dumps({"now": time.time(), "root": ROOT, "machine": machine(), "procs": procs, "runs": runs}, separators=(",", ":")))
