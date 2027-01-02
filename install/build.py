#!/usr/bin/env python3
"""Makes the page: build/index.html, one file with everything in it. Nothing is loaded from anywhere, so it also works saved on a disk.

  python3 build.py [--early] [--preview] [--stock FOLDER URL] [--out FILE]

It needs firmware/build (firmware/build.sh), lists/us.pack and lists/safety.pack.
"""
import argparse
import base64
import hashlib
import json
import pathlib
import re
import struct
import sys
import zlib

HERE = pathlib.Path(__file__).resolve().parent
PROJECT = HERE.parent
# It writes to real radios: Kara's decision of 2026-12-27, after the whole page had been through it with an emulated radio in two browsers (test_whole.py).
READY = True
# What real radios have been through, of "first" (a radio with Baofeng's own firmware), "update" and "back". About the others the page says that it's only simulated ones so far.
# On 2026-12-28 Kara updated both radios with it, and a tester put Beowulf on one that still had Baofeng's firmware.
# On 2026-12-30 Kara put Baofeng's firmware back on one with it.
TRIED = ["first", "update", "back"]
# For the preview: what a search among pages may find it by.
SEARCH = ("A page that puts Beowulf, a free firmware, on a Baofeng UV-5RM handheld radio through its programming cable, like a web flasher. Six steps on a lilac page, beside a drawn radio "
          "that shows which buttons to press. It can be tried with a pretend radio, without any hardware.")
sys.path.insert(0, str(PROJECT / "loader"))
from beowulf import STOCK, STOCK_FILES  # noqa: E402

MODULES = ("radio.js", "computer.js", "pretend.js", "page.js")


def data(name, kind):
    return f"data:{kind};base64," + base64.b64encode((HERE / name).read_bytes()).decode()


def squeezed(b):
    c = zlib.compressobj(9, zlib.DEFLATED, -15)
    return base64.b64encode(c.compress(b) + c.flush()).decode()


def count(pack):
    """How many repeaters, airports, weather and FM stations are in the lists. docs/LISTS.md describes them."""
    # Behind them the names of the ZIP codes' areas, since 0.10.0.
    starts = struct.unpack_from("<6I", pack, 36)
    out = {}
    for i, (name, size) in enumerate((("repeaters", 21), ("airports", None), ("weather", 19), ("music", 7)), 1):
        b = pack[starts[i]:starts[i + 1]]
        squares, = struct.unpack_from("<H", b)
        at, n = 2 + 5 * (squares + 1), 0
        while at < len(b):
            at += size or 18 + 2 * b[at + 5]
            n += 1
        assert at == len(b), f"{name}: {at} of {len(b)} bytes"
        out[name] = n
    return out


def around(pack):
    """How many stations of police, fire, towns and counties there are: each square says it of its own."""
    squares, at = struct.unpack_from("<H", pack, 8)[0], struct.unpack_from("<I", pack, 40)[0]
    return sum(struct.unpack_from("<H", pack, at + 7 * i + 5)[0] for i in range(squares))


SIZES = {"firmware": 65_552, "with_b": 65_552, "letters": 495_616, "voices": 573_440}


def stock(test=None):
    """Where Baofeng's files are, and by what they're known. They aren't in here."""
    if not test:
        return {"from": STOCK, "files": {k: {"name": name, "size": SIZES[k], "sum": s} for k, (name, s) in STOCK_FILES.items()}}
    folder, url = pathlib.Path(test[0]), test[1]
    return {"from": url, "files": {k: {"name": name, "size": len(b := (folder / name).read_bytes()), "sum": hashlib.sha256(b).hexdigest()} for k, (name, _) in STOCK_FILES.items()}}


