"""Which of the 120 signs between the voices of a P25 frame say who the call is for? Makes core/src/p25/group.bin.

Twenty-four words of ten bits carry the link control: 72 bits, protected twice (a Hamming code in each word, and a Reed-Solomon code over all of them). The radio only hears the first bit of each pair, five
of ten. But both codes are sums of bits, and so everything can be turned round: each bit of the talkgroup is the sum of some of the signs. The rest of the signs only checks: some sums are always zero.
Forty sums are enough: the 16 bits of the talkgroup, the highest one first, and 24 checks. The first eight of those say that it's a call to a group at all: they're the bits of the format, which is 0 then.
The table says for each sign in which of the sums it is, five bytes for each. Behind them is one more that's in none: with it, a single wrong sign is a pair, too, and so is none at all. So one or two wrong signs can be found: they're the ones that explain which checks fail.
"""
import pathlib
import random
import sys

HERE = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(HERE / "emu"))
EXP, LOG, x = [0] * 126, [0] * 64, 1
for i in range(63):
    EXP[i] = EXP[i + 63] = x
    LOG[x] = i
    x = x << 1 ^ (0x43 if x & 32 else 0)


def reed(data, more):
    """Numbers of six bits, and so many behind them that all together are a word of the Reed-Solomon code with the roots 2^1, 2^2 and so on."""
    times = lambda a, b: EXP[LOG[a] + LOG[b]] if a and b else 0
    g = [1]
    for j in range(1, more + 1):
        g = [a ^ times(b, EXP[j]) for a, b in zip(g + [0], [0] + g)]
    r = list(data) + [0] * more
    for i in range(len(data)):
        c = r[i]
        for k in range(1, more + 1):
            r[i + k] ^= times(g[k], c)
    return list(data) + r[len(data):]


def hamming10(v):
    p = 0
    for i, row in enumerate((0b111001, 0b110101, 0b101110, 0b011110)):
        p |= (bin(v & row).count("1") & 1) << (3 - i)
    return v << 4 | p


def signs(link):
    """The 120 signs of a link control of 72 bits, as one number, the first sign on top."""
    out = 0
    for h in reed([link >> (66 - 6 * k) & 63 for k in range(12)], 12):
        w = hamming10(h)
        for i in range(5):
            out = out << 1 | w >> (9 - 2 * i) & 1
    return out


def table():
    # What each of the 72 bits does to the signs, the highest first. Then all of it is turned round: rows of signs, and beside each the bits that they give.
    does = [signs(1 << (71 - b)) for b in range(72)]
    rows = [(1 << (119 - s), sum((d >> (119 - s) & 1) << (71 - b) for b, d in enumerate(does))) for s in range(120)]
    done = []
    for b in range(72):
        i = next(i for i, (_, v) in enumerate(rows) if v >> (71 - b) & 1)
        pick = rows.pop(i)
        rows = [(s ^ pick[0], v ^ pick[1]) if v >> (71 - b) & 1 else (s, v) for s, v in rows]
        done = [(s ^ pick[0], v ^ pick[1]) if v >> (71 - b) & 1 else (s, v) for s, v in done] + [pick]
    assert all(v == 1 << (71 - b) for b, (_, v) in enumerate(done)) and all(v == 0 for _, v in rows) and len(rows) == 48
    # Sixteen checks out of all that there could be: those that tell any one or two wrong signs apart from any others. Chance finds them, always the same ones.
    group, format, rnd, best = [done[32 + b][0] for b in range(16)], [done[b][0] for b in range(8)], random.Random(25), None
    for _ in range(60):
        some = []
        for _ in range(16):
            v = 0
            for s, _ in rnd.sample(rows, 24):
                v ^= s
            some.append(v)
        t = turned(group + format + some)
        seen, twins = {c & 0xFF_FFFF: c >> 24 for c in t}, 120
        twins -= len(seen)
        for i, c in enumerate(t):
            for d in t[:i]:
                bad, turns = (c ^ d) & 0xFF_FFFF, (c ^ d) >> 24
                twins += seen.setdefault(bad, turns) != turns
        if best is None or twins < best[0]:
            best = twins, t
    print("wrong pairs that look like others:", best[0], "of", 120 * 119 // 2)
    return best[1]


def turned(t):
    """For each sign, the first one first, the sums it's in: 40 bits."""
    return [sum((row >> (119 - s) & 1) << (39 - i) for i, row in enumerate(t)) for s in range(120)]


def read(columns, s):
    """The talkgroup, or None if something is wrong with it that can't be put right. As in core/src/p25/mod.rs."""
    v = 0
    for i, c in enumerate(columns):
        v ^= c if s >> (119 - i) & 1 else 0
    bad = v & 0xFF_FFFF
    if bad:
        by = {c & 0xFF_FFFF: c for c in columns}
        one = by.get(bad)
        two = next((c ^ by[c & 0xFF_FFFF ^ bad] for c in columns if c & 0xFF_FFFF ^ bad in by), None)
        if one is None and two is None:
            return None
        v ^= two if one is None else one
    return v >> 24


if __name__ == "__main__":
    t, rnd = table(), random.Random(1)
    assert len({c & 0xFF_FFFF for c in t}) == 120, "two signs that nobody can tell apart"
    wrong = [0] * 6
    for _ in range(500):
        group = rnd.randrange(65_536)
        s = signs(rnd.getrandbits(8) << 48 | rnd.getrandbits(8) << 56 & 0 | group << 24 | rnd.getrandbits(24))
        assert read(t, s) == group
        for k in (1, 2):
            wrong[k] += read(t, s ^ sum(1 << i for i in rnd.sample(range(120), k))) != group
        for k in (3, 4, 5):
            wrong[k] += read(t, s ^ sum(1 << i for i in rnd.sample(range(120), k))) not in (None, group)
    b = b"".join(c.to_bytes(5, "big") for c in [*t, 0])
    (HERE / "core/src/p25/group.bin").write_bytes(b)
    print(len(b), "bytes; not the right group with 1 or 2 wrong signs:", wrong[1:3], "and a wrong one with 3, 4 or 5:", wrong[3:], "of 500 each")
