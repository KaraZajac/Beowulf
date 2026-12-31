#!/usr/bin/env python3
"""Trains the small net of Phase 2's voice (core/src/p25/two/half.rs). Half the bits leave one question open in each piece, which of two words is the second, and sometimes a sign that was heard is the wrong one. The net says
how much a reading sounds like speech behind the last piece. Needs numpy.

    cargo build --release -p beowulf-core --example p25_two_features                    # what the radio's own code sees
    python3 tools/p25_two_net.py EXAMPLE CODER dev-clean.tar.gz                         # writes core/src/p25/two/net.bin, in some minutes
    python3 tools/p25_two_net.py EXAMPLE FOLDER                                         # the same with people coded before

CODER is made from tools/p25_two_coder.cc, and dev-clean.tar.gz are the same 40 people who read aloud as for Phase 1's net (LibriSpeech, by Vassil Panayotov and others, https://www.openslr.org/12,
CC BY 4.0), prepared the same way, 150 seconds of each. FOLDER has a file for each of them, seven bytes for each piece of voice.

It learns under a radio's conditions: signs are wrong as often as they were on a real one and on weaker signals (LEVELS), and the voice goes on with what the net itself has said, not with the right answers. That's the net
that EXAMPLE was built with, so the best one comes out if it's built and trained once more. Every seventh person the net never hears: by them it's judged. Another seventh chooses the best of several beginnings.
"""
import concurrent.futures
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(Path(__file__).resolve().parent), str(HERE / "emu")]
import p25_net as N  # noqa: E402
import p25_two as P  # noqa: E402

IN, HIDDEN, SECONDS = 33, 16, 150
# How many signs aren't certain, how many of those are wrong, and how many of the others: everything right; a real radio with a strong signal, 2026-12-30; and calculated ones at 16 and 13 dB.
LEVELS = ((0, 0, 0), (.035, .105, .0003), (.13, .166, .004), (.19, .177, .0145))
# How much less likely it is that a sign is wrong, as half.rs has it (DOUBT), as the logarithm of the odds.
DOUBT = 1.75


def coded(coder, tar, folder):
    """Each person as a radio's microphone hears them, as tools/p25_net.py has them, and then through the half-rate coder."""
    def one(job):
        i, files = job
        r, out, n = np.random.default_rng(1_000 + i), [], 0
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
        Path(folder, "p%02d.amb" % i).write_bytes(subprocess.run([coder], input=sound, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, check=True).stdout)

    N.SECONDS = SECONDS
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        list(pool.map(one, enumerate(N.people(tar).values())))


