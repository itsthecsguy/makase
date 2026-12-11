"""The short form the model writes. Mirrors src/wire.rs.

A reply is one to three actions, one per line. A question or a handoff is
always the whole reply. tests/fixtures/wire.json pins this file to the Rust
side. Run this file to check it.

There are two forms. Wire version 1 is JSON, and every training file stores
its answers that way. Wire version 2 is the compact form: a letter for the
kind of action, then the same words with the quotes, brackets and field names
gone. A question or a reason goes by its place in policy.json, and a label the
binary can fill in is left out. `render_v2` and `parse_v2` turn actions into
it and back, and tests/fixtures/wire_v2.json pins them to the Rust side.
"""

import json
from pathlib import Path

POLICY = json.loads((Path(__file__).resolve().parent / "policy.json").read_text())

KINDS = ("omarchy", "launch", "webapp", "tui", "menu", "panel")
# Targets that name themselves, so the reply carries no label for them.
BARE = ("key", "do", "run")
MAX_ACTIONS = 3


def _s(text):
    return json.dumps(text, ensure_ascii=False)


def cmd(*argv):
    return {"type": "cmd", "argv": [str(a) for a in argv]}


def bind(keys, label, kind, value):
    assert kind in KINDS, kind
    return {"type": "bind", "keys": keys, "label": label, "target": {"kind": kind, "value": value}}


def remap(keys, chord):
    """`keys` presses `chord` instead."""
    return {"type": "bind", "keys": keys, "label": "", "target": {"kind": "key", "value": chord}}


def do(keys, name):
    """`keys` runs a window manager action such as close-window."""
    return {"type": "bind", "keys": keys, "label": "", "target": {"kind": "do", "value": name}}


def run(keys, *argv):
    """`keys` runs an allowlisted Omarchy command."""
    return {"type": "bind", "keys": keys, "label": "", "target": {"kind": "run", "value": [str(a) for a in argv]}}


def unbind(keys):
    return {"type": "unbind", "keys": keys}


def setting(key, to):
    return {"type": "set", "key": key, "to": str(to)}


def start(program):
    return {"type": "start", "program": program}


def ask(question):
    return {"type": "ask", "question": question}


def handoff(reason):
    return {"type": "handoff", "reason": reason}


def render_one(action):
    kind = action["type"]
    if kind == "cmd":
        return "[" + ",".join(_s(a) for a in action["argv"]) + "]"
    if kind == "ask":
        return '{"ask":' + _s(action["question"]) + "}"
    if kind == "handoff":
        return '{"handoff":' + _s(action["reason"]) + "}"
    if kind == "unbind":
        return '{"unbind":' + _s(action["keys"]) + "}"
    if kind == "set":
        return '{"set":%s,"to":%s}' % (_s(action["key"]), _s(action["to"]))
    if kind == "start":
        return '{"start":' + _s(action["program"]) + "}"
    if kind == "bind":
        target = action["target"]
        if target["kind"] == "run":
            return '{"bind":%s,"run":[%s]}' % (_s(action["keys"]), ",".join(_s(a) for a in target["value"]))
        if target["kind"] in BARE:
            return '{"bind":%s,"%s":%s}' % (_s(action["keys"]), target["kind"], _s(target["value"]))
        return '{"bind":%s,"label":%s,"%s":%s}' % (
            _s(action["keys"]),
            _s(action["label"]),
            target["kind"],
            _s(target["value"]),
        )
    raise ValueError(kind)


def render(actions):
    """Wire text for one action or a list of them."""
    if isinstance(actions, dict):
        return render_one(actions)
    return "\n".join(render_one(a) for a in actions)


def _strings(value):
    return isinstance(value, list) and all(isinstance(w, str) for w in value)


def parse_one(line):
    """One line of wire text back to an action, or None if it is not one."""
    try:
        value = json.loads(line)
    except ValueError:
        return None
    if _strings(value):
        return cmd(*value)
    if not isinstance(value, dict) or not all(isinstance(v, str) or (k == "run" and _strings(v)) for k, v in value.items()):
        return None
    names = list(value)
    if names == ["ask"]:
        return ask(value["ask"])
    if names == ["handoff"]:
        return handoff(value["handoff"])
    if names == ["unbind"]:
        return unbind(value["unbind"])
    if names == ["start"]:
        return start(value["start"])
    if sorted(names) == ["set", "to"]:
        return setting(value["set"], value["to"])
    if "bind" not in value:
        return None
    if len(value) == 2:
        for kind in BARE:
            if kind in value and isinstance(value[kind], list) == (kind == "run"):
                return {"type": "bind", "keys": value["bind"], "label": "", "target": {"kind": kind, "value": value[kind]}}
        return None
    kinds = [k for k in value if k in KINDS]
    if len(value) == 3 and "label" in value and len(kinds) == 1:
        return bind(value["bind"], value["label"], kinds[0], value[kinds[0]])
    return None


