#!/usr/bin/env python3
"""Helps to collect repeaters from the pages of the people who run them, into repeaters-us.csv. The rules are in README.md.

  python3 collect.py page URL…       fetches pages and shows their lines that look like repeaters, or links that may lead to them
  python3 collect.py add FILE        adds entries, each checked against its page. FILE:

      https://www.example.org/repeaters
      146.880 | - | 88.5 | W5XYZ | Tulsa, OK | Downtown | on; linked to 443.850
      443.850 | + | D023 | W5XYZ | Sand Springs, OK
      147.390 | + | 88.5 | W5XYZ | Bixby, OK | Leonard Mountain @35.913,-95.805 | off since a storm

      output | shift: - or + for the usual one, or a number | tone, nothing if there's none | call sign, nothing if they don't say | town, state | site | status and notes

      A second address on the first line is for a call sign that's only written there: https://www.example.org/repeaters https://www.example.org/about
      A position after the site if the page gives one. The status begins with "on" or "off". Without one it's "on".

  python3 collect.py try FILE        the same checks, but nothing is added

  python3 collect.py check           checks every entry in the list against its pages, as they were when they were fetched
  python3 collect.py check again     the same, with the pages as they are now

An entry is only taken if its frequency and its call sign are on the page (or the site is named after it) and its tone is near the frequency. Without a position it's that of the town.
Pages are kept in cache/pages. It asks a site no faster than every three seconds, and leaves alone what robots.txt forbids.
"""
import collections
import concurrent.futures
import csv
import datetime
import hashlib
import html.parser
import http.client
import io
import json
import pathlib
import re
import subprocess
import sys
import threading
import time
import urllib.parse
import urllib.request
import urllib.robotparser
import zipfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import build  # noqa: E402

HERE = build.HERE
OURS, PAGES = HERE / "repeaters-us.csv", build.CACHE / "pages"
COLUMNS = "output shift tone call site place state lat lon position mode status source checked".split()
TOWNS = "https://www2.census.gov/geo/docs/maps-data/data/gazetteer/2024_Gazetteer/2024_Gaz_{}_national.zip"
AGENT = {"User-Agent": "Mozilla/5.0 (compatible; open repeater list)"}
BANDS = ((144, 148, 0.6), (222, 225, 1.6), (420, 450, 5.0))
FREQUENCY = re.compile(r"(?<![\d.])(14[4-7]|22[2-4]|4[234]\d)[.,] ?(\d{1,5})(?![\d.]*\d)")
WAIT = 3.0                  # seconds between two questions to the same site
MOST = 90                   # lines shown of one page


class Text(html.parser.HTMLParser):
    """A page as plain lines: a line for each row of a table, its cells with a | between them. And its links."""
    LINES, CELLS, SKIP = {"tr", "p", "div", "br", "li", "h1", "h2", "h3", "h4", "h5", "table", "ul", "dt", "dd", "pre", "article", "section"}, {"td", "th"}, {"script", "style", "noscript", "svg"}

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.out, self.links, self.skip, self.cell, self.link = [], [], 0, 0, None

    def handle_starttag(self, tag, attrs):
        self.skip += tag in self.SKIP
        if tag == "a":
            self.link = [dict(attrs).get("href") or "", ""]
            self.links.append(self.link)
        if tag in self.CELLS:
            self.cell += 1
            self.out.append(" | ")
        elif tag in self.LINES:
            # A paragraph inside a cell doesn't end the row.
            self.out.append(" " if self.cell and tag != "tr" else "\n")

    def handle_endtag(self, tag):
        self.skip -= tag in self.SKIP and self.skip > 0
        if tag == "a":
            self.link = None
        if tag in self.CELLS:
            self.cell = max(0, self.cell - 1)
        elif tag in ("tr", "table"):
            self.cell = 0
            self.out.append("\n")

    def handle_data(self, data):
        if not self.skip:
            self.out.append(re.sub(r"\s+", " ", data) if self.cell else data)
            if self.link:
                self.link[1] += data


class NoPage(Exception):
    pass


sites, one = {}, threading.Lock()


class Site:
    """One host: what its robots.txt says, and when it was last asked."""

    def __init__(self, host):
        self.host, self.lock, self.robots, self.before = host, threading.Lock(), None, -100.0

    def get(self, url, seconds=40):
        time.sleep(max(0, self.before + WAIT - time.monotonic()))
        try:
            with urllib.request.urlopen(urllib.request.Request(urllib.parse.quote(url, safe="%/:=&?~#+!$,;'@()*[]"), headers=AGENT), timeout=seconds) as r:
                return r.read(20 << 20), r.headers.get("Content-Type", ""), r.geturl()
        finally:
            self.before = time.monotonic()

    def allows(self, url):
        if not self.robots:
            self.robots = urllib.robotparser.RobotFileParser()
            try:
                self.robots.parse(self.get(self.host + "/robots.txt", 20)[0].decode("utf-8", "replace").splitlines())
            except Exception:
                self.robots.allow_all = True
        return self.robots.can_fetch(AGENT["User-Agent"], url)


