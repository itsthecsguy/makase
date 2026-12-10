"""Step 3. Turns verified requests into training rows.

Each row is {"themes", "fonts", "request", "answer"}. The theme and font lists
change from row to row, so the model has to read the list in front of it. Some
rows ask for a theme or font that is not in the list. Some join two or three
requests, and their answer holds every action, one per line. Four or more get
a handoff.
"""

import collections
import json
import os
import pathlib
import random
import re

import hints
import more
import plain
import prompt
import spec
import wire

DATA = pathlib.Path(__file__).parent / "data"
MISSING_THEME = wire.render(wire.handoff("That theme is not installed."))
MISSING_FONT = wire.render(wire.handoff("That font is not installed."))
TOO_MANY = wire.render(wire.handoff("Makase makes up to three changes at a time."))
# Things people type that name no setting. Written by hand: asked for these,
# the teacher describes the typing ("enter a question mark") instead of doing it.
VAGUE = wire.render(wire.ask("What would you like to change?"))
NOTHING = """hello|hi|hey|hey there|yo|sup|hello?|hi makase|good morning|help|help me|help please|?|??|test|testing|test 123|ok|okay|k|
asdf|asdfgh|qwerty|aaa|sdfsdf|jkl|x|.|...|hmm|um|uh|idk|settings|options|preferences|config|configure|customize|menu|
what can you do|what can you do?|what do you do|what is this|what's this|how does this work|what can i ask|what can i change|
commands|list commands|show me what you can do|anything|something|whatever|surprise me|do something|do it|go|yes|no|
please|thanks|thank you|nice|cool|make it better|make it nicer|make it look good|fix it|fix this|it's broken|something is off|
change it|change something|change things|improve my desktop|i'm bored|tweak|tweak things|setup|set up|personalize|
make my desktop pretty|make this look cool|make it pop|i don't like how this looks|this looks bad|ugly|it looks weird|
new look|fresh look|different|other|more|less|again|undo that thing|nevermind|never mind|cancel|stop|wait|what|why|how|
hola|bonjour|hallo|ciao|good evening|is this thing on|anyone there|are you there|ping|hello world|hey you|can you help me""".replace("\n", "").split("|")
# Questions that sit right next to a plain command ("volume" beside "volume
# down"). Too many of them and the model asks when it should act.
ROOMY = ("volume", "brightness", "restart")
JOINERS = [" and ", " and ", " and then ", ", then ", " and also ", ", ", "; ", " then ", " & ", " plus "]


def reminder_answer(request, minutes, task):
    """The message is copied from the request as the user typed it."""
    at = request.lower().find(task.lower())
    if at < 0:
        return None
    return wire.render(wire.cmd("reminder", minutes, request[at:at + len(task)]))


def copied(request, name):
    """`name` as the request spells it, or None if it is not there."""
    at = request.lower().find(name.lower())
    return request[at:at + len(name)] if at >= 0 else None


def answer_for(item, request):
    """The item's answer for this request. Some answers copy a name out of the request as typed."""
    if "reminder" in item:
        return reminder_answer(request, *item["reminder"])
    if "media" in item:
        span = copied(request, item["media"])
        return span and wire.render(wire.cmd("theme", "bg", "set", span))
    if "link" in item:
        span = copied(request, item["link"])
        address = span and hints.url(span)
        return address and wire.render(wire.cmd("theme", "install", address))
    return item["answer"]


INSTALLS = re.compile(r"inst|intsa|isnta|istal|insat|add|get|download|set ?up|grab|fetch|put|obtain|acquire", re.IGNORECASE)
REMOVES = re.compile(r"remov|uninst|unins|delet|rid of|drop|purge|eras|wipe|unistal|remvoe|trash|ditch|nuke", re.IGNORECASE)


def says_the_verb(key, request):
    """A request to install or remove a listed app has to say so.

    The teacher sometimes wrote "set the font to Fira Code" for the menu entry
    that installs Fira Code, and those rows teach the wrong command.
    """
    route = key[len("menu."):]
    if not key.startswith("menu.") or route in more.ROUTE_DESC or ".named." in key:
        return True
    return bool((INSTALLS if route.startswith("install.") else REMOVES).search(request))


def like(found, new):
    """`new` written the way `found` was: lowercase stays lowercase."""
    if found.islower():
        return new.lower()
    if found.isupper() and len(found) > 3:
        return new.upper()
    return new


def swap(request, old, new):
    """`request` with the name `old` replaced by `new`, or None if `old` is not in it as a whole name."""
    match = re.search(r"(?<![A-Za-z0-9])" + re.escape(old) + r"(?![A-Za-z0-9])", request, re.IGNORECASE)
    if not match:
        return None
    return request[: match.start()] + like(match.group(0), new) + request[match.end():]


