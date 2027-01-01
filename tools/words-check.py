#!/usr/bin/env python3
"""Holds the phrases of the cards against the requests in train/ and against themselves.

    tools/words-check.py <binary>

It needs no model. First the cards read every labeled request in train/. Where
a card answers, its actions have to be the ones of the label. A card that takes
a request away with a question, or with a range, counts as wrong too. What is
right all the same is in RIGHT, each with a reason.

Then every `say` phrase is spelled out in up to SPELLED ways, and each has to
reach its own card. Then it is changed in three ways: a word more, a "don't" in
front, and the other way around. A changed one must not be a clear order for
the same card with the same values. It fails when one is.

Two kinds of change are right and left out. One is a word more that another
phrase of the card asks for, such as "show the bar again". The other is up for
down where a number says where it ends: "turn it down to 5" and "turn it up to
5" are the same.
"""
import importlib.util
import itertools
import json
import os
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

root = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(root / "train"))
import wire  # noqa: E402
from eval import same  # noqa: E402

spec = importlib.util.spec_from_file_location("everyday", root / "tools/everyday.py")
everyday = importlib.util.module_from_spec(spec)
spec.loader.exec_module(everyday)

LABELED = ["testset*.jsonl", "names-*.jsonl", "reminders.jsonl", "typos.jsonl"]

# A request, the card that is right, and why the label is not. Say what the card
# does that the label could not, such as opening an app. One that no longer
# differs from its label has to go, unless this binary does not have the card.
RIGHT = {
    "turn off wifi": ("net.wifi_off", "the label is from before Makase could turn Wi-Fi off"),
    "dark mode": ("theme.dark", "the card picks a theme, or says that this one is dark already"),
}
DOCK = "the card has the way of Omarchy 4.6, which shows a dock in more ways than the label knows"
STEP = "the label asks for a size, and the card takes one step"
OPEN = "the label is from before Makase could open things"
for card, why, requests in [
    ("dock.hide", DOCK, ["auto hide the dock", "make the dock auto-hide"]),
    ("dock.show", DOCK, ["stop hiding the dock", "keep the dock visible all the time", "stop hidng the dock"]),
    ("text.bigger", STEP, ["bigger text", "text bigger", "make text bigger", "biggger text", "text buigger", "make text bifger"]),
    ("text.smaller", STEP, ["smaller text", "smalleer text"]),
    ("open.app", OPEN, ["open firefox", "launch spotify", "start discord", "open spotify", "open slack"]),
    ("open.site", OPEN, ["open youtube"]),
    ("open.address", OPEN, ["go to github.com", "go to githyb.com"]),
    ("open.terminal", OPEN, ["open the terminal", "open the terminl"]),
    ("open.browser", OPEN, ["launch the browser", "launch the brlowser"]),
]:
    RIGHT.update({request: (card, why) for request in requests})

# What a card says for a switch, and what the label has for it.
TOGGLES = {f"{base} {way}": toggle.split(" ") for toggle, base, *ways in everyday.SWITCHES for way in ways}

# How many ways of one phrase are tried.
SPELLED = 20
# How many of MORE and of NOT each of them gets at least. They take turns, and
# every phrase meets them all. With every one on every way the step takes more
# than twice as long.
EACH = 2
# What stands in a slot. Each is there on the stand-in desktop.
FILLED = {
    "app": "firefox",
    "site": "youtube",
    "address": "example.org",
    "folder": "downloads",
    "theme": "tokyo night",
    "font": "hack nerd font",
    "text": "red shoes",
    "side": "left",
}
NUMBER = "5"
MORE = ["again", "twice", "when the song ends", "at 7", "every hour", "in the kitchen", "except this one", "or not"]
NOT = ["don't", "do not", "never"]
# Both ways. The first that is in a phrase is turned around.
OTHER = [
    ("turn on", "turn off"),
    ("switch on", "switch off"),
    ("on", "off"),
    ("enable", "disable"),
    ("unmute", "mute"),
    ("show", "hide"),
    ("up", "down"),
    ("louder", "quieter"),
    ("bigger", "smaller"),
    ("larger", "smaller"),
    ("brighter", "darker"),
    ("brighter", "dimmer"),
    ("increase", "decrease"),
    ("raise", "lower"),
    ("more", "less"),
    ("open", "close"),
    ("start", "stop"),
    ("next", "previous"),
    ("ahead", "back"),
    ("forward", "back"),
    ("dark", "light"),
    ("left", "right"),
    ("top", "bottom"),
    ("lock", "unlock"),
    ("pin", "unpin"),
    ("connect", "disconnect"),
    ("play", "pause"),
    ("maximize", "minimize"),
]
# Of these, the ones that mean the same when a number says where it ends.
STEPS = [("up", "down"), ("increase", "decrease"), ("raise", "lower")]