def fetch(url, again=False):
    """The page as lines of text, and its links. From the cache if it's there."""
    PAGES.mkdir(parents=True, exist_ok=True)
    file = PAGES / (re.sub(r"[^a-z0-9]+", "-", url.lower().split("//", 1)[1])[:60] + "-" + hashlib.sha256(url.encode()).hexdigest()[:8] + ".json")
    if file.exists() and not again:
        page = json.loads(file.read_text())
        return page["lines"], page["links"]
    parts = urllib.parse.urlsplit(url)
    host = f"{parts.scheme}://{parts.netloc}"
    with one:
        site = sites.setdefault(host, Site(host))
    with site.lock:
        if not site.allows(url):
            raise NoPage(f"{host} doesn't want programs on that page (robots.txt). Leave it.")
        try:
            raw, kind, really = site.get(url)
        except (OSError, http.client.HTTPException, ValueError) as e:
            raise NoPage(f"{url}: {getattr(e, 'reason', None) or e}") from None
    links = []
    if raw[:4] == b"%PDF":
        done = subprocess.run(["pdftotext", "-layout", "-", "-"], input=raw, capture_output=True)
        if done.returncode:
            raise NoPage(f"{url}: that PDF can't be read")
        text = done.stdout.decode("utf-8", "replace")
    elif "html" in kind or raw[:200].lstrip().startswith(b"<"):
        t = Text()
        coding = re.search(r"charset=([\w-]+)", kind) or re.search(rb"charset=[\"']?([\w-]+)", raw[:3000])
        coding = coding[1] if coding else "utf-8"
        try:
            page = raw.decode(coding if isinstance(coding, str) else coding.decode(), "replace")
        except LookupError:
            page = raw.decode("utf-8", "replace")
        t.feed(page)
        text = "".join(t.out)
        links = [[urllib.parse.urljoin(really, a.strip()), " ".join(b.split())[:80]] for a, b in t.links if a and not a.startswith(("#", "mailto:", "tel:", "javascript:"))]
    elif kind.startswith(("image/", "video/", "audio/")):
        raise NoPage(f"{url}: that's a picture, not text")
    else:
        text = raw.decode("utf-8", "replace")
    lines = [re.sub(r"[ \t\xa0\u200b]+", " ", x).strip(" |") for x in text.splitlines()]
    lines = [x for x in lines if x]
    file.write_text(json.dumps({"url": url, "lines": lines, "links": links}, ensure_ascii=False))
    return lines, links


CALL = re.compile(r"(?<![A-Z0-9])(?:[KNW][A-Z]?|A[A-L])\d[A-Z]{1,3}(?![A-Z0-9])")


def calls(lines, url):
    """The call signs in a page's text and in its site's name, the most frequent first."""
    text = " ".join([*lines, urllib.parse.urlsplit(url).netloc]).upper().replace("Ø", "0")
    return [c for c, _ in collections.Counter(CALL.findall(text)).most_common(15)]


def show(url):
    """What of the page looks like repeaters, as text."""
    try:
        lines, links = fetch(url)
    except NoPage as e:
        return f"{url}\n   NO PAGE: {e}\n"
    want = set()
    for i, x in enumerate(lines):
        if FREQUENCY.search(x):
            want.update(range(max(0, i - 2), min(len(lines), i + 3)))
    out, before = [f"{url}\n{len(lines)} lines, {len(want)} of them near a frequency"], -1
    for i in sorted(want)[:MOST]:
        if i > before + 1:
            out.append("   ...")
        out.append(f"{i + 1:5}  {lines[i][:230]}")
        before = i
    if len(want) > MOST:
        out.append(f"   ... and {len(want) - MOST} more lines")
    if want:
        out.append("  call signs on it: " + (", ".join(calls(lines, url)) or "none"))
    here = {url.rstrip("/")}
    more = [(a, b) for a, b in links if re.search(r"repeater|frequenc|machines|\brptr", a + " " + b, re.I) and not (a.split("#")[0].rstrip("/") in here or here.add(a.split("#")[0].rstrip("/")))]
    if more and len(want) < 12:
        out.append("  links that may lead further:")
        out += [f"       {a}  ({b})" for a, b in more[:12]]
    return "\n".join(out) + "\n"