def is_talk(action):
    return action["type"] in ("ask", "handoff")


def parse(wire):
    """Wire text back to a list of actions, or None if it is not a reply."""
    lines = wire.strip().split("\n")
    if len(lines) > MAX_ACTIONS:
        return None
    actions = [parse_one(line.strip()) for line in lines]
    if any(a is None for a in actions):
        return None
    if len(actions) > 1 and any(is_talk(a) for a in actions):
        return None
    return actions


# Wire version 2, the compact form.

_RULES = POLICY["rules"]
_ROUTES = [route for route, _, _ in POLICY["routes"]]
_SETTINGS = [setting["key"] for setting in POLICY["settings"]]
_MENU_RULE = next(i for i, rule in enumerate(_RULES) if [a["kind"] for a in rule["args"]] == ["route"])
_SITES = {(label, url): slug for slug, label, url in POLICY["webapps"]}
_SLUGS = {slug: (label, url) for slug, label, url in POLICY["webapps"]}
_LABELS = {
    "omarchy": dict(zip(POLICY["launchers"], POLICY["launcher_labels"])),
    "menu": dict(zip(POLICY["menus"], POLICY["menu_labels"])),
    "panel": dict(zip(POLICY["panels"], POLICY["panel_labels"])),
}
_LETTER = {"omarchy": "o", "launch": "l", "tui": "t", "webapp": "w", "menu": "m", "panel": "p"}
_KIND = {letter: kind for kind, letter in _LETTER.items()}
# Values that may hold spaces. One of these takes the rest of the line.
_REST = ("listed", "free", "media")


def _site(link):
    """The name part of a host: `acme` in `https://app.acme.io/board`. As hints::site."""
    if not link.startswith("https://"):
        return None
    host = link[8:]
    for stop in "/?#":
        host = host.split(stop)[0]
    labels = host.split(".")
    n = len(labels)
    if n < 2:
        return None
    at = n - 3 if n >= 3 and labels[n - 2] in ("co", "com", "org", "net", "ac", "gov", "edu") else n - 2
    return labels[at]


def _capital(word):
    first = word[:1]
    return (first.upper() if first.isascii() else first) + word[1:]


def default_label(kind, value):
    """The label a binding gets when the reply names none. As bind::default_label."""
    if kind in _LABELS:
        return _LABELS[kind].get(value)
    if kind == "launch":
        return _capital(value) if value else None
    if kind == "tui":
        return value or None
    if kind == "webapp":
        site = _site(value)
        return _capital(site) if site is not None else None
    return None


def _host_label(link):
    """The label for a web address whose host has no dot, such as https://localhost:3000. As wire::host_label."""
    host = link[len("https://"):]
    for mark in "/?#:":
        host = host.split(mark, 1)[0]
    return _capital(host) if host and "." not in host else None


def _find(argv):
    """The rule with the longest leading words that match. As policy::find."""
    best = None
    for at, rule in enumerate(_RULES):
        prefix = rule["prefix"]
        if argv[: len(prefix)] == prefix and (best is None or len(prefix) > len(_RULES[best]["prefix"])):
            best = at
    return best


def _keys_v2(keys):
    return keys.replace(" + ", "+")


def _keys_from_v2(keys):
    return " + ".join(keys.split("+")) if keys and " " not in keys else None


def _index(text, size):
    plain = 0 < len(text) <= 4 and text.isascii() and text.isdigit() and (text == "0" or not text.startswith("0"))
    return int(text) if plain and int(text) < size else None


def _command_v2(argv):
    at = _find(argv)
    if at is None:
        return None
    rule = _RULES[at]
    args = argv[len(rule["prefix"]) :]
    if len(args) > len(rule["args"]):
        return None
    if at == _MENU_RULE:
        return "M " + args[0] if args and args[0] in _ROUTES else None
    out = "C " + " ".join(rule["prefix"])
    for i, (value, spec) in enumerate(zip(args, rule["args"])):
        last = i + 1 == len(rule["args"])
        if not value or "\n" in value or (" " in value and not (last and spec["kind"] in _REST)):
            return None
        out += " " + value
    # A value that begins like the rest of a longer rule would read back as that rule.
    return out if _parse_command_v2(out) == argv else None


