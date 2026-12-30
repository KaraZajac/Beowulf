"""P25's Phase 2, as it's sent: two calls take turns on one frequency, thirty milliseconds each. Needs numpy.

    python3 p25_two.py                          # makes p25-two-*.modem, for test_firmware.py and core/src/p25/tests.rs

Written from the published descriptions (TIA-102.BBAB, BBAC and BABA-1), and checked with OP25's receiver, which hears and understands it. The voice is the same sentence of John F. Kennedy's as in p25_signal.py,
coded by the half-rate coder in OP25 (Max Parke, GPL-3.0), 49 bits for every twenty milliseconds: moon2.p25 has seven bytes for each.

A round of 360 ms has twelve slots of 180 symbols. Each begins with twenty symbols that say where in the round it is, or that are always the same. Behind them are 160 more, for one of the two calls: four pieces of
voice, or two and what protects the word about encryption, or something about the call. All of that but the slot's kind has a fixed pattern laid over it, which follows from the numbers of the system. That isn't
encryption: the system says these numbers to everybody, all the time.
"""
import pathlib
import struct
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import p25_signal as S  # noqa: E402

BAUD = 6_000
SYNC = 0x575D57F7FF
FOUR, SACCH, TWO, FACCH = 0, 3, 6, 9    # kinds of slots
KINDS = {FOUR: 0x00, SACCH: 0x39, TWO: 0x65, FACCH: 0x9A}
WHOSE = (0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 1, 0)
PTT, ENDS, IDLE, ACTIVE, HANGS = 1, 2, 3, 4, 6
CLEAR, SECRET = 0x80, 0x84
TAPS = 1 << 40 | 1 << 35 | 1 << 29 | 1 << 24 | 1 << 10 | 1
# Where a piece of voice begins in its slot, counted from the slot's first symbol.
PIECES = (21, 58, 106, 143)


def place(loc, chan, count=0):
    """The twenty symbols that say which slot this is: a (40, 9) code. Its rows were read out of OP25's table."""
    v = chan << 5 | loc << 3 | count
    w = 0x184229D461
    for i, r in enumerate((0x00343D8597, 0x0058CBAA4E, 0x009DA3A171, 0x09048D9B72, 0x020807F7FF, 0x0C00DED18E, 0x100F4B1758)):
        w ^= r if v >> i & 1 else 0
    return w


def mask(nac, system, wacn):
    """The pattern for a round, two bits for each of its 2,160 symbols."""
    seed, r, out = wacn << 24 | system << 12 | nac, 0, []
    for i in range(44):
        if seed >> i & 1:
            r ^= sum(1 << i - j for j in (0, 4, 9, 15, 20, 34) if i >= j)
    r = r or (1 << 44) - 1
    for _ in range(4_320):
        top = r >> 43
        out.append(top)
        r = (r << 1 & (1 << 44) - 1) ^ (TAPS if top else 0)
    return np.array(out).reshape(-1, 2)


def golay24(v):
    w = S.golay(v)
    return w << 1 | bin(w).count("1") & 1


ORDER = [("0", 23), ("0", 5), ("1", 10), ("2", 3), ("0", 22), ("0", 4), ("1", 9), ("2", 2), ("0", 21), ("0", 3), ("1", 8), ("2", 1), ("0", 20), ("0", 2), ("1", 7), ("2", 0)]
ORDER += [x for i in range(7) for x in (("0", 19 - i), ("0", 1 - i) if i < 2 else ("1", 24 - i), ("1", 6 - i), ("3", 13 - i))]
ORDER += [x for i in range(7) for x in (("0", 12 - i), ("1", 17 - i), ("2", 10 - i), ("3", 6 - i))]
assert len(ORDER) == 72 and len(set(ORDER)) == 72


def numbers(d):
    """The nine numbers from a coder's 49 bits, and from those the four words."""
    where = ((0, 1, 2, 3, 37, 38, 39), (4, 5, 6, 7, 35), (8, 9, 10, 11, 36), (12, 13, 14, 15, 16, 17, 18, 19, 40), (20, 21, 22, 23, 41, 42, 43), (24, 25, 26, 27, 44), (28, 29, 30, 45), (31, 32, 33, 46), (34, 47, 48))
    return [int("".join(str(int(d[i])) for i in w), 2) for w in where]


