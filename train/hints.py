"""What a reply may copy out of the request. Mirrors src/hints.rs.

The binary only lets the model pick an app name from the request's own words,
a web address from the addresses typed in the request, and a background from
the request's own runs of words. A training row
whose answer the binary could never produce teaches nothing, so build.py
drops it. tests/fixtures/hints.json pins this file to the Rust side. Run this
file to check it.
"""
import json
import re
import string
from pathlib import Path

ALIASES = ["code", "element-desktop", "ghb", "hx", "nvim", "telegram-desktop", "xournalpp"]
EDGE = "\"'`.,;:!?()[]{}<>"
MEDIA_EDGE = "\"'`()[]{}<>,;!?"
MAX_WORDS = 60
MAX_URL = 190
MAX_MEDIA = 120
ID = re.compile(r"[a-z0-9._][a-z0-9._-]{0,63}")
LABEL = re.compile(r"[a-z0-9-]+")
URL_CHARS = set(string.ascii_letters + string.digits + "._~:/?#@!$&()*+,;=%-")
LOWER = str.maketrans(string.ascii_uppercase, string.ascii_lowercase)


def lower(text):
    return text.translate(LOWER)


def url(token):
    low = lower(token)
    start = 8 if low.startswith("https://") else 7 if low.startswith("http://") else 0
    rest = token[start:]
    cut = min([i for i in (rest.find(c) for c in "/?#") if i >= 0], default=len(rest))
    host, tail = lower(rest[:cut]), rest[cut:]
    # `https://192.168.1.1:8443` says itself that it is an address.
    if start == 8:
        host_name, colon, port = host.partition(":")
        labels = host_name.split(".")
        if colon and not re.fullmatch(r"[0-9]{1,5}", port):
            return None
    else:
        labels = host.split(".")
        if len(labels) < 2 or not re.fullmatch(r"[a-z]{2,}", labels[-1]):
            return None
    if not all(LABEL.fullmatch(part) for part in labels):
        return None
    if not all(c in URL_CHARS for c in tail):
        return None
    out = "https://" + host + tail
    return out if len(out) <= MAX_URL else None


def hints(request):
    """Returns (ids, urls) for a request, in the order the binary lists them."""
    words, ids, urls = [], [], []

    def push(items, item):
        if item not in items:
            items.append(item)

    for token in request.split()[:MAX_WORDS]:
        token = token.strip(EDGE)
        found = url(token)
        if found:
            push(urls, found)
            push(urls, lower(found))
        word = lower(token)
        if word.endswith("'s"):
            word = word[:-2]
        words.append(word)
    for i, word in enumerate(words):
        if ID.fullmatch(word):
            push(ids, word)
        if i + 1 < len(words):
            for joined in (word + words[i + 1], word + "-" + words[i + 1]):
                if ID.fullmatch(joined):
                    push(ids, joined)
    for alias in ALIASES:
        push(ids, alias)
    return ids, urls


def media(request):
    """Every run of one to three words of the request, as typed."""
    typed = [t for t in (token.lstrip(MEDIA_EDGE).rstrip(MEDIA_EDGE + ".:") for token in request.split()[:MAX_WORDS]) if t]
    out = []
    for start in range(len(typed)):
        for n in range(1, min(3, len(typed) - start) + 1):
            span = " ".join(typed[start : start + n])
            if len(span) <= MAX_MEDIA and not span.startswith("-") and span not in out:
                out.append(span)
    return out


def copies(request, text):
    """True when `text` is a run of the request's words as typed.

    Punctuation may be dropped in front of the first word and after the last.
    """
    typed = request.split()[:MAX_WORDS]
    wanted = text.split(" ")
    for start in range(len(typed) - len(wanted) + 1):
        for i, word in enumerate(wanted):
            token = typed[start + i]
            if i == 0:
                token = token.lstrip(MEDIA_EDGE)
            if i == len(wanted) - 1:
                token = token.rstrip(MEDIA_EDGE + ".:")
            if not word or token != word:
                break
        else:
            return True
    return False


def _argv_ok(argv, ids, urls, request):
    if argv[:1] == ["reminder"] and len(argv) == 3:
        return copies(request, argv[2])
    if argv[:3] == ["theme", "bg", "set"]:
        return len(argv) == 4 and argv[3] in media(request)
    if argv[:2] in (["dock", "pin"], ["dock", "unpin"]):
        return len(argv) == 3 and argv[2] in ids
    if argv[:2] == ["theme", "install"]:
        return len(argv) == 3 and argv[2] in urls
    return True


def _words(request):
    words = []
    for token in request.split()[:MAX_WORDS]:
        word = lower(token.strip(EDGE))
        words.append(word[:-2] if word.endswith("'s") else word)
    return words


def says_terminal(request):
    """True when the request has a word for a terminal in it, as `Hints::says_terminal` has it."""
    words = _words(request)
    if any(word in ("command-line", "commandline") for word in words):
        return True
    if any(a == "command" and b == "line" for a, b in zip(words, words[1:])):
        return True
    return any(word.endswith("cli") or any(mark in word for mark in ("termin", "tui", "console", "shell")) for word in words)


def reachable(request, answer):
    """False when the binary's grammar would not allow this answer for this request."""
    ids, urls = hints(request)
    for line in answer.split("\n"):
        step = json.loads(line)
        if isinstance(step, list):
            if not _argv_ok(step, ids, urls, request):
                return False
            continue
        if "start" in step and step["start"] not in ids:
            return False
        if "bind" not in step:
            continue
        for kind in ("launch", "tui"):
            if kind in step and step[kind] not in ids:
                return False
        if "webapp" in step and urls and step["webapp"] not in urls:
            return False
        if "run" in step and not _argv_ok(step["run"], ids, urls, request):
            return False
    return True


if __name__ == "__main__":
    fixture = json.loads((Path(__file__).resolve().parent.parent / "tests/fixtures/hints.json").read_text())
    assert fixture["aliases"] == ALIASES
    import spec
    assert fixture["tuis"] == [cmd for _, cmd in spec.TUIS] + spec.MORE_TUIS, "tests/fixtures/hints.json and src/hints.rs list other terminal programs"
    for case in fixture["cases"]:
        ids, urls = hints(case["request"])
        assert says_terminal(case["request"]) == case.get("terminal", False), case["request"]
        assert ids == case["ids"], (case["request"], ids)
        assert urls == case["urls"], (case["request"], urls)
        assert media(case["request"]) == case["media"], (case["request"], media(case["request"]))
        for text in case.get("copies", []):
            assert copies(case["request"], text), (case["request"], text)
        for text in case.get("not_copies", []):
            assert not copies(case["request"], text), (case["request"], text)
    print("hints.py matches the fixture")