def _parse_command_v2(text):
    if text.startswith("M "):
        return _RULES[_MENU_RULE]["prefix"] + [text[2:]] if text[2:] in _ROUTES else None
    if not text.startswith("C "):
        return None
    # The rule with the most leading words, as policy::find picks it.
    at, lead = None, ""
    for i, rule in enumerate(_RULES):
        words = " ".join(rule["prefix"])
        if (text[2:] == words or text[2:].startswith(words + " ")) and (at is None or len(rule["prefix"]) > len(_RULES[at]["prefix"])):
            at, lead = i, words
    if at is None or at == _MENU_RULE:
        return None
    rule = _RULES[at]
    argv = list(rule["prefix"])
    space, values = text[2 + len(lead) : 3 + len(lead)], text[3 + len(lead) :]
    if space:
        n = len(rule["args"])
        if n == 0:
            return None
        pieces = values.split(" ", n - 1)
        for i, piece in enumerate(pieces):
            rest = i + 1 == n and rule["args"][i]["kind"] in _REST
            if not piece or (" " in piece and not rest) or piece != piece.strip(" "):
                return None
            argv.append(piece)
    return argv


def render_one_v2(action):
    """The compact form of one action, or None if it has none."""
    kind = action["type"]
    if kind == "cmd":
        return _command_v2(action["argv"])
    if kind == "ask":
        return "Q%d" % POLICY["questions"].index(action["question"]) if action["question"] in POLICY["questions"] else None
    if kind == "handoff":
        return "H%d" % POLICY["reasons"].index(action["reason"]) if action["reason"] in POLICY["reasons"] else None
    if kind == "unbind":
        return "U " + _keys_v2(action["keys"])
    if kind == "set":
        return "S %s %s" % (action["key"], action["to"]) if action["key"] in _SETTINGS else None
    if kind == "start":
        return "A " + action["program"]
    if kind != "bind":
        raise ValueError(kind)
    keys, target, label = _keys_v2(action["keys"]), action["target"], action["label"]
    value = target["value"]
    if target["kind"] == "key":
        return "Bk %s|%s" % (keys, _keys_v2(value))
    if target["kind"] == "do":
        return "Bd %s|%s" % (keys, value) if value in POLICY["do"] else None
    if target["kind"] == "run":
        command = _command_v2(value)
        return None if command is None else "Br %s|%s" % (keys, command)
    if target["kind"] == "webapp" and (label, value) in _SITES:
        return "Bw %s|%s" % (keys, _SITES[(label, value)])
    shown = value
    if target["kind"] == "panel" and value in POLICY["panels"] and value.startswith("omarchy."):
        shown = value[len("omarchy.") :]
    if not shown or "|" in shown or "\n" in shown or "\n" in label:
        return None
    letter = _LETTER[target["kind"]]
    if default_label(target["kind"], value) == label:
        return "B%s %s|%s" % (letter, keys, shown)
    return "B%s %s|%s|%s" % (letter, keys, shown, label)


def render_v2(actions):
    """Compact text for one action or a list of them, or None if one has no compact form."""
    if isinstance(actions, dict):
        return render_one_v2(actions)
    lines = [render_one_v2(a) for a in actions]
    return None if any(line is None for line in lines) else "\n".join(lines)


def _parse_bind_v2(letter, rest):
    keys, bar, rest = rest.partition("|")
    keys = _keys_from_v2(keys)
    if not bar or keys is None:
        return None
    bare = lambda kind, value: {"type": "bind", "keys": keys, "label": "", "target": {"kind": kind, "value": value}}
    if letter == "k":
        chord = _keys_from_v2(rest)
        return None if chord is None else bare("key", chord)
    if letter == "d":
        return bare("do", rest) if rest in POLICY["do"] else None
    if letter == "r":
        argv = _parse_command_v2(rest)
        return None if argv is None else bare("run", argv)
    if letter not in _KIND:
        return None
    value, bar, label = rest.partition("|")
    label = label if bar else None
    if not value:
        return None
    kind = _KIND[letter]
    if kind == "panel" and "omarchy." + value in POLICY["panels"]:
        value = "omarchy." + value
    if kind == "webapp" and not value.startswith("https://"):
        if value not in _SLUGS:
            return None
        known, link = _SLUGS[value]
        return bind(keys, known if label is None else label, "webapp", link)
    if label is None:
        label = default_label(kind, value)
    if label is None and kind == "webapp":
        label = _host_label(value)
    return None if label is None else bind(keys, label, kind, value)


