#!/usr/bin/env python3
"""Tests collect.py with a small website of its own: python3 test_collect.py. Takes a few seconds, needs no network."""
import csv
import http.server
import pathlib
import sys
import tempfile
import threading
import types

import collect

PAGES = {
    "/robots.txt": "User-agent: *\nDisallow: /private\n",
    "/": '<html><body><h1>Example Radio Club</h1><p>We are W5XYZ.</p><a href="/our-repeaters.html">Our <b>repeaters</b></a> <a href="/dues">Dues</a></body></html>',
    "/our-repeaters.html": """<html><head><style>.x{width:146.52px}</style></head><body><table><tr><th>Output</th><th>Shift</th><th>Tone</th><th>Where</th></tr>
        <tr><td><p>146.880</p></td><td>-</td><td>88.5&nbsp;Hz</td><td>Tulsa</td></tr>
        <tr><td>443.8500</td><td>+</td><td>DCS 023</td><td>Sand Springs</td></tr></table>
        <p>147.39 MHz, off the air since a storm. Leonard Mountain, 35.913, -95.805</p>
        <p>A line in between, so that the tones above aren't near.</p><p>one</p><p>two</p><p>three</p><p>four</p><p>five</p><p>six</p><p>seven</p><p>eight</p><p>nine</p>
        <p>224.100 and nothing else</p></body></html>""",
    "/one-tone": "<p>W5XYZ. All repeaters need a tone of 146.2 Hz.</p>" + "<p>filler</p>" * 20 + "<p>146.620- Ft. Davis</p><p>1146.620 isn't one, 146.6205 is</p>",
    "/bands": "<p>W5XYZ</p><p>146.880-</p>" + "<p>filler</p>" * 20 + "<p>443.850+</p>" + "<p>filler</p>" * 20 + "<p>Note: VHF - 88.5 Hz tone</p><p>UHF - 162.2 Hz tone</p>",
    "/whole": "<p>W5XYZ: 443.850+ with 107, 444.100+ with 100.0</p>",
    "/picture": b"\x89PNG....",
    "/private/list": "146.880 88.5 W5XYZ",
}


