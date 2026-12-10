"""Step 2. The round trip.

The teacher reads each request cold, next to a line-up of near misses, and has
to pick the item the request was written for. A request it cannot place is
dropped. Output goes to data/verified.jsonl, one line per request, with `ok`.
"""

import concurrent.futures
import json
import pathlib
import random
import string
import threading

import spec
import teacher

DATA = pathlib.Path(__file__).parent / "data"
SYSTEM = "You match a typed request to what the person wants. You reply only with JSON."
PROMPT = """A person typed this into the command box of an Omarchy Linux desktop:

{request}

Which one of these does the person want? Read all of them, then pick the single best fit.

{options}

Reply as JSON: {{"choice": "<letter>"}}"""


def check(row, by_key, pool):
    item = by_key[row["key"]]
    request = row["request"]
    for needed in item.get("must", []):
        if needed.lower() not in request.lower():
            return {**row, "ok": False, "why": "missing words"}
    if len(request) > 200 or len(request.split()) > 26:
        return {**row, "ok": False, "why": "too long"}
    if not spec.keys_named(request, item):
        return {**row, "ok": False, "why": "keys not spelled out"}
    rng = random.Random(row["key"] + request)
    options, answers = spec.lineup(item, pool, rng)
    letters = string.ascii_uppercase[: len(options)]
    prompt = PROMPT.format(request=json.dumps(request, ensure_ascii=False), options="\n".join(f"{l}. {o}" for l, o in zip(letters, options)))
    schema = {"type": "object", "required": ["choice"], "additionalProperties": False, "properties": {"choice": {"type": "string", "enum": list(letters)}}}
    reply = teacher.ask(SYSTEM, prompt, schema, temperature=0.0, max_tokens=20)
    if not reply:
        return None
    picked = letters.index(reply["choice"])
    # A reminder's answer is built later from the request, so it is matched by description.
    right = options[picked] == spec._desc(item) if item["answer"] is None else answers[picked] == item["answer"]
    return {**row, "ok": right, "why": "" if right else options[picked]}


def main():
    pool = spec.items()
    by_key = {item["key"]: item for item in pool}
    rows = [json.loads(line) for line in (DATA / "gen.jsonl").read_text().splitlines()]
    out_path = DATA / "verified.jsonl"
    done = set()
    if out_path.exists():
        done = {(r["key"], r["request"]) for r in map(json.loads, out_path.read_text().splitlines())}
    todo, seen = [], set(done)
    for row in rows:
        mark = (row["key"], row["request"])
        if mark not in seen and row["key"] in by_key:
            seen.add(mark)
            todo.append(row)
    print(f"{len(todo)} to check, {len(done)} already done", flush=True)
    lock = threading.Lock()
    good = 0
    with out_path.open("a") as out, concurrent.futures.ThreadPoolExecutor(8) as workers:
        futures = [workers.submit(check, row, by_key, pool) for row in todo]
        for n, future in enumerate(concurrent.futures.as_completed(futures), 1):
            result = future.result()
            if result:
                good += result["ok"]
                with lock:
                    out.write(json.dumps(result, ensure_ascii=False) + "\n")
            if n % 1000 == 0 or n == len(futures):
                out.flush()
                print(f"{n}/{len(futures)} checked, {good} kept", flush=True)


if __name__ == "__main__":
    main()
