"""Writes src/common.txt, the words a request is most often made of.

    python3 train/common.py > src/common.txt

While somebody types, `src/typing.rs` guesses the word they are in the middle
of. It takes the first word of this list that starts the same way, so the
order is how often the phrases behind the training requests say each word.
A word they say only once is left out.
"""

import ast
import collections
import re
from pathlib import Path

PHRASES = ("spec", "more", "plain", "build", "remind", "rare")


def words(text):
    # Phrases stand in lists parted by a `|` or a line each.
    return re.findall(r"(?<![\w'-])[a-z][a-z']*[a-z](?![\w'-])", text.lower())


def main():
    counts = collections.Counter()
    for name in PHRASES:
        tree = ast.parse((Path(__file__).parent / f"{name}.py").read_text())
        for node in ast.walk(tree):
            if isinstance(node, ast.Constant) and isinstance(node.value, str):
                counts.update(words(node.value))
    print("\n".join(sorted((word for word, n in counts.items() if n > 1), key=lambda word: (-counts[word], word))))


if __name__ == "__main__":
    main()
