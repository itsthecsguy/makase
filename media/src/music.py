#!/usr/bin/env python3
"""Makase launch theme, the 48.8 s background track for the launch video.

Everything is synthesized here with numpy. No samples and no downloaded audio.

    python music.py                       writes ../makase-theme.flac
    python music.py out.wav               writes a 24-bit WAV
    python music.py out.m4a               writes AAC at 192k
    python music.py out.flac --stems DIR  also writes one WAV per instrument

WAV output needs only numpy. The .flac and .m4a outputs call ffmpeg.

The piece is in D hirajoshi (D E F A Bb) at 60 beats per minute. Beat one sits
at 0.35 s so the bar lines fall on the scene changes of launch.html.
"""
import os
import subprocess
import sys
import wave

import numpy as np

SR = 48000
DURATION = 48.8
N = int(round(DURATION * SR))
TARGET_LUFS = -17.0
CEILING_DB = -2.6   # sample peak ceiling, leaves room for inter-sample peaks
FADE_OUT = 2.5
SEED = 20261209

NOTE_INDEX = {'C': 0, 'D': 2, 'E': 4, 'F': 5, 'G': 7, 'A': 9, 'B': 11}


def midi(name):
    letter, rest = name[0], name[1:]
    acc = 0
    if rest[0] == 'b':
        acc, rest = -1, rest[1:]
    elif rest[0] == '#':
        acc, rest = 1, rest[1:]
    return 12 * (int(rest) + 1) + NOTE_INDEX[letter] + acc


def hz(name):
    return 440.0 * 2.0 ** ((midi(name) - 69) / 12.0)


def smooth(x):
    x = np.clip(x, 0.0, 1.0)
    return x * x * (3.0 - 2.0 * x)


def slow_noise(rng, n, rate):
    """Band-limited random curve in -1..1, one new random value every 1/rate s."""
    pts = int(n / SR * rate) + 4
    v = rng.uniform(-1.0, 1.0, pts)
    x = np.arange(n) / SR * rate
    i = x.astype(int)
    f = smooth(x - i)
    return v[i] * (1.0 - f) + v[i + 1] * f


# Filters. All of them run in the frequency domain on a zero-padded copy,
# which gives the same result as running the causal filter over the signal.

def _pad_len(n, extra):
    return 1 << int(np.ceil(np.log2(n + extra)))


def fd_filter(x, response, tail=SR):
    n = x.shape[0]
    size = _pad_len(n, tail)
    f = np.fft.rfftfreq(size, 1.0 / SR)
    h = response(f)
    if x.ndim == 2:
        h = h[:, None]
    return np.fft.irfft(np.fft.rfft(x, size, axis=0) * h, size, axis=0)[:n]


def biquad(kind, f0, q=0.7071, gain_db=0.0):
    """RBJ cookbook biquad. Returns a function of frequency in Hz."""
    a_lin = 10.0 ** (gain_db / 40.0)
    w0 = 2.0 * np.pi * f0 / SR
    cs, sn = np.cos(w0), np.sin(w0)
    alpha = sn / (2.0 * q)
    if kind == 'peak':
        b = [1 + alpha * a_lin, -2 * cs, 1 - alpha * a_lin]
        a = [1 + alpha / a_lin, -2 * cs, 1 - alpha / a_lin]
    elif kind == 'lp':
        b = [(1 - cs) / 2, 1 - cs, (1 - cs) / 2]
        a = [1 + alpha, -2 * cs, 1 - alpha]
    elif kind == 'hp':
        b = [(1 + cs) / 2, -(1 + cs), (1 + cs) / 2]
        a = [1 + alpha, -2 * cs, 1 - alpha]
    elif kind == 'bp':
        b = [alpha, 0.0, -alpha]
        a = [1 + alpha, -2 * cs, 1 - alpha]
    else:
        raise ValueError(kind)

    def response(f):
        z = np.exp(-2j * np.pi * f / SR)
        return (b[0] + b[1] * z + b[2] * z * z) / (a[0] + a[1] * z + a[2] * z * z)
    return response


def chain(*responses):
    def response(f):
        h = np.ones(len(f), dtype=complex)
        for r in responses:
            h = h * r(f)
        return h
    return response


