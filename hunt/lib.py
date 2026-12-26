import json, os, subprocess, threading, time, random, math, re, statistics
from pathlib import Path
def cpu(pid): return time.clock_gettime(((~pid) << 3) | 2) * 1000      # processor time of another process, all threads, ms
class S:
    """One open `makase session`."""
    def __init__(s, binary, env, pre=()):
        s.p = subprocess.Popen([*pre, binary, 'session', '--idle-secs', '7200'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, env=env, bufsize=1)
        s.seq = 0; s.back = {}; s.cv = threading.Condition(); threading.Thread(target=s.read, daemon=True).start()
        s.wait(s.send('zzz qqq')); time.sleep(.12)
    def read(s):
        for l in s.p.stdout:
            t = time.perf_counter(); e = json.loads(l)
            with s.cv: s.back[e.get('seq')] = (t, e); s.cv.notify_all()
    def send(s, text, op='ask', **kw):
        s.seq += 1; s.p.stdin.write(json.dumps(dict({'op': op, 'seq': s.seq, 'text': text}, **kw)) + '\n'); s.p.stdin.flush(); return s.seq
    def line(s, text): s.p.stdin.write(text + '\n'); s.p.stdin.flush()
    def wait(s, seq):
        with s.cv:
            assert s.cv.wait_for(lambda: seq in s.back, 90), 'no answer'
            return s.back[seq]
    def quit(s): s.line('{"op":"quit"}'); s.p.wait(10)
def same(e):
    """An event without what differs from run to run: its number, the plan's id and clock times."""
    e = {k: v for k, v in e.items() if k not in ('seq', 'id')}
    return re.sub(r'\b\d\d?:\d\d\b|in (\d+ hours? ?)?\d+ min\w*', 'TIME', json.dumps(e, sort_keys=True))
def rows(names=('testset', 'testset2', 'testset3', 'testset4', 'testset5')):
    return [json.loads(l)['request'].strip() for f in names for l in Path(f'train/{f}.jsonl').read_text().splitlines()]
def typed(text, gap, rng, slips=0.0):
    """What the box holds after each key, and when: [(seconds, text)]. Log-normal gaps with this mean, 40% longer after a
    space. With `slips`, that share of the letters goes wrong and is taken back after one or two more keys."""
    t = 0; out = []; have = ''
    def press(new, c):
        nonlocal t, have
        have = new; out.append((t, have)); g = gap * math.exp(rng.gauss(-0.08, 0.4)); t += max(0.025, g * (1.4 if c == ' ' else .92))
    for i, c in enumerate(text):
        if c.isalpha() and rng.random() < slips:
            more = rng.choice((0, 1, 2)); wrong = rng.choice('abcdefghijklmnopqrstuvwxyz') + text[i + 1:i + 1 + more]
            for w in wrong: press(have + w, w)
            for _ in wrong: press(have[:-1], '<')
        press(have + c, c)
    return out
def until(t):
    d = t - time.perf_counter()
    if d > 0: time.sleep(d)
def old(s, keys):
    """The box of 0.5.1: asks 100 ms after a key, and a key stops what runs."""
    t0 = time.perf_counter() + .02; seq = dropped = None; shown = 0
    for i, (at, have) in enumerate(keys):
        if seq and seq != dropped:
            until(t0 + at)
            if seq not in s.back: s.line('{"op":"drop"}')
            else: shown += s.back[seq][1]['event'] in ('proposal', 'question')
            dropped = seq
        if i + 1 < len(keys) and keys[i + 1][0] <= at + .1 or len(have.strip()) < 3: continue
        until(t0 + at + .1); seq = s.send(have.strip())
    done, e = s.wait(seq); return (done - t0 - keys[-1][0]) * 1000, shown, e
def new(s, keys):
    """The new box: every key sends the text, but a space leaves an answer that is there."""
    t0 = time.perf_counter() + .02; seq = prev = None; shown = 0
    for at, have in keys:
        v = have.strip()
        until(t0 + at)
        if v == prev and (seq is None or seq in s.back): continue
        if seq and seq in s.back: shown += s.back[seq][1]['event'] in ('proposal', 'question')
        elif seq and len(v) < 3: s.line('{"op":"drop"}')
        prev = v; seq = None
        if len(v) >= 3: seq = s.send(v, typing=True)
    done, e = s.wait(seq); return (done - t0 - keys[-1][0]) * 1000, shown, e

def human(text, gap, rng):
    """Uneven typing: bursts of a few keys at a pace of their own, stops of 0.15 to 1.2 s before and inside words, and 4 in
    100 letters wrong and taken back after up to three more keys. `gap` is the usual time between keys in seconds."""
    t = 0; out = []; have = ''; left = 0; pace = gap
    def press(new, c):
        nonlocal t, have, left, pace
        have = new; out.append((t, have))
        if left <= 0: left = rng.randint(3, 9); pace = gap * rng.choice((.55, .7, .9, 1.1, 1.4))
        left -= 1; g = pace * math.exp(rng.gauss(-.06, .35)) * (1.3 if c == ' ' else 1); x = rng.random()
        if x < .03: g += rng.uniform(.25, 1.2)
        elif c == ' ' and x < .12: g += rng.uniform(.15, .9)
        t += max(.02, g)
    for i, c in enumerate(text):
        if c.isalpha() and rng.random() < .04:
            more = rng.choice((0, 0, 1, 2, 3)); wrong = rng.choice('abcdefghijklmnopqrstuvwxyz') + text[i + 1:i + 1 + more]
            for w in wrong: press(have + w, w)
            t += rng.uniform(.05, .25)
            for _ in wrong: press(have[:-1], '<')
        press(have + c, c)
    return out
def table(label, Q, gap, ways, make=typed, seed=0, pre=()):
    """ways: [(name, binary, environment, old or new)]. The box starts a session each time it opens, so every request gets its own."""
    got = {n: [] for n, *_ in ways}; first = {}; differ = []
    for n, q in enumerate(Q):
        k = make(q, gap / 1000, random.Random(n * 7 + seed)); order = ways[:]; random.Random(n).shuffle(order)
        for name, binary, env, how in order:
            s = S(binary, env, pre); c = cpu(s.p.pid); ms, shown, ev = how(s, k); time.sleep(.01)
            got[name].append((ms, cpu(s.p.pid) - c, shown)); s.quit()
            if first.setdefault(q, same(ev)) != same(ev): differ.append((name, q))
    base = [x[0] for x in got[ways[0][0]]]; cb = sum(x[1] for x in got[ways[0][0]])
    for name, *_ in ways:
        m = [x[0] for x in got[name]]; s = sorted(m); d = [a - b for a, b in zip(m, base)]; c = sum(x[1] for x in got[name])
        print(f'{label}, {make.__name__}, key every {gap} | {name:12} median {statistics.median(m):4.0f} mean {statistics.mean(m):4.0f} 9 in 10 {s[int(.9*len(s))]:4.0f} worst {s[-1]:4.0f} | later by 10 {sum(x > 10 for x in d)}, by 25 {sum(x > 25 for x in d)}, most {max(d):4.0f} | plans on the way {statistics.mean(x[2] for x in got[name]):4.1f} | processor {c/len(m):5.0f} ms, {c/cb:4.2f}', flush=True)
        for q, x, b in sorted(zip(Q, m, base), key=lambda z: z[2] - z[1])[:2]:
            if x - b > 15: print(f'      {b:4.0f} to {x:4.0f}  {q}')
    print('  requests', len(Q), 'answers that differ', differ, flush=True)
