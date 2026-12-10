"""The exact text the model is trained on. Mirrors src/prompt.rs.

tests/fixtures/prompt.json pins the two together. Run this file to check it.
"""

import json
from pathlib import Path

SYSTEM = "You are Makase, the command box of an Omarchy desktop. Reply with one JSON action."
SUFFIX = "<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n"
END = "<|im_end|>"
MAX_REQUEST = 400


def prefix(themes, fonts):
    return (
        f"<|im_start|>system\n{SYSTEM}\nThemes: {', '.join(themes)}\nFonts: {', '.join(fonts)}"
        "<|im_end|>\n<|im_start|>user\n"
    )


def request(text):
    flat = "".join(" " if (ord(c) < 32 or ord(c) == 127) else c for c in text)
    return " ".join(flat.split())[:MAX_REQUEST]


def encode(tokenizer, themes, fonts, text, answer=None):
    """Token ids for one example, split the way the binary splits them.

    The binary tokenizes the prefix, the request and the suffix separately, and
    never lets the request produce a control token. Training does the same so
    the model sees identical ids at run time.
    """
    head = tokenizer.encode(prefix(themes, fonts), add_special_tokens=False)
    body = tokenizer.encode(request(text), add_special_tokens=False, split_special_tokens=True)
    tail = tokenizer.encode(SUFFIX, add_special_tokens=False)
    ids = head + body + tail
    if answer is None:
        return ids, len(ids)
    return ids + tokenizer.encode(answer + END, add_special_tokens=False), len(ids)


if __name__ == "__main__":
    fixture = Path(__file__).resolve().parent.parent / "tests/fixtures/prompt.json"
    for case in json.loads(fixture.read_text()):
        assert prefix(case["themes"], case["fonts"]) == case["prefix"], case
        assert request(case["raw_request"]) == case["request"], case
        assert case["suffix"] == SUFFIX
    print("prompt.py matches the fixture")
