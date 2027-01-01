#!/usr/bin/env python3
"""Makes screens.png: every screen that loader/beside.py walks through, photographed in the emulated radio, with its name above it.

    python3 docs/img/make.py          needs what the loader's tests need, and Pillow
"""
import pathlib
import sys

from PIL import Image, ImageDraw, ImageFont

PROJECT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(PROJECT / "loader"))
import beowulf  # noqa: E402
from beside import FIRST, WALK, twin  # noqa: E402
from simulated import emulated, factory_chip  # noqa: E402

SCALE, GAP, TOP, ROW = 2, 20, 18, 8
nor, files = factory_chip(), beowulf.Files()
# Everything the radio fetches from its memory chip. Without it, most screens would only say that something is missing.
for at, what in ((beowulf.LISTS, files.lists()), (beowulf.SAFETY, files.safety()), (beowulf.WORDS, files.words()), (beowulf.LANGUAGES, files.languages()), (beowulf.EXAMS, files.exams()), (beowulf.APPS, files.apps())):
    nor[at:at + len(what)] = what
steps = FIRST + WALK
on_air = [*(emulated.Voice(hz, dbm, half=9_000) for hz, dbm in ((444_375_000, -80), (445_212_500, -97), (447_100_000, -90))), emulated.Voice(162_550_000, -93), emulated.Voice(462_712_500, -86), *(emulated.Voice(hz, -58) for hz in range(87_900_000, 90_000_000, 200_000))]
pictures, _, _ = twin(nor, steps, {"on_air": on_air})
w, h = 160 * SCALE, 128 * SCALE
sheet = Image.new("RGB", (ROW * (w + GAP) + GAP, -(-len(steps) // ROW) * (h + GAP + TOP) + GAP), (24, 24, 34))
draw = ImageDraw.Draw(sheet)
font = next((ImageFont.truetype(str(f), 15) for f in sorted(pathlib.Path("/usr/share/fonts").rglob("NotoSans*egular.ttf"))), ImageFont.load_default(15))
for i, (step, dots) in enumerate(zip(steps, pictures)):
    screen = Image.new("RGB", (160, 128))
    screen.putdata([((p >> 11) * 255 // 31, (p >> 5 & 63) * 255 // 63, (p & 31) * 255 // 31) for p in dots])
    x, y = GAP + i % ROW * (w + GAP), GAP // 2 + i // ROW * (h + GAP + TOP)
    draw.text((x, y), step[0], (170, 175, 200), font)
    sheet.paste(screen.resize((w, h), Image.NEAREST), (x, y + TOP + 4))
out = pathlib.Path(__file__).with_name("screens.png")
sheet.quantize(64, dither=Image.Dither.NONE).save(out, optimize=True)
print(f"{out.name}: {len(steps)} screens, {out.stat().st_size // 1024} KB")
