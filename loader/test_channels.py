#!/usr/bin/env python3
"""Are channels kept the way CHIRP keeps them?    CHIRP=/path/to/chirp python3 test_channels.py

Takes random channels through CHIRP's own driver for the 5RM and through the loader, in both directions. Needs a copy of CHIRP's source,
https://github.com/kk7ds/chirp, which isn't part of Beowulf. Without one it's skipped.
"""
import builtins
import os
import random
import sys

import beowulf

if not os.environ.get("CHIRP"):
    print("skipped: CHIRP isn't set")
    sys.exit()
sys.path.insert(0, os.environ["CHIRP"])
builtins._ = str  # CHIRP translates its texts with this
from chirp import chirp_common, memmap  # noqa: E402
from chirp.drivers import baofeng_uv17Pro as driver, generic_csv  # noqa: E402

rnd = random.Random(7)
BANDS = [(108_000_000, 136_000_000), (136_000_000, 174_000_000), (200_000_000, 260_000_000), (350_000_000, 390_000_000), (400_000_000, 520_000_000)]


def blank_radio():
    r = driver.BF5RM(None)
    r._mmap = memmap.MemoryMapBytes(b"\xff" * r.MEM_TOTAL)
    r.process_mmap()
    return r


def channel(n):
    m = chirp_common.Memory(n)
    low, high = rnd.choice(BANDS)
    m.freq = rnd.randrange(low, high - 1, 2_500)
    m.name = "".join(rnd.choice("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 -/") for _ in range(rnd.randrange(13))).strip()
    m.duplex = rnd.choice(["", "", "+", "-", "split", "off"])
    m.offset = {"+": 600_000, "-": 5_000_000, "split": 146_520_000}.get(m.duplex, 0)
    m.tmode = rnd.choice(["", "Tone", "TSQL", "DTCS", "Cross"])
    m.rtone, m.ctone = rnd.choice(chirp_common.TONES), rnd.choice(chirp_common.TONES)
    codes = driver.BF5RM.DTCS_CODES
    m.dtcs, m.rx_dtcs = rnd.choice(codes), rnd.choice(codes)
    m.dtcs_polarity = rnd.choice(["NN", "NR", "RN", "RR"])
    m.cross_mode = rnd.choice(["Tone->Tone", "DTCS->", "->DTCS", "Tone->DTCS", "DTCS->Tone", "->Tone", "DTCS->DTCS"])
    m.mode = rnd.choice(["FM", "NFM"])
    m.skip = rnd.choice(["", "S"])
    m.power = rnd.choice(driver.BF5RM.POWER_LEVELS)
    return m


def what_counts(m):
    """What the radio does with a channel, however it's written down."""
    sends, wants = ("", 0, ""), ("", 0, "")
    pol = m.dtcs_polarity
    if m.tmode == "Tone":
        sends = ("Tone", m.rtone, "")
    elif m.tmode == "TSQL":
        sends = wants = ("Tone", m.ctone, "")
    elif m.tmode == "DTCS":
        sends, wants = ("DTCS", m.dtcs, pol[0]), ("DTCS", m.dtcs, pol[1])
    elif m.tmode == "Cross":
        a, b = m.cross_mode.split("->")
        sends = {"Tone": ("Tone", m.rtone, ""), "DTCS": ("DTCS", m.dtcs, pol[0]), "": sends}[a]
        wants = {"Tone": ("Tone", m.ctone, ""), "DTCS": ("DTCS", m.rx_dtcs, pol[1]), "": wants}[b]
    talks = {"": m.freq, "+": m.freq + m.offset, "-": m.freq - m.offset, "split": m.offset, "off": 0}[m.duplex]
    return m.freq, talks, sends, wants, m.mode, m.skip, str(m.power), m.name.rstrip()


checked = 0
for _ in range(4):
    # CHIRP writes, the loader reads and writes the same.
    r, want = blank_radio(), []
    first = r.get_features().memory_bounds[0]
    for n in range(1000):
        m = channel(first + n)
        r.set_memory(m)
        want.append(what_counts(r.get_memory(m.number)))
    image = r._mmap.get_packed()[:32_000]
    rows = [beowulf.to_row(first + i, image[i * 32:i * 32 + 32]) for i in range(1000)]
    # The loader's file, read by CHIRP's own reader for such files.
    text = beowulf.table(rows)
    path = "/dev/shm/beowulf-test.csv" if os.path.isdir("/dev/shm") else "beowulf-test.csv"
    with open(path, "w") as f:
        f.write(text)
    c = generic_csv.CSVRadio(path)
    for i in range(1000):
        got = what_counts(c.get_memory(first + i))
        a, b = list(want[i]), list(got)
        if 108e6 <= a[0] < 137e6:
            a[4] = b[4] = "AM"  # there the radio always uses AM
        assert a[:6] + a[7:] == b[:6] + b[7:], f"{i}:\n  CHIRP   {a}\n  loader  {b}\n  {rows[i]}"
        # And back into the radio: byte for byte, but for what this radio doesn't use and a 5-tone number.
        raw = beowulf.from_row({k: str(v) for k, v in rows[i].items()})
        mine, theirs = bytearray(raw), bytearray(image[i * 32:i * 32 + 32])
        for b in (mine, theirs):
            b[12:14] = b"\0\0"
            b[15] &= 0x04 if want[i][0] < 137e6 else 0x44  # wide or narrow means nothing in AM
            b[16:20] = b"\0\0\0\0"
        name = lambda b: bytes(b[20:32]).split(b"\xff")[0].split(b"\0")[0].rstrip()
        assert mine[:16] == theirs[:16] and name(mine) == name(theirs), f"{i}: {mine.hex()}\n   {theirs.hex()}\n{rows[i]}"
        checked += 1
    os.unlink(path)
print(f"{checked} channels, both ways: the same as CHIRP's")

# The mark of the watch list lies in four bytes of a channel that CHIRP doesn't know (MARKED in firmware/core/src/memory.rs). It stays there, unless that very channel is changed.
marked = bytearray(image)
for i in range(0, 1000, 7):
    marked[i * 32 + 16] = 0xFE
whole = r._mmap.get_packed()
r._mmap = memmap.MemoryMapBytes(bytes(marked) + whole[32_000:])
r.process_mmap()
one = r.get_memory(first + 14)
one.name = "changed"
r.set_memory(one)
after = r._mmap.get_packed()[:32_000]
lost = [i for i in range(1000) if after[i * 32 + 16:i * 32 + 20] != marked[i * 32 + 16:i * 32 + 20]]
assert lost == [14] and all(after[i * 32:i * 32 + 32] == marked[i * 32:i * 32 + 32] for i in range(1000) if i != 14), lost
print("the marks of the watch list stay, but for a channel that's changed in CHIRP")
