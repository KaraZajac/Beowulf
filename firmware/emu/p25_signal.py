"""A P25 transmitter, the air, and what the radio chip's modem makes of it. Needs numpy.

    python3 p25_signal.py                       # makes p25-*.modem, for test_firmware.py and core/src/p25/tests.rs

A call as it's sent: the first frame, voice frames in pairs, and an end, with everything that protects them. Written from the published descriptions of TIA-102.BAAA and BABA, a second time beside the
receiver's (core/src/p25/). What the modem does at twice its speed was measured on a real radio on 2026-12-29 (docs/P25.md). moon.p25 is a sentence of John F. Kennedy's at Rice University in 1962, which
belongs to everybody, coded by Pavel Yazev's IMBE coder in OP25; voice frames of eleven bytes each.
"""
import pathlib
import struct
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
BEGIN = 0x5575F5FF77FF
ROWS = [0x8000cd930bdd3b2a, 0x4000ab5a8e33a6be, 0x2000983e4cc4e874, 0x10004c1f2662743a, 0x0800eb9c98ec0136, 0x0400b85d47ab3bb0, 0x02005c2ea3d59dd8, 0x01002e1751eaceec,
        0x0080170ba8f56776, 0x0040c616dfa78890, 0x0020630b6fd3c448, 0x00103185b7e9e224, 0x000818c2dbf4f112, 0x0004c1f2662743a2, 0x0002ad6a38ce9afb, 0x00019b2617ba7657]
FIRST, END, ONE, DATA, TWO = 0, 3, 5, 7, 10  # kinds of frames
CLEAR, SECRET = 0x80, 0x84


def bits(v, n):
    return [v >> i & 1 for i in range(n - 1, -1, -1)]


def head(net, kind):
    """What every frame begins with: 48 bits that are always the same, then the network and the kind, with a code around them."""
    w = 0
    for i, r in enumerate(ROWS):
        w ^= r if (net << 4 | kind) & 0x8000 >> i else 0
    return bits(BEGIN, 48) + bits(w, 64)


# --- the codes ---

EXP, LOG = [0] * 126, [0] * 64
x = 1
for i in range(63):
    EXP[i] = EXP[i + 63] = x
    LOG[x] = i
    x = x << 1 ^ (0x43 if x & 32 else 0)


def times(a, b):
    return EXP[LOG[a] + LOG[b]] if a and b else 0


def reed(data, more):
    """Numbers of six bits, and so many behind them that all together are a word of the Reed-Solomon code with the roots 2^1, 2^2 and so on."""
    g = [1]
    for j in range(1, more + 1):
        g = [a ^ times(b, EXP[j]) for a, b in zip(g + [0], [0] + g)]
    r = list(data) + [0] * more
    for i in range(len(data)):
        c = r[i]
        for k in range(1, more + 1):
            r[i + k] ^= times(g[k], c)
    return list(data) + r[len(data):]


def sixes(b):
    return [int("".join(map(str, b[i:i + 6])), 2) for i in range(0, len(b), 6)]


def golay(v):
    w = v << 11
    for i in range(22, 10, -1):
        if w >> i & 1:
            w ^= 0xC75 << (i - 11)
    return v << 11 | w


def hamming15(v):
    p = 0
    for i, n in enumerate((15, 14, 13, 12, 11, 10, 9, 7, 6, 5, 3)):
        p ^= n * (v >> (10 - i) & 1)
    return v << 4 | p


def hamming10(v):
    p = 0
    for i, row in enumerate((0b111001, 0b110101, 0b101110, 0b011110)):
        p |= (bin(v & row).count("1") & 1) << (3 - i)
    return v << 4 | p


def golay18(v):
    w = golay(v)
    return (w << 1 | bin(w).count("1") & 1) & 0x3FFFF


# --- the frames ---

VOICE = (112, 256, 440, 624, 808, 992, 1176, 1360, 1536)
BETWEEN = (400, 584, 768, 952, 1136, 1320)


def packed(u):
    """The 144 bits of a voice frame in the order they're sent, from its eight words."""
    mix, b = u[0] << 4, bits(golay(u[0]), 23)
    for i, w in enumerate(u[1:7]):
        for x in bits(golay(w), 23) if i < 3 else bits(hamming15(w), 15):
            mix = (173 * mix + 13849) & 0xFFFF
            b.append(x ^ mix >> 15)
    b += bits(u[7], 7)
    return [b[r + 24 * (c ^ r & 1)] for r in range(24) for c in range(6)]


