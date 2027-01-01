"""Looks after the languages in firmware/languages.

    python3 firmware/tools/languages.py                    after a word was changed or added in core/src/words.rs or extra_words.rs, or in one of the languages
    python3 firmware/tools/languages.py --fonts FOLDER     the same, when a new letter is needed that our own fonts haven't got (it says so)

It puts the English beside every word, says what's still to translate, and draws the letters that the radio hasn't got: languages/letters.txt. That file is part of the repository, so
building the firmware takes neither this nor the fonts. Needs Pillow.

The letters come from the fonts in design/fonts, like all others on the radio (make_fonts.py). Those have no Japanese, Chinese or Korean, and Cyrillic only as small text. For these it takes two
more, both free (SIL Open Font License 1.1), which FOLDER has to hold as they are:
  fusion-pixel-12px-monospaced-ja.bdf, -zh_hans.bdf and -ko.bdf   text      https://github.com/TakWolf/fusion-pixel-font   (Fusion Pixel, TakWolf and others)
  unifont-18.0.02.bdf and unifont_jp-18.0.02.bdf                  larger    https://unifoundry.com/unifont               (GNU Unifont, Roman Czyborra, Paul Hardy and others)
"""
import pathlib
import re
import sys

from PIL import Image, ImageDraw, ImageFont

HERE = pathlib.Path(__file__).resolve().parent
CORE, FONTS, HOME = HERE.parent / "core" / "src", HERE.parents[1] / "design" / "fonts", HERE.parent / "languages"
ROW = re.compile(r'^    (\w+) +(BODY|HEAD|NAME) +(\d+) +"((?:[^"\\]|\\.)*)";', re.M)
PARTS = [("the radio", "words.rs"), ("the apps", "extra_words.rs"), ("ham lingo", "lingo.rs")]
# A term, how it's used, and what it means. Only that has other languages, on three lines.
LINGO = re.compile(r'^    (\w+) +"[^"]+" +"[^"]+" +"([^"]+)";', re.M)
HAS = set(map(chr, range(32, 127))) | set("áéíóúüñ¿¡°")
# Text, headings, names: rows above the line the letters stand on, and below it. As in core/src/fonts.rs.
CELLS = [(9, 2), (13, 2), (17, 4)]
OURS = [("DepartureMono.otf", 11), ("Jersey10.ttf", 1400 / 75), ("Jersey15.ttf", 27)]


def tables():
    out = []
    for title, file in PARTS:
        text = (CORE / file).read_text()
        rows = [(m[1], "BODY", 3 * 147, m[2]) for m in LINGO.finditer(text)] if file == "lingo.rs" else [(m[1], m[2], int(m[3]), m[4].replace('\\"', '"')) for m in ROW.finditer(text)]
        assert len(rows) > 30, file
        out.append((title, [r for r in rows if r[3]]))
    return out


def read(path):
    """What's in a file: its head as a dict, and the words of each part."""
    head, words, part = {}, {}, None
    for line in path.read_text(encoding="utf-8").splitlines():
        if m := re.match(r"\[(.*)\]$", line):
            part = words.setdefault(m[1], {})
        elif part is None and (m := re.match(r"(\w+): (.*)$", line)):
            head[m[1]] = m[2]
        elif part is not None and line.strip():
            cells = [c.strip() for c in line.split("|")]
            assert len(cells) == 4, f"{path.name}: {line}"
            part[cells[0]] = cells[3], cells[2]
    return head, words


