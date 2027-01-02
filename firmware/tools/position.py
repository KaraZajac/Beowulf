"""Teaches the radio to find out where it is by the FM stations and weather stations around it (core/src/position.rs), and makes up places to try that with.

    python3 firmware/tools/position.py learn                    makes up 8,000 places, learns from them, and writes core/src/position.bin
    python3 firmware/tools/position.py places 1000 FILE         1,000 others, for trying it:
        cd firmware && cargo run --release -p beowulf-core --features picture --example position -- FILE

docs/POSITION.md says how all of it works. What the radio knows about a station is where it stands and how far it reaches. What's true is more than that: hills and houses are in the way, the noise is different everywhere, some things
on the dial are no station at all, and every antenna hears differently. All of that is thrown in here, by the numbers at the top. They fit what one of Kara's radios really heard. Needs numpy.
"""
import math
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
PACK, OUT = HERE.parents[1] / "lists/us.pack", HERE.parent / "core/src/position.bin"

# The four kinds of places. `house`: what its walls take, in dB. `hill`: shadows that all stations at the same spot share, `each`: what a single one has of its own, `fades`: what a step to the side changes. `noise`: what the FM chip
# reads without any station, and how much that goes up and down over the dial. `buzz`: so many things that are no station.
KINDS = [
    dict(house=0, hill=7, each=4, fades=4, noise=31, rough=2.5, buzz=3),     # in the open
    dict(house=0, hill=10, each=5, fades=5, noise=31, rough=2.5, buzz=3),    # among hills
    dict(house=6, hill=8, each=5, fades=5, noise=32, rough=2.5, buzz=5),     # in a house
    dict(house=10, hill=8, each=5, fades=5, noise=34, rough=4, buzz=8),      # beside a computer
]
# At the edge of its reach a station comes in with so many decibels above a microvolt on the FM chip, in the open.
EDGE = 36
# What a station reads beside its own frequency, each 100 kHz farther, in dB: as on a real dial.
BESIDE = [0, 4.5, 17, 33, 45]
# All weather stations count as if they reached 40 miles. There they come in with so many dBm, and the radio chip's own noise is at -118.
REACH, WEATHER_EDGE, WEATHER_NOISE = 40, -100, -118

# The table's edges. They're in position.rs, too: LEVELS there, and the hills in `begin`.
LEVELS, HILLS, WEATHER_LEVELS = [0, 3, 6, 10, 15, 21, 30], [-6, -1, 2], [-111, -104, -96, -86, -74]
STEPS, WEATHER_STEPS = 14, 8


def read(pack):
    """ZIP codes, FM stations (where, channel, reach in miles) and weather stations (where, channel) from the radio's own lists."""
    b = pack.read_bytes()
    two, three = (lambda i: b[i] | b[i + 1] << 8), (lambda i: int.from_bytes(b[i:i + 3], "little"))
    starts = [int.from_bytes(b[i:i + 4], "little") for i in range(36, 60, 4)]
    signed = lambda v: v - 256 if v > 127 else v
    zips = []
    for area in range(1000):
        e = starts[0] + area * 10
        k, step = two(e + 4), 1 << (b[e + 6] & 7)
        for code in range(area * 100, area * 100 + 100):
            if b[starts[0] + 10_000 + (code >> 3)] >> (code & 7) & 1:
                p = starts[0] + 22_501 + 2 * k
                zips.append((17 + (two(e) + signed(b[p]) * step) / 256, -181 + (two(e + 2) + signed(b[p + 1]) * step) / 256))
                k += 1

    def records(start, size):
        for j in range(two(start)):
            n = two(start + 2 + j * 5)
            for q in range(start + three(start + 4 + j * 5), start + three(start + 9 + j * 5), size):
                yield 17 + (n >> 7) + b[q] / 256, -181 + (n & 127) + b[q + 1] / 256, b[q + 2], b[q + 3]
    fm = [(la, lo, c, r / 128 * 69.09) for la, lo, c, r in records(starts[4], 7)]
    return np.array(zips), np.array(fm), np.array([(la, lo, c - 1) for la, lo, c, _ in records(starts[3], 19)])


def miles(a, b):
    return np.hypot((a[0] - b[:, 0]) * 69.09, (a[1] - b[:, 1]) * 69.09 * np.cos(np.radians((a[0] + b[:, 0]) / 2)))


def weaker(d):
    """How much weaker a signal is after so many miles: 33 dB for ten times as far, and a quarter more for each mile."""
    d = np.maximum(d, 0.7)
    return 33 * np.log10(d) + 0.26 * d


def strongest(level, channel, n):
    out = np.full(n, -60.0)
    np.maximum.at(out, channel.astype(int), level)
    return out