def parse_one_v2(line):
    """One line of compact text back to an action, or None if it is not one."""
    first, rest = line[:1], line[1:]
    if first in ("C", "M"):
        argv = _parse_command_v2(line)
        return None if argv is None else cmd(*argv)
    if first == "S":
        key, space, to = rest[1:].partition(" ")
        return setting(key, to) if rest.startswith(" ") and key in _SETTINGS and to else None
    if first == "Q":
        at = _index(rest, len(POLICY["questions"]))
        return None if at is None else ask(POLICY["questions"][at])
    if first == "H":
        at = _index(rest, len(POLICY["reasons"]))
        return None if at is None else handoff(POLICY["reasons"][at])
    if first == "U":
        keys = _keys_from_v2(rest[1:]) if rest.startswith(" ") else None
        return None if keys is None else unbind(keys)
    if first == "A":
        program = rest[1:] if rest.startswith(" ") else ""
        return start(program) if program and " " not in program else None
    if first == "B" and rest[1:2] == " ":
        return _parse_bind_v2(rest[:1], rest[2:])
    return None


def parse_v2(text):
    """Compact text back to a list of actions, or None if it is not a reply."""
    lines = text.strip("\n\r").split("\n")
    if len(lines) > MAX_ACTIONS:
        return None
    actions = [parse_one_v2(line) for line in lines]
    if any(a is None for a in actions):
        return None
    if len(actions) > 1 and any(is_talk(a) for a in actions):
        return None
    return actions


def to_v2(answer):
    """An answer stored in the JSON form, in the compact form. None if it has none."""
    actions = parse(answer)
    return None if actions is None else render_v2(actions)


def _without_made_labels(actions):
    """The binary fills in a label for a target that names itself. This side leaves it empty."""
    out = []
    for action in actions:
        if action["type"] == "bind" and action["target"]["kind"] in BARE:
            action = {**action, "label": ""}
        out.append(action)
    return out


if __name__ == "__main__":
    fixture = Path(__file__).resolve().parent.parent / "tests/fixtures/wire.json"
    pairs = json.loads(fixture.read_text())
    for pair in pairs:
        assert render(pair["actions"]) == pair["wire"], pair
        assert parse(pair["wire"]) == _without_made_labels(pair["actions"]), pair
    for bad in ["", '["bar",3]', '{"ask":"x","handoff":"y"}', '{"bind":"SUPER + E","exec":"rm"}', '{"set":"a","to":5}',
                '["toggle","bar"]\n{"ask":"x"}', "\n".join(['["toggle","bar"]'] * 4)]:
        assert parse(bad) is None, bad
    print(f"wire.py matches {len(pairs)} fixture pairs")

    compact = json.loads((fixture.parent / "wire_v2.json").read_text())
    tables = compact["tables"]
    # Questions and reasons are written by number, so their order is pinned. The rest go by name.
    for name in ("questions", "reasons"):
        assert POLICY[name] == tables[name], name
    same = lambda now, pinned: sorted(map(json.dumps, now)) == sorted(map(json.dumps, pinned))
    assert same([" ".join(r["prefix"]) for r in _RULES], tables["rules"])
    assert same(_ROUTES, tables["routes"]) and same(_SETTINGS, tables["settings"]) and same(POLICY["do"], tables["do"])
    for name, labels in (("launchers", "launcher_labels"), ("menus", "menu_labels"), ("panels", "panel_labels")):
        assert same([list(pair) for pair in zip(POLICY[name], POLICY[labels])], tables[name]), name
    assert same(POLICY["webapps"], tables["webapps"])
    for pair in compact["pairs"]:
        actions = parse(pair["json"])
        assert render_v2(actions) == pair["wire"], pair
        assert parse_v2(pair["wire"]) == actions, pair
        assert to_v2(pair["json"]) == pair["wire"]
        assert parse(pair["wire"]) is None and parse_v2(pair["json"]) is None, pair
    for text in compact["none"]:
        assert render_v2(parse(text)) is None, text
    for bad in compact["bad"]:
        assert parse_v2(bad) is None, bad
    # Lines a model may write that render_v2 never does.
    for pair in compact["reads"]:
        actions = parse(pair["json"])
        assert parse_v2(pair["wire"]) == actions and render_v2(actions) != pair["wire"], pair
    print(f"wire.py matches {len(compact['pairs'])} compact fixture pairs and {len(tables)} tables")