def together(work, urls):
    """The same work for many pages, several sites at a time. Results in the order of the addresses."""
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        return list(pool.map(work, urls))


def towns():
    """Every town and township of the US with its position: (NAME, STATE) to (lat, lon), all capitals."""
    out = {}
    for kind in ("cousubs", "place"):  # towns win over townships of the same name
        file = build.CACHE / f"census-{kind}.zip"
        if not file.exists():
            file.write_bytes(urllib.request.urlopen(urllib.request.Request(TOWNS.format(kind), headers=AGENT), timeout=120).read())
        z = zipfile.ZipFile(file)
        for r in csv.DictReader(io.StringIO(z.read(z.namelist()[0]).decode("utf-8-sig")), delimiter="\t"):
            r = {k.strip(): v.strip() for k, v in r.items()}
            name = re.sub(r"\s+(city and borough|consolidated government|metro(politan)? government|unified government|charter township|city|town|village|borough|CDP|township|municipality|"
                          r"plantation|UT|gore|district|precinct|\(balance\)|corporation)( \(balance\))?$", "", r["NAME"])
            for n in {name, name.split("-")[0], name.split("/")[0]}:
                out[plain(n), r["USPS"]] = float(r["INTPTLAT"]), float(r["INTPTLONG"])
    return out


def plain(name):
    name = re.sub(r"[^A-Z ]", "", name.upper().replace("-", " ").replace("SAINT ", "ST ").replace("MOUNT ", "MT ").replace("FORT ", "FT "))
    return " ".join(name.split())


def on_page(source, output, tone, call, again=False):
    """What's not on the page as the entry says: an empty list is good. `source` is the page, and perhaps a second one that has the call sign."""
    urls = source.split()
    bad, pages = [], [fetch(u, again)[0] for u in urls]
    lines = pages[0]
    at = [i for i, x in enumerate(lines) if any(abs(float(f"{m[1]}.{m[2]}") - output) < 0.0006 for m in FREQUENCY.finditer(x))]
    if not at:
        return [f"{output:.4f} isn't on the page"]
    if tone:
        near = " ".join(lines[j] for i in at for j in range(max(0, i - 6), min(len(lines), i + 9)))
        # A tone that all of them share is often said once, above the list.
        near += " " + " ".join(x for x in lines if re.search(r"\b(all|every|each)\b", x, re.I) and re.search(r"tone|\bPL\b|CTCSS|\bHz\b", x, re.I))
        number = tone.lstrip("D")
        found = re.search(rf"(?<!\d){int(number):03}(?!\d)", near) if tone[0] == "D" else any(x in (tone, tone.split(".")[0]) for x in re.findall(r"(?<![\d.])\d{2,3}(?:\.\d)?(?![\d.]*\d)", near))
        if not found:
            bad.append(f"no tone {tone} near {output:.4f}")
    # The site's own name counts, too: k5xyz.org.
    text = " ".join([*(x for p in pages for x in p), *(urllib.parse.urlsplit(u).netloc for u in urls)]).upper().replace("Ø", "0")
    if call and not re.search(rf"(?<![A-Z0-9]){call}(?![A-Z0-9])", text):
        bad.append(f"{call} isn't on the page" + (". Is it on another page of that site? Then write that address behind the first" if len(urls) == 1 else ", nor on the second one"))
    return bad


def ours():
    return list(csv.DictReader(open(OURS)))


