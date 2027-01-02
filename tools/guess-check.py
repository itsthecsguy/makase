#!/usr/bin/env python3
"""Scores a release binary, and checks that nothing done for speed changes a reply.

    tools/guess-check.py <binary> [--quick | --part <name>]

Runs every request in train/ twice with the real model, as Makase does it and
with `MAKASE_GUESS=off`, which writes one token at a time. Then it does the
same for requests as they look while somebody types them, because a session
keeps what it has read of the one before. It fails when a reply differs, when
guessing does not save runs of the model, and when more replies are wrong than
LIMITS in tools/model-check.py allows. A third run with `MAKASE_KERNEL=off`
leaves the sums to llama.cpp's own code. The replies and how sure the model was
of them have to be the same to the last digit, and the other two runs must have
used our code. A request whose card picks at random, as RANDOM in train/known.py
says, is scored and not compared. `--quick` takes the first hand-written set and
fewer of the half-typed requests. `--part` takes the groups PARTS lists under
that name.
"""
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

root = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location("model_check", root / "tools/model-check.py")
model_check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(model_check)
sys.path.insert(0, str(root / "train"))
from eval import right  # noqa: E402
from known import at_random  # noqa: E402


def rows(name):
    return [json.loads(line) for line in (root / "train" / name).read_text().splitlines() if line.strip()]


def typed(cases, every):
    """Each request as it grows, three letters at a time, on one machine."""
    out = []
    for case in cases[::every]:
        text = case["request"]
        out += [dict(cases[0], request=text[:end]) for end in [*range(4, len(text), 3), len(text)]]
    return out


def run(binary, path, env):
    done = subprocess.run([binary, "eval", path], capture_output=True, text=True, env=env)
    if done.returncode != 0:
        sys.exit(f"makase eval failed: {done.stderr}")
    return [json.loads(line) for line in done.stdout.splitlines()]


def main():
    binary = Path(sys.argv[1]).resolve()
    quick = "--quick" in sys.argv[2:]
    env = dict(os.environ, MAKASE_MODEL=str(model_check.model(root / "dist/model")))
    env.pop("MAKASE_GUESS", None)
    env.pop("MAKASE_KERNEL", None)
    groups = model_check.QUICK if quick else model_check.LIMITS
    sets = {group: [row for name in files for row in rows(name)] for group, (files, _) in groups.items()}
    sets["half typed"] = typed(rows("testset2.jsonl"), 12 if quick else 3)
    if not quick and sorted(sets) != sorted(group for part in model_check.PARTS.values() for group in part):
        sys.exit("PARTS in tools/model-check.py must name every group once")
    if "--part" in sys.argv:
        sets = {group: sets[group] for group in model_check.PARTS[sys.argv[sys.argv.index("--part") + 1]]}
    failed = False
    for group, cases in sets.items():
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
            file.write("".join(json.dumps({key: case[key] for key in ("request", "themes", "fonts")}) + "\n" for case in cases))
            file.flush()
            plain = run(binary, file.name, dict(env, MAKASE_GUESS="off"))
            ahead = run(binary, file.name, env)
            slow = run(binary, file.name, dict(env, MAKASE_KERNEL="off"))
        if not len(plain) == len(ahead) == len(slow) == len(cases):
            sys.exit(f"{group}: {len(cases)} requests and {len(plain)}, {len(ahead)} and {len(slow)} replies")
        # Each request with its three lines, but for those a card answers at random.
        compared = [row for row in zip(cases, plain, ahead, slow) if not at_random(row[0]["request"], *row[1:])]
        if len(compared) < len(cases):
            print(f"{group}: {len(cases) - len(compared)} of {len(cases)} answered at random by a card and not compared")
        differ = [(case["request"], a["reply"], b["reply"]) for case, a, b, _ in compared if a["reply"] != b["reply"]]
        for request, a, b in differ:
            print(f"  DIFFERS {request!r}: {a} became {b}")
        # The replies a user gets are the ones with guessing on. A full run holds
        # the first hand-written set to the limit of a quick one as well.
        limits = {group: groups[group]} if group in groups else {}
        if group == "hand-written":
            limits.update(model_check.QUICK)
        for name, (files, limit) in limits.items():
            size = sum(len(rows(file)) for file in files)
            misses = [(case, b) for case, b in zip(cases[:size], ahead) if not right(b, case)]
            for case, b in misses:
                print(f"  MISS {case['request']!r}\n     want {case['answer']}\n     got  {b['reply']}")
            failed |= len(misses) > limit
            print(f"{name}: {len(misses)} of {size} wrong. {'ok' if len(misses) <= limit else f'FAIL, the limit is {limit}'}", flush=True)
        asked = [(a, b) for a, b in zip(plain, ahead) if a["output_tokens"]]
        mean = lambda which, *keys: sum(pair[which][key] for pair in asked for key in keys) / len(asked)
        runs = mean(0, "steps"), mean(1, "steps")
        bad = bool(differ) or runs[1] >= runs[0]
        # A request of more than 256 tokens can differ here with nothing wrong,
        # because llama.cpp then rounds differently for each number of threads.
        # Ours is right if it equals `MAKASE_KERNEL=off MAKASE_THREADS=1`.
        same = ("reply", "sureness", "unsure", "steps")
        changed = [(case["request"], a, b) for case, _, b, a in compared if any(a[key] != b[key] for key in same)]
        for request, a, b in changed[:5]:
            print(f"  OUR SUMS DIFFER {request!r}: {[a[key] for key in same]} became {[b[key] for key in same]}")
        kernel, without = ahead[-1]["kernel"], slow[-1]["kernel"]
        ours = not changed and kernel != "ggml" and without == "ggml"
        took = sum(row["prompt_ms"] + row["decode_ms"] for row in slow) / len(asked)
        failed |= bad or not ours
        times = mean(0, "prompt_ms", "decode_ms"), mean(1, "prompt_ms", "decode_ms")
        print(
            f"{group}: {len(differ)} of {len(compared)} replies differ, {runs[0]:.1f} runs of the model became {runs[1]:.1f}, "
            f"{times[0]:.1f} ms became {times[1]:.1f}, {mean(1, 'prompt_ms'):.0f} to read the prompt and {mean(1, 'decode_ms'):.0f} to write, "
            f"on {'/'.join(map(str, sorted({b['threads'] for _, b in asked})))} threads. {'FAIL' if bad else 'ok'}",
            flush=True,
        )
        print(f"{group}: {len(changed)} of {len(compared)} differ between {without} and {kernel}, {took:.1f} ms became {times[1]:.1f}. {'ok' if ours else 'FAIL'}", flush=True)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
