#!/usr/bin/env python3
"""Types into a session at random and compares every plan it shows with a fresh one.

    tools/typing-check.py <binary> [--seconds N] [--seed N]

A session reads ahead while somebody types and keeps replies. None of that may
change a plan. This types requests from train/ into one, with uneven pauses,
wrong letters taken back, jumps, pasted text and Enter in between. Each version
has to get its one event. Each event that is not `skipped` has to be the one a
second session gives when it is asked for the same words at once, with
`MAKASE_GUESS=off`, so that it reads them whole and keeps nothing. Where a card
picks at random, only the card and what Enter does have to be the same.
"""
import importlib.util
import json
import random
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

root = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(root / "train"))
from known import RANDOM  # noqa: E402


def load(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), root / f"tools/{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class Session:
    def __init__(self, binary, env):
        self.child = subprocess.Popen([binary, "session"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=env)
        self.seq = 0

    def line(self, **message):
        self.child.stdin.write(json.dumps(message) + "\n")
        self.child.stdin.flush()

    def ask(self, text, **more):
        self.seq += 1
        self.line(op="ask", seq=self.seq, text=text, **more)
        return self.seq

    def events_to(self, seq):
        """What came back, up to the event of this request."""
        while True:
            line = self.child.stdout.readline()
            if not line:
                sys.exit(f"the session is gone, with {self.child.wait()}, before it answered request {seq}")
            event = json.loads(line)
            yield event
            if event["seq"] == seq:
                return


def told(event):
    """An event without its number and id. The minutes to a time of day change while this runs."""
    if event.get("card") in RANDOM:
        event = {key: event.get(key) for key in ("event", "card", "once", "unsure")}
    text = json.dumps({key: value for key, value in event.items() if key not in ("seq", "id")}, sort_keys=True)
    return re.sub(r"\d+", "N", text) if "remind" in text else text


def versions(text, rng):
    """What the box holds after each key, from somewhere in the text to its end."""
    have = text[: rng.randint(0, len(text) - 1)]
    while have != text:
        x = rng.random()
        if x < 0.06:
            have += rng.choice("abcdefghijklmnopqrstuvwxyz ")
        elif x < 0.08:
            have = text[: rng.randint(0, len(text))]
        elif not text.startswith(have) or x < 0.12:
            have = have[:-1]
        else:
            have = text[: len(have) + 1]
        yield have


def main():
    args = sys.argv[1:]
    number = lambda flag, usual: int(args[args.index(flag) + 1]) if flag in args else usual
    seconds, seed = number("--seconds", 60), number("--seed", 1)
    binary, rng = str(Path(args[0]).resolve()), random.Random(seed)
    names = ("testset", "testset2", "testset3", "names-a", "names-b", "typos", "reminders")
    requests = [json.loads(line)["request"].strip() for name in names for line in (root / f"train/{name}.jsonl").read_text().splitlines()]
    # The box asks about nothing shorter.
    requests = [request for request in requests if len(request) >= 3]
    typed = compared = 0
    differ = []
    with tempfile.TemporaryDirectory() as work:
        # One thread adds the numbers in one order, so a difference is a real one.
        env = dict(load("bench").desktop(Path(work)), MAKASE_MODEL=str(load("model-check").model(root / "dist/model")), MAKASE_THREADS="1")
        env.pop("MAKASE_TIMING")
        box, fresh = Session(binary, env), Session(binary, dict(env, MAKASE_GUESS="off"))
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            asked, pace, last = {}, rng.choice((0.0, 0.03, 0.08, 0.12, 0.2)), None
            for have in versions(rng.choice(requests), rng):
                if len(have.strip()) >= 3:
                    last = box.ask(have.strip(), typing=True)
                    asked[last] = have.strip()
                time.sleep(pace * rng.choice((0.3, 0.7, 1, 1, 1.6)) if rng.random() < 0.97 else 0.4)
            if rng.random() < 0.5:
                box.line(op="go", seq=0)
            events = list(box.events_to(last))
            if [event["seq"] for event in events] != list(asked):
                sys.exit(f"seed {seed}: {list(asked.values())[-1]!r} did not get one event for each version")
            if events[-1]["event"] == "skipped":
                sys.exit(f"seed {seed}: the last version of {asked[last]!r} got no answer")
            typed += 1
            for event in events:
                if event["event"] == "skipped":
                    continue
                words = asked[event["seq"]]
                want = list(fresh.events_to(fresh.ask(words)))[-1]
                compared += 1
                if told(event) != told(want):
                    differ.append(words)
                    print(f"  DIFFERS {words!r}\n     fresh {told(want)}\n     typed {told(event)}")
        for session in (box, fresh):
            session.line(op="quit")
            session.child.wait(10)
    print(f"{typed} requests typed with seed {seed}, {len(differ)} of {compared} plans on the way differ. {'FAIL' if differ or not compared else 'ok'}")
    sys.exit(1 if differ or not compared else 0)


if __name__ == "__main__":
    main()
