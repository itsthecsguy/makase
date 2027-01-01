#!/usr/bin/env python3
"""Picks the two numbers that say when the word table may offer a card.

    tools/thresholds.py [--half-a] [<requests.tsv>]

The numbers are LOWEST_OFFER and LEAD in `src/alike.rs`, and this prints what
they should be. It changes no file. The requests are in
`tests/everyday/dev.tsv` unless another file is named. With `--half-a` the
counts of half b are left out, for a look before the phrases are done. Each
request has four columns: the
half `a` or `b`, the request, the answers that are right with ` | ` between
them, and a note. The requests the model already handles come from
`train/testset*.jsonl`.

1. Every pair from 0.60 to 0.95 and from 0.00 to 0.20 is tried.
2. A pair is out when it offers something for more than 1 in 200 requests the
   model handles, or for more than 1 in 20 requests of half a that nothing
   should be offered for. One that does just what the label says does not count.
3. It is out when fewer than 9 in 10 of its offers in half a are right.
4. Of the rest the one with the most right offers wins, and in a tie the one
   with the higher score, then with the larger lead.
5. Half b is counted once with that pair. If it breaks rule 2 or 3 there, the
   score goes up by 0.03, and that is the end of it.

Only counts are printed for half b, so that nobody gets to know its requests.
The table is not asked about a request that the cards read, so there is no offer
for one in any count, neither right nor wrong. It still counts as one of the
requests of its half. The model is not asked here. So the right offers of a half
are the most the table can add to it, and the model may have some of them already.
The scores come from the code itself, through a test that prints them. cargo
has to be there, and no model and no desktop is needed.
"""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# In hundredths, so that no sum of them is a hair off.
SCORES, LEADS = range(60, 96), range(0, 21)
UP = 3


def cases(path):
    out = []
    for at, line in enumerate(Path(path).read_text().splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        fields = line.split("\t")
        if len(fields) != 4 or fields[0] not in ("a", "b") or not fields[1].strip():
            sys.exit(f"{path}:{at}: needs four columns: a or b, request, wants, note")
        out.append((fields[0], " ".join(fields[1].split()), fields[2].split(" | ")))
    return out


def actions_of(answer):
    """What a label does, if it is made of commands and settings."""
    out = []
    for line in answer.splitlines():
        part = json.loads(line)
        if isinstance(part, list):
            out.append({"type": "cmd", "argv": part})
        elif set(part) == {"set", "to"}:
            out.append({"type": "set", "key": part["set"], "to": part["to"]})
        else:
            return None
    return out


def handled():
    """The labeled requests that get a plan from the model, with that plan."""
    out = []
    for path in sorted((ROOT / "train").glob("testset*.jsonl")):
        for line in path.read_text().splitlines():
            case = json.loads(line)
            if not any(word in case["answer"] for word in ('"handoff"', '"ask"')):
                out.append((" ".join(case["request"].split()), actions_of(case["answer"])))
    return out


def scores(texts):
    with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
        file.write("".join(f"{text}\n" for text in texts))
        file.flush()
        call = ["cargo", "test", "--locked", "-q", "alike::tests::print_scores", "--", "--exact", "--ignored", "--nocapture"]
        done = subprocess.run(call, cwd=ROOT, env=dict(os.environ, MAKASE_SCORES=file.name), capture_output=True, text=True)
    if done.returncode != 0:
        sys.exit(f"the scores could not be read: {done.stdout}{done.stderr}")
    # The first line may have a mark of the test program before it.
    marked = (line.partition("scores {") for line in done.stdout.splitlines() if "scores {" in line)
    rows = [json.loads("{" + rest) for _, _, rest in marked]
    if [row["text"] for row in rows] != texts:
        sys.exit("there is not one score for each request")
    return rows


def is_right(row, wants):
    for want in wants:
        kind, _, rest = want.strip().partition(":")
        if kind == "card":
            card, _, value = rest.partition("=")
            if row["card"] == card and (not value or row["values"][:1] == [value]):
                return True
        if kind == "do":
            wanted = json.loads(rest)
            if row["actions"] == (wanted if isinstance(wanted, list) else [wanted]):
                return True
    return False


def offers(row, pair):
    # The same sum as `clear` makes, and no rounding of ours in between.
    return not row["read"] and bool(row.get("may")) and row["score"] >= pair[0] / 100 and row["lead"] >= pair[1] / 100


def count(rows, pair):
    """Offers that are right, all offers, and those where there should be none."""
    made = [(row, wants) for row, wants in rows if offers(row, pair)]
    return sum(is_right(*one) for one in made), len(made), sum("none" in wants for _, wants in made)


def breaks(rows, pair):
    right, made, unwanted = count(rows, pair)
    nones = sum("none" in wants for _, wants in rows)
    return unwanted * 20 > nones or right * 10 < made * 9


def says(rows, pair):
    right, made, unwanted = count(rows, pair)
    nones = sum("none" in wants for _, wants in rows)
    return f"{right} right of {made} offers in {len(rows)} requests, {unwanted} for the {nones} that want none"


def main():
    args = sys.argv[1:]
    only_a = "--half-a" in args
    args = [arg for arg in args if arg != "--half-a"]
    known = cases(args[0] if args else ROOT / "tests/everyday/dev.tsv")
    old = handled()
    rows = scores([text for _, text, _ in known] + [text for text, _ in old])
    halves = {half: [(row, wants) for row, (of, _, wants) in zip(rows, known) if of == half] for half in "ab"}
    # Only these can count against a pair.
    other = [row for row, (_, does) in zip(rows[len(known) :], old) if does is None or row.get("actions") != does]

    def too_many(pair):
        return sum(offers(row, pair) for row in other) * 200 > len(old)

    pairs = [(score, lead) for score in SCORES for lead in LEADS]
    quiet = [pair for pair in pairs if not too_many(pair)]
    fit = [pair for pair in quiet if not breaks(halves["a"], pair)]
    print(f"{len(pairs)} pairs, {len(quiet)} leave the model's requests alone, and {len(fit)} of them are right often enough")
    if not fit:
        # Something to go by: what the highest pair does.
        made = [row for row in other if offers(row, pairs[-1])]
        print(f"with {pairs[-1][0] / 100:.2f} and {pairs[-1][1] / 100:.2f}: {len(made)} offers for the {len(old)} requests the model handles")
        for row in made:
            print(f"  {row['text']}: {row['card']}")
        print(f"half a: {says(halves['a'], pairs[-1])}")
        sys.exit("No pair keeps to the rules, so the table may offer nothing. Take out words.bin and Rows::offer.")
    best = max(fit, key=lambda pair: (count(halves["a"], pair)[0], pair))
    print(f"half a with {best[0] / 100:.2f} and {best[1] / 100:.2f}: {says(halves['a'], best)}")
    print(f"requests the model handles: {sum(offers(row, best) for row in other)} offers for {len(old)}")
    if not only_a:
        print(f"half b: {says(halves['b'], best)}")
    if not only_a and breaks(halves["b"], best):
        best = (best[0] + UP, best[1])
        print(f"That breaks a rule, so the score goes up by 0.03. half b: {says(halves['b'], best)}")
    print(f"LOWEST_OFFER {best[0] / 100:.2f}, LEAD {best[1] / 100:.2f}")
    if count(halves["a"], best)[0] * 50 < len(halves["a"]):
        print("It is right for fewer than 2 in 100 requests of half a. Take out words.bin and Rows::offer.")


if __name__ == "__main__":
    main()
