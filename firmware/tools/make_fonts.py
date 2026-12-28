"""Turns the four pixel fonts in design/fonts into bitmaps for the radio: core/src/fonts.rs, and core/src/large.bin for its memory chip.

The text font is part of the program, packed. The large ones take six times the room and are in the memory chip, three bytes for each row of a letter, so the
radio finds a letter without looking at the others. Behind them there's a mark with their checksum: the program uses none but the ones it was made with.

    python3 firmware/tools/make_fonts.py        (needs Pillow)

Each font is rendered at the size where one font pixel is one dot. All are under the SIL Open Font License 1.1:
Departure Mono (Helena Zhang), Jersey 10, 15 and 20 (The Soft Type Project Authors), Silkscreen (The Silkscreen Project Authors).
"""
import pathlib

from PIL import Image, ImageDraw, ImageFont

HERE = pathlib.Path(__file__).resolve().parent
FONTS = HERE.parents[1] / "design" / "fonts"
OUT = HERE.parent / "core" / "src" / "fonts.rs"
LARGE = OUT.with_name("large.bin")
ASCII = "".join(map(chr, range(32, 127)))
EXTRA = "áéíóúüñ¿¡°"  # In this order in core/src/letters.rs, too. No capitals among them: those would make every line two dots taller. All others come with their language.
SETS = [
    ("BODY", "DepartureMono.otf", 11, ASCII + EXTRA, "Text."),
    ("HEAD", "Jersey10.ttf", 1400 / 75, ASCII + EXTRA, "Headings and list entries."),
    ("NAME", "Jersey15.ttf", 27, ASCII + EXTRA, "Names of channels."),
    ("BIG", "Jersey20.ttf", 34, "0123456789.-_", "Frequencies and channel numbers."),
]


def glyph(font, ch, width):
    im = Image.new("1", (width + 40, 80))
    d = ImageDraw.Draw(im)
    d.fontmode = "1"
    d.text((20, 50), ch, font=font, fill=1, anchor="ls")
    return im


out = ["//! The fonts, as bitmaps. Made by firmware/tools/make_fonts.py from design/fonts (SIL Open Font License 1.1); don't edit.", "",
       "use crate::font::Font;", ""]
total, large = 0, b""


def checksum(b):
    c = 0xFFFF
    for x in b:
        c ^= x << 8
        for _ in range(8):
            c = (c << 1 ^ 0x1021 if c & 0x8000 else c << 1) & 0xFFFF
    return c


for name, file, size, chars, what in SETS:
    font = ImageFont.truetype(str(FONTS / file), size)
    ims, widths, top, bottom = [], [], 99, -99
    for ch in chars:
        w = round(font.getlength(ch))
        im = glyph(font, ch, w)
        box = im.getbbox()
        if box:
            assert box[0] >= 20 and box[2] <= 20 + w, (name, ch, "sticks out of its cell")
            top, bottom = min(top, box[1] - 50), max(bottom, box[3] - 50)
        ims.append(im)
        widths.append(w)
    # Most rows repeat the one above. A 1 says so; a 0 is followed by a new row. Above the first row is an empty one.
    h, bits = bottom - top, []
    for im, w in zip(ims, widths):
        px = im.load()
        above = [False] * w
        for y in range(h):
            row = [px[20 + x, 50 + top + y] > 0 for x in range(w)]
            bits += [True] if row == above else [False, *row]
            above = row
    bits += [False] * (-len(bits) % 8)
    data = bytes(sum(b << (7 - k) for k, b in enumerate(bits[i:i + 8])) for i in range(0, len(bits), 8))
    at = len(large)
    if name != "BODY":
        data = b""
        for im, w in zip(ims, widths):
            px = im.load()
            large += b"".join(sum((px[20 + x, 50 + top + y] > 0) << (w - 1 - x) for x in range(w)).to_bytes(3, "big") for y in range(h))
    # Two widths in a byte, as what they have more than the narrowest letter. None at all if they are all the same.
    least = min(widths)
    more = [w - least for w in widths] + [0]
    assert max(more) < 16, name
    widths = [more[i] | more[i + 1] << 4 for i in range(0, len(chars), 2)] if any(more) else []
    total += len(data) + len(widths)
    full = chars.startswith(ASCII)
    rows = lambda v, k: "".join("        " + ", ".join(map(str, v[i:i + k])) + ",\n" for i in range(0, len(v), k))
    out += [f"/// {what} {file.split('.')[0]}, {h} rows.", f"pub static {name}: Font = Font {{", f"    rows: {h},", f"    ascent: {-top},",
            f"    no: {[n for n, *_ in SETS].index(name)},", f"    chars: b\"{'' if full else chars}\",",
            f"    least: {least},", "    widths: &[\n" + rows(widths, 32) + "    ]," if widths else "    widths: &[],", "    bits: &[\n" + rows(list(data), 24) + "    ]," if data else "    bits: &[],", f"    at: {at},", "};", ""]
    print(f"{name:5} {len(chars):3} letters, {h:2} rows, {len(data) + len(widths):5} bytes")
mark = b"Aa" + checksum(large).to_bytes(2, "little")
LARGE.write_bytes(large + mark)
out += ["/// The large ones in the memory chip: how many bytes, and the mark behind them.", f"pub const LARGE: (u32, [u8; 4]) = ({len(large)}, {list(mark)});", ""]
OUT.write_text("\n".join(out))
print("together", total, "bytes in the program,", len(large), "in the memory chip")
