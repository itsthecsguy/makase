"""remind.py <seed> <rows> <out>: reminder rows with messages the training data never had.

The checked requests hold 72 different reminder messages. A small model learns
the 72 and not the rule, which is to copy whatever follows the delay. This takes
real reminder rows and swaps each message for a made-up task. Names and requests
from the tests stay out, the same way rare.py keeps them out."""
import json, os, random, re, sys
import hints, prompt
D = os.path.dirname(os.path.abspath(__file__)) + "/"
rng = random.Random(int(sys.argv[1])); want = int(sys.argv[2])
tests = ["names-a.jsonl", "names-b.jsonl", "names-c.jsonl", "names-d.jsonl", "reminders.jsonl"] + [f"testset{n}.jsonl" for n in ("", 2, 3, 4, 5)]
held, held_texts = set(), {json.loads(l)["request"].lower() for l in open(D + "data/val.jsonl")}
for f in tests:
    for line in open(D + f):
        text = json.loads(line)["request"].lower(); held_texts.add(text)
        held.update(re.findall(r"[a-z0-9]+", text))
skip = ("lib", "python", "ruby", "node", "golang", "fonts", "php", "perl", "linux", "gir1", "texlive", "language", "firmware")
pool = [n for n in sorted(os.popen("apt-cache pkgnames").read().split())
        if re.fullmatch(r"[a-z][a-z0-9]{2,13}(-[a-z0-9]{2,8})?", n) and not n.startswith(skip) and not any(p in held for p in n.split("-"))]
VERBS = [v.strip() for v in """update, call, email, check, water, feed, buy, pay, book, cancel, renew, restart, deploy, merge, review, send, pick up, drop off,
take out, turn off, turn on, clean, fix, finish, start, stop, open, close, charge, print, sign, read, write, back up, sync, test, ship, post,
reply to, ping, message, text, wash, fold, walk, order, cook, bake, defrost, stir, grab, return, schedule, prepare, pack, unpack, download,
upload, install, reboot, patch, rotate, submit, file, draft, proofread, rebase, tag, release, archive, delete, rename, move, copy, scan,
plug in, unplug, reset, refill, empty, vacuum, iron, mow, rake, paint, measure, weigh, label, wrap, mail, fax, confirm, approve, reject,
look at, ask about, think about, get ready for, log into, log out of, sign up for, switch off, top up, put away, bring in, hang up, set up,
warm up, cool down""".split(",")]
NOUNS = """oven stove kettle rice pasta soup bread chicken salmon burgers pancakes eggs tofu curry stew roast pie cookies
laundry dishes trash recycling plants garden lawn car bike tires windows floor bathroom kitchen fridge freezer garage
dog cat fish hamster kids baby dentist doctor landlord plumber electrician boss team client recruiter accountant lawyer
invoice report slides proposal contract budget taxes rent bill ticket passport visa booking flight train hotel parcel package
server database backup build pipeline branch release changelog readme tests migration cache router modem printer laptop phone
tablet charger headphones camera drone monitor keyboard mouse battery thermostat heater fan lights alarm door gate mailbox
meeting standup interview lecture exam homework essay thesis podcast playlist stream match game workout run swim yoga nap""".split()
PEOPLE = "Sam Maya Priya Jonas Lena Omar Yuki Carlos Ines Tomas Aisha Dmitri Freya Hugo Noor Elif Kofi Marta Ravi Zoe grandma dad mom".split()
def task():
    roll = rng.random()
    verb = rng.choice(VERBS)
    if roll < 0.30: return f"{verb} {rng.choice(pool)}"
    if roll < 0.60: return f"{verb} {rng.choice(['the', 'the', 'my', 'our', 'that', 'the new', 'the old'])} {rng.choice(NOUNS)}"
    if roll < 0.70: return f"{verb} {rng.choice(PEOPLE)}"
    if roll < 0.78: return f"{verb} {rng.choice(NOUNS)} and {rng.choice(NOUNS)}"
    if roll < 0.86: return f"{verb} the {rng.choice(NOUNS)} for {rng.choice(PEOPLE)}"
    if roll < 0.93: return rng.choice(NOUNS) if rng.random() < 0.5 else f"{rng.choice(NOUNS)} with {rng.choice(PEOPLE)}"
    return f"{verb} {rng.choice(pool)} on the {rng.choice(NOUNS)}"
dump = lambda a: json.dumps(a, separators=(",", ":"), ensure_ascii=False)
rows = []
for line in open(D + "data/train.jsonl"):
    row = json.loads(line); a = row["answer"]
    if not a.startswith('["reminder"') or "\n" in a: continue
    argv = json.loads(a)
    if len(argv) == 3 and row["request"].count(argv[2]) == 1 and len(argv[2]) > 2: rows.append((row, argv))
print(len(rows), "reminder rows to draw from,", len(pool), "names,", len(VERBS), "verbs")
out, seen = [], set()
while len(out) < want:
    row, argv = rng.choice(rows)
    new = task()
    if row["request"] == row["request"].lower(): new = new.lower()
    request = row["request"].replace(argv[2], new)
    answer = dump(argv[:2] + [new])
    if request.lower() in seen or request.lower() in held_texts: continue
    try:
        if not hints.reachable(prompt.request(request), answer): continue
    except Exception: continue
    seen.add(request.lower())
    out.append({"themes": row["themes"], "fonts": row["fonts"], "request": request, "answer": answer})
with open(sys.argv[3], "w") as f:
    for r in out: f.write(json.dumps(r, ensure_ascii=False) + "\n")
for r in out[:12]: print("  ", r["request"], "=>", r["answer"])
