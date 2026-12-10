"""Step 1. The teacher writes requests for every item in the spec.

Each call asks for ten requests in ten different styles, and shows the teacher
what it already wrote for that item so it does not repeat itself. Output goes
to data/gen.jsonl. Run it again after a stop and it picks up where it left off.
"""

import concurrent.futures
import json
import pathlib
import random
import sys
import threading

import spec
import teacher

OUT = pathlib.Path(__file__).parent / "data" / "gen.jsonl"
PER_CALL = 10

# People type short things into a command box, so the short styles get the most weight.
STYLES = [
    ("two to four words, keywords only, all lowercase", 16),
    ("one to three words, as short as it can be while still clear", 8),
    ("a short command, like an order to a tool", 14),
    ("a full polite sentence", 6),
    ("a question that starts with can you, could you or how do I", 7),
    ("casual, all lowercase, no punctuation", 12),
    ("a short command with one realistic typo", 7),
    ("says what the user wants to end up with, in plain everyday words", 4),
    ("uses a common synonym for the main thing", 4),
    ("starts with I want, I need or I'd like", 6),
    ("gives a short reason first, then the request", 4),
    ("slightly broken English from a non-native speaker", 3),
    ("starts with please", 3),
    ("written like a search query", 4),
    ("ALL CAPS and short", 1),
    ("starts with set, switch, change, make, put, use or turn", 8),
]
# Extra rounds for commands. Most people type the obvious thing, so the obvious
# thing has to be well covered.
PLAIN = [
    "the most common way to say it, two to four words",
    "the most obvious short command",
    "the shortest clear way to say it",
    "how someone in a hurry would type it, lowercase",
    "a plain short sentence a beginner would type",
    "two or three keywords, lowercase",
    "an obvious short command using a different verb",
    "the way it would be said out loud, short",
    "a short command starting with the thing being changed",
    "a short lowercase command with no punctuation",
]
SYSTEM = "You write realistic things people type into a desktop command box. You reply only with JSON."
PROMPT = """Makase is a command box on an Omarchy Linux desktop. A person types one short request and Makase changes one setting.

What the person wants:
{desc}
{vocab}

Write {n} different requests a real person might type to get exactly this. A careful reader must not be able to mistake any of them for a different setting or a different value. Do not mention Makase. Do not write shell commands or code. No request may be longer than 20 words.

Line by line, use these styles:
{styles}
{seen}
Reply as JSON: {{"requests": [...]}} with exactly {n} strings, in the same order as the styles."""


def styles_for(rng):
    names = [s for s, _ in STYLES]
    weights = [w for _, w in STYLES]
    picked = []
    while len(picked) < PER_CALL:
        style = rng.choices(names, weights)[0]
        if picked.count(style) < 2:
            picked.append(style)
    return picked


def run_item(item, done_rounds, lock, out):
    rng = random.Random(item["key"])
    seen = list(done_rounds.get("seen", []))
    for round_number in list(range(item["rounds"])) + [100 + n for n in range(item.get("plain", 0))]:
        styles = styles_for(rng) if round_number < 100 else PLAIN
        if round_number in done_rounds.get("rounds", ()):
            continue
        shown = rng.sample(seen, min(len(seen), 30))
        seen_text = "\nAlready written, do not repeat or lightly reword these:\n" + "\n".join(f"- {s}" for s in shown) + "\n" if shown else ""
        prompt = PROMPT.format(
            desc=item["desc"], vocab=item["vocab"], n=PER_CALL,
            styles="\n".join(f"{i + 1}. {s}" for i, s in enumerate(styles)), seen=seen_text)
        schema = {"type": "object", "required": ["requests"], "additionalProperties": False, "properties": {
            "requests": {"type": "array", "minItems": PER_CALL, "maxItems": PER_CALL, "items": {"type": "string", "minLength": 2, "maxLength": 200}}}}
        reply = teacher.ask(SYSTEM, prompt, schema, temperature=1.0)
        if not reply:
            continue
        requests = [" ".join(r.split()) for r in reply["requests"]]
        seen += requests
        with lock:
            for style, request in zip(styles, requests):
                out.write(json.dumps({"key": item["key"], "round": round_number, "style": style, "request": request}, ensure_ascii=False) + "\n")
            out.flush()


def main():
    limit = int(sys.argv[1]) if len(sys.argv) > 1 else None
    items = spec.items()
    if limit:
        items = random.Random(3).sample(items, limit)
    OUT.parent.mkdir(exist_ok=True)
    done = {}
    if OUT.exists():
        for line in OUT.read_text().splitlines():
            row = json.loads(line)
            entry = done.setdefault(row["key"], {"rounds": set(), "seen": []})
            entry["rounds"].add(row["round"])
            entry["seen"].append(row["request"])
    lock = threading.Lock()
    with OUT.open("a") as out, concurrent.futures.ThreadPoolExecutor(8) as pool:
        futures = [pool.submit(run_item, item, done.get(item["key"], {}), lock, out) for item in items]
        for n, future in enumerate(concurrent.futures.as_completed(futures), 1):
            future.result()
            if n % 50 == 0 or n == len(futures):
                print(f"{n}/{len(futures)} items", flush=True)


if __name__ == "__main__":
    main()