def spread(b):
    """After every 70 bits come two for the repeater, and a frame is filled up to the next of those."""
    b = b + [0] * (-len(b) % 70)
    return [x for i in range(0, len(b), 70) for x in b[i:i + 70] + [1, 0]]


def call(frames, net=0x293, group=1234, source=567890, algorithm=CLEAR, key=0, seed=1, zero=False):
    """Everything that's sent, bit by bit. Nine voice frames of eight words each make a frame. An encrypted one says so, and its voice is nothing but chance. With `zero`, only the algorithm and the key say it:
    what should be different every time is all zeros, as in a call that isn't encrypted."""
    rnd = np.random.default_rng(seed)
    secret = [int(x) for x in rnd.integers(0, 2, 72)] if algorithm != CLEAR else [0] * 72
    if zero:
        secret = [0] * 72
    first = head(net, FIRST)
    for h in reed(sixes(secret + bits(0, 8) + bits(algorithm, 8) + bits(key, 16) + bits(group, 16)), 16):
        first += bits(golay18(h), 18)
    out = spread(first)
    for n in range(len(frames) // 9):
        b = head(net, TWO if n % 2 else ONE) + [0] * (1680 - 112)
        for k, u in enumerate(frames[9 * n:9 * n + 9]):
            u = [int(x) for x in u]
            if algorithm != CLEAR:
                u = [int(rnd.integers(0, 1 << w)) for w in (12, 12, 12, 12, 11, 11, 11, 7)]
            b[VOICE[k]:VOICE[k] + 144] = packed(u)
        said = reed(sixes(secret + bits(algorithm, 8) + bits(key, 16)), 8) if n % 2 else reed(sixes(bits(0, 32) + bits(group, 16) + bits(source, 24)), 12)
        for k, h in enumerate(said):
            at = BETWEEN[k // 4] + k % 4 * 10
            b[at:at + 10] = bits(hamming10(h), 10)
        out += spread(b)
    return out + spread(head(net, END) + [0] * 28)


def tail(seconds, seed=9):
    """What some repeaters go on with after the last word: symbols as fast as ever, and no frame that says what they are. A listener heard them rattle at the end of every call (2026-12-30)."""
    return [int(x) for x in np.random.default_rng(seed).integers(0, 2, int(seconds * 4_800) * 2)]


def control(frames, net=0x293, seed=1):
    """A channel that only tells other radios where to go: short frames without a voice, one after the other, of one to three blocks each. What's in the blocks is nothing but chance here."""
    rnd, out = np.random.default_rng(seed), []
    for _ in range(frames):
        out += spread(head(net, DATA) + [int(x) for x in rnd.integers(0, 2, 196 * rnd.integers(1, 4))])
    return out


# --- the air, and the chip ---

def shape(per=10, span=8):
    """The transmitter's filter: a raised cosine to 2,880 Hz, and the opposite of what the receiver's sum over one symbol does."""
    n = 4096
    f = np.fft.fftfreq(n, 1 / (per * 4800))
    H = np.where(abs(f) <= 1920, 1, np.where(abs(f) < 2880, .5 + .5 * np.cos(2 * np.pi * np.clip(abs(f) - 1920, 0, 960) / 1920), 0))
    P = np.where(f == 0, 1, (np.pi * f / 4800) / np.sin(np.pi * np.where(f == 0, 1, f) / 4800))
    return np.roll(np.real(np.fft.ifft(H * P)), span * per)[:2 * span * per + 1] * per


def sent(levels):
    """What the transmitter makes of them, 240,000 times a second: the frequency goes up and down."""
    x = np.zeros(len(levels) * 10)
    x[::10] = levels
    x = np.convolve(x, shape(), "same") * 600.0
    x = np.interp(np.arange(len(x) * 5) / 5, np.arange(len(x)), x)
    return np.exp(2j * np.pi * np.cumsum(x) / 240_000)


def simulcast(levels, wide=.85):
    """The other kind, which many transmitters can send at the same time: the phase takes steps of an eighth or three of a circle, and the strength goes up and down with it. The standard's filter is narrower than
    this one, but systems like that are known to have wider pulses."""
    t = np.arange(-400, 401) / 50
    h = np.sinc(t) * np.cos(np.pi * wide * t) / (1 - (2 * wide * t) ** 2)
    x = np.zeros(len(levels) * 50, complex)
    x[::50] = np.exp(1j * np.pi / 4 * np.cumsum(levels))
    m = len(x) + 1024
    z = np.fft.ifft(np.fft.fft(x, m) * np.fft.fft(h, m))[400:400 + len(x)]
    return z / np.sqrt(np.mean(abs(z) ** 2))


def heard(levels, db, seed=1, how=sent):
    """What an FM receiver makes of the symbols, in hertz, 240,000 times a second, with this much signal over the noise in 12.5 kHz."""
    x, r, fs = how(levels), np.random.default_rng(seed), 240_000
    noise = 10 ** (-db / 20) * np.sqrt(fs / 12_500 / 2)
    z = x + noise * (r.standard_normal(len(x)) + 1j * r.standard_normal(len(x)))
    k = np.arange(-200, 201)
    h = np.sinc(2 * 6_250 / fs * k) * np.hamming(401)
    m = len(z) + 1024
    z = np.fft.ifft(np.fft.fft(z, m) * np.fft.fft(h / h.sum(), m))[200:200 + len(x)]
    q = np.angle(z[1:] * np.conj(z[:-1])) * fs / 2 / np.pi
    return np.append(q, q[-1])


CLOCK = 26e6 / 512  # so often the chip looks at the signal then


def modem(x, lead=9.6, box=6, dead=0):
    """The bits it hears, and at which of its looks each one was ready. Each change of the plain signal begins the count anew: the first bit comes after three looks, and then one after every four. What it
    says is the side of the smoothed signal, `lead` looks before. With `dead`, the plain signal keeps its side as long as it's within so many hertz of the middle: the real chip does that. Phase 1 hardly ever
    dwells there, but Phase 2 does, between two symbols on the same side, and there a real radio's bytes fit 400 Hz (2026-12-30, docs/P25.md)."""
    w, n = 240_000 / CLOCK, int(len(x) / 240_000 * CLOCK) - 30
    c, a = np.concatenate([[0], np.cumsum(x)]), (np.arange(n) + .3) * 240_000 / CLOCK
    mean = lambda at, wide: (np.interp(at + wide / 2, np.arange(len(c)), c) - np.interp(at - wide / 2, np.arange(len(c)), c)) / wide
    plain, smooth = mean(a, w), mean(a - lead * w, box * w)
    out, at, count, side = [], [], 0, None
    for i in range(12, n):
        s = side if side is not None and abs(plain[i]) < dead else plain[i] > 0
        count, side = (1 if s != side else count + 1), s
        if count == 4:
            count = 0
            out.append(int(smooth[i] > 0))
            at.append(i)
    return out, at


def record(b, db, name, seed=1, how=sent):
    """A file for the emulated chip: which symbols are below (what the modem hears at its usual speed; it misses some of the weak ones), then each bit at double speed with how many looks after the last."""
    d = np.array(b).reshape(-1, 2)
    levels = np.array([1, 3, -1, -3])[d[:, 0] * 2 + d[:, 1]]
    out, at = modem(heard(np.concatenate([[3, -3] * 30, levels, [3, -3] * 20]), db, seed, how))
    r = np.random.default_rng(seed)
    below = (levels < 0) ^ ((abs(levels) == 1) & (r.random(len(levels)) < .25))
    gaps = np.diff([0] + at)
    assert gaps[1:].max() < 128
    first = int(gaps[0])
    body = struct.pack("<III", len(levels), len(out), first) + np.packbits(below).tobytes() + bytes((o << 7 | (int(g) if i else 0)) for i, (o, g) in enumerate(zip(out, gaps)))
    (HERE / name).write_bytes(body)
    print(f"{name}: {len(levels) / 4800:.2f} s, {(HERE / name).stat().st_size} bytes")


if __name__ == "__main__":
    raw = np.frombuffer((HERE / "moon.p25").read_bytes(), np.uint8).reshape(-1, 11)
    b = np.unpackbits(raw, axis=1)
    frames, at = [], 0
    for n in (12, 12, 12, 12, 11, 11, 11, 7):
        frames.append(b[:, at:at + n] @ (1 << np.arange(n - 1, -1, -1)))
        at += n
    frames = np.stack(frames, 1)
    record(call(frames[36:36 + 9 * 12]), 28, "p25-clear.modem")
    record(call(frames[:9 * 6], net=0x2AB, algorithm=SECRET, key=77), 28, "p25-secret.modem")
    record(control(30), 28, "p25-data.modem")
    record(call(frames[:9 * 2], group=4321, algorithm=SECRET, key=77, zero=True), 28, "p25-zero.modem")
    # One that's hard to hear: six signs in a hundred are wrong.
    record(call(frames[210:210 + 9 * 12]), 14, "p25-weak.modem", seed=514)
    record(call(frames[99:99 + 9 * 12], net=0x1A7, group=4321, source=765432), 24, "p25-simulcast.modem", how=simulcast)
    record(call(frames[36:36 + 9 * 4]) + tail(2), 22, "p25-tail.modem")
