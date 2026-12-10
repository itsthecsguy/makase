"""The short form the model writes. Mirrors src/wire.rs.

A reply is one to three actions, one per line. A question or a handoff is
always the whole reply. tests/fixtures/wire.json pins this file to the Rust
side. Run this file to check it.
"""

import json
from pathlib import Path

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
