#!/usr/bin/env python3
"""Trains the small net of Phase 2's voice (core/src/p25/two/half.rs), which answers the one question that half the bits leave open in each piece: which of two words is the second. Needs numpy.

    cargo build --release -p beowulf-core --features two --example p25_two_features     # what the radio's own code sees
    python3 tools/p25_two_net.py EXAMPLE CODER dev-clean.tar.gz                         # writes core/src/p25/two/net.bin, in a minute
    python3 tools/p25_two_net.py EXAMPLE FOLDER                                         # the same with people coded before

CODER is made from tools/p25_two_coder.cc, and dev-clean.tar.gz are the same 40 people who read aloud as for Phase 1's net (LibriSpeech, by Vassil Panayotov and others, https://www.openslr.org/12,
CC BY 4.0), prepared the same way, 45 seconds of each. FOLDER has a file for each of them, seven bytes for each piece of voice. Every seventh person the net never hears: by them it's judged.
"""
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import p25_net as N  # noqa: E402

HERE = Path(__file__).resolve().parents[1]
IN, HIDDEN = 33, 16


def coded(coder, tar, folder):
    """Each person as a radio's microphone hears them, as tools/p25_net.py has them (the same seeds), and then through the half-rate coder."""
    N.SECONDS = 45
    for i, files in enumerate(N.people(tar).values()):
        r, out, n = np.random.default_rng(i), [], 0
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
            if n > N.SECONDS * 8_000:
                break
        sound = np.concatenate(out).astype("<i2").tobytes()
        Path(folder, "p%02d.amb" % i).write_bytes(subprocess.run([coder], input=sound, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, check=True).stdout)


def seen(example, files):
    """What the net sees: for each piece worth learning from, the right answer's 33 numbers and the other one's, in 256ths."""
    x, who = [], []
    with tempfile.TemporaryDirectory() as d:
        for i, f in enumerate(files):
            subprocess.run([example, str(f), d + "/x"], check=True)
            r = np.frombuffer(Path(d + "/x").read_bytes(), np.uint8).reshape(-1, 1 + 4 * IN)
            keep = r[:, 0] == 1
            x.append(r[keep, 1:].copy().view("<i2").reshape(-1, 2, IN))
            who += [i] * keep.sum()
    return np.concatenate(x).astype(np.float32) / 256, np.array(who)


def learn(x, rounds=10, many=256):
    r = np.random.default_rng(1)
    p = [r.normal(0, np.sqrt(1 / IN), (IN, HIDDEN)).astype(np.float32), np.zeros(HIDDEN, np.float32), r.normal(0, .5, HIDDEN).astype(np.float32)]
    adam, rate = N.Adam(p), N.rates(rounds * (len(x) // many), 4e-3)
    for _ in range(rounds):
        order = r.permutation(len(x))
        for k in range(0, len(x) - many + 1, many):
            y = x[order[k:k + many]].reshape(-1, IN)
            h = y @ p[0] + p[1]
            s = (np.maximum(h, 0) @ p[2]).reshape(-1, 2)
            g = N.likely(s[:, 1] - s[:, 0]) / many
            g = np.stack([-g, g], 1).reshape(-1).astype(np.float32)
            back = g[:, None] * p[2][None] * (h > 0)
            adam.step([y.T @ back, back.sum(0), np.maximum(h, 0).T @ g], next(rate))
    return p


def packed(p):
    """The weights in 32nds, a byte each, hidden unit by hidden unit; where each unit begins, in 8192ths (the numbers it sees are in 256ths), four bytes; then how much each counts, in 32nds."""
    w = np.clip(np.round(p[0].T * 32), -127, 127).astype(np.int8)
    b = np.round(p[1] * 8192).astype("<i4")
    o = np.clip(np.round(p[2] * 32), -127, 127).astype(np.int8)
    return w, b, o, w.tobytes() + b.tobytes() + o.tobytes()


def right(w, b, o, x):
    """How often the right answer wins, as the radio works it out."""
    y = np.round(x * 256).astype(np.int64)
    s = np.maximum(y @ w.T.astype(np.int64) + b, 0) @ o.astype(np.int64)
    return float((s[:, 0] > s[:, 1]).mean())


def main():
    example = sys.argv[1]
    out = HERE / "core/src/p25/two/net.bin"
    with tempfile.TemporaryDirectory() as d:
        if len(sys.argv) > 3:
            coded(sys.argv[2], sys.argv[3], d)
            folder = Path(d)
        else:
            folder = Path(sys.argv[2])
        x, who = seen(example, sorted(folder.glob("*.amb")))
    judge = who % 7 == 0
    print(f"{(~judge).sum()} pieces to learn from, {judge.sum()} to judge by")
    p = learn(x[~judge])
    w, b, o, body = packed(p)
    print(f"the right answer wins {right(w, b, o, x[judge]):.3f} of the time, on people the net hasn't heard ({right(w, b, o, x[~judge]):.3f} on the others)")
    out.write_bytes(body)
    print(f"{out.name}: {len(body)} bytes")


if __name__ == "__main__":
    main()
