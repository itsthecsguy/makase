"""Writes src/real.txt, the words the typo repair must leave alone.

    python3 train/slips.py <dictionary> <core.files> <extra.files> <packages.gz> > src/real.txt

Makase puts a missing, an extra or a wrong letter right when that makes one
common word of src/words.txt. This goes through every slip it could ever see
that way and keeps the ones that are a word or a program already: `muse` is
not a slip of `mouse`, and `sntop` is a program.

The dictionary is one word a line, such as /usr/share/dict/words. The two
`.files` are the package databases of Arch Linux from any mirror, unpacked
into folders, and `packages.gz` is the list at aur.archlinux.org/packages.gz.
"""

import collections
import gzip
import re
import sys
from pathlib import Path

LETTERS = "abcdefghijklmnopqrstuvwxyz"
# Short forms, and words of other languages that people do type.
SAID = set("mins secs mach says lauter minuten minutos volumen".split())
ENDINGS = [("s", ""), ("es", ""), ("ies", "y"), ("ed", ""), ("ed", "e"), ("ied", "y"), ("ing", ""), ("ing", "e"), ("er", ""), ("er", "e"), ("ly", "")]


def slips(words):
    """Every way to get one letter wrong.
    Nobody gets the first letter wrong or adds one in front of it often, and
    names are made that way: `kbackup`, `xwatch`."""
    found = set()
    for word in words:
        for i in range(len(word)):
            found.add(word[:i] + word[i + 1 :])
        for i in range(1, len(word) + 1):
            for letter in LETTERS:
                found.add(word[:i] + letter + word[i:])
                if i < len(word):
                    found.add(word[:i] + letter + word[i + 1 :])
    return found


def packages(folder):
    """The names in a package database and what its descriptions say."""
    names, said = set(), collections.Counter()
    for package in Path(folder).iterdir():
        fields = {}
        for part in ("desc", "files"):
            if (package / part).is_file():
                blocks = (package / part).read_text(errors="replace").split("\n\n")
                fields.update((block.split("\n", 1) + [""])[:2] for block in blocks if block.startswith("%"))
        names.add(fields.get("%NAME%", "").strip())
        names.update(line[8:] for line in fields.get("%FILES%", "").splitlines() if line.startswith("usr/bin/"))
        said.update(re.findall(r"[a-z]+", fields.get("%DESC%", "").lower()))
    return {part for name in names for part in re.split(r"[^a-z]+", name.lower())} | {name.lower() for name in names}, said


def main():
    dictionary, core, extra, aur = sys.argv[1:]
    listed = [line.strip() for line in open(Path(__file__).parent.parent / "src/words.txt")]
    known = {word.lstrip("*") for word in listed}
    common = {word[1:] for word in listed if word.startswith("*")}
    written = {line.strip().lower() for line in open(dictionary)}
    names, said = set(), collections.Counter()
    for folder in (core, extra):
        more, counts = packages(folder)
        names |= more
        said.update(counts)
    for line in gzip.open(aur, "rt"):
        line = line.strip().lower()
        names.update((line, re.sub(r"-(bin|git|appimage|desktop|app|gui|cli|tui)$", "", line)))

    def real(word):
        if word in names or word in written or word in SAID or said[word] >= 3:
            return True
        if len(word) == 4 and word.endswith("s") and word[:-1] in written:
            return True
        stems = [word[: -len(end)] + put for end, put in ENDINGS if word.endswith(end) and len(word) - len(end) >= 3]
        return any(stem in known or said[stem] >= 2 for stem in stems)

    found = {slip for slip in slips(common) if len(slip) >= 4 and slip not in known and real(slip)}
    print("\n".join(sorted(found)))


if __name__ == "__main__":
    main()