def place(seed, kind, zips, fm, weather, own):
    """One place: where, what both chips read there, and what should be heard, as the radio works it out."""
    rng = np.random.default_rng(seed)
    k = KINDS[kind]
    p = zips[rng.integers(len(zips))] + rng.normal(0, 0.02, 2)
    near = fm[(abs(fm[:, 0] - p[0]) < 2.3) & (abs(fm[:, 1] - p[1]) < 3.3)]
    d = miles(p, near)
    level = weaker(near[:, 3]) - weaker(d)
    believed = strongest(np.where(d < 90, level, -60), near[:, 2], 101)
    # Behind the horizon not all fall off alike. And whoever stands on the same hill is in the same shadow.
    true = level - np.maximum(0, d - near[:, 3]) * rng.normal(0, 0.08, len(near))
    _, hill = np.unique(np.round(near[:, :2] * 25), axis=0, return_inverse=True)
    true += rng.normal(0, k["hill"], len(near) + 1)[hill.ravel()] + rng.normal(0, math.hypot(k["each"], k["fades"]), len(near))
    dial = np.zeros(206)
    dial[4:205:2] = np.bincount(near[:, 2].astype(int), 10 ** (np.minimum(true + EDGE - k["house"], 75) / 10), 101)
    for _ in range(k["buzz"]):
        dial[rng.integers(206)] += 10 ** ((k["noise"] + rng.uniform(4, 30)) / 10)
    dial = np.convolve(dial, 10 ** (-np.array(BESIDE[:0:-1] + BESIDE) / 10), "same")
    noise = k["noise"] + np.interp(np.arange(206), np.linspace(0, 205, 12), rng.normal(0, k["rough"], 12)) + rng.normal(0, k["rough"] * 0.6, 206)
    dial = np.clip(np.round(10 * np.log10(dial + 10 ** (noise / 10)) + rng.normal(0, 0.8, 206)), 20, 90)
    # The weather, by the other chip. Its antenna is the same, but not as good or as bad there as for FM. Somebody has to be clean, some 6 dB over the noise.
    d = miles(p, weather)
    level = weaker(np.array(REACH)) - weaker(d)
    expected = strongest(np.where(d < 130, level, -60), weather[:, 2], 7)
    w = d < 140
    heard = level[w] + own[w] + WEATHER_EDGE - k["house"] + rng.normal(0, k["hill"], w.sum()) + rng.normal(0, k["fades"], w.sum()) + rng.normal(0, 4)
    heard = strongest(heard + 300, weather[w, 2], 7) - 300
    least = max(-111, WEATHER_NOISE + 2 * (k["noise"] - 31) + 6)
    heard = np.where(heard > least, np.minimum(np.round(heard), -1), -120)
    return p, dial, heard, believed, expected


def made_up(many, seed):
    zips, fm, weather = read(PACK)
    # Some weather stations are stronger than others, and always the same ones.
    own = np.random.default_rng(99).normal(0, 5, len(weather))
    return [(kind, *place(seed + i, kind, zips, fm, weather, own)) for kind in range(len(KINDS)) for i in range(many // len(KINDS))]


def unlikely(seen, mixed):
    """How unlikely each reading is, in sixteenths of a natural logarithm. All places are judged by the same readings, so only differences between the rows matter: the least of each column is 0."""
    p = (seen + 0.5) / (seen + 0.5).sum(1, keepdims=True)
    t = -np.log((1 - mixed) * p + mixed / seen.shape[1])
    return np.round((t - t.min(0)) * 16).clip(0, 255).astype(np.uint8)


def learn():
    fm, weather = np.zeros((STEPS, (len(LEVELS) + 1) * 4)), np.zeros((WEATHER_STEPS, len(WEATHER_LEVELS) + 1))
    for kind, _, dial, heard, believed, expected in made_up(8_000, 500_000):
        house = KINDS[kind]["house"]
        floor = np.sort(dial[3:])[50]
        here = dial[4:205:2]
        hill = here - np.maximum(dial[3:204:2], dial[5:206:2])
        reading = np.digitize(here - floor, LEVELS) * 4 + np.digitize(hill, HILLS)
        step = np.clip((np.round(believed) + EDGE - house - floor + 18) // 4, 0, STEPS - 1).astype(int)
        np.add.at(fm, (step, reading), 1)
        step = np.clip((np.round(expected) - house + 24) // 8, 0, WEATHER_STEPS - 1).astype(int)
        np.add.at(weather, (step, np.digitize(heard, WEATHER_LEVELS)), 1)
    # What's expected is never known to the decibel, so each row has a little of its neighbors.
    wide = np.pad(fm, ((1, 1), (0, 0)), "edge")
    fm = wide[:-2] * 0.15 + fm * 0.7 + wide[2:] * 0.15
    # How much weaker a signal is, by the square of its distance in 1/256 degree: four steps for each time that doubles, from 4 on, in half decibels.
    mile = 69.09 / 256
    far = [round(2 * weaker(np.array(math.sqrt((4 + i % 4 + 0.5) / 4 * 2 ** (i // 4 + 2)) * mile)).item() + 40) for i in range(64)]
    OUT.write_bytes(unlikely(fm, 0.03).tobytes() + unlikely(weather, 0.05).tobytes() + bytes(far))
    print(f"{OUT.name}: {OUT.stat().st_size} bytes, up to {unlikely(fm, 0.03).max()} and {unlikely(weather, 0.05).max()}, weaker from {far[0]} to {far[-1]}")


def main():
    if sys.argv[1:2] == ["learn"]:
        return learn()
    if sys.argv[1:2] != ["places"]:
        sys.exit(__doc__)
    out = b"".join(p.astype(np.float32).tobytes() + dial.astype(np.uint8).tobytes() + (heard + 200).astype(np.uint8).tobytes() for _, p, dial, heard, _, _ in made_up(int(sys.argv[2]), int(sys.argv[4]) if len(sys.argv) > 4 else 1_000))
    pathlib.Path(sys.argv[3]).write_bytes(out)
    print(len(out) // 221, "places")


if __name__ == "__main__":
    main()
