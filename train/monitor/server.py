#!/usr/bin/env python3
"""A local page that shows the training runs on the box as they happen.

    python3 train/monitor/server.py        then open http://127.0.0.1:8787

Every POLL seconds it runs collect.py on the box through `instabox exec`. That script only
reads logs and asks nvidia-smi for numbers, so a run in progress is never touched. Polling
stops a couple of minutes after the last browser tab closes.

Settings come from the environment: MAKASE_BOX, MAKASE_TRAIN_DIR, PORT, POLL.
"""
import base64, json, os, shlex, subprocess, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).parent
BOX = os.environ.get("MAKASE_BOX", "loopy-5090")
ROOT = os.environ.get("MAKASE_TRAIN_DIR", "/data/workspace/makase-train")
PORT = int(os.environ.get("PORT", "8787"))
POLL = float(os.environ.get("POLL", "10"))
IDLE = 120  # seconds without a browser asking before polling pauses
KEEP = 2160  # machine samples kept, six hours at the default pace

state = {"snapshot": None, "fetched": 0.0, "error": None, "took": None}
history = []
lock = threading.Lock()
asked = time.time()


def collect():
    source = base64.b64encode((HERE / "collect.py").read_bytes()).decode()
    remote = "python3 -c \"import base64;exec(base64.b64decode('%s'))\" %s" % (source, shlex.quote(ROOT))
    done = subprocess.run(["instabox", "exec", BOX, "--timeout", "60", "--", "bash", "-lc", remote],
                          capture_output=True, text=True, timeout=90)
    for line in done.stdout.splitlines():
        if line.startswith("MAKASE_JSON "):
            return json.loads(line[len("MAKASE_JSON "):])
    raise RuntimeError((done.stderr or done.stdout or "the box sent nothing back").strip()[-400:])


def poll():
    while True:
        started = time.time()
        if state["snapshot"] is None or started - asked < IDLE:
            try:
                snapshot = collect()
                gpu = (snapshot["machine"].get("gpus") or [{}])[0]
                with lock:
                    state.update(snapshot=snapshot, fetched=time.time(), error=None, took=time.time() - started)
                    history.append({"t": snapshot["now"], "util": gpu.get("util"), "mem_used": gpu.get("mem_used"),
                                    "mem_total": gpu.get("mem_total"), "temp": gpu.get("temp"), "power": gpu.get("power")})
                    del history[:-KEEP]
            except Exception as error:
                with lock:
                    state["error"] = str(error)[-400:]
        time.sleep(max(1.0, POLL - (time.time() - started)))


class Page(BaseHTTPRequestHandler):
    def send(self, body, kind):
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        global asked
        path = self.path.split("?")[0]
        if path == "/api/state":
            asked = time.time()
            with lock:
                body = json.dumps({**state, "age": time.time() - state["fetched"] if state["fetched"] else None,
                                   "history": history, "box": BOX, "poll": POLL}, separators=(",", ":"))
            self.send(body.encode(), "application/json")
        elif path in ("/", "/index.html"):
            self.send((HERE / "index.html").read_bytes(), "text/html; charset=utf-8")
        else:
            self.send_error(404)

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    threading.Thread(target=poll, daemon=True).start()
    print(f"Watching {BOX}:{ROOT} at http://127.0.0.1:{PORT}", flush=True)
    ThreadingHTTPServer(("127.0.0.1", PORT), Page).serve_forever()
