#!/usr/bin/env python3
"""Photographs the emulated radio's screen for the page: python3 pictures.py makes pictures.png, one screen above the other, in the order of NAMES.
Needs what the loader's tests need, and Pillow. Run it again when the look of these screens changes."""
import pathlib
import sys

from PIL import Image

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "loader"))
import beowulf  # noqa: E402
from simulated import Body, factory_chip  # noqa: E402

PERCENT = range(0, 101, 5)
NAMES = ["hello", "question", *(f"percent {n}" for n in PERCENT)]


def main():
    shots = {}
    # With the large letters, as after the first installation.
    nor, words = factory_chip(), beowulf.Files().words()
    nor[beowulf.WORDS:beowulf.WORDS + len(words)] = words
    body = Body("beowulf", nor=nor)
    r = lambda: body.state.r
    body.run(1_600)
    shots["hello"] = r().snap()
    body.run(4_000)
    shots["question"] = r().snap()
    radio = beowulf.Beowulf(body)
    assert radio.hello()
    for n in PERCENT:
        radio.percent(n)
        body.run(200)
        shots[f"percent {n}"] = r().snap()
    strip = Image.new("RGB", (160, 128 * len(NAMES)))
    for i, name in enumerate(NAMES):
        screen = Image.new("RGB", (160, 128))
        screen.putdata([((p >> 11) * 255 // 31, (p >> 5 & 63) * 255 // 63, (p & 31) * 255 // 31) for p in shots[name]])
        strip.paste(screen, (0, 128 * i))
    colours = len(strip.getcolors(1 << 20))
    strip.quantize(min(256, colours), dither=Image.Dither.NONE).save(HERE / "pictures.png", optimize=True)
    print(f"pictures.png: {len(NAMES)} screens, {colours} colors, {(HERE / 'pictures.png').stat().st_size} bytes")


if __name__ == "__main__":
    main()