def heard(raw, seed):
    """What a radio hears of these pieces, 15 bytes for each: the coder's own seven, then the 36 signs with the marks above them (vcw.rs). Every two seconds the signal is another one."""
    r, out = np.random.default_rng(seed), []
    mark = np.array([1 << (53 - k // 2) if k % 2 == 0 else 1 << (63 - k // 2) if k < 20 else 0 for k in range(36)], np.uint64)
    place = np.array([1 << k for k in range(36)], np.uint64)
    for n in range(len(raw) // 7):
        if n % 100 == 0:
            unsure, wrong, other = LEVELS[r.integers(0, len(LEVELS))]
        f = raw[7 * n:7 * n + 7]
        signs = np.array(P.piece(P.words(P.numbers(np.unpackbits(np.frombuffer(f, np.uint8))[:49])))[::2])
        u = r.random(36) < unsure
        signs ^= r.random(36) < np.where(u, wrong, other)
        out.append(f + int((place[signs > 0]).sum() + mark[u].sum()).to_bytes(8, "little"))
    return b"".join(out)


def watched(job):
    """What the net sees of one person."""
    example, i, f = job
    with tempfile.TemporaryDirectory() as d:
        Path(d, "in").write_bytes(heard(f.read_bytes(), i))
        subprocess.run([example, d + "/in", d + "/out"], check=True)
        r = np.frombuffer(Path(d, "out").read_bytes(), np.uint8).reshape(-1, 1 + 8 * IN)
    return r[r[:, 0] == 1, 1:].copy().view("<i2").reshape(-1, 4, IN).astype(np.float32) / 256


def seen(example, files):
    """For each piece worth learning from, the right reading's 33 numbers, those of the other answer, and of both with a sign the other way round, and whose piece it is."""
    with concurrent.futures.ProcessPoolExecutor(8) as pool:
        x = list(pool.map(watched, [(example, i, f) for i, f in enumerate(files)]))
    return np.concatenate(x), np.concatenate([np.full(len(v), i) for i, v in enumerate(x)])


def learn(x, seed, rounds=60, many=512, rate=6e-3):
    r, prior = np.random.default_rng(seed), np.array([0, 0, -DOUBT, -DOUBT], np.float32)
    p = [r.normal(0, np.sqrt(1 / IN), (IN, HIDDEN)).astype(np.float32), np.zeros(HIDDEN, np.float32), r.normal(0, .5, HIDDEN).astype(np.float32)]
    adam, rates = N.Adam(p), N.rates(rounds * (len(x) // many), rate)
    for _ in range(rounds):
        order = r.permutation(len(x))
        for k in range(0, len(x) - many + 1, many):
            y = x[order[k:k + many]].reshape(-1, IN)
            h = y @ p[0] + p[1]
            s = (np.maximum(h, 0) @ p[2]).reshape(-1, 4) + prior
            g = np.exp(s - s.max(1, keepdims=True))
            g /= g.sum(1, keepdims=True)
            g[:, 0] -= 1
            g = (g / many).reshape(-1).astype(np.float32)
            back = g[:, None] * p[2][None] * (h > 0)
            adam.step([y.T @ back, back.sum(0), np.maximum(h, 0).T @ g], next(rates))
    return p


def packed(p):
    """The weights in 32nds, a byte each, hidden unit by hidden unit; where each unit begins, in 8192ths (the numbers it sees are in 256ths), four bytes; then how much each counts, in 32nds."""
    w = np.clip(np.round(p[0].T * 32), -127, 127).astype(np.int8)
    b = np.round(p[1] * 8192).astype("<i4")
    o = np.clip(np.round(p[2] * 32), -127, 127).astype(np.int8)
    return w, b, o, w.tobytes() + b.tobytes() + o.tobytes()


def right(w, b, o, x):
    """How often the right answer to the open question wins, as the radio works it out, and how often the right one of all four."""
    y = np.round(x * 256).astype(np.int64)
    s = (np.maximum(y @ w.T.astype(np.int64) + b, 0) @ o.astype(np.int64)).reshape(-1, 4) - np.array([0, 0, 1, 1]) * int(DOUBT * 2 ** 18)
    return float((s[:, 0] > s[:, 1]).mean()), float((s.argmax(1) == 0).mean())


def beginning(job):
    x, who, seed = job
    p = learn(x[(who % 7 != 0) & (who % 7 != 3)], seed)
    w, b, o, body = packed(p)
    return right(w, b, o, x[who % 7 == 3]), right(w, b, o, x[who % 7 == 0]), body


def main():
    example = sys.argv[1]
    out = HERE / "core/src/p25/two/net.bin"
    with tempfile.TemporaryDirectory() as d:
        if len(sys.argv) > 3:
            coded(sys.argv[2], sys.argv[3], d)
        x, who = seen(example, sorted(Path(d if len(sys.argv) > 3 else sys.argv[2]).glob("*.amb")))
    print(f"{len(x)} pieces, {(who % 7 == 0).sum()} of them to judge by")
    with concurrent.futures.ProcessPoolExecutor(4) as pool:
        nets = sorted(pool.map(beginning, [(x, who, seed) for seed in range(1, 5)]), reverse=True)
    for choose, judge, _ in nets:
        print(f"the open question is answered right {choose[0]:.3f} of the time by those who choose, {judge[0]:.3f} by people the net hasn't heard; with a doubtful sign {choose[1]:.3f} and {judge[1]:.3f}")
    out.write_bytes(nets[0][2])
    print(f"{out.name}: {len(nets[0][2])} bytes")


if __name__ == "__main__":
    main()
