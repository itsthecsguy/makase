"""Scores a model by running the real binary over a file of requests.

    MAKASE_MODEL=model.gguf python3 eval.py testset.jsonl [path/to/makase]

Every reply goes through the same grammar a user would get. The state on disk
is off, but the fixed part of the prompt stays in memory from one row to the
next, and rows answered without the model count as 0 ms. So the timings are
those of a running session, not of a first request.
"""

import collections
import json
import os
import subprocess
import sys

import wire
from known import RIGHT, toggled


def kind_of(answer):
    actions = wire.parse(answer)
    if not actions:
        return "bad"
    if len(actions) > 1:
        return "multi"
    action = actions[0]
    if action["type"] == "bind" and action["target"]["kind"] in wire.BARE:
        return "bind." + action["target"]["kind"]
    return action["type"]


def seconds(text):
    """A length of time such as 90s, 10m or 2h, in seconds."""
    scale = {"s": 1, "m": 60, "h": 3600}.get(text[-1:])
    return int(text[:-1]) * scale if scale and text[:-1].isdigit() else text


def same(a, b):
    """Same action, ignoring a keybinding's label and the unit a length of time is written in."""
    if a["type"] != b["type"]:
        return False
    if a["type"] == "bind":
        return a["keys"] == b["keys"] and a["target"] == b["target"]
    if a["type"] == "set" and a["key"].startswith("idle."):
        return a["key"] == b["key"] and seconds(a["to"]) == seconds(b["to"])
    return a == b


def loosely_equal(got, want):
    """The same actions, in any order."""
    a, b = wire.parse(got), wire.parse(want)
    if not a or not b or len(a) != len(b):
        return False
    left = list(b)
    for action in map(toggled, a):
        match = next((other for other in left if same(action, other)), None)
        if match is None:
            return False
        left.remove(match)
    return True


def right(reply, row):
    """A line of `makase eval` does what its label asks for."""
    # A card can know more than an old label. tools/words-check.py looks at what it says then.
    better = reply.get("by") == "cards" and row["request"] in RIGHT
    return better or loosely_equal(reply["reply"], row["answer"])


def main():
    path = sys.argv[1]
    binary = sys.argv[2] if len(sys.argv) > 2 else "makase"
    rows = [json.loads(line) for line in open(path) if line.strip()]
    run = subprocess.run([binary, "eval", path], capture_output=True, text=True, env=os.environ)
    if run.returncode != 0:
        sys.exit(run.stdout + run.stderr)
    replies = [json.loads(line) for line in run.stdout.splitlines() if line.strip()]
    assert len(replies) == len(rows), (len(replies), len(rows))
    exact, loose = collections.Counter(), collections.Counter()
    total = collections.Counter()
    misses = []
    for row, reply in zip(rows, replies):
        kind = kind_of(row["answer"])
        total[kind] += 1
        exact[kind] += reply["reply"] == row["answer"]
        ok = right(reply, row)
        loose[kind] += ok
        if not ok:
            misses.append((row["request"], row["answer"], reply["reply"]))
    n = len(rows)
    result = {
        "rows": n,
        "exact": round(sum(exact.values()) / n, 4),
        "action": round(sum(loose.values()) / n, 4),
        "by_kind": {k: {"rows": total[k], "exact": round(exact[k] / total[k], 4), "action": round(loose[k] / total[k], 4)} for k in sorted(total)},
        "prompt_ms": round(sum(r["prompt_ms"] for r in replies) / n, 1),
        "decode_ms": round(sum(r["decode_ms"] for r in replies) / n, 1),
        "output_tokens": round(sum(r["output_tokens"] for r in replies) / n, 1),
    }
    for request, want, got in misses[:60]:
        print(f"MISS {request!r}\n     want {want}\n     got  {got}")
    print(json.dumps(result, indent=1))


if __name__ == "__main__":
    main()