def module(name):
    """One of the programs, in a scope of its own, with what it takes from the others and what it gives them."""
    text = (HERE / name).read_text()
    text = re.sub(r'^import (\{.*\}) from "\./(.+)";$', r'const \1 = M["\2"];', text, flags=re.M)
    gives = re.findall(r"^export (?:async )?(?:class|const|function) (\w+)", text, re.M)
    text = re.sub(r"^export ", "", text, flags=re.M)
    return f'// ----- {name} -----\nM["{name}"] = (() => {{\n{text}return {{{", ".join(gives)}}};\n}})();\n'


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--early", action="store_true", default=not READY, help="only copies real radios, and changes nothing on them")
    a.add_argument("--preview", action="store_true", help="leaves out the page's own rules on what it may load, for places that wrap pages in theirs")
    a.add_argument("--stock", nargs=2, metavar=("FOLDER", "URL"), help="for tests: gets Baofeng's files from there, and takes the ones in this folder for the right ones")
    a.add_argument("--out", type=pathlib.Path, default=HERE / "build/index.html")
    a = a.parse_args()
    program, pack = (PROJECT / "firmware/build/beowulf.bin").read_bytes(), (PROJECT / "lists/us.pack").read_bytes()
    safety = (PROJECT / "lists/safety.pack").read_bytes()
    files = {"program": program, "pack": pack, "safety": safety, "words": (PROJECT / "firmware/build/words.pack").read_bytes(), "languages": (PROJECT / "firmware/build/languages.pack").read_bytes(),
             "exams": (PROJECT / "firmware/build/exams.pack").read_bytes(), "apps": (PROJECT / "firmware/build/apps.pack").read_bytes()}
    code = "const M = {};\n" + "".join(map(module, MODULES))
    names = re.search(r"^PERCENT = .*\n^NAMES = .*$", (HERE / "pictures.py").read_text(), re.M)[0]
    space = {}
    exec(names, space)
    day = str(struct.unpack_from("<I", pack, 24)[0])
    about = {"version": re.search(r'^version = "([\d.]+)"', (PROJECT / "firmware/Cargo.toml").read_text(), re.M)[1], "date": f"{day[:4]}-{day[4:6]}-{day[6:]}", "ready": not a.early, "tried": TRIED,
             "pictures": space["NAMES"], "stock": stock(a.stock), **count(pack), "safety": around(safety)}
    assert about["version"].encode() in program, "firmware/build is of another version"
    page = (HERE / "page.html").read_text()
    pieces = "".join(f'<script type="text/plain" id="{k}">{squeezed(v)}</script>\n' for k, v in files.items())
    pieces += f'<script type="application/json" id="about">{json.dumps(about)}</script>'
    for mark, what in (("/*JERSEY*/", data("fonts/jersey20.woff2", "font/woff2")), ("/*REDHAT*/", data("fonts/redhattext.woff2", "font/woff2")), ("/*DISPLAY*/", data("fonts/redhatdisplay.woff2", "font/woff2")), ("/*PICTURES*/", data("pictures.png", "image/png")),
                       ("<!--FILES-->", pieces), ("/*CODE*/", "\n" + code)):
        assert page.count(mark) == 1, mark
        page = page.replace(mark, what)
    if a.preview:
        page = page.replace("<!--RULES-->", f'<meta name="claude:search" content="{SEARCH}">')
    else:
        # The browser enforces them: no connection to anywhere, and no other program than this one.
        script = re.search(r'<script type="module">(.*?)</script>', page, re.S)[1]
        rules = f"default-src 'none'; connect-src {about['stock']['from']}; script-src 'sha256-{base64.b64encode(hashlib.sha256(script.encode()).digest()).decode()}'; style-src 'unsafe-inline'; img-src data:; font-src data:; base-uri 'none'; form-action 'none'"
        page = page.replace("<!--RULES-->", f'<meta http-equiv="Content-Security-Policy" content="{rules}">')
    a.out.parent.mkdir(exist_ok=True)
    a.out.write_text(page)
    print(f"{a.out.name}: {len(page.encode()):,} bytes, Beowulf {about['version']}, {about['repeaters']:,} repeaters, {about['airports']:,} airports, {about['weather']:,} weather stations of {about['date']}, {about['safety']:,} of police, fire and towns")


if __name__ == "__main__":
    main()
