"""The exact text the model is trained on. Mirrors src/prompt.rs.

tests/fixtures/prompt.json pins the two together. Run this file to check it.
"""

import json
from pathlib import Path

SYSTEM = "You are Makase, the command box of an Omarchy desktop. Reply with one JSON action."
# Prompt version 2, for a model trained on the compact reply form. Such a
# model needs no instructions, and the line is read again whenever the lists change.
SYSTEM_V2 = "Makase."
VERSIONS = (1, 2)
MAX_REQUEST = 400

# Each model family marks the turns of a conversation with its own control
# tokens, and a model is trained and run with the ones it was built with. The
# binary picks the style the same way `style` does, from the model's vocabulary.
#
#   chatml-think  <|im_start|> turns, and an empty <think> block before the
#                 reply. Qwen 3.5 and LFM2.5, the models of 0.1 to 0.3.0.
#   chatml        the same turns with no think block, for a model that has no
#                 <think> token. SmolLM2, the model since 0.3.1.
#   granite       <|start_of_role|> turns. Granite 4.0, which no release ships.
STYLES = {
    "chatml-think": {
        "open": "<|im_start|>system\n",
        "user": "<|im_end|>\n<|im_start|>user\n",
        "suffix": "<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n",
        "end": "<|im_end|>",
    },
    "chatml": {
        "open": "<|im_start|>system\n",
        "user": "<|im_end|>\n<|im_start|>user\n",
        "suffix": "<|im_end|>\n<|im_start|>assistant\n",
        "end": "<|im_end|>",
    },
    "granite": {
        "open": "<|start_of_role|>system<|end_of_role|>",
        "user": "<|end_of_text|>\n<|start_of_role|>user<|end_of_role|>",
        "suffix": "<|end_of_text|>\n<|start_of_role|>assistant<|end_of_role|>",
        "end": "<|end_of_text|>",
    },
}
SUFFIX = STYLES["chatml-think"]["suffix"]
END = STYLES["chatml-think"]["end"]


def style(tokenizer):
    """The style a model takes, read from its vocabulary."""

    def one(piece):
        return len(tokenizer.encode(piece, add_special_tokens=False)) == 1

    if one("<|im_start|>") and one("<|im_end|>"):
        return "chatml-think" if one("<think>") else "chatml"
    if one("<|start_of_role|>") and one("<|end_of_role|>") and one("<|end_of_text|>"):
        return "granite"
    raise ValueError("this model has none of the turn markers Makase knows")


def prefix(themes, fonts, style="chatml-think", version=1):
    marks = STYLES[style]
    system = SYSTEM_V2 if version == 2 else SYSTEM
    return f"{marks['open']}{system}\nThemes: {', '.join(themes)}\nFonts: {', '.join(fonts)}{marks['user']}"


def request(text):
    flat = "".join(" " if (ord(c) < 32 or ord(c) == 127) else c for c in text)
    return " ".join(flat.split())[:MAX_REQUEST]


def encode(tokenizer, themes, fonts, text, answer=None, version=1):
    """Token ids for one example, split the way the binary splits them.

    The binary tokenizes the prefix, the request and the suffix separately, and
    never lets the request produce a control token. Training does the same so
    the model sees identical ids at run time.
    """
    name = style(tokenizer)
    head = tokenizer.encode(prefix(themes, fonts, name, version), add_special_tokens=False)
    body = tokenizer.encode(request(text), add_special_tokens=False, split_special_tokens=True)
    tail = tokenizer.encode(STYLES[name]["suffix"], add_special_tokens=False)
    ids = head + body + tail
    if answer is None:
        return ids, len(ids)
    return ids + tokenizer.encode(answer + STYLES[name]["end"], add_special_tokens=False), len(ids)


if __name__ == "__main__":
    fixture = Path(__file__).resolve().parent.parent / "tests/fixtures/prompt.json"
    for case in json.loads(fixture.read_text()):
        name = case.get("style", "chatml-think")
        assert prefix(case["themes"], case["fonts"], name, case.get("prompt", 1)) == case["prefix"], case
        assert request(case["raw_request"]) == case["request"], case
        assert case["suffix"] == STYLES[name]["suffix"], case
        assert case.get("end", END) == STYLES[name]["end"], case
    assert {case.get("prompt", 1) for case in json.loads(fixture.read_text())} == set(VERSIONS)
    print("prompt.py matches the fixture")