def tidy(path, tables):
    """The same file with today's English in it. Words whose English has changed are kept, but it says so."""
    head, words = read(path)
    out = [f"# {head['name']}. One line for each word on the radio: its name in the program, how much room it has, in letters of the small font, the English, and the word itself.",
           "# A # stands for a number. Something sounds wrong? Please change it, and run firmware/tools/languages.py. The tests say if it's too long.", ""]
    out += [f"{k}: {v}" for k, v in head.items()]
    todo = []
    wide = 12 if head["alphabet"] in CJK else 7
    for title, rows in tables:
        out += ["", f"[{title}]"]
        for name, font, room, english in rows:
            # One that has moved to another part takes its translation along.
            word, was = next((w[name] for w in (words.get(title, {}), *words.values()) if name in w), ("", english))
            was = english if was == "?" else was  # a new file, written without the English
            if not word or was != english:
                todo.append(f"{name}: {english!r}" + (f", was {was!r}: {word!r}" if word else ""))
            out.append(f"{name:14} | {room // wide:2} | {english:24} | {word}")
    path.write_text("\n".join(out) + "\n", encoding="utf-8")
    return head, words, todo


# --- letters ---

def dots(font, ch):
    """The dots of a letter, by column and row. Row -1 is the lowest one that stands on the line."""
    im = Image.new("1", (120, 120))
    d = ImageDraw.Draw(im)
    d.fontmode = "1"
    d.text((40, 60), ch, font=font, fill=1, anchor="ls")
    px = im.load()
    return round(font.getlength(ch)), {(x - 40, y - 60) for y in range(120) for x in range(120) if px[x, y]}