def words(b):
    u0 = (b[0] & 0x78) << 5 | (b[1] & 0x1E) << 3 | b[2] >> 1
    u1 = (b[3] & 0x1FE) << 3 | b[4] >> 3
    u2 = (b[5] & 0x1E) << 6 | (b[6] & 0xE) << 3 | b[7] & 0xE | b[8] >> 2
    u3 = (b[1] & 1) << 13 | (b[2] & 1) << 12 | (b[0] & 7) << 9 | (b[3] & 1) << 8 | (b[4] & 7) << 5 | (b[5] & 1) << 4 | (b[6] & 1) << 3 | (b[7] & 1) << 2 | b[8] & 3
    return u0, u1, u2, u3


def piece(u):
    """The 72 bits of twenty milliseconds of voice, in the order they're sent."""
    mix, over = 16 * u[0], 0
    for _ in range(23):
        mix = (173 * mix + 13_849) & 0xFFFF
        over = over << 1 | mix >> 15
    w = {"0": golay24(u[0]), "1": S.golay(u[1]) ^ over, "2": u[2], "3": u[3]}
    return [w[n] >> i & 1 for n, i in ORDER]


def crc12(b):
    r = list(b) + [0] * 12
    for i in range(len(b)):
        if r[i]:
            for j, p in enumerate((1, 1, 0, 0, 0, 1, 0, 0, 1, 0, 1, 1, 1)):
                r[i + j] ^= p
    return [x ^ 1 for x in r[-12:]]


def said(data, more):
    """Something about the call: with a checksum, then with `more` sixes of a longer code."""
    b = [x for v in data for x in S.bits(v, 8)]
    h = S.sixes(b + crc12(b))
    whole = S.reed([0] * (35 - len(h)) + h, 28)[35 - len(h):]
    return [x for v in whole[:len(h) + more] for x in S.bits(v, 6)]


def sacch(op, group=0, source=0, offset=0, more=()):
    b = [op << 5 | offset << 2]
    if op == ACTIVE:
        b += [0x01, 0, group >> 8, group & 255, source >> 16, source >> 8 & 255, source & 255, *more]
    return said(b + [0] * (21 - len(b)), 22)


def facch(op, group=0, source=0, offset=0, secret=bytes(9), algorithm=CLEAR, key=0):
    b = [op << 5 | offset << 2]
    if op in (PTT, ENDS):
        b += [*secret, algorithm, key >> 8, key & 255, source >> 16, source >> 8 & 255, source & 255, group >> 8, group & 255]
    return said(b + [0] * (18 - len(b)), 19)