def save(rows):
    rows.sort(key=lambda r: (r["state"], r["place"], float(r["output"])))
    with open(OURS, "w", newline="") as f:
        w = csv.DictWriter(f, COLUMNS, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


def number(tone):
    """The packer's number for a tone as it's written in our list."""
    return build.tone_number(tone.replace("D", "DCS") if tone[:1] == "D" else tone)


def entry(line, url, known):
    """One line of the file as a row of the list. ValueError says what's wrong with it."""
    f = [x.strip() for x in line.split("|")] + [""] * 7
    output, shift, tone, call, where, site, status = f[:7]
    if len(f) > 14:
        raise ValueError("too many fields")
    try:
        output = float(output)
    except ValueError:
        raise ValueError(f"{output} isn't a frequency") from None
    usual = next((u for a, b, u in BANDS if a <= output < b), None)
    if not usual:
        raise ValueError("not in a ham band the radio has")
    try:
        shift = {"-": -usual, "+": usual}.get(shift) or float(shift)
    except ValueError:
        raise ValueError(f"the shift {shift!r} is neither -, + nor a number") from None
    if not 0 < abs(shift) < 12 or round(output * 1e6) % 2500:
        raise ValueError("that can't be the frequency or the shift")
    if re.fullmatch(r"\d{2,3}(\.\d)?", tone) and round(float(tone) * 10) in build.TONES:
        tone = f"{float(tone):.1f}"
    elif tone and not (re.fullmatch(r"D\d{3}", tone) and tone[1:] in build.TONES):
        raise ValueError(f"{tone} isn't a tone that radios have")
    if call and not re.fullmatch(r"[A-Z]{1,2}\d[A-Z]{1,3}", call):
        raise ValueError(f"{call} isn't a call sign")
    place, comma, state = where.rpartition(",")
    place, state = place.strip(), state.strip()
    if (plain(place), state) not in known:
        raise ValueError(f"no town {place} in {state}. Take the nearest one that exists")
    lat, lon = town = known[plain(place), state]
    exact = re.search(r"@\s*(-?\d+\.\d+)\s*,\s*(-?\d+\.\d+)$", site)
    if exact:
        lat, lon, site = float(exact[1]), float(exact[2]), site[:exact.start()].strip()
        if build.miles((lat, lon), town) > 40:
            raise ValueError(f"{lat}, {lon} is {build.miles((lat, lon), town):.0f} miles from {place}")
    status = status or "on"
    if not re.match(r"(on|off)\b", status):
        raise ValueError('the status begins with "on" or "off"')
    if not url:
        raise ValueError("no page above it")
    if bad := on_page(url, output, tone, call):
        raise ValueError("; ".join(bad))
    return dict(zip(COLUMNS, [f"{output:.4f}", f"{shift:+.1f}" if abs(shift * 10 - round(shift * 10)) < 1e-9 else f"{shift:+.4f}", tone, call, site, place, state, f"{lat:.2f}", f"{lon:.2f}",
                              "exact" if exact else "area", "FM", status, url, datetime.date.today().isoformat()]))


def add(file, really=True):
    known, rows, url, count = towns(), ours(), None, collections.Counter()
    hearham = collections.defaultdict(list)
    for r in json.loads((build.CACHE / "hearham-repeaters.json").read_text()):
        hearham[r["frequency"]].append((float(r["latitude"]), float(r["longitude"]), str(r["encode"] or "")))
    refused = 0
    for n, line in enumerate(open(file), 1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("http"):
            url = line
            continue
        try:
            r = entry(line, url, known)
        except (ValueError, NoPage) as e:
            print(f"line {n}: {line}\n    NO: {e}")
            refused += 1
            continue
        at = float(r["lat"]), float(r["lon"])
        if any(x["output"] == r["output"] and build.miles((float(x["lat"]), float(x["lon"])), at) < 20 for x in rows):
            print(f"line {n}: {line}\n    is there already")
            continue
        rows.append(r)
        same = [h for h in hearham[round(float(r["output"]) * 1e6)] if build.miles(h[:2], at) < 25]
        count["off the air" if r["status"].startswith("off") else "new" if not same else "as in HearHam" if any(build.tone_number(h[2]) == number(r["tone"]) for h in same) else "corrects HearHam"] += 1
    if really:
        save(rows)
    print(f"{sum(count.values())} {'added' if really else 'would be added'} ({', '.join(f'{v} {k}' for k, v in count.items())}), {refused} refused. The list {'has' if really else 'would have'} {len(rows)}{' now' if really else ''}.")
    return refused


def check(again):
    rows, bad = ours(), 0
    if again:
        def anew(url):
            try:
                fetch(url, True)
            except NoPage as e:
                print(f"still as it was: {e}")
        together(anew, sorted({u for r in rows for u in r["source"].split()}))
    for r in rows:
        try:
            why = on_page(r["source"], float(r["output"]), r["tone"], r["call"])
        except NoPage as e:
            why = [str(e)]
        for w in why:
            print(f"{r['output']} {r['call']} {r['place']}, {r['state']}: {w}  ({r['source']})")
        bad += bool(why)
    print(f"{len(rows)} entries from {len({r['source'].split()[0] for r in rows})} pages, {bad} that aren't as on their page")
    return bad


if __name__ == "__main__":
    a = sys.argv[1:]
    try:
        if len(a) >= 2 and a[0] == "page":
            print("\n".join(together(show, a[1:])))
        elif len(a) == 2 and a[0] in ("add", "try"):
            sys.exit(bool(add(a[1], a[0] == "add")))
        elif a in (["check"], ["check", "again"]):
            sys.exit(bool(check(len(a) == 2)))
        else:
            sys.exit(__doc__)
    except NoPage as e:
        sys.exit(str(e))