class Site(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        body = PAGES.get(self.path)
        self.send_response(200 if body else 404)
        self.send_header("Content-Type", "image/png" if self.path == "/picture" else "text/plain" if self.path == "/robots.txt" else "text/html; charset=utf-8")
        self.end_headers()
        self.wfile.write(body if isinstance(body, bytes) else (body or "").encode())

    def log_message(self, *a):
        pass


def main():
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    site = f"http://127.0.0.1:{server.server_port}"
    folder = pathlib.Path(tempfile.mkdtemp(prefix="beowulf-lists-"))
    collect.WAIT, collect.PAGES, collect.OURS = 0, folder / "pages", folder / "ours.csv"
    collect.OURS.write_text(",".join(collect.COLUMNS) + "\n")
    known = {("TWICE", "OK"): None, ("TULSA", "OK"): (36.13, -95.90), ("SAND SPRINGS", "OK"): (36.13, -96.13), ("BIXBY", "OK"): (35.95, -95.88), ("FT DAVIS", "TX"): (30.59, -103.89)}
    collect.towns = lambda: known
    collect.build = types.SimpleNamespace(**vars(collect.build))
    collect.build.CACHE = folder
    (folder / "hearham-repeaters.json").write_text('[{"frequency": 146880000, "latitude": "36.1", "longitude": "-95.9", "encode": "100.0"}]')
    bad = 0

    def expect(what, ok):
        nonlocal bad
        bad += not ok
        print("fine " if ok else "BAD  ", what)

    page = site + "/our-repeaters.html"
    shown = collect.show(page)
    expect("the page as text, a table's row in one line", "146.880 | - | 88.5 Hz | Tulsa" in shown and "width" not in shown)
    expect("the front page leads to the repeaters", page in collect.show(site + "/") and "dues" not in collect.show(site + "/"))
    expect("robots.txt is respected", "robots.txt" in collect.show(site + "/private/list"))
    expect("a picture is no page, nor is a missing one", "picture" in collect.show(site + "/picture") and "NO PAGE" in collect.show(site + "/nothing"))

    def refused(line, url=f"{page} {site}/"):
        try:
            return "" if collect.entry(line, url, known) else "nothing"
        except (ValueError, collect.NoPage) as e:
            return str(e)
    good = "146.880 | - | 88.5 | W5XYZ | Tulsa, OK | Downtown"
    expect("a right entry is taken", refused(good) == "")
    for what, line, word in (("a frequency that isn't there", "146.940 | - | 88.5 | W5XYZ | Tulsa, OK", "isn't on the page"), ("another tone", "146.880 | - | 100.0 | W5XYZ | Tulsa, OK", "no tone 100.0"),
                             ("a tone far away on the page", "224.100 | - | 88.5 | W5XYZ | Tulsa, OK", "no tone 88.5"), ("somebody else's call sign", "146.880 | - | 88.5 | W5XY | Tulsa, OK", "W5XY isn't on"),
                             ("no such town", "146.880 | - | 88.5 | W5XYZ | Tulza, OK", "no town"),
                             ("a town that exists twice", "146.880 | - | 88.5 | W5XYZ | Twice, OK", "more than one"), ("no tone at all", "146.880 | - | 88.4 | W5XYZ | Tulsa, OK", "isn't a tone"),
                             ("no shift", "146.880 | | 88.5 | W5XYZ | Tulsa, OK", "the shift"), ("a position far off", good + " @31.0,-95.9", "miles from"), ("a strange status", good + " | sometimes", "begins with"),
                             ("the national calling frequency's neighbor step", "146.8812 | - | 88.5 | W5XYZ | Tulsa, OK", "can't be the frequency"), ("another band", "927.700 | - | | W5XYZ | Tulsa, OK", "not in a ham band")):
        expect(f"refused: {what}", word in refused(line))
    expect("a town that exists twice, but with a position", refused("146.880 | - | 88.5 | W5XYZ | Twice, OK | Hill @35.5,-96.1") == "")
    expect("the call sign only on a second page: says so", "another page" in refused(good, page))
    expect("no call sign, if they don't say", refused(good.replace("W5XYZ", ""), page) == "")
    expect("a tone said once for all", refused("146.620 | - | 146.2 | W5XYZ | Ft. Davis, TX", site + "/one-tone") == "")
    expect("or once for each band", refused("443.850 | + | 162.2 | W5XYZ | Sand Springs, OK", site + "/bands") == "" and refused("146.880 | - | 88.5 | W5XYZ | Tulsa, OK", site + "/bands") == "")
    expect("a tone without its decimals, on the page and in the entry", refused("443.850 | + | 107.2 | W5XYZ | Sand Springs, OK", site + "/whole") == "" and collect.entry("444.100 | + | 100 | W5XYZ | Tulsa, OK", site + "/whole", known)["tone"] == "100.0")
    expect("a digital code", refused("443.850 | + | D023 | W5XYZ | Sand Springs, OK") == "" and "no tone D025" in refused("443.850 | + | D025 | W5XYZ | Sand Springs, OK"))

    file = folder / "new.txt"
    file.write_text(f"# from the test\n{page} {site}/\n{good}\n443.850 | + | D023 | W5XYZ | Sand Springs, OK\n147.390 | + | | W5XYZ | Bixby, OK | Leonard Mountain @35.913,-95.805 | off since a storm\n"
                    f"{good}\n146.880 | - | 77.0 | W5XYZ | Tulsa, OK\n")
    expect("trying adds nothing", collect.add(file, False) == 1 and not collect.ours())
    expect("one of the lines is refused", collect.add(file) == 1)
    rows = list(csv.DictReader(open(collect.OURS)))
    expect("three are in, each once, sorted", [r["output"] for r in rows] == ["147.3900", "443.8500", "146.8800"])
    expect("with its position", rows[0]["position"] == "exact" and rows[0]["lat"] == "35.91" and rows[0]["site"] == "Leonard Mountain" and rows[2]["position"] == "area" and rows[2]["shift"] == "-0.6")
    expect("the check agrees", collect.check(False) == 0)
    PAGES["/our-repeaters.html"] = PAGES["/our-repeaters.html"].replace("88.5", "91.5")
    expect("a tone that changed is only noticed by asking again", collect.check(False) == 0 and collect.check(True) == 1)
    print("all fine" if not bad else f"{bad} BAD")
    for f in sorted(folder.rglob("*"), reverse=True):
        f.unlink() if f.is_file() else f.rmdir()
    folder.rmdir()
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
