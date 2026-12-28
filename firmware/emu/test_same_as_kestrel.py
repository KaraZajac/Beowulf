"""Does Beowulf set the radio chip the way Kestrel does? Kestrel's firmware runs on real radios, so its settings are known to work.

    python firmware/emu/test_same_as_kestrel.py

Both firmware files start in the emulated radio, with the same channel and the same calibration, and every register of the radio chip is
compared: listening, talking, listening again, and asleep and awake again with the battery saver. Needs Kestrel's release in reference/UV-5RM-Kestrel; without it there's nothing to do.
"""
import os
import pathlib
import struct
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor

from radio import WITH_B, Radio, calibrated, write_channel
from test_firmware import HAM, remember, said_who

RELEASE = pathlib.Path(__file__).resolve().parents[2] / "reference" / "UV-5RM-Kestrel" / "release" / "firmware.BF"
# name, hears, talks, tones, power (0 high, 1 low, 2 medium), flags (0x40 narrow, 4 scan)
CHANNELS = [
    ("2 m simplex", 146_520_000, 146_520_000, (0, 0), 0, 4),
    ("2 m repeater", 146_910_000, 146_310_000, (0, 770), 0, 4),
    ("both tones", 147_210_000, 147_810_000, (1000, 1000), 1, 4),
    ("70 cm, narrow", 446_000_000, 446_000_000, (0, 0), 2, 0x44),
    ("digital", 448_375_000, 443_375_000, (1, 1), 0, 4),
    ("upside down", 443_000_000, 448_000_000, (120, 120), 1, 4),
    ("aircraft", 121_500_000, None, (0, 0), 0, 4),
    ("weather", 162_550_000, None, (0, 0), 0, 4),
    ("family 1", 462_562_500, None, (0, 0), 1, 0x44),
    ("family 15", 462_550_000, None, (1318, 0), 1, 4),
]
# What may differ: 0x0C is read only. 0x33 and 0x37 are compared where they matter, see below.
NAMES = {0x07: "tone", 0x08: "digital code", 0x30: "on and off", 0x33: "antenna", 0x36: "power stage", 0x37: "supplies", 0x38: "frequency", 0x39: "frequency",
         0x43: "width", 0x47: "sound", 0x48: "volume", 0x51: "tone kind", 0x52: "tone limits", 0x78: "squelch", 0x4F: "noise squelch"}


def unwrap(bf):
    """The program inside a .BF file. The format is in docs/HARDWARE.md."""
    size = struct.unpack(">I", bf[1:5])[0]
    body, out = bf[16:16 + size], bytearray()
    blocks = -(-size // 1024)
    for n in range(blocks):
        key = (None, b"KDHT", b"RBGI")[n % 3] if 2 <= n < blocks - 2 else None
        for i, x in enumerate(body[n * 1024:(n + 1) * 1024]):
            y = x ^ key[i % 4] if key else x
            out.append(x if x in (0, 0xFF) or y in (0, 0xFF) else y)
    return bytes(out)


def kestrels_settings(m, saver=0):
    """Its own defaults, but with transmitting allowed: it's delivered with that off. The format is in its flash_map.rs."""
    d = bytearray(168)
    d[:23] = bytes([3, 1, 0, 0, 0, 0, 0, 1, 8, 1, 0, 0, 2, 1, 0, 0, 2, 2, 0, 0, 5, 0xE9, 0x09])
    d[15] = saver
    d[29] = 1  # the US amateur bands
    d[32:40] = b"\xff\xff\xff\x7f" * 2
    crc = 0
    for x in d:
        crc ^= x << 8
        for _ in range(8):
            crc = (crc << 1 ^ 0x1021 if crc & 0x8000 else crc << 1) & 0xFFFF
    m[0x9010:0x9010 + 170] = d + struct.pack("<H", crc)
    m[0xB000:0xB004] = b"AURA"  # its first start is over


def registers(image, channel, ours):
    name, hears, talks, tones, power, flags = channel
    m = calibrated()
    write_channel(m, 1, name[:12], hears, talks, tones, power, flags)
    if ours:
        said_who(remember(m, HAM, group=8), b"")
    else:
        kestrels_settings(m)
    r = Radio(nor=bytes(m), image=image, chip=WITH_B)
    r.run_ms(2600)
    out = [("listening", dict(r.rf.regs))]
    if talks:
        r.key = "PTT"
        r.run_ms(700)
        assert r.rf.sending, f"{'Beowulf' if ours else 'Kestrel'} doesn't talk on {name}"
        out.append(("talking", dict(r.rf.regs)))
        r.key = None
        r.run_ms(1500)
        out.append(("listening again", dict(r.rf.regs)))
    return out


def sleeping(image, channel, ours):
    """After ten quiet seconds: the registers while the receiver sleeps, and when it's awake again."""
    name, hears, talks, tones, power, flags = channel
    m = calibrated()
    write_channel(m, 1, name[:12], hears, talks, tones, power, flags)
    if ours:
        said_who(remember(m, HAM, group=8), b"")
    else:
        kestrels_settings(m, saver=3)
    r = Radio(nor=bytes(m), image=image, chip=WITH_B)
    out = []
    for what, asleep in (("asleep", True), ("awake again", False)):
        while r.rf.asleep != asleep:
            r.run_ms(5)
            assert r.t_us < 20_000_000, f"{'Beowulf' if ours else 'Kestrel'} is never {what}"
        r.run_ms(50)
        out.append((what, dict(r.rf.regs)))
    return out


def main():
    if not RELEASE.exists():
        print("skipped: Kestrel's release isn't in reference/")
        return 0
    with tempfile.TemporaryDirectory() as d:
        kestrel = pathlib.Path(d) / "kestrel.bin"
        kestrel.write_bytes(unwrap(RELEASE.read_bytes()))
        from radio import IMAGE
        with ProcessPoolExecutor(max(2, (os.cpu_count() or 4) - 2)) as pool:
            jobs = [(c, pool.submit(what, kestrel, c, False), pool.submit(what, IMAGE, c, True)) for what, some in ((registers, CHANNELS), (sleeping, CHANNELS[1:4:2])) for c in some]
            bad = 0
            for c, k, b in jobs:
                for (what, theirs), (_, mine) in zip(k.result(), b.result(), strict=True):
                    diff = {a: (theirs.get(a), mine.get(a)) for a in sorted(set(theirs) | set(mine)) if theirs.get(a) != mine.get(a)}
                    bad += bool(diff)
                    print(("ok    " if not diff else "DIFF  ") + f"{c[0]}, {what}: {len(mine)} registers")
                    for a, (t, o) in diff.items():
                        show = lambda v: "not set" if v is None else f"{v:#06x}"
                        print(f"        {a:#04x} {NAMES.get(a, '')}: Kestrel {show(t)}, Beowulf {show(o)}")
    print("the same as Kestrel everywhere" if not bad else f"{bad} differences")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
