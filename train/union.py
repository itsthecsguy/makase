"""union.py <seed>...: a larger training set from the same checked requests.

build.py and rare.py make every random choice from one seed: the theme and font
lists a row gets, which requests are joined into one, which names are swapped
in. This runs both again with other seeds in a scratch copy of this folder and
joins the results with the first build, so the model meets each request among
other lists and other neighbours. A model of 135M or 230M gains more from that than from
a second pass over the same rows.

    python build.py && python rare.py      # the first build, seed 11
    python union.py 21 22 23               # writes data/union.jsonl

Three things keep the tests honest and the labels right:
- A row whose request is in the first build's validation set is dropped, and
  so is one that uses a name from the names tests.
- remind.py adds 8,000 reminders with made-up tasks.
- A shortcut to an unknown program is a desktop app unless the request says
  terminal. Swapped-in names that were labelled as terminal programs with no
  such word in the request taught the model to guess, so they go."""
import json, os, re, shutil, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
DATA = HERE + "/data/"
seeds = sys.argv[1:] or ["21", "22", "23"]
words = lambda text: re.findall(r"[a-z0-9]+", text.lower())
read = lambda path: [json.loads(line) for line in open(path)]

val = {row["request"].lower() for row in read(DATA + "val.jsonl")}
seen = {w for row in read(DATA + "train.jsonl") for w in words(row["request"])}
held = {w for f in ("names-a", "names-b", "names-c") for row in read(f"{HERE}/{f}.jsonl") for w in words(row["request"]) if w not in seen}

builds = [open(DATA + "train-aug.jsonl").read()]
for seed in seeds:
    with tempfile.TemporaryDirectory() as scratch:
        work = scratch + "/train"
        shutil.copytree(HERE, work, ignore=shutil.ignore_patterns("data", "__pycache__", "monitor"))
        os.makedirs(work + "/data")
        shutil.copy(DATA + "verified.jsonl", work + "/data/")
        # The scripts share fixtures with the Rust tests, two folders up.
        if os.path.isdir(HERE + "/../tests/fixtures"):
            shutil.copytree(HERE + "/../tests/fixtures", scratch + "/tests/fixtures")
        env = {**os.environ, "BUILD_SEED": seed}
        subprocess.run([sys.executable, "build.py"], cwd=work, env=env, check=True, stdout=subprocess.DEVNULL)
        rows = [row for name in ("train", "val") for row in read(f"{work}/data/{name}.jsonl")]
        kept = [row for row in rows if row["request"].lower() not in val and not held.intersection(words(row["request"]))]
        with open(work + "/data/train.jsonl", "w") as f:
            for row in kept: f.write(json.dumps(row, ensure_ascii=False) + "\n")
        subprocess.run([sys.executable, "rare.py"], cwd=work, env=env, check=True, stdout=subprocess.DEVNULL)
        builds.append(open(work + "/data/train-aug.jsonl").read())
        print(f"seed {seed}: {len(kept)} rows kept, {len(rows) - len(kept)} dropped for the validation set or a held-out name")

subprocess.run([sys.executable, "remind.py", "31", "8000", DATA + "remind.jsonl"], cwd=HERE, check=True, stdout=subprocess.DEVNULL)
builds.append(open(DATA + "remind.jsonl").read())

TERMINAL = re.compile(r"termin|tui|cli\b|console|shell|command.line", re.I)
kept = dropped = 0
with open(DATA + "union.jsonl", "w") as f:
    for line in "".join(builds).splitlines():
        row = json.loads(line); answer = row["answer"]
        # Rows from rare.py carry no "key". Rows from build.py keep theirs.
        if "key" not in row and "\n" not in answer and answer.startswith('{"bind"') and '"tui":' in answer and not TERMINAL.search(row["request"]):
            dropped += 1; continue
        f.write(line + "\n"); kept += 1
print(f"{kept} rows in data/union.jsonl, {dropped} terminal shortcuts with no terminal word dropped")
