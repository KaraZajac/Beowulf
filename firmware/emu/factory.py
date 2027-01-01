"""What does Baofeng's own firmware tell the radio chip on a board that says 5RHNRF? It runs here, on a simulated radio, and every register is written down.

    python firmware/emu/factory.py          makes factory-5rhnrf.json, a minute and a half

test_same_as_factory.py compares Beowulf with that. The firmware is one of the two that are public for this board (amoxu's collection, in reference/). Only numbers are
kept: which register holds what, for some channels, while it listens, talks, listens again, and hears somebody, and what its beep at the end of a transmission is made of. Nothing here talks to a real radio.
"""
import json
import os
import pathlib
import sys
from concurrent.futures import ProcessPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parents[1] / "loader")]
import stock  # noqa: E402
from radio import ITS_OWN, PLAIN, calibrated, write_channel  # noqa: E402

VERSION = "5RH_NRF_Fangti_V0.14_231124"
FILE = HERE / "factory-5rhnrf.json"
# name, hears, talks, tones, power (0 high, 1 low, 2 medium), flags (0x40 narrow, 4 scan)
CHANNELS = [
    ("2 m simplex", 146_520_000, 146_520_000, (0, 0), 0, 4),
    ("2 m repeater, low", 146_910_000, 146_310_000, (0, 770), 1, 4),
    ("both tones", 147_210_000, 147_810_000, (1000, 1000), 2, 4),
    ("70 cm, narrow", 446_000_000, 446_000_000, (0, 0), 2, 0x44),
    ("70 cm, low", 446_000_000, 446_000_000, (0, 0), 1, 4),
    ("digital", 448_375_000, 443_375_000, (1, 1), 0, 4),
    ("upside down", 443_000_000, 448_000_000, (120, 120), 1, 4),
    ("1.25 m", 223_500_000, 223_500_000, (0, 0), 0, 4),
    ("aircraft", 121_500_000, None, (0, 0), 0, 4),
    ("weather", 162_550_000, None, (0, 0), 0, 4),
]


def calibration(channel):
    """A calibration for each channel: the same one, but every radio's crystal is off by something else. The last ones are nonsense, as in a chip nobody has measured."""
    m = calibrated()
    m[0xF216] = 3 + 2 * CHANNELS.index(channel)
    return m


class Chip(stock.parts.Rf):
    """The radio chip, which says it's the plain one and wakes up with its own bits in two registers."""

    def __init__(self):
        super().__init__()
        self.regs = {reg: value for reg, (value, _) in ITS_OWN.items()}

    def read(self, a):
        # Whatever tone or code is wanted, that's the one.
        return PLAIN if a == 0 else super().read(a) | 0xC400 * (a == 0x0C and self.tone_match)


def recorded(channel):
    name, hears, talks, tones, power, flags = channel
    m = calibration(channel)
    write_channel(m, 1, name[:12], hears, talks, tones, power, flags)
    stock.parts.Rf = Chip
    r = stock.Stock(VERSION, bytes(m))

    def listening():
        """It goes back and forth between two places in its memory that both hold this channel. In between the antenna is on neither side."""
        while not r.rf.regs[0x33] & 0x60:
            r.run(5)
        return dict(r.rf.regs)
    r.run(2_300)
    out = {"listening": listening()}
    if talks:
        r.keys = {("A", 10)}
        r.run(500)
        out["talking"] = dict(r.rf.regs)
        r.keys = set()
        r.run(800)
        out["listening again"] = listening()
    # Somebody talks there, with the right tone.
    r.rf.signals, r.rf.tone_match = [(hears, 6_000, -70)], True
    for _ in range(60):
        r.run(10)
        if r.rf.regs[0x47] & 0x0F00:
            out["hearing"] = dict(r.rf.regs)
            break
    return name, {state: {f"{k:02x}": f"{v:04x}" for k, v in sorted(regs.items())} for state, regs in out.items()}


# Its own beep at the end of a transmission is "Roger" in its menu. That's this byte of its working memory: found by trying everything it looks at when the button is let go.
ROGER = 0x2000_078F


def end_beep():
    """What it tells the chip's tone generator for that: how many milliseconds after the button was let go, which register, and what."""
    told = []

    class Told(dict):
        def __setitem__(self, k, v):
            told.append((k, v))
            super().__setitem__(k, v)
    channel = CHANNELS[3]
    m = calibration(channel)
    write_channel(m, 1, *channel)
    stock.parts.Rf = Chip
    r = stock.Stock(VERSION, bytes(m))
    r.rf.regs = Told(r.rf.regs)
    r.run(2_300)
    r.uc.mem_write(ROGER, b"\1")
    r.keys = {("A", 10)}
    r.run(600)
    r.keys, out = set(), []
    for ms in range(0, 300, 2):
        told.clear()
        r.run(2)
        out += [(ms, f"{k:02x}", f"{v:04x}") for k, v in told if k in (0x70, 0x71)]
    return out


def main():
    with ProcessPoolExecutor(max(2, (os.cpu_count() or 4) - 4)) as pool:
        beep = pool.submit(end_beep)
        channels = dict(pool.map(recorded, CHANNELS))
        beep = beep.result()
    lines = [f'  {json.dumps(n)}: {{\n' + ",\n".join(f"    {json.dumps(s)}: {json.dumps(regs)}" for s, regs in states.items()) + "\n  }" for n, states in channels.items()]
    FILE.write_text(f'{{"from": "{VERSION}.BF",\n "end beep": {json.dumps(beep)},\n "channels": {{\n' + ",\n".join(lines) + "\n}}\n")
    print("its end beep:", beep)
    for n, states in channels.items():
        print(n, *(f"{s}: {len(regs)}" for s, regs in states.items()), sep=", ")


if __name__ == "__main__":
    main()
