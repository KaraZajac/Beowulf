#!/usr/bin/env python3
"""Trains the small net of the digital voices (core/src/p25/net.rs), which has to say what sounds like speech where the radio hears only half of the bits. Needs numpy, ffmpeg, and some 10 minutes.

    cargo build --release -p beowulf-core --example p25_net         # what the radio's own code sees
    python3 tools/p25_net.py EXAMPLE CODER dev-clean.tar.gz         # writes core/src/p25/net.bin

EXAMPLE is that program, CODER is made from tools/p25_coder.cc, and dev-clean.tar.gz are 40 people who read aloud, from LibriSpeech by Vassil Panayotov and others (https://www.openslr.org/12, CC BY 4.0). Of every
seventh one the net hears nothing: by them it's judged. Each piece of voice comes with the right signs and with wrong ones, and the net learns to like the right ones more.
"""
import collections
import io
import os
import subprocess
import sys
import tarfile
import tempfile
import time
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

for name in ("OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS", "MKL_NUM_THREADS", "FLEXIBLAS_NUM_THREADS"):
    os.environ.setdefault(name, "2")
import numpy as np  # noqa: E402

HERE = Path(__file__).resolve().parents[1]
IN, HIDDEN, SECONDS = 91, 24, 95
WORDS = (12, 12, 12, 12, 11, 11, 11, 7)
GROUPS = [0, 2, 5, 7, 9, 11]  # nobody hears whether these are tones


# --- people, as a radio's microphone hears them ---

def spoken(job):
    """One of them, coded: sentences with more or less bass, as loud as people are, and half of them with an engine, wind or a room around them."""
    files, coder, seed = job
    r, out, n = np.random.default_rng(seed), [], 0
    for f in files:
        cut = f"highpass=f={r.integers(80, 250)},lowpass=f={r.integers(3300, 3900)}"
        x = np.frombuffer(subprocess.run(["ffmpeg", "-v", "error", "-i", "pipe:0", "-af", cut, "-ar", "8000", "-ac", "1", "-f", "s16le", "-"], input=f, stdout=subprocess.PIPE, check=True).stdout, "<i2").astype(float)
        x -= x.mean()
        x *= 3000 * 10 ** (r.uniform(-8, 5) / 20) / (np.sqrt((x[abs(x) > abs(x).max() / 30] ** 2).mean()) + 1)
        if r.random() < .5:
            f = np.fft.rfft(r.normal(0, 1, len(x))) * (1 + (np.fft.rfftfreq(len(x), 1 / 8000) / r.uniform(150, 900)) ** 2) ** -r.uniform(.2, .8)
            q = np.fft.irfft(f, len(x))
            x += q / q.std() * np.sqrt((x ** 2).mean()) * 10 ** (-r.uniform(8, 26) / 20)
        out.append(np.clip(x, -32_000, 32_000))
        n += len(x)
        if n > SECONDS * 8_000:
            break
    sound = np.concatenate(out).astype("<i2").tobytes()
    return np.frombuffer(subprocess.run([coder], input=sound, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, check=True).stdout, "<i2").reshape(-1, 8).astype(int)


def people(tar):
    """Enough sentences of each."""
    by, size = collections.defaultdict(list), collections.Counter()
    with tarfile.open(tar) as t:
        for m in t:
            who = Path(m.name).name.split("-")[0]
            if m.name.endswith(".flac") and size[who] < SECONDS * 40_000:
                by[who].append(t.extractfile(m).read())
                size[who] += m.size
    return dict(sorted(by.items()))


# --- what's sent of it ---

def golay(v):
    w = v << 11
    for i in range(22, 10, -1):
        w = np.where(w >> i & 1, w ^ 0xC75 << (i - 11), w)
    return v << 11 | w


def hamming(v):
    p = np.zeros_like(v)
    for i, n in enumerate((15, 14, 13, 12, 11, 10, 9, 7, 6, 5, 3)):
        p ^= n * (v >> (10 - i) & 1)
    return v << 4 | p