# Koto. Each note is the sum of the decaying modes of a plucked string.
# The pluck position sets the mode amplitudes, string stiffness stretches the
# upper modes a little sharp, loss grows with frequency so the tone starts
# bright and mellows, and two polarisations with slightly different pitch and
# decay give the slow beating and two-stage decay of a real string.

def bend_curve(kind, t):
    """Pitch offset in cents for the left-hand pressing techniques."""
    if kind is None:
        return 0.0
    name, amount = kind
    if name == 'ato':      # pluck, then press the string up
        return amount * smooth((t - 0.20) / 0.30)
    if name == 'ret':      # press up, hold, let it back down
        return amount * (smooth((t - 0.24) / 0.30) - smooth((t - 0.95) / 0.45))
    if name == 'han':      # pluck a pressed string, then release it
        return amount * (1.0 - smooth((t - 0.28) / 0.50))
    if name == 'tsuki':    # short press and release
        return amount * np.exp(-((t - 0.30) / 0.085) ** 2)
    if name == 'yuri':     # slow shallow vibrato from rocking the string
        depth = amount * smooth((t - 0.30) / 0.35) * np.exp(-t / 2.2)
        return depth * np.sin(2.0 * np.pi * 5.1 * (t - 0.30))
    raise ValueError(name)


def koto_note(freq, vel, bend, rng):
    sig1 = 1.7 * (freq / 294.0) ** 0.4 + 0.0009 * freq + 2.6e-7 * freq * freq
    dur = min(8.0, np.log(0.32 / 2e-4) / (0.6 * sig1))
    n = int(dur * SR)
    t = np.arange(n) / SR
    # A hard pluck stretches the string, so the pitch starts a few cents sharp.
    cents = 7.0 * vel * np.exp(-t / 0.05) + bend_curve(bend, t)
    phase = 2.0 * np.pi * freq * np.cumsum(2.0 ** (cents / 1200.0)) / SR
    pos = rng.uniform(0.075, 0.105)          # pluck point, close to the bridge as on a koto
    pick_fc = 2200.0 + 5000.0 * vel          # softer plucks are duller
    stiff = 6e-5
    out = np.zeros(n)
    for k in range(1, int(min(70, 13000.0 / freq)) + 1):
        stretch = k * np.sqrt(1.0 + stiff * k * k)
        fk = freq * stretch
        amp = np.sin(np.pi * k * pos) / k
        amp *= (1.0 + (fk / pick_fc) ** 2) ** -0.5
        amp *= 10.0 ** (rng.uniform(-1.5, 1.5) / 20.0)
        if abs(amp) < 1e-4:
            continue
        sig = 1.7 * (freq / 294.0) ** 0.4 + 0.0009 * fk + 2.6e-7 * fk * fk
        nk = min(n, int(SR * np.log(0.32 * abs(amp) / 2e-5) / (0.6 * sig)) + 1)
        if nk < 64:
            continue
        tk = t[:nk]
        ph = stretch * phase[:nk]
        # Spread the phases of the upper modes a little, as the bridge and body do.
        p0 = rng.uniform(-1.2, 1.2) * min(1.0, (k - 1) / 4.0)
        detune = 1.0 + rng.uniform(0.3, 1.0) * 5e-4
        part = 0.68 * np.exp(-1.25 * sig * tk) * np.sin(ph + p0)
        part += 0.32 * np.exp(-0.6 * sig * tk) * np.sin(detune * ph + p0 + rng.uniform(-0.6, 0.6))
        tail = min(480, nk)
        part[-tail:] *= np.linspace(1.0, 0.0, tail)
        out[:nk] += amp * part
    # Soft pick. The string leaves the pick over a few milliseconds.
    ramp = int(SR * (0.0060 - 0.0030 * vel))
    out[:ramp] *= 0.5 - 0.5 * np.cos(np.pi * np.arange(ramp) / ramp)
    # The pick itself, a short quiet scrape.
    m = int(0.05 * SR)
    scrape = rng.standard_normal(m) * np.exp(-np.arange(m) / (0.007 * SR))
    scrape[:96] *= np.linspace(0.0, 1.0, 96)
    scrape = fd_filter(scrape, chain(biquad('bp', 2600.0, 0.9), biquad('lp', 6000.0)), tail=4096)
    out[:m] += 0.05 * (0.4 + vel) * scrape
    fade = int(0.12 * SR)
    out[-fade:] *= np.linspace(1.0, 0.0, fade) ** 2
    return out * vel ** 1.25


