#!/usr/bin/env python3
"""Makes src/data/words.bin, the table of words behind src/alike.rs.

    tools/word-table.py <folder>    fetch the table it comes from, and write it
    tools/word-table.py --check     hold the file against the sums below

The table is a small part of minishlab/potion-base-8M, under the MIT license.
That is a list of word pieces with 256 numbers each. Two requests are alike when
the means of their pieces point the same way.

- It keeps every piece that the cards, src/data/like.tsv, Omarchy's labels and
  the training requests use. Room that is left goes to the most common English
  words, because a word that is cut into pieces loses its meaning. Keeping the
  other pieces from inside words in their place made it worse.
- It turns 256 numbers into the 128 that tell those requests and lines apart
  best, and stores each in one byte.

Only whoever changes the table runs the first form. It needs numpy, and puts the
downloads in the folder, which has to be new or its own from last time. Another
version of numpy may give another file with the same use. CI runs `--check`.

The file, little endian: `MKW1`, the number of pieces as u32, the numbers for
each as u32, what one step of a byte is worth as f32. Then the pieces in order of
their bytes, each as a u16 length and its bytes, then the rows as i8.
"""
import hashlib
import json
import re
import struct
import sys
import unicodedata
import urllib.request
from pathlib import Path

REVISION = "bf8b056651a2c21b8d2565580b8569da283cab23"
SOURCE = f"https://huggingface.co/minishlab/potion-base-8M/resolve/{REVISION}/"
SUMS = {
    "model.safetensors": "f65d0f325faadc1e121c319e2faa41170d3fa07d8c89abd48ca5358d9a223de2",
    "tokenizer.json": "e67e803f624fb4d67dea1c730d06e1067e1b14d830e2c2202569e3ef0f70bb50",
}
# What the last run wrote. The script puts both lines here by itself.
SHA256 = "17e327e58b4e27bc1fca2143fbad3df9b0c3f605e2db154815f4ecb3513e2050"
PIECES = 9063

NUMBERS = 128
MOST_BYTES = 1_234_000
ROOT = Path(__file__).resolve().parent.parent
FILE = ROOT / "src/data/words.bin"


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def fetch(folder):
    folder.mkdir(parents=True, exist_ok=True)
    for name, wanted in SUMS.items():
        path = folder / name
        if not path.exists():
            with urllib.request.urlopen(SOURCE + name) as answer:
                path.write_bytes(answer.read())
        if sha256(path) != wanted:
            sys.exit(f"{path} is not the file this script was written for")


def words(text):
    """The words of a text and its punctuation, as src/alike.rs cuts it."""
    plain = unicodedata.normalize("NFD", text.lower().replace("\u2019", "'"))
    return re.findall(r"[a-z0-9]+|[!-/:-@\[-`{-~]", plain.encode("ascii", "ignore").decode())


def pieces(word, vocabulary):
    """The longest piece first, then the longest that goes on from there."""
    out, at = [], 0
    while at < len(word):
        for end in range(len(word), at, -1):
            piece = ("##" if at else "") + word[at:end]
            if piece in vocabulary:
                out.append(piece)
                at = end
                break
        else:
            return []
    return out


def texts():
    """Everything the table is asked about, as far as it is known here."""
    for path in sorted((ROOT / "src/data/phrases").glob("*.tsv")):
        for line in path.read_text().splitlines():
            if not line.startswith("#"):
                yield re.sub(r"[\[\](){}<>|]", " ", line.split("\t")[-1])
    for path in sorted((ROOT / "src/cards").glob("*.rs")):
        yield from re.findall(r'(?:title|done): "([^"]*)"', path.read_text())
    for path, column in [("tests/fixtures/cards.tsv", 1), ("src/data/like.tsv", 1), ("src/data/sorts.tsv", 3)]:
        for line in (ROOT / path).read_text().splitlines():
            if not line.startswith("#"):
                yield line.split("\t")[column]
    for path in sorted((ROOT / "train").glob("*.jsonl")):
        for line in path.read_text().splitlines():
            yield request(json.loads(line))
    yield (ROOT / "src/common.txt").read_text()


def request(row):
    """The request of a line of training data, whatever the file calls it."""
    return next(str(row[name]) for name in ("request", "text", "input", "q") if name in row)


def kept(vocabulary):
    used = {piece for text in texts() for word in words(text) for piece in pieces(word, vocabulary)}
    used |= {piece for piece in vocabulary if re.fullmatch(r"[a-z0-9]|##[0-9]", piece)}
    size = lambda piece: 2 + len(piece) + NUMBERS
    left = MOST_BYTES - 16 - sum(map(size, used))
    if left < 0:
        sys.exit("the pieces that are needed take more room than there is")
    # The vocabulary has the common words first.
    for piece in sorted(vocabulary, key=vocabulary.get):
        if re.fullmatch(r"[a-z]{2,}", piece) and piece not in used and size(piece) <= left:
            used.add(piece)
            left -= size(piece)
    return sorted(used)


def write(folder):
    import numpy as np

    fetch(folder)
    vocabulary = json.loads((folder / "tokenizer.json").read_text())["model"]["vocab"]
    data = (folder / "model.safetensors").read_bytes()
    (header,) = struct.unpack("<Q", data[:8])
    table = json.loads(data[8 : 8 + header])["embeddings"]
    start, end = (8 + header + at for at in table["data_offsets"])
    rows = np.frombuffer(data[start:end], dtype="<f4").reshape(table["shape"])
    names = kept(vocabulary)
    rows = rows[[vocabulary[name] for name in names]].astype(np.float64)
    # The directions in which the texts differ most. Nothing is taken off first,
    # so that an angle stays what it was.
    at = {name: n for n, name in enumerate(names)}
    places = [[at[piece] for word in words(text) for piece in pieces(word, vocabulary)] for text in texts()]
    places = np.stack([rows[place].sum(axis=0) for place in places if place])
    places /= np.linalg.norm(places, axis=1, keepdims=True)
    _, directions = np.linalg.eigh(places.T @ places)
    small = rows @ directions[:, ::-1][:, :NUMBERS]
    scale = np.float32(np.abs(small).max() / 127)
    small = np.clip(np.round(small / scale), -127, 127).astype(np.int8)
    out = b"MKW1" + struct.pack("<IIf", len(names), NUMBERS, scale)
    out += b"".join(struct.pack("<H", len(name)) + name.encode() for name in names) + small.tobytes()
    FILE.write_bytes(out)
    script = Path(__file__)
    text = re.sub(r'(?m)^SHA256 = .*$', f'SHA256 = "{sha256(FILE)}"', script.read_text())
    script.write_text(re.sub(r"(?m)^PIECES = .*$", f"PIECES = {len(names)}", text))
    print(f"{len(names)} pieces, {len(out)} bytes")


def check():
    data = FILE.read_bytes()
    name, count, numbers, _ = struct.unpack("<4sIIf", data[:16])
    if (name, count, numbers) != (b"MKW1", PIECES, NUMBERS) or len(data) > MOST_BYTES:
        sys.exit(f"words.bin has {count} pieces with {numbers} numbers in {len(data)} bytes")
    if sha256(FILE) != SHA256:
        sys.exit("words.bin is not what this script wrote last")
    print(f"{count} pieces, as the script wrote them")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    check() if sys.argv[1] == "--check" else write(Path(sys.argv[1]))