def bits(v, n):
    return v[:, None] >> np.arange(n - 1, -1, -1) & 1


def signs(u):
    """The 74 signs of each piece as src/p25/guess.rs has them: the first bit of each of the 72 symbols, and at the end the two of the second and fourth word that nobody hears."""
    words = [golay(u[:, i]) for i in range(4)] + [hamming(u[:, i]) for i in range(4, 7)] + [u[:, 7]]
    b, mix = np.concatenate([bits(w, n) for w, n in zip(words, (23,) * 4 + (15,) * 3 + (7,))], 1), u[:, 0] << 4
    for i in range(114):
        mix = 173 * mix + 13849 & 0xFFFF
        b[:, 23 + i] ^= mix >> 15
    at = [r + 24 * (c ^ r & 1) for r in range(24) for c in range(0, 6, 2)]
    return np.concatenate([b[:, at], words[1][:, None] >> 22 & 1, words[3][:, None] >> 20 & 1], 1)


def about(u, new):
    """How many harmonics each piece has, in groups of three, which groups are tones, and how loud it is."""
    b, i = np.concatenate([bits(u[:, i], n) for i, n in enumerate(WORDS)], 1), np.arange(len(u))
    height = b[:, :6] @ (1 << np.arange(7, 1, -1)) + b[:, 85] * 2 + b[:, 86]
    groups = np.minimum((((height + 40) >> 2) * 60647 >> 16) // 3 + ((((height + 40) >> 2) * 60647 >> 16) % 3 > 0), 12)
    behind = lambda k: b[i, np.minimum(48 + groups + k, 87)]
    loud = b[:, 6] * 32 + b[:, 7] * 16 + b[:, 8] * 8 + behind(0) * 4 + behind(1) * 2 + b[:, 84]
    return groups, b[:, 48:60], np.where(height < 208, loud, 0), new | np.concatenate([[True], height[:-1] >= 208])


# --- learning ---

class Adam:
    def __init__(self, p):
        self.p, self.m, self.v, self.t = p, [np.zeros_like(x) for x in p], [np.zeros_like(x) for x in p], 0

    def step(self, g, rate):
        self.t += 1
        for p, g, m, v in zip(self.p, g, self.m, self.v):
            g = g + 2e-4 * p
            m[...] = .9 * m + .1 * g
            v[...] = .999 * v + .001 * g * g
            p -= rate * (m / (1 - .9 ** self.t)) / (np.sqrt(v / (1 - .999 ** self.t)) + 1e-8)
            np.clip(p, -3.9, 3.9, out=p)  # what fits into a byte


def likely(x):
    return 1 / (1 + np.exp(-np.clip(x, -30, 30)))


def rates(steps, most):
    return (most * min(1, i / 200) * (1 - i / steps) + 1e-5 for i in range(1, steps + 1))


def score(p, x):
    return np.maximum(x @ p[0] + p[1], 0) @ p[2]


def judge(p, x, ok):
    """How often the right signs win against each of the wrong ones."""
    s = score(p, x.reshape(-1, IN)).reshape(-1, 9)
    return [round(float((s[:, 0] > s[:, k])[ok[:, k]].mean()), 3) for k in range(1, 9)]


def learn(x, ok, rounds=10, many=128):
    r = np.random.default_rng(1)
    p = [r.normal(0, np.sqrt(1 / IN), (IN, HIDDEN)).astype(np.float32), np.zeros(HIDDEN, np.float32), r.normal(0, .5, HIDDEN).astype(np.float32)]
    weight, adam, rate = np.array([0, 1, 1, .7, .7, .7, .7, .7, .7], np.float32), Adam(p), rates(rounds * (len(x) // many), 4e-3)
    for _ in range(rounds):
        order = r.permutation(len(x))
        for k in range(0, len(x) - many + 1, many):
            i = order[k:k + many]
            y = x[i].reshape(-1, IN)
            h = y @ p[0] + p[1]
            s = (np.maximum(h, 0) @ p[2]).reshape(-1, 9)
            g = (likely(s - s[:, :1])) * weight * ok[i]
            g[:, 0] = -g[:, 1:].sum(1)
            g = (g / many).reshape(-1).astype(np.float32)
            back = g[:, None] * p[2][None] * (h > 0)
            adam.step([y.T @ back, back.sum(0), np.maximum(h, 0).T @ g], next(rate))
    return p


def tones(x, tone, there, rounds=12, many=256):
    """Is a group a tone? One weight for everything there is to see."""
    r = np.random.default_rng(3)
    p = [np.zeros((IN, 6), np.float32), np.zeros(6, np.float32)]
    adam, rate = Adam(p), rates(rounds * (len(x) // many), 5e-3)
    for _ in range(rounds):
        order = r.permutation(len(x))
        for k in range(0, len(x) - many + 1, many):
            i = order[k:k + many]
            g = ((likely(x[i] @ p[0] + p[1]) - tone[i]) * there[i] / many).astype(np.float32)
            adam.step([x[i].T @ g, g.sum(0)], next(rate))
    return p


def packed(p, t):
    """All weights in 32nds, a byte each, and where each sum begins in 32nds of 256ths, four bytes."""
    byte, begin = lambda w: np.clip(np.round(w * 32), -127, 127).astype(np.int8).tobytes(), lambda w: np.round(w * 32 * 256).astype("<i4").tobytes()
    return byte(p[0].T) + begin(p[1]) + byte(p[2]) + byte(t[0].T) + begin(t[1])


def main():
    example, coder, tar = (str(Path(a).resolve()) for a in sys.argv[1:4])
    out = Path(sys.argv[4]) if len(sys.argv) > 4 else HERE / "core/src/p25/net.bin"
    began = time.time()
    say = lambda what: print(f"{time.time() - began:4.0f} s  {what}", flush=True)
    by = people(tar)
    with ProcessPoolExecutor(min(8, os.cpu_count() or 1)) as pool:
        coded = list(pool.map(spoken, [(f, coder, i) for i, f in enumerate(by.values())]))
    u, who = np.concatenate(coded), np.concatenate([np.full(len(c), i) for i, c in enumerate(coded)])
    groups, tone, loud, new = about(u, np.concatenate([[True], who[1:] != who[:-1]]))
    say(f"{len(u) / 3000:.0f} minutes of {len(coded)} people")
    with tempfile.TemporaryDirectory() as d:
        np.concatenate([new[:, None], signs(u)], 1).astype(np.uint8).tofile(d + "/in")
        subprocess.run([example, d + "/in", d + "/out"], check=True)
        seen = np.fromfile(d + "/out", "<i2").reshape(-1, 9, IN)
    ok = seen[:, :, 0] > -30_000
    keep = ok[:, 0] & (loud > 14) & ~new
    x, ok, groups, tone, others = (seen[keep] / 256).astype(np.float32), ok[keep], groups[keep], tone[keep], who[keep] % 7 == 0
    say(f"{(~others).sum()} pieces to learn from, {others.sum()} to judge by")
    there, tone = (groups[:, None] > np.array(GROUPS)).astype(np.float32), tone[:, GROUPS].astype(np.float32)
    t = tones(x[~others, 0], tone[~others], there[~others])
    right = ((x[others, 0] @ t[0] + t[1] > 0) == (tone[others] > 0)) & (there[others] > 0)
    say(f"tones right: {[round(float(v), 3) for v in right.sum(0) / there[others].sum(0)]}")
    p = learn(x[~others], ok[~others])
    e = judge(p, x[others], ok[others])
    say(f"the right signs win against either unheard one {e[:2]}, one behind the first word {e[2:5]}, one in it {e[5:]}")
    b = packed(p, t)
    out.write_bytes(b)
    say(f"{out.name}: {len(b)} bytes")


if __name__ == "__main__":
    main()