def slot(kind, body, index, over, count=0):
    """The 180 symbols of a slot, two bits each. `body` has the bits behind the kind, without the kind's own."""
    k = S.bits(KINDS[kind], 8)
    at = 0
    out = S.bits(SYNC if index % 4 > 1 else place(index // 4, index % 2, count), 40)
    for i in range(20, 180):
        if i in (20, 57, 142, 179):
            j = 2 * (20, 57, 142, 179).index(i)
            out += k[j:j + 2]
        else:
            m = over[180 * index + i - 10]
            out += [body[at] ^ int(m[0]), body[at + 1] ^ int(m[1])]
            at += 2
    assert at == len(body) == 312, (at, len(body), kind)
    return out


class Call:
    """One of the two: when it begins, in slots of its own, and what's said."""

    def __init__(self, frames, at=0, group=1234, source=567890, algorithm=CLEAR, key=0, seed=1, late=False, more=()):
        r = np.random.default_rng(seed)
        self.group, self.source, self.algorithm, self.key, self.more = group, source, algorithm, key, more
        self.secret = bytes(9) if algorithm == CLEAR else r.integers(0, 256, 9, dtype=np.uint8).tobytes()
        self.at, self.late, self.frames = at, late, [tuple(int(x) for x in f) for f in frames]
        if algorithm != CLEAR:
            self.frames = [tuple(int(r.integers(0, 1 << w)) for w in (12, 12, 11, 14)) for _ in self.frames]
        self.n = 0 if late else -2

    def slot(self, k):
        """The body of its k-th slot, and what kind that is."""
        if k < self.at or 18 * (self.n // 5) + 4 * (self.n % 5) >= len(self.frames) and self.n >= 0:
            if self.n >= 0:
                self.n = -99
                return FACCH, self.padded(facch(ENDS, self.group, self.source))
            return SACCH, sacch(IDLE)
        if self.n < 0:
            if self.n == -99:
                return SACCH, sacch(IDLE)
            self.n += 1
            return FACCH, self.padded(facch(PTT, self.group, self.source, -self.n, self.secret, self.algorithm, self.key))
        n, self.n = self.n % 5, self.n + 1
        begin = 18 * ((self.n - 1) // 5) + 4 * n
        p = [piece(f) for f in (self.frames[begin:begin + (2 if n == 4 else 4)] + [(0xF80, 0, 0, 0)] * 4)[:4]]
        code = S.reed(S.sixes(S.bits(self.algorithm, 8) + S.bits(self.key, 16) + [x for v in self.secret for x in S.bits(v, 8)]), 28)
        code = [x for v in code for x in S.bits(v, 6)]
        if n < 4:
            return FOUR, p[0] + p[1] + code[24 * n:24 * n + 24] + p[2] + p[3]
        return TWO, p[0] + p[1] + code[96:]

    @staticmethod
    def padded(b):
        """The shorter kind leaves 42 bits in the middle for something else. Nothing is there."""
        return b[:134] + [0] * 42 + b[134:]

    def active(self):
        return sacch(ACTIVE, self.group, self.source, more=self.more) if self.n > 0 else sacch(IDLE)


def rounds(one, two, many, nac=0x293, system=0x1A4, wacn=0xBEE00):
    """So many rounds of both calls, bit by bit."""
    over, out, k = mask(nac, system, wacn), [], [0, 0]
    for _ in range(many):
        for i in range(12):
            who, c = WHOSE[i], (one, two)[WHOSE[i]]
            if i >= 10:
                kind, body = SACCH, c.active()
            else:
                kind, body = c.slot(k[who])
                k[who] += 1
            out += slot(kind, body, i, over)
    return out


# --- the air ---

def shape(cut=3_600, fs=240_000, n=1_600):
    """A raised cosine that's down by half at 3,600 Hz and at nothing at twice that."""
    t = np.arange(-n, n + 1) / fs
    T = 1 / (2 * cut)
    d = 1 - (2 * t / T) ** 2
    h = np.sinc(t / T) * np.cos(np.pi * t / T) / np.where(abs(d) < 1e-9, 1, d)
    h[abs(d) < 1e-9] = np.pi / 4 * np.sinc(.5)
    return h


def turned(levels):
    """What the transmitter makes of the symbols, 240,000 times a second: the phase takes steps of an eighth of a circle or three."""
    up, h = 40, shape()
    c = np.exp(1j * np.concatenate([[0], np.cumsum(np.asarray(levels) * np.pi / 4)]))
    x = np.zeros((len(levels) + 1) * up, complex)
    x[::up] = c
    m = len(x) + len(h)
    z = np.fft.ifft(np.fft.fft(x, m) * np.fft.fft(h, m))[len(h) // 2:len(h) // 2 + len(x)][up // 2:][:len(levels) * up]
    return z / np.sqrt(np.mean(abs(z) ** 2))


def levels(b):
    d = np.array(b).reshape(-1, 2)
    return np.array([1, 3, -1, -3])[d[:, 0] * 2 + d[:, 1]]


def speech(raw):
    """Words of the voice from a file with seven bytes for every twenty milliseconds."""
    return [words(numbers(np.unpackbits(np.frombuffer(raw[i:i + 7], np.uint8))[:49])) for i in range(0, len(raw) // 7 * 7, 7)]


# --- what the radio chip's modem makes of it ---

# The real chip keeps its side within so many hertz of the middle: fitted to what a real radio gave for Phase 2 on 2026-12-29 (docs/P25.md).
DEAD = 400


def heard_bytes(levels, db, seed=1):
    """The modem's bytes at twice its speed, as p25_signal.py has the chip, and when the radio fetched each one: 2 to 18 microseconds after it was ready, in 1/39 of a microsecond."""
    out, at = S.modem(S.heard(np.concatenate([[3, -3] * 60, levels, [3, -3] * 30]), db, seed, turned), dead=DEAD)
    r, n = np.random.default_rng(seed), len(out) // 8
    ready = np.array(at[7:8 * n:8]) / S.CLOCK * 1e6
    return np.packbits(np.array(out[:8 * n], np.uint8)), (np.floor(ready + r.uniform(2, 18, n)).astype(np.int64) * 39) & 0xFFFFFFFF


def key(algorithm):
    """The key's number: a call in the clear has none."""
    return 0 if algorithm == CLEAR else 77


def record(name, db=26, seed=11, many=126, algorithm=CLEAR):
    """For core/src/p25/two/: a call of 2.9 seconds on slot 0 of the system 0xBEE00, 0x1A4, 0x293, what the modem makes of it, and which symbols were below the middle. `P2B1`, how many bytes and how many
    symbols, then six bytes for each byte (itself, nothing, when it was fetched), then a bit for each symbol."""
    frames = speech((HERE / "moon2.p25").read_bytes())[:many]
    lv = levels(rounds(Call(frames, late=True, algorithm=algorithm, key=key(algorithm)), Call([], at=9_999), many // 18 + 1))
    b, t = heard_bytes(lv, db, seed)
    body = b"P2B1" + struct.pack("<II", len(b), len(lv)) + b"".join(struct.pack("<BBI", x, 0, y) for x, y in zip(b, t)) + np.packbits(lv < 0).tobytes()
    (HERE / name).write_bytes(body)
    print(f"{name}: {len(lv) / BAUD:.2f} s, {len(b)} bytes from the modem, {len(body)} in the file")


def chip(name, db=26, seed=11, many=72, algorithm=CLEAR):
    """For emu/test_firmware.py: the same kind of call as a file for the emulated chip, as p25_signal.py makes them for Phase 1. Which symbols are below the middle (at its usual speed it misses some of
    the weak ones), then each bit at double speed with how many looks after the last. p25_radio.py knows from the name that it's at 6,000 symbols a second."""
    frames = speech((HERE / "moon2.p25").read_bytes())[:many]
    lv = levels(rounds(Call(frames, late=True, algorithm=algorithm, key=key(algorithm)), Call([], at=9_999), many // 18 + 1))
    out, at = S.modem(S.heard(np.concatenate([[3, -3] * 30, lv, [3, -3] * 20]), db, seed, turned), dead=DEAD)
    r = np.random.default_rng(seed)
    below = (lv < 0) ^ ((abs(lv) == 1) & (r.random(len(lv)) < .25))
    gaps = np.diff([0] + at)
    assert gaps[1:].max() < 128
    body = struct.pack("<III", len(lv), len(out), int(gaps[0])) + np.packbits(below).tobytes() + bytes((o << 7 | (int(g) if i else 0)) for i, (o, g) in enumerate(zip(out, gaps)))
    (HERE / name).write_bytes(body)
    print(f"{name}: {len(lv) / BAUD:.2f} s, {len(body)} bytes")


def hackrf(path, many=405, rate=2_000_000, up=250_000, rms=35):
    """For a real radio: the whole sentence (8.1 s) on slot 0 of the system 0xBEE00, 0x1A4, 0x293, in the clear, the other slot idle, with a second of nothing before and after. Signed bytes, I and Q,
    `rate` of them a second, the channel `up` hertz above where the HackRF is tuned, as loud as the Phase 2 signal of 2026-12-29: `hackrf_transfer -t PATH -f (channel - up) -s rate -x 0`."""
    frames = speech((HERE / "moon2.p25").read_bytes())[:many]
    z = turned(levels(rounds(Call(frames, late=True), Call([], at=9_999), many // 18 + 1)))
    # Up to the HackRF's rate in the spectrum: nothing is above 12 kHz.
    n, m = len(z), int(round(len(z) * rate / 240_000))
    spectrum, wide, half = np.fft.fft(z), np.zeros(m, complex), len(z) // 2
    wide[:half], wide[-half:] = spectrum[:half], spectrum[-half:]
    w = np.fft.ifft(wide) * m / n * np.exp(2j * np.pi * up * np.arange(m) / rate)
    w = np.concatenate([np.zeros(rate), w * rms / np.sqrt(np.mean(abs(w) ** 2)), np.zeros(rate)])
    iq = np.empty(2 * len(w), np.int8)
    iq[0::2], iq[1::2] = np.clip(np.round(w.real), -127, 127), np.clip(np.round(w.imag), -127, 127)
    iq.tofile(path)
    print(f"{path}: {len(w) / rate:.1f} s, {iq.nbytes} bytes")


if __name__ == "__main__":
    chip("p25-two.modem")
    chip("p25-two-secret.modem", many=36, seed=12, algorithm=SECRET)
    record("p25-two.bytes")
    # Encrypted, and shorter.
    record("p25-two-secret.bytes", many=72, seed=12, algorithm=SECRET)