def squeezed(ink, up, down):
    """Letters with something on top or below can be too tall for their line. Then rows go that look like their neighbors: a shorter stroke still is that stroke."""
    row = lambda y: frozenset(x for x, r in ink if r == y)

    def without(ink, y, above):
        """Row y goes, and what's above it comes down, or what's below it goes up."""
        return {(x, r + 1 if above and r < y else r - 1 if not above and r > y else r) for x, r in ink if r != y}
    while min(y for _, y in ink) < -up:
        top, bottom = min(y for _, y in ink), max(y for _, y in ink)
        body = [y for y in range(top + 1, min(bottom, 0)) if row(y) == row(y - 1) and row(y)] or [y for y in range(top + 1, min(bottom, 0)) if not row(y)] or [-3]
        # The longest straight stroke loses a row in its middle.
        runs = [[y for y in body if all(z in body for z in range(min(y, s), max(y, s) + 1))] for s in body]
        run = max(runs, key=len)
        ink = without(ink, run[len(run) // 2], True)
        row = lambda y, ink=ink: frozenset(x for x, r in ink if r == y)
    while max(y for _, y in ink) >= down:
        bottom = max(y for _, y in ink)
        same = [y for y in range(1, bottom + 1) if row(y) == row(y - 1)] or [y for y in range(0, bottom) if not row(y)] or [bottom]
        ink = without(ink, same[0], False)
        row = lambda y, ink=ink: frozenset(x for x, r in ink if r == y)
    return ink


def bold(wide, ink):
    """Every stroke a dot wider, but not where that would close the gap to the next one."""
    return wide + 1, ink | {(x + 1, y) for x, y in ink if (x + 2, y) not in ink}


def bdf(path, wanted):
    out, bits, code = {}, None, None
    for line in open(path, encoding="utf-8", errors="replace"):
        k = line.split() or [""]
        if k[0] == "ENCODING":
            code = chr(int(k[1])) if int(k[1]) > 0 else ""
        elif k[0] == "DWIDTH":
            wide = int(k[1])
        elif k[0] == "BBX":
            w, h, x, y = map(int, k[1:5])
        elif k[0] == "BITMAP":
            bits = []
        elif k[0] == "ENDCHAR":
            if code in wanted:
                out[code] = wide, {(x + c, r - y - h) for r, v in enumerate(bits) for c in range(w) if int(v, 16) >> (len(v) * 4 - 1 - c) & 1}
            bits = None
        elif bits is not None:
            bits.append(k[0])
    return out


CJK = {"ja": ("ja", "unifont_jp"), "zh": ("zh_hans", "unifont"), "ko": ("ko", "unifont")}


def drawn(alphabet, letters, folder):
    """All of them in all three sizes: letter -> [(width, dots), ...]."""
    if alphabet != "latin":
        assert folder, f"new letters for {alphabet}: {''.join(sorted(letters))}. Run it again with --fonts FOLDER"
    if alphabet in CJK:
        small, large = CJK[alphabet]
        text = bdf(folder / f"fusion-pixel-12px-monospaced-{small}.bdf", letters)
        names = bdf(folder / f"{large}-18.0.02.bdf", letters)
        assert not (gone := [c for c in letters if c not in text or c not in names]), f"no font has {gone}"
        up = lambda g, n: (g[0], {(x, y - n) for x, y in g[1]})
        return {c: [text[c], up(bold(*text[c]), 1), bold(*names[c])] for c in letters}
    fonts = [ImageFont.truetype(str(FONTS / f), size) for f, size in OURS]
    if alphabet == "latin":
        return {c: [dots(f, c) for f in fonts] for c in letters}
    # Jersey has no other alphabet. In bold, small text isn't legible any more (its м looks like an и), so headings are of another font. They stand a little closer than names.
    more = bdf(folder / "unifont-18.0.02.bdf", letters)
    return {c: [dots(fonts[0], c), (more[c][0], bold(*more[c])[1]), bold(*more[c])] for c in letters}


def lines(alphabet, glyphs):
    """One line for each size of a letter: alphabet, size, the letter, its width, and its rows from the top, as numbers in base 16."""
    out = []
    for c in sorted(glyphs):
        for size, ((wide, ink), (up, down)) in enumerate(zip(glyphs[c], CELLS)):
            ink = squeezed(ink, up, down)
            left, right = min(x for x, _ in ink), max(x for x, _ in ink)
            # An accent can be wider than its letter.
            ink, wide = ({(x - min(left, 0), y) for x, y in ink}, max(wide, right + 1) - min(left, 0))
            rows = [sum(1 << (wide - 1 - x) for x in range(wide) if (x, y) in ink) for y in range(-up, down)]
            out.append(f"{alphabet} {size} {c} {wide} " + " ".join(f"{r:x}" for r in rows))
    return out


def main():
    folder = pathlib.Path(sys.argv[sys.argv.index("--fonts") + 1]) if "--fonts" in sys.argv else None
    have = {}
    if (HOME / "letters.txt").exists():
        for line in (HOME / "letters.txt").read_text(encoding="utf-8").splitlines():
            if line and line[0] != "#":
                alphabet, size, letter, _ = line.split(" ", 3)
                have.setdefault((alphabet, letter), []).append(line)
    needed, t = {}, tables()
    for path in sorted(HOME.glob("??.txt")):
        head, words, todo = tidy(path, t)
        needed.setdefault(head["alphabet"], set()).update(set(head["name"] + "".join(w for part in words.values() for w, _ in part.values())) - HAS)
        print(f"{path.name}: {head['name']}" + (f", {len(todo)} to do: " + "; ".join(todo[:8]) if todo else ", complete"))
    out = ["# The letters the radio's own fonts haven't got. Made by firmware/tools/languages.py, don't edit. It says where they come from.",
           "# An alphabet, a size (0 text, 1 headings, 2 names), a letter, how wide it is, and its rows from the top, each a number in base 16."]
    for alphabet in sorted(needed):
        new = {c for c in needed[alphabet] if len(have.get((alphabet, c), [])) != 3} if alphabet != "latin" and not folder else needed[alphabet]
        made = lines(alphabet, drawn(alphabet, new, folder)) if new else []
        out += sorted(made + [l for c in needed[alphabet] - new for l in have[alphabet, c]], key=lambda l: (l.split(" ")[2], l.split(" ")[1]))
        print(f"{alphabet}: {len(needed[alphabet])} letters")
    (HOME / "letters.txt").write_text("\n".join(out) + "\n", encoding="utf-8")


main()