def needs(answer):
    """The themes and fonts an answer names. They have to be in its row's lists."""
    themes, fonts = [], []
    for action in wire.parse(answer) or []:
        argv = action.get("argv") or (action["target"]["value"] if action["type"] == "bind" and action["target"]["kind"] == "run" else [])
        if argv[:2] in (["theme", "set"], ["theme", "remove"]):
            themes.append(argv[2])
        if argv[:2] == ["font", "set"]:
            fonts.append(argv[2])
    return themes, fonts


def lists_for(rng, answer):
    """Theme and font lists a machine might report that hold everything the answer names."""
    wanted_themes, wanted_fonts = needs(answer)
    themes, fonts = spec.sample_lists(rng, theme=wanted_themes[0] if wanted_themes else None, font=wanted_fonts[0] if wanted_fonts else None)
    themes = sorted(set(themes) | set(wanted_themes), key=str.lower)
    fonts = sorted(set(fonts) | set(wanted_fonts), key=str.lower)
    return themes, fonts


def rule_of(argv):
    """The policy rule a command falls under, as its words."""
    for n in range(len(argv), 0, -1):
        if " ".join(argv[:n]) in spec.RULES:
            return " ".join(argv[:n])
    return " ".join(argv)


def slots(actions):
    """What each action touches. Two actions on one slot in a single request make no sense together."""
    out = []
    for action in actions:
        kind = action["type"]
        if kind == "cmd":
            out.append("cmd:" + rule_of(action["argv"]))
        elif kind == "set":
            out.append("set:" + action["key"])
        elif kind in ("bind", "unbind"):
            out.append("keys:" + action["keys"])
        else:
            out.append("start:" + action["program"])
    return out


def family(actions):
    first = actions[0]
    return "bind." + first["target"]["kind"] if first["type"] == "bind" else first["type"]


SYLLABLES = "ka lo mi ra te vo zu fi no be ri sta dex plu mor tan vel qui zen gro flux bit nova pix orb lum sky tra del son ark neo cy ver ix".split()
TLDS = ["com", "com", "com", "io", "dev", "app", "org", "net", "co", "so", "xyz", "cloud", "ai", "tech", "me"]
HOSTS = ["", "", "", "app.", "my.", "dashboard.", "portal.", "admin.", "docs.", "mail."]
PATHS = ["", "", "", "", "/inbox", "/dashboard", "/board", "/docs", "/login", "/home", "/week", "/projects", "/status"]


def made_up(rng):
    return "".join(rng.choice(SYLLABLES) for _ in range(rng.randint(2, 3)))


def renamed(example, item, rng):
    """The same shortcut request aimed at a different app or site.

    The pools the teacher wrote for are small, and a model trained only on
    them answers an unknown name with the nearest one it knows. Swapping in a
    few hundred other names teaches it to copy what the request says.
    """
    if "swap" in item:
        # Start at login, pin to the dock: the program is the name in lowercase.
        name = rng.choice(spec.MORE_APPS) if rng.random() < 0.8 else made_up(rng).capitalize()
        request = swap(example["request"], item["swap"][0], name)
        if not request:
            return None
        action = wire.parse(example["answer"])[0]
        if action["type"] == "start":
            answer = wire.start(name.lower())
        else:
            answer = wire.cmd(*action["argv"][:-1], name.lower())
        return {"request": request, "answer": wire.render(answer), "key": item["family"] + ".renamed"}
    if "media" in item:
        new = plain.made_file(rng)
        request = swap(example["request"], item["media"], new)
        answer = request and answer_for({"media": new}, request)
        return answer and {"request": request, "answer": answer, "key": "bg.renamed"}
    if "link" in item:
        new = plain.made_repo(rng)
        request = swap(example["request"], item["link"], new)
        answer = request and answer_for({"link": new}, request)
        return answer and {"request": request, "answer": answer, "key": "themeinstall.renamed"}
    if "target" not in item:
        return None
    kind, _, value = item["target"]
    action = wire.parse(example["answer"])[0]
    label = action["label"]
    if kind == "launch":
        roll = rng.random()
        name = rng.choice(spec.MORE_APPS) if roll < 0.75 else made_up(rng).capitalize()
        target = name.lower()
    elif kind == "tui":
        name = target = rng.choice(spec.MORE_TUIS)
    elif kind == "webapp" and item.get("must"):
        word = made_up(rng)
        target = f"https://{rng.choice(HOSTS)}{word}.{rng.choice(TLDS)}{rng.choice(PATHS)}"
        request = swap(example["request"], value, target)
        if not request:
            return None
        return {"request": request, "answer": wire.render(wire.bind(action["keys"], word.capitalize(), kind, target)), "key": "bind.renamed"}
    elif kind == "webapp":
        name, target = rng.choice(spec.MORE_SITES)
    else:
        return None
    request = swap(example["request"], label, name)
    if not request:
        return None
    return {"request": request, "answer": wire.render(wire.bind(action["keys"], name, kind, target)), "key": "bind.renamed"}