KOTO_BODY = chain(
    biquad('hp', 70.0, 0.7),
    biquad('peak', 185.0, 3.5, 3.5),     # air in the long hollow body
    biquad('peak', 430.0, 2.5, 3.0),     # soundboard
    biquad('peak', 1150.0, 2.5, 2.5),
    biquad('peak', 2400.0, 1.0, 1.5),
    biquad('lp', 11000.0, 0.7),
)


# Shakuhachi. A few harmonics with a slow wide vibrato, a pitch that scoops up
# into the note and sags at the end of the breath, and breath noise shaped by
# the same resonances as the tone.

FLUTE_HARMONICS = [1.0, 0.40, 0.21, 0.075, 0.045, 0.018, 0.010]


def flute_phrase(notes, vel, rng):
    """notes is a list of (name, start, end) played in one breath. Returns (start, mono)."""
    t0, t1 = notes[0][1], notes[-1][2]
    play = t1 - t0
    release = 0.55
    n = int((play + release) * SR)
    t = np.arange(n) / SR
    logf = np.full(n, np.log2(hz(notes[0][0])))
    dips = np.ones(n)
    for prev, cur in zip(notes, notes[1:]):
        step = np.log2(hz(cur[0])) - np.log2(hz(prev[0]))
        tc = cur[1] - t0
        logf += step * smooth((t - tc + 0.06) / 0.12)
        dips -= 0.22 * np.exp(-((t - tc) / 0.07) ** 2)
    vib_depth = 20.0 * smooth((t - 0.45) / 0.9)
    vib_rate = 4.6 + 0.5 * slow_noise(rng, n, 0.7)
    vib_phase = 2.0 * np.pi * np.cumsum(vib_rate) / SR
    cents = -60.0 * np.exp(-t / 0.075)
    cents -= 38.0 * smooth((t - (play - 0.20)) / 0.6)
    cents += vib_depth * np.sin(vib_phase)
    cents += 4.0 * slow_noise(rng, n, 3.0)
    freq = 2.0 ** (logf + cents / 1200.0)
    phase = 2.0 * np.pi * np.cumsum(freq) / SR

    env = smooth(t / 0.24) * (1.0 - smooth((t - play) / release))
    env *= 0.78 + 0.22 * np.sin(np.pi * np.clip(t / play, 0.0, 1.0)) ** 0.8
    env *= dips
    shimmer = 1.0 + 0.05 * slow_noise(rng, n, 7.0) + 0.006 * vib_depth * np.sin(vib_phase + 1.1)

    tone = np.zeros(n)
    for k, a in enumerate(FLUTE_HARMONICS, start=1):
        # Upper harmonics drop out first as the breath gets quieter.
        tone += a * env ** (0.4 * (k - 1)) * np.sin(k * phase + rng.uniform(0, 2 * np.pi))
    tone *= env * shimmer

    breath = np.zeros(n)
    white = rng.standard_normal(n)
    for i, (name, a, b) in enumerate(notes):
        f0 = hz(name)

        def shape(f, f0=f0):
            h = np.zeros(len(f))
            for k, w in enumerate([1.0, 0.8, 0.55, 0.4, 0.3, 0.2], start=1):
                bw = 40.0 * k ** 0.6
                h += w / (1.0 + ((f - k * f0) / bw) ** 2)
            h += 0.035 * np.exp(-0.5 * (np.log2(np.maximum(f, 1.0) / 3200.0) / 0.7) ** 2)
            return h.astype(complex)
        seg = fd_filter(white, shape, tail=4096)
        seg /= np.sqrt(np.mean(seg ** 2))
        lo = 1.0 if i == 0 else smooth((t - (a - t0) + 0.06) / 0.12)
        hi = 1.0 if i == len(notes) - 1 else 1.0 - smooth((t - (b - t0) + 0.06) / 0.12)
        breath += seg * lo * hi
    breath_amp = env * (0.17 + 0.42 * np.exp(-t / 0.13)) * (1.0 + 0.3 * slow_noise(rng, n, 11.0))
    out = tone + breath * breath_amp
    return t0, out * vel


