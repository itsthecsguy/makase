#!/usr/bin/env python3
"""Runs a release binary with the real model over every test set in train/.

    tools/model-check.py <binary> [--quick]
    tools/model-check.py --model            fetches the model and prints its path
    tools/model-check.py --parts full|quick <arch>   the checks CI runs, as JSON

Fetches the model the source names into dist/model, checks its SHA-256, and
fails when the binary gets more requests wrong than LIMITS allows. `--quick`
runs the first hand-written set only, which takes a tenth of the time. A build for another
processor type adds the same numbers in another order, so a request the model
is unsure about can come out differently. The limits leave room for that and
for nothing else.
"""
import hashlib
import json
import os
import re
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

root = Path(__file__).resolve().parent.parent

# The most requests a build may get wrong in each group. The x86-64 build of
# 0.3.1 got 13, 0 and 0 wrong.
# Four of the requests, two of them with a typing slip, ask for four changes and
# still expect the refusal of 0.4. Since 0.5.0 they get a plan and count as wrong.
LIMITS = {
    "hand-written": (["testset.jsonl", "testset2.jsonl", "testset3.jsonl", "testset4.jsonl", "testset5.jsonl"], 15),
    "app names, a to c": (["names-a.jsonl", "names-b.jsonl", "names-c.jsonl"], 1),
    "app names, d": (["names-d.jsonl"], 1),
    "reminders": (["reminders.jsonl"], 1),
    # Hand-written requests with one letter missing, too many or wrong. 0.4.2
    # got 71 of them wrong.
    "typing slips": (["typos.jsonl"], 24),
}
# The x86-64 build of 0.3.1 got 5 of these wrong.
QUICK = {"the first hand-written set": (["testset.jsonl"], 6)}
# CI runs each part on a machine of its own. "half typed" is made up by
# tools/guess-check.py, which refuses to start when a group is in no part.
PARTS = {
    "hand": ["hand-written"],
    "names": ["app names, a to c", "reminders"],
    "more-names": ["app names, d"],
    "slips": ["typing slips", "half typed"],
}


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as file:
        for block in iter(lambda: file.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def model(keep):
    setup = (root / "src/setup.rs").read_text()
    url = re.search(r'^pub const MODEL_URL: &str = "([^"]+)";', setup, re.M).group(1)
    want = re.search(r'^pub const MODEL_SHA256: &str = "([0-9a-f]{64})";', setup, re.M).group(1)
    keep.mkdir(parents=True, exist_ok=True)
    path = keep / f"{want}.gguf"
    for other in keep.glob("*.gguf"):
        if other != path:
            other.unlink()
    if not path.is_file() or sha256(path) != want:
        print(f"Fetching {url}", file=sys.stderr, flush=True)
        for wait in (5, 20, None):
            try:
                urllib.request.urlretrieve(url, path)
                break
            except OSError as problem:
                if wait is None:
                    raise
                print(f"{problem}. Again in {wait} s", file=sys.stderr, flush=True)
                time.sleep(wait)
        if sha256(path) != want:
            sys.exit(f"{path} does not have the SHA-256 the source names")
    return path


def main():
    if sys.argv[1:] == ["--model"]:
        return print(model(root / "dist/model"))
    if sys.argv[1:2] == ["--parts"]:
        which, arch = sys.argv[2:]
        parts = {"full": [*PARTS], "quick": ["quick"]}[which]
        return print(json.dumps(parts + ["armv8"] * (arch == "aarch64")))
    binary = Path(sys.argv[1]).resolve()
    env = dict(os.environ, MAKASE_MODEL=str(model(root / "dist/model")))
    failed = False
    for group, (files, limit) in (QUICK if "--quick" in sys.argv[2:] else LIMITS).items():
        rows = wrong = 0
        prompt = decode = 0.0
        for name in files:
            run = subprocess.run([sys.executable, root / "train/eval.py", root / "train" / name, binary], capture_output=True, text=True, env=env)
            if run.returncode != 0:
                sys.exit(f"{name}: {run.stdout}{run.stderr}")
            # The misses, if any, then the result as JSON that starts on a line of its own.
            report, result = ("\n" + run.stdout).rsplit("\n{\n", 1)
            result = json.loads("{" + result)
            for line in report.splitlines():
                print(f"  {name}: {line}" if line.startswith("MISS") else f"  {line}")
            rows += result["rows"]
            wrong += round(result["rows"] * (1 - result["action"]))
            prompt += result["prompt_ms"] * result["rows"]
            decode += result["decode_ms"] * result["rows"]
        verdict = "ok" if wrong <= limit else f"FAIL, the limit is {limit}"
        failed |= wrong > limit
        print(f"{group}: {wrong} of {rows} wrong, {prompt / rows:.0f} ms to read the prompt and {decode / rows:.0f} ms to write the reply per request. {verdict}", flush=True)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