def toggled(action):
    """The command as the labels have it."""
    if action["type"] == "cmd":
        return dict(action, argv=TOGGLES.get(" ".join(action["argv"]), action["argv"]))
    return action


def agree(actions, label):
    left = list(label)
    for action in map(toggled, actions):
        match = next((other for other in left if action["type"] == other["type"] and same(action, other)), None)
        if match is None:
            return False
        left.remove(match)
    return not left


def read(binary, env, work, requests):
    """What the cards make of each request. Every processor reads a part of them."""
    size = max(200, -(-len(requests) // (os.cpu_count() or 1)))

    def some(start):
        asked = requests[start : start + size]
        path = Path(work) / f"requests-{start}"
        path.write_text("".join(request + "\n" for request in asked))
        run = subprocess.run([binary, "words", str(path)], capture_output=True, text=True, env=env)
        lines = [json.loads(line) for line in run.stdout.splitlines()]
        if run.returncode != 0 or [line["text"] for line in lines] != asked:
            raise RuntimeError(f"makase words failed: {run.stdout[-500:]}{run.stderr}")
        return lines

    with ThreadPoolExecutor() as pool:
        return list(itertools.chain.from_iterable(pool.map(some, range(0, len(requests), size))))


def answers(line):
    return bool(line["card"] or line["actions"] or line["which"] or line["out"])


def short(line):
    if line["which"]:
        return "asks: " + " or ".join(line["which"])
    values = ",".join(value["id"] for value in line["values"] or [])
    return line["out"] or f"{line['card'] or 'a list'} {values} {line['evidence']} {json.dumps(line['actions'])}"


def labeled(binary):
    """The requests of train/. Gives how many were read and answered, how many differ for a reason, and what is wrong."""
    groups = {}
    for path in sorted(itertools.chain.from_iterable((root / "train").glob(name) for name in LABELED)):
        for text in path.read_text().splitlines():
            if text.strip():
                row = json.loads(text)
                groups.setdefault((tuple(row["themes"]), tuple(row["fonts"])), []).append(row)
    rows = taken = 0
    wrong, used = [], set()
    for (themes, fonts), group in groups.items():
        with tempfile.TemporaryDirectory() as work:
            env = everyday.desktop(Path(work), themes, fonts)
            for row, line in zip(group, read(binary, env, work, [" ".join(row["request"].split()) for row in group])):
                rows += 1
                if not answers(line):
                    continue
                taken += 1
                if line["actions"] and agree(line["actions"], wire.parse(row["answer"])):
                    continue
                # An answer such as "that is a dark theme already" names no card.
                if row["request"] in RIGHT and (line["out"] or line["card"] == RIGHT[row["request"]][0]):
                    used.add(row["request"])
                else:
                    wrong.append(f"{row['request']!r}\n     label {row['answer']}\n     card  {short(line)}")
    printed = subprocess.run([binary, "cards"], capture_output=True, text=True, check=True).stdout.splitlines()
    known = {json.loads(line)["id"] for line in printed}
    stale = [request for request, (card, _) in RIGHT.items() if card in known and request not in used]
    wrong += [f"{request!r} is in RIGHT and no card differs from its label" for request in stale]
    return rows, taken, len(used), wrong


def lists(*texts):
    rows = [line.split("\t") for text in texts for line in text.splitlines() if line and not line.startswith("#")]
    return {row[0]: row[2] for row in rows if len(row) == 3 and row[1] == "list"}


def spelled(text, named, most, rng):
    """Ways to say a phrase, with its slots filled. See src/phrase.rs for the form."""

    def parts(text):
        for token in re.findall(r"\[[^\]]*\]|\([^)]*\)|\{[^}]*\}|<[^>]*>|[^\s\[\](){}<>]+", text):
            inside = token[1:-1]
            if token[0] == "<":
                yield from parts(named[inside])
            elif token[0] in "[(":
                yield [list(parts(way)) for way in inside.split("|")] + ([[]] if token[0] == "(" else [])
            elif token[0] == "{":
                yield FILLED.get(inside, NUMBER)
            else:
                yield token

    def one(some):
        out = []
        for part in some:
            out += [part] if isinstance(part, str) else one(rng.choice(part))
        return out

    whole = list(parts(text))
    ways = {}
    for _ in range(most * 4):
        ways.setdefault(" ".join(one(whole)))
    return list(ways)[:most]


def asks_for(text, named, word):
    """What a phrase fits that has this word in it, and not only in round brackets. None for another phrase."""
    if not re.search(rf"(?<![\w'-]){word}(?![\w'-])", re.sub(r"\([^)]*\)", " ", text)):
        return None

    def form(text):
        out = ""
        for token in re.findall(r"\[[^\]]*\]|\([^)]*\)|\{[^}]*\}|<[^>]*>|[^\s\[\](){}<>]+", text):
            inside = token[1:-1]
            if token[0] == "<":
                out += form(named[inside])
            elif token[0] in "[(":
                out += "(?:" + "|".join(map(form, inside.split("|"))) + ")" + "?" * (token[0] == "(")
            else:
                out += " " + re.escape(FILLED.get(inside, NUMBER) if token[0] == "{" else token)
        return out

    return re.compile(form(text))


def turned(request):
    """The request the other way around, in every way OTHER knows. What fills a slot is turned too."""
    ends = re.search(rf"\b(to|at) {NUMBER}\b", request)
    for pair in OTHER:
        if ends and pair in STEPS:
            continue
        for word, other in (pair, pair[::-1]):
            changed = re.sub(rf"(?<![\w'-]){word}(?![\w'-])", other, request)
            if changed != request:
                yield changed


def phrases(binary):
    """The phrases themselves. Gives how many ways were tried, changed and wrong."""
    rng = random.Random(7)
    folder = root / "src/data/phrases"
    shared = (folder / "shared.tsv").read_text()
    tries, wrong, skipped, asking = [], [], 0, {}
    for path in sorted(folder.glob("*.tsv")):
        text = path.read_text()
        named = lists(shared, text)
        for line in text.splitlines():
            columns = line.split("\t")
            if line.startswith("#") or len(columns) != 3 or columns[1] != "say":
                continue
            ways = spelled(columns[2], named, SPELLED, rng)
            tries += [(columns[0], "{text}" in columns[2], len(ways), request) for request in ways]
            for word in MORE:
                if form := asks_for(columns[2], named, word):
                    asking.setdefault((columns[0], word), []).append(form)
    with tempfile.TemporaryDirectory() as work:
        env = everyday.desktop(Path(work))
        lines = read(binary, env, work, [request for *_, request in tries]) if tries else []
        # By what is asked, so that none is read twice.
        changed = {}
        turns = {id(words): itertools.cycle(words) for words in (MORE, NOT)}

        def some(words, ways):
            return itertools.islice(turns[id(words)], max(EACH, -(-len(words) // ways)))

        for (card, is_open, ways, request), line in zip(tries, lines):
            if line["out"]:
                # It cannot run on this desktop, such as text that is as big as it gets.
                skipped += 1
            elif line["card"] != card or line["evidence"] != "whole":
                wrong.append(f"{request!r} is said for {card} and reads as {short(line) if answers(line) else 'nothing'}")
            else:
                others = [f"{word} {request}" for word in some(NOT, ways)] + list(turned(request))
                # Words behind an open text are more of the text.
                for word in [] if is_open else some(MORE, ways):
                    other = f"{request} {word}"
                    if not any(form.fullmatch(f" {other}") for form in asking.get((card, word), [])):
                        others.append(other)
                for other in others:
                    changed.setdefault((other, card), (request, line))
        again = read(binary, env, work, [other for other, _ in changed]) if changed else []
    for ((other, _), (request, before)), line in zip(changed.items(), again):
        if line["evidence"] == "whole" and (line["card"], line["values"]) == (before["card"], before["values"]):
            wrong.append(f"{other!r} is still a clear order for {line['card']}, as {request!r} is")
    return len(tries), skipped, len(changed), wrong


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    binary = str(Path(sys.argv[1]).resolve())
    rows, taken, right, wrong = labeled(binary)
    for line in wrong:
        print(f"  WRONG {line}")
    print(f"labeled requests: the cards answer {taken} of {rows}, {len(wrong)} wrong, {right} differ for a reason")
    tried, skipped, changed, more = phrases(binary)
    for line in more:
        print(f"  WRONG {line}")
    print(f"phrases: {tried} spelled out, {skipped} of them cannot run on the stand-in desktop, {changed} changed, {len(more)} wrong")
    sys.exit(1 if wrong or more else 0)


if __name__ == "__main__":
    main()