FLUTE_TONE = chain(biquad('hp', 180.0, 0.7), biquad('peak', 1500.0, 1.0, -2.0), biquad('lp', 6500.0, 0.7))


# Pad and drone. Three slightly detuned voices per pitch with a soft roll-off.

def pad_voice(freq, points, rng, rolloff=2.2, partials=6):
    """points is a list of (time, level) breakpoints. Returns stereo."""
    t = np.arange(N) / SR
    times, levels = zip(*points)
    env = np.interp(t, times, levels)
    k = int(0.4 * SR)
    win = np.hanning(k)
    env = np.convolve(np.pad(env, k // 2, mode='edge'), win / win.sum(), mode='valid')[:N]
    out = np.zeros((N, 2))
    for cents, pan in ((-5.0, -0.7), (0.5, 0.0), (5.5, 0.7)):
        f = freq * 2.0 ** (cents / 1200.0)
        drift = 2.0 ** (2.0 * slow_noise(rng, N, 0.25) / 1200.0)
        phase = 2.0 * np.pi * f * np.cumsum(drift) / SR
        v = np.zeros(N)
        for h in range(1, partials + 1):
            v += np.sin(h * phase + rng.uniform(0, 2 * np.pi)) / h ** rolloff
        v *= env * (1.0 + 0.22 * slow_noise(rng, N, 0.18))
        out[:, 0] += v * np.cos((pan + 1.0) * np.pi / 4.0)
        out[:, 1] += v * np.sin((pan + 1.0) * np.pi / 4.0)
    return out / 3.0


# Taiko. A low drum head with a falling pitch and a short soft slap.

def taiko_hit(vel, rng):
    n = int(1.8 * SR)
    t = np.arange(n) / SR
    f = 60.0 + 34.0 * np.exp(-t / 0.035)
    phase = 2.0 * np.pi * np.cumsum(f) / SR
    body = np.sin(phase) * np.exp(-t / 0.30)
    body += 0.32 * np.sin(1.59 * phase + 0.4) * np.exp(-t / 0.12)
    body += 0.12 * np.sin(2.30 * phase + 1.0) * np.exp(-t / 0.07)
    slap = rng.standard_normal(n) * np.exp(-t / 0.020)
    slap = fd_filter(slap, chain(biquad('lp', 700.0, 0.7), biquad('hp', 90.0, 0.7)), tail=4096)
    out = body + 0.22 * slap
    ramp = int(0.004 * SR)
    out[:ramp] *= 0.5 - 0.5 * np.cos(np.pi * np.arange(ramp) / ramp)
    out[-2400:] *= np.linspace(1.0, 0.0, 2400)
    return out * vel


# Reverb. A synthetic room response: shaped noise that decays faster at high
# frequencies, plus a few early reflections. Convolved with the send bus.

def room_response(rng, length=2.8):
    n = int(length * SR)
    t = np.arange(n) / SR
    bands = [(150, 1.9), (400, 2.0), (1000, 1.8), (2500, 1.4), (5000, 1.0), (9000, 0.6)]
    ir = np.zeros((n, 2))
    for ch in range(2):
        white = rng.standard_normal(n)
        spec = np.fft.rfft(white)
        f = np.fft.rfftfreq(n, 1.0 / SR)
        logf = np.log2(np.maximum(f, 1.0))
        acc = np.zeros(n)
        centers = [np.log2(c) for c, _ in bands]
        for i, (_, rt) in enumerate(bands):
            lo = centers[i - 1] if i > 0 else centers[0] - 2.0
            hi = centers[i + 1] if i < len(bands) - 1 else centers[-1] + 1.0
            up = smooth((logf - lo) / (centers[i] - lo))
            down = 1.0 - smooth((logf - centers[i]) / (hi - centers[i]))
            if i == 0:
                up = smooth((logf - lo) / (centers[i] - lo))
            mask = np.sqrt(np.clip(up * down, 0.0, 1.0))
            band = np.fft.irfft(spec * mask, n)
            acc += band * np.exp(-6.91 * t / rt)
        acc *= smooth(t / 0.035)            # the diffuse field builds up, no slapback
        for _ in range(7):                  # early reflections
            d = int(rng.uniform(0.009, 0.060) * SR)
            acc[d] += rng.choice([-1.0, 1.0]) * rng.uniform(3.0, 7.0) * np.exp(-d / (0.03 * SR))
        ir[:, ch] = acc
    pre = int(0.018 * SR)
    ir = np.vstack([np.zeros((pre, 2)), ir])
    ir = fd_filter(ir, chain(biquad('hp', 220.0, 0.7), biquad('lp', 7500.0, 0.7)), tail=4096)
    return ir / np.sqrt(np.sum(ir ** 2, axis=0, keepdims=True))


def convolve_stereo(mono, ir):
    size = _pad_len(len(mono), len(ir))
    spec = np.fft.rfft(mono, size)
    out = np.empty((len(mono), 2))
    for ch in range(2):
        out[:, ch] = np.fft.irfft(spec * np.fft.rfft(ir[:, ch], size), size)[:len(mono)]
    return out


# Loudness, ITU-R BS.1770 with gating, and a look-ahead limiter.

def integrated_lufs(x):
    def k_weight(f):
        z = np.exp(-2j * np.pi * f / SR)
        shelf = (1.53512485958697 - 2.69169618940638 * z + 1.19839281085285 * z * z) / \
                (1.0 - 1.69065929318241 * z + 0.73248077421585 * z * z)
        high = (1.0 - 2.0 * z + z * z) / (1.0 - 1.99004745483398 * z + 0.99007225036621 * z * z)
        return shelf * high
    y = fd_filter(x, k_weight)
    block, hop = int(0.4 * SR), int(0.1 * SR)
    sq = np.cumsum(np.vstack([np.zeros((1, 2)), y ** 2]), axis=0)
    starts = np.arange(0, len(y) - block + 1, hop)
    power = ((sq[starts + block] - sq[starts]) / block).sum(axis=1)
    loud = -0.691 + 10.0 * np.log10(np.maximum(power, 1e-12))
    keep = power[loud > -70.0]
    if len(keep) == 0:
        return -70.0
    rel = -0.691 + 10.0 * np.log10(keep.mean()) - 10.0
    keep = power[(loud > -70.0) & (loud > rel)]
    return -0.691 + 10.0 * np.log10(keep.mean())


def limit(x, ceiling):
    peak = np.max(np.abs(x), axis=1)
    want = np.minimum(1.0, ceiling / np.maximum(peak, 1e-9))
    if want.min() >= 1.0:
        return x, 0.0
    hold = int(0.012 * SR)
    padded = np.pad(want, hold, mode='edge')
    view = np.lib.stride_tricks.sliding_window_view(padded, 2 * hold + 1)
    held = view.min(axis=1)
    win = np.hanning(hold | 1)
    gain = np.convolve(np.pad(held, len(win) // 2, mode='edge'), win / win.sum(), mode='valid')[:len(x)]
    return x * gain[:, None], -20.0 * np.log10(gain.min())


# Score. Times are seconds in the video.

def build_score():
    """Returns (koto, flute, taiko, pad). Koto rows are (time, name, velocity, bend)."""
    K = []

    def k(t, name, vel, bend=None):
        K.append((t, name, vel, bend))

    def pair(t, low, high, vel):          # two strings an octave or fifth apart, low one first
        k(t - 0.022, low, vel * 0.72)
        k(t, high, vel)

    # Title, 0 to 3. Sparse.
    pair(0.35, 'D3', 'D4', 0.62)
    k(1.85, 'A4', 0.50, ('ret', 100))
    # Desktop appears near 3. A small rise.
    k(3.00, 'A3', 0.40); k(3.115, 'D4', 0.44); k(3.23, 'E4', 0.48); k(3.35, 'A4', 0.66)
    k(3.85, 'D5', 0.46)
    # "move the bar to the bottom", 4.35 to 8.2. Enter lands at 7.05.
    pair(4.35, 'D3', 'D4', 0.72)
    k(5.35, 'A4', 0.54); k(5.85, 'Bb4', 0.50); k(6.35, 'A4', 0.54, ('yuri', 11))
    k(7.10, 'F4', 0.66); k(7.85, 'E4', 0.48, ('tsuki', 100))
    # "tokyo night", 8.3 to 11.9. The theme changes from 10.42.
    pair(8.35, 'A3', 'D4', 0.70)
    k(9.35, 'E4', 0.50); k(9.85, 'F4', 0.50)
    pair(10.40, 'A3', 'A4', 0.70)
    k(10.65, 'D5', 0.50); k(10.90, 'E5', 0.52); k(11.35, 'D5', 0.46, ('yuri', 10))
    # "gaps to 8", 12.0 to 17.2. The gaps open from 15.4.
    k(12.00, 'A3', 0.50)
    pair(12.35, 'D3', 'D4', 0.68)
    k(13.35, 'F4', 0.50); k(13.85, 'E4', 0.48); k(14.35, 'D4', 0.46)
    k(14.62, 'A4', 0.64)
    k(15.38, 'A4', 0.58, ('han', 100))    # plucked as Bb, released to A while the gaps widen
    k(16.35, 'F4', 0.48); k(16.85, 'E4', 0.48, ('yuri', 11))
    # Workspace switch, 17.35 to 17.9. A falling run across the strings.
    run = ['A5', 'F5', 'E5', 'D5', 'Bb4', 'A4', 'F4', 'E4']
    for i, name in enumerate(run):
        k(17.35 + 0.068 * i + 0.004 * i * i * 0.5, name, 0.42 - 0.018 * i)
    pair(18.02, 'D3', 'D4', 0.58)
    # "change the background to sunset.jpg", 18.5 to 22.6. Wallpaper changes at 21.15.
    k(18.50, 'A3', 0.50)
    k(19.35, 'D4', 0.50); k(19.85, 'E4', 0.50); k(20.35, 'F4', 0.54, ('yuri', 11))
    pair(21.15, 'D4', 'A4', 0.70)
    k(21.65, 'Bb4', 0.48); k(22.15, 'A4', 0.48); k(22.65, 'F4', 0.44)
    # Montage, 23.4 to 32.35. Cards land every two seconds. Fuller texture:
    # a quiet low pattern under the melody, bass moving D, Bb, A, D.
    low = [(23.35, 'D3'), (23.85, 'A3'), (24.35, 'D4'), (24.85, 'A3'),
           (25.35, 'D3'), (25.85, 'A3'), (26.35, 'D4'), (26.85, 'F3'),
           (27.35, 'D3'), (27.85, 'A3'), (28.35, 'Bb2'), (28.85, 'F3'),
           (29.35, 'D4'), (29.85, 'F3'), (30.35, 'A2'), (30.85, 'E3'),
           (31.35, 'A3'), (31.85, 'E3')]
    for i, (t, name) in enumerate(low):
        k(t - 0.012, name, 0.40 if i % 4 == 0 else 0.31)
    k(23.35, 'D5', 0.74)
    k(24.35, 'F5', 0.54); k(24.85, 'E5', 0.50)
    k(25.35, 'A5', 0.68)
    k(26.35, 'D5', 0.50); k(26.85, 'F5', 0.50)
    k(27.35, 'E5', 0.66, ('yuri', 10)); k(27.85, 'D5', 0.48)
    k(28.35, 'F5', 0.60); k(28.85, 'D5', 0.48)
    k(29.35, 'Bb4', 0.66); k(29.85, 'D5', 0.50)
    k(30.35, 'E5', 0.60, ('yuri', 10))
    k(31.35, 'A4', 0.50); k(31.85, 'A4', 0.48, ('han', 100))
    # Facts card one, 32.4 to 37.4. Thinner again.
    pair(32.35, 'D3', 'D4', 0.68)
    k(33.35, 'A4', 0.50)
    k(34.35, 'F4', 0.48); k(34.85, 'E4', 0.46, ('tsuki', 100))
    k(35.85, 'D4', 0.48); k(36.85, 'A3', 0.44)
    # Facts card two, 37.4 to 42.0.
    pair(37.35, 'A3', 'A4', 0.62)
    k(38.35, 'A4', 0.50, ('han', 100))
    k(39.35, 'F4', 0.48); k(39.85, 'E4', 0.48, ('yuri', 11))
    k(41.35, 'E4', 0.42); k(41.85, 'A3', 0.46)
    # End card, 42.0 on. The seal stamps down near 42.4. Resolve to D.
    pair(42.40, 'D3', 'D4', 0.68)
    k(42.47, 'D5', 0.40)
    k(43.35, 'A4', 0.48); k(43.85, 'F4', 0.46); k(44.35, 'E4', 0.48, ('tsuki', 100))
    k(45.35, 'D3', 0.46); k(45.47, 'A3', 0.42); k(45.59, 'D4', 0.54)
    k(46.10, 'D5', 0.34)

    flute = [
        ([('A4', 10.55, 12.75)], 0.80),
        ([('D5', 21.25, 23.30)], 0.72),
        ([('A4', 24.40, 26.25), ('Bb4', 26.25, 27.25), ('A4', 27.25, 28.15)], 0.85),
        ([('D5', 28.50, 30.30), ('A4', 30.30, 32.00)], 0.80),
        ([('D4', 45.70, 48.30)], 0.80),
    ]

    taiko = [(23.38, 0.75), (32.38, 0.70), (42.42, 0.85)]

    pad = [
        ('D2', [(0, 0), (2.5, .50), (3.8, .80), (23, .80), (24.5, 1.0), (28.3, .80), (32.3, .80),
                (33.2, .90), (42, .80), (43, .90), (46.3, .70), (48.8, 0)], 1.9, 8),
        ('D3', [(0, 0), (2.5, .30), (4.2, .65), (30.2, .65), (30.9, .35), (32.2, .35), (33, .65),
                (44, .60), (48.8, 0)], 2.2, 6),
        ('A2', [(2.8, 0), (4.2, .50), (28.0, .50), (28.7, 0), (30.1, 0), (30.8, .60), (32.5, .50),
                (44, .45), (47.5, 0)], 2.2, 6),
        ('A3', [(3.0, 0), (4.8, .45), (28.0, .45), (28.7, 0), (30.1, 0), (30.8, .50), (32.5, .45),
                (42, .40), (46.5, 0)], 2.4, 5),
        ('F3', [(22.8, 0), (24.5, .45), (30.0, .45), (30.7, 0)], 2.4, 5),
        ('D4', [(22.8, 0), (25.0, .30), (32.0, .30), (34.5, 0)], 2.6, 4),
        ('Bb2', [(28.0, 0), (28.7, .55), (30.0, .55), (30.7, 0)], 2.2, 6),
        ('E3', [(30.1, 0), (30.8, .45), (32.0, .45), (32.8, 0)], 2.4, 5),
    ]
    return K, flute, taiko, pad


def place(bus, start, mono, pan, gain=1.0):
    i = int(round(start * SR))
    if i >= N:
        return
    if i < 0:
        mono, i = mono[-i:], 0
    m = min(len(mono), N - i)
    angle = (np.clip(pan, -1.0, 1.0) + 1.0) * np.pi / 4.0
    bus[i:i + m, 0] += mono[:m] * gain * np.cos(angle)
    bus[i:i + m, 1] += mono[:m] * gain * np.sin(angle)


def render():
    rng = np.random.default_rng(SEED)
    koto_rows, flute_rows, taiko_rows, pad_rows = build_score()

    # Koto
    koto_rows = sorted(koto_rows)
    koto = np.zeros((N, 2))
    for i, (t, name, vel, bend) in enumerate(koto_rows):
        note = koto_note(hz(name), vel, bend, rng)
        # Plucking a string again stops what was ringing on it.
        again = [t2 for t2, name2, _, _ in koto_rows[i + 1:] if name2 == name]
        if again:
            cut = int((again[0] - t) * SR)
            if cut < len(note):
                f = int(0.03 * SR)
                note = note[:cut + f].copy()
                note[-f:] *= np.linspace(1.0, 0.0, f)
        pan = float(np.clip((midi(name) - 62) / 45.0, -0.22, 0.32))
        place(koto, t + rng.uniform(-0.006, 0.006), note, pan)
    koto = fd_filter(koto, KOTO_BODY)

    # Shakuhachi
    flute = np.zeros((N, 2))
    for notes, vel in flute_rows:
        start, mono = flute_phrase(notes, vel, rng)
        place(flute, start, mono, 0.22)
    flute = fd_filter(flute, FLUTE_TONE)

    # Taiko
    drum = np.zeros((N, 2))
    for t, vel in taiko_rows:
        place(drum, t, taiko_hit(vel, rng), 0.0)

    # Pad
    pad = np.zeros((N, 2))
    for name, points, rolloff, partials in pad_rows:
        level = 1.0 if name != 'D2' else 0.6
        pad += level * pad_voice(hz(name), points, rng, rolloff, partials)
    pad = fd_filter(pad, chain(biquad('hp', 45.0, 0.7), biquad('lp', 2200.0, 0.6)))

    # Balance. Stems are set against each other by loudness, then summed.
    stems = {'koto': koto, 'flute': flute, 'taiko': drum, 'pad': pad}
    offsets = {'koto': 0.0, 'flute': -7.5, 'pad': -12.5}
    for name, rel in offsets.items():
        stems[name] *= 10.0 ** ((-20.0 + rel - integrated_lufs(stems[name])) / 20.0)
    stems['taiko'] *= 0.20 / np.max(np.abs(stems['taiko']))

    sends = {'koto': 0.17, 'flute': 0.30, 'taiko': 0.08, 'pad': 0.08}
    send = sum(stems[name].mean(axis=1) * g for name, g in sends.items())
    wet = convolve_stereo(send, room_response(rng))
    stems['reverb'] = wet

    mix = sum(stems.values())
    master = chain(biquad('hp', 30.0, 0.7))
    t = np.arange(N) / SR
    fade = 1.0 - smooth((t - (DURATION - FADE_OUT)) / FADE_OUT)
    fade *= smooth(t / 0.02)

    def finish(x):
        return fd_filter(x, master) * fade[:, None]

    mix = finish(mix)
    # Even out the two channels.
    rms = np.sqrt((mix ** 2).mean(axis=0))
    mix *= (np.sqrt(rms[0] * rms[1]) / rms)[None, :]
    ceiling = 10.0 ** (CEILING_DB / 20.0)
    reduction = 0.0
    for _ in range(3):
        mix *= 10.0 ** ((TARGET_LUFS - integrated_lufs(mix)) / 20.0)
        mix, r = limit(mix, ceiling)
        reduction = max(reduction, r)
    stats = {
        'lufs': integrated_lufs(mix),
        'peak_db': 20.0 * np.log10(np.max(np.abs(mix))),
        'dc': np.abs(mix.mean(axis=0)).max(),
        'limiter_db': reduction,
    }
    return mix, {name: finish(s) for name, s in stems.items()}, stats


def write_wav(path, x, bits=24):
    rng = np.random.default_rng(1)
    full = 2 ** (bits - 1)
    dither = (rng.random(x.shape) - rng.random(x.shape)) / full   # triangular, one step wide
    q = np.clip(np.round((x + dither) * full), -full, full - 1).astype(np.int32)
    with wave.open(path, 'wb') as w:
        w.setnchannels(x.shape[1])
        w.setsampwidth(bits // 8)
        w.setframerate(SR)
        if bits == 16:
            w.writeframes(q.astype('<i2').tobytes())
        else:
            raw = q.astype('<i4').view(np.uint8).reshape(-1, 4)[:, :3]
            w.writeframes(raw.tobytes())


def main(argv):
    here = os.path.dirname(os.path.abspath(__file__))
    out = os.path.join(here, '..', 'makase-theme.flac')
    stems_dir = None
    args = list(argv[1:])
    if '--stems' in args:
        i = args.index('--stems')
        stems_dir = args[i + 1]
        del args[i:i + 2]
    if args:
        out = args[0]
    mix, stems, stats = render()
    print('integrated loudness %.2f LUFS, sample peak %.2f dBFS, dc %.1e, limiter %.2f dB'
          % (stats['lufs'], stats['peak_db'], stats['dc'], stats['limiter_db']))
    if stems_dir:
        os.makedirs(stems_dir, exist_ok=True)
        for name, s in stems.items():
            write_wav(os.path.join(stems_dir, name + '.wav'), s)
    ext = os.path.splitext(out)[1].lower()
    if ext == '.wav':
        write_wav(out, mix)
    else:
        tmp = out + '.tmp.wav'
        write_wav(tmp, mix)
        codec = ['-c:a', 'flac', '-compression_level', '12', '-sample_fmt', 's16'] if ext == '.flac' \
            else ['-c:a', 'aac', '-b:a', '192k']
        try:
            subprocess.run(['ffmpeg', '-loglevel', 'error', '-y', '-i', tmp] + codec + [out], check=True)
        finally:
            os.remove(tmp)
    print('wrote', os.path.normpath(out))


if __name__ == '__main__':
    main(sys.argv)