def tidy(request, rng):
    """A share of requests lose their capitals or closing punctuation, as typed text does."""
    if rng.random() < 0.3:
        request = request.rstrip(".!")
    if rng.random() < 0.15:
        request = request.lower()
    return request.strip()


def main():
    # union.py builds again with other seeds. 11 is the build every model started from.
    rng = random.Random(int(os.environ.get("BUILD_SEED", 11)))
    items = {item["key"]: item for item in spec.items()}
    rows = [json.loads(line) for line in (DATA / "verified.jsonl").read_text().splitlines()]
    kept = [r for r in rows if r["ok"] and r["key"] in items]
    print(f"{len(rows)} written, {len(kept)} passed the round trip ({100 * len(kept) / max(1, len(rows)):.1f}%)")

    # One request text may stand for one answer only. Anything else is dropped whole.
    examples, claims = [], collections.defaultdict(set)
    crowd = collections.Counter()
    rng.shuffle(kept)
    for row in kept:
        item = items[row["key"]]
        if item["kind"] == "ask" and item["group"] == "vague" and item["topic"].split()[0] in ("types", "says"):
            continue
        request = tidy(row["request"], rng)
        answer = answer_for(item, request)
        if not answer or len(request) < 2:
            continue
        if not spec.keys_named(request, item) or not says_the_verb(row["key"], request):
            continue
        if item["kind"] == "ask" and item["group"] in ROOMY:
            crowd[item["group"]] += 1
            if crowd[item["group"]] > 90:
                continue
        examples.append({"request": request, "answer": answer, "key": row["key"]})
        claims[request.lower()].add(answer)
    for text in NOTHING:
        examples.append({"request": text, "answer": VAGUE, "key": "ask.vague.typed"})
        claims[text.lower()].add(VAGUE)
    # The hand tests stay out of training, whoever wrote the row.
    held_out = set()
    for path in sorted(pathlib.Path(__file__).parent.glob("testset*.jsonl")):
        held_out |= {json.loads(line)["request"].lower() for line in path.read_text().splitlines()}
    for key, text, answer in plain.rows(rng, held_out):
        hand = answer is None or key == "typed"
        answer = answer or items[key]["answer"]
        examples.append({"request": text, "answer": answer, "key": key, "hand": hand})
        claims[text.lower()].add(answer)
    for example in list(examples):
        item = items.get(example["key"], {})
        copies = 0
        if "target" in item:
            copies = 2 if item.get("must") or item["target"][0] in ("launch", "tui") else 1
        elif "swap" in item or "link" in item:
            copies = 3
        elif "media" in item:
            copies = 2
        for _ in range(copies):
            other = renamed(example, item, rng)
            if other:
                examples.append(other)
                claims[other["request"].lower()].add(other["answer"])
    clash = {text for text, answers in claims.items() if len(answers) > 1}
    seen, unique = set(), []
    for example in examples:
        text = example["request"].lower()
        if text in clash or text in seen or text in held_out:
            continue
        seen.add(text)
        unique.append(example)
    print(f"{len(examples) - len(unique)} dropped as repeats, clashes or hand test rows ({len(clash)} clashing texts)")
    # The binary only lets a keybinding copy its app name or typed-out address
    # from the request. A row that asks for anything else can never be right.
    kept = [e for e in unique if hints.reachable(prompt.request(e["request"]), e["answer"])]
    print(f"{len(unique) - len(kept)} rows dropped because the request does not spell out the answer")
    unique = kept

    out = []
    for example in unique:
        themes_needed, fonts_needed = needs(example["answer"])
        theme = themes_needed[0] if themes_needed else None
        font = fonts_needed[0] if fonts_needed else None
        # A name has to be read off the list in front of it, so rows that name a theme or font come three
        # times, each with other lists. Questions and refusals come twice: there are few of them.
        times = 3 if theme or font else 2 if example["key"].startswith(("ask.", "handoff.")) else 1
        for _ in range(times):
            if theme and len(themes_needed) == 1 and "\n" not in example["answer"] and rng.random() < 0.15:
                themes, fonts = spec.sample_lists(rng, no_theme=theme)
                out.append({"themes": themes, "fonts": fonts, "request": example["request"], "answer": MISSING_THEME, "key": "missing.theme"})
            elif font and "\n" not in example["answer"] and rng.random() < 0.22:
                themes, fonts = spec.sample_lists(rng, no_font=font)
                out.append({"themes": themes, "fonts": fonts, "request": example["request"], "answer": MISSING_FONT, "key": "missing.font"})
            else:
                themes, fonts = lists_for(rng, example["answer"])
                out.append({"themes": themes, "fonts": fonts, "request": example["request"], "answer": example["answer"], "key": example["key"]})

    # Two or three real requests in one line. The answer is every action, in order.
    parts = []
    for example in unique:
        actions = wire.parse(example["answer"])
        if any(wire.is_talk(a) for a in actions) or len(example["request"].split()) > 10:
            continue
        parts.append({**example, "actions": actions, "slots": slots(actions), "family": family(actions), "words": len(example["request"].split())})
    by_family = collections.defaultdict(list)
    for part in parts:
        by_family[part["family"]].append(part)
    families = sorted(by_family)
    short = [p for p in parts if p["words"] <= 5]
    tiny = [p for p in parts if p["words"] <= 2]
    # The everyday short commands written by hand: louder, mute, lock the screen.
    common = [p for p in parts if p.get("hand") and p["words"] <= 4]

    def draw(n):
        roll = rng.random()
        if roll < 0.12:
            # "lock and mute", "louder, brighter".
            return rng.sample(tiny, n)
        if roll < 0.3:
            # "mute and lock the screen".
            return rng.sample(common, n) if roll < 0.22 else [rng.choice(common)] + rng.sample(short, n - 1) if roll < 0.26 else rng.sample(short, n - 1) + [rng.choice(common)]
        roll = rng.random()
        if roll < 0.3:
            # People chain changes of one kind: two remaps, two settings.
            return rng.sample(by_family[rng.choice(families)], n)
        if roll < 0.55:
            return [rng.choice(by_family[rng.choice(families)]) for _ in range(n)]
        return rng.sample(short if roll < 0.85 else parts, n)

    made = collections.Counter()
    for n, wanted in ((2, 17000), (3, 6500), (4, 1500), (5, 500)):
        for _ in range(wanted * 2):
            if made[n] >= wanted:
                break
            picked = draw(n)
            total = sum(len(p["actions"]) for p in picked)
            taken = [slot for p in picked for slot in p["slots"]]
            if len(set(taken)) < len(taken) or (n <= 3 and total > wire.MAX_ACTIONS):
                continue
            # A reminder's message runs to the end of its request, so it can only come last.
            if any(p["actions"][0]["argv"][:1] == ["reminder"] and len(p["actions"][0]["argv"]) == 3 for p in picked[:-1] if p["actions"][0]["type"] == "cmd"):
                continue
            text = picked[0]["request"].rstrip(".!?")
            # Three or more often come as a list: "a, b and c".
            listed = n > 2 and rng.random() < 0.4
            for i, p in enumerate(picked[1:], 1):
                tail = p["request"] if i == len(picked) - 1 else p["request"].rstrip(".!?")
                first = tail.split()[0]
                if rng.random() < 0.6 and first.strip(hints.MEDIA_EDGE + ".:") not in p["answer"]:
                    tail = tail[0].lower() + tail[1:]
                if listed:
                    joiner = ", " if i < len(picked) - 1 else rng.choice([" and ", " and ", ", and ", " and then "])
                else:
                    joiner = ", " if n > 2 and i < len(picked) - 1 and rng.random() < 0.5 else rng.choice(JOINERS)
                text += joiner + tail
            answer = "\n".join(p["answer"] for p in picked) if n <= 3 else TOO_MANY
            if text.lower() in seen or text.lower() in held_out or len(text) > 300 or not hints.reachable(prompt.request(text), answer):
                continue
            seen.add(text.lower())
            themes, fonts = lists_for(rng, answer)
            out.append({"themes": themes, "fonts": fonts, "request": text, "answer": answer, "key": f"multi.{n}"})
            made[n] += 1

    rng.shuffle(out)
    held = max(300, len(out) // 30)
    # A request that comes several times goes to one side whole.
    held_texts = {row["request"] for row in out[:held]}
    val = [row for row in out if row["request"] in held_texts]
    train = [row for row in out if row["request"] not in held_texts]
    for name, part in (("train", train), ("val", val)):
        with (DATA / f"{name}.jsonl").open("w") as f:
            for row in part:
                f.write(json.dumps(row, ensure_ascii=False) + "\n")
    counts = collections.Counter(".".join(row["key"].split(".")[:2]) if row["key"].startswith(("multi", "typed")) else row["key"].split(".")[0] for row in out)
    print(f"{len(train)} train rows, {len(val)} val rows")
    for kind, n in counts.most_common():
        print(f"  {kind:10} {n}")
    answers = collections.Counter(row["answer"] for row in out)
    print(f"{len(answers)} different answers. Most common:")
    for answer, n in answers.most_common(8):
        print(f"  {n:5} {answer}")


if __name__ == "__main__":
    main()
