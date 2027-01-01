#!/usr/bin/env python3
"""Police, fire, ambulances, towns, counties and the like: who's on the air around a place, from the FCC's license database (ULS, public domain), for the whole United States in one file, safety.pack.

    python3 lists/safety.py --get      gets five tables of the FCC's file (270 MB) into cache/uls/, and packs them
    python3 lists/safety.py            packs what's there
    python3 lists/safety.py --near LAT LON [MILES]      what a radio would show at a place
    python3 lists/safety.py --tests    a small one around Seattle for the firmware's tests, and what has to be found in it

What's in: every active public safety license with a fixed transmitter, on a frequency that the radio hears, with a kind of signal that it understands: FM, or P25. Left out: what sends only data, DMR, NXDN or P25's Phase 2, and the
channels that all teams share, which are in emergency.csv. Only the name of the licensee is read, nothing about persons.
Nobody knows from this who's encrypted, and which frequencies of a network carry its voices just now.
"""
import argparse
import binascii
import collections
import csv
import functools
import math
import pathlib
import re
import struct
import zipfile
import zlib

HERE = pathlib.Path(__file__).resolve().parent
CACHE = HERE / "cache" / "uls"
URL = "https://data.fcc.gov/download/pub/uls/complete/l_LMpriv.zip"
# Public safety below 512 MHz and at 800 MHz, each for single channels and for networks.
SERVICES = set("PW YW GE GF GP YE YF YP".split())
BANDS = [(136.0, 174.0), (216.0, 260.0), (350.0, 390.0), (400.0, 520.0), (851.0, 869.0), (896.0, 901.0), (935.0, 940.0)]
ROOM = 0x14_C000 - 0x0C_0000
# Towers of one licensee that are closer than this are one. In degrees of latitude: some 17 miles, about as far as a handheld hears them.
TOGETHER = 0.25
LETTERS = " ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789'"
SOUTH, WEST = 17, -181
# So many of the nearest ones the radio takes (MOST in firmware/core/src/around.rs).
MOST = 48

KINDS = ["Other", "Police", "Sheriff", "Fire", "Medical", "911", "School", "Roads", "Parks", "Utility", "State", "County", "Town"]
# In this order: the first that fits says what it is, and the words for all of them go away.
WORDS = [("Sheriff", r"SHERIFFS?"), ("Police", r"POLICE|PD|PUBLIC SAFETY|LAW ENFORCEMENT|MARSHALS?|CONSTABLES?|TROOPERS?|HIGHWAY PATROL|STATE PATROL"),
         ("Fire", r"FIRE PROTECTION DISTRICT|FIRE (PROTECTION|PROT|DISTRICT|DIST|RESCUE|COMPANY|CO|CONTROL)|FIRE|FIREFIGHTERS|FIREMENS?|VFD|FD|FPD|HOSE|ENGINE COMPANY|HOOK AND LADDER"),
         ("Medical", r"AMBULANCE|EMS|RESCUE SQUAD|RESCUE|HOSPITALS?|MEDICAL|HEALTH ?CARE|HEALTH|PARAMEDICS?|CLINIC|LIFE ?FLIGHT"),
         ("911", r"E ?911|911|9 1 1|EMERGENCY|COMMUNICATIONS?|DISPATCH|INTEROPERAB\w+|RADIO"), ("School", r"SCHOOL DISTRICT|SCHOOLS?|ISD|CISD|USD|UNIVERSITY|COLLEGE|EDUCATION|ACADEMY"),
         ("Roads", r"TRANSIT|HIGHWAYS?|TRANSPORTATION|DOT|TURNPIKE|TOLLWAY|ROADS?|BRIDGE|BUS|AIRPORTS?|PORT OF|PORT"), ("Parks", r"PARKS?|FORESTS?|FORESTRY|WILDLIFE|NATURAL RESOURCES|FISH|GAME|CONSERVATION|RECREATION"),
         ("Utility", r"WATER|POWER|ELECTRIC|UTILIT\w+|SEWER|IRRIGATION|SANITATION|FLOOD|WASTE|GAS|PUD"), ("State", r"STATE OF|STATE|COMMONWEALTH OF|COMMONWEALTH"), ("County", r"COUNTY OF|COUNTY|PARISH OF|PARISH|CNTY"),
         ("Town", r"CITY AND COUNTY OF|(CITY|TOWN|VILLAGE|BOROUGH|TOWNSHIP|MUNICIPALITY) OF|CITY|TOWN|VILLAGE|BOROUGH|TOWNSHIP|TWP|MUNICIPALITY|METROPOLITAN|METRO")]
WORDS = [(n, re.compile(rf"\b({p})\b")) for n, p in WORDS]
NOTHING = re.compile(r"\b(THE|INC|INCORPORATED|LLC|CORP|CORPORATION|DEPARTMENT|DEPT|DEP|OFFICE|OFC|DIVISION|DIV|BUREAU|GOVERNMENT|GOVT|COMMISSION|COMMISSIONERS|BOARD|BD|AUTHORITY|AUTH|AGENCY|SERVICES?|SVCS?|SYSTEMS?|ASSOCIATION|ASSN|COMPANY|ADMINISTRATION"
                     r"|ADMIN|OFFICIALS?|GENERAL|INFORMATION|TECHNOLOG(Y|IES)|IT|MANAGEMENT|MGMT|CENTER|CTR|OPERATIONS|PUBLIC WORKS|UNIFIED|CONSOLIDATED|JOINT|VOLUNTEERS?|VOL)\b")
SHORTER = [(r"\bNorth(ern|east|west)?\b", "N"), (r"\bSouth(ern|east|west)?\b", "S"), (r"\bEast(ern)?\b", "E"), (r"\bWest(ern)?\b", "W"), (r"\bSaint\b", "St"), (r"\bMount(ain)?\b", "Mt"), (r"\bDistrict\b", "Dist"), (r"\bRegional\b", "Reg"), (r"\bCentral\b", "Ctl"), (r"\b(Of|And|The|For)\b ?", "")]


@functools.lru_cache(None)
def called(name):
    """What a licensee is, and the name without that, in 16 letters at most: "KING COUNTY FIRE PROTECTION DISTRICT 20" is King, Fire."""
    s = re.sub(r"\s+", " ", re.sub(r"[^A-Z0-9 ]", " ", re.sub(r"['’`]", "", name.upper().split(" DBA ")[0]))).strip()
    kind = None
    for n, p in WORDS:
        if not p.search(s):
            continue
        kind = kind or n
        rest = re.sub(r"\s+", " ", p.sub(" ", s)).strip()
        # Kansas City and Park City are called so.
        if rest and not (n == "Town" and re.search(r" CITY$", s) and "," not in name):
            s = rest
    s = re.sub(r"\s+", " ", NOTHING.sub(" ", s)).strip() or s
    s = re.sub(r"^(OF|AND|FOR) | (OF|AND|FOR|DISTRICT|DIST|NO|NUMBER)$", "", s).strip().title()
    for a, b in SHORTER:
        if len(s) > 16:
            s = re.sub(a, b, s).strip()
    if len(s) > 16:
        s = s[:16].rsplit(" ", 1)[0] if " " in s[8:16] else s[:16]
    return KINDS.index(kind or "Other"), s.strip() or "Unknown"


@functools.lru_cache(None)
def understood(code):
    """Is this kind of emission a voice that the radio understands? The FCC's code begins with the width of the signal and ends with what it is."""
    width, what = code[:4], code[4:]
    if re.match(r"[FG]3[EW]?$", what):
        return True
    # P25's first phase, from one tower and from several.
    return what in ("F1E", "F1W") and width not in ("4K00", "7K60", "8K30", "20K0") or width in ("8K60", "8K70", "8K90", "9K70", "9K80", "10K0", "10K1") and what in ("D1W", "D1E", "G1W", "G1E", "F9W")


def get():
    """Only the five tables, in parts of the file: kinder to their server than all of it."""
    import fcc
    import shutil
    CACHE.mkdir(parents=True, exist_ok=True)
    z = zipfile.ZipFile(fcc.Far(URL))
    for n in ("HD", "EN", "LO", "FR", "EM"):
        part = CACHE / f"{n}.part"
        with z.open(f"{n}.dat") as a, open(part, "wb") as b:
            shutil.copyfileobj(a, b, 1 << 20)
        part.rename(CACHE / f"{n}.dat")
        print(f"{n}: {(CACHE / f'{n}.dat').stat().st_size >> 20} MB", flush=True)
    (CACHE / "date").write_text("%04d%02d%02d" % z.getinfo("HD.dat").date_time[:3])


def rows(name, fields, wanted=None):
    """The lines of a table, each taken apart. `wanted`: only of these licenses, whose number is the second word. There are millions of others."""
    with open(CACHE / f"{name}.dat", encoding="latin-1") as f:
        for line in f:
            if wanted is None or line[3:line.find("|", 3)] in wanted:
                x = line.rstrip("\n").split("|")
                if len(x) >= fields:
                    yield x


def read():
    """Every frequency that a licensee has at a fixed place: what it is, its name, where, and the frequency in hertz."""
    active = {x[1] for x in rows("HD", 8) if x[5] == "A" and x[6] in SERVICES}
    who = {x[1]: called(x[7]) for x in rows("EN", 9, active) if x[5] == "L"}
    place = {}
    for x in rows("LO", 27, who):
        if x[6] == "F" and x[19] and x[23]:
            la, lo = (float(x[k]) + float(x[k + 1] or 0) / 60 + float(x[k + 2] or 0) / 3600 for k in (19, 23))
            la, lo = la * (-1 if x[22] == "S" else 1), lo * (-1 if x[26] == "W" else 1)
            if SOUTH <= la < SOUTH + 64 and WEST <= lo < WEST + 128:
                place[x[1], x[8]] = la, lo
    shared = {round(float(r["mhz"]) * 1e6) for r in csv.DictReader(open(HERE / "emergency.csv"))}
    hears = {}
    for x in rows("FR", 11, {k[0] for k in place}):
        if (x[1], x[6]) in place and x[8].startswith("FB") and any(a <= float(x[10]) < b for a, b in BANDS):
            hz = round(float(x[10]) * 1e6)
            if hz not in shared and hz % 1250 == 0:
                hears[x[1], x[6], x[7], x[10]] = hz
    fine = {key for x in rows("EM", 10, {k[0] for k in hears}) if (key := (x[1], x[5], x[6], x[7])) in hears and understood(x[9].strip())}
    return [(*who[k[0]], *place[k[0], k[1]], hears[k]) for k in fine]


def stations(all_, together=TOGETHER):
    """One for each licensee and neighborhood: what, the name, where, and its frequencies. Each begins where the licensee has the most frequencies that aren't in one yet, and takes in every tower closer than `together`."""
    of = collections.defaultdict(lambda: collections.defaultdict(set))
    for kind, name, la, lo, hz in all_:
        of[kind, name][round(la, 3), round(lo, 3)].add(hz)
    done = []
    for (kind, name), towers in sorted(of.items()):
        left = sorted(towers, key=lambda p: (-len(towers[p]), p))
        while left:
            la, lo = left[0]
            wide = together / math.cos(math.radians(la))
            mine = [p for p in left if ((p[0] - la) / together) ** 2 + ((p[1] - lo) / wide) ** 2 < 1]
            done.append((kind, name, la, lo, sorted(set().union(*(towers[p] for p in mine)))))
            left = [p for p in left if p not in mine]
    return done


class Bits:
    """Bits one after the other, the highest of each byte first."""

    def __init__(self):
        self.out, self.v, self.n = bytearray(), 0, 0

    def put(self, v, n):
        self.v, self.n = self.v << n | v, self.n + n
        while self.n >= 8:
            self.n -= 8
            self.out.append(self.v >> self.n & 255)
        self.v &= (1 << self.n) - 1

    def rice(self, v, k):
        """As many ones as it's times 2^k, a zero, and the rest in k bits. Small numbers are short."""
        for _ in range(v >> k):
            self.put(1, 1)
        self.put(0, 1)
        self.put(v & (1 << k) - 1, k)

    def whole(self):
        if self.n:
            self.put(0, 8 - self.n)
        return bytes(self.out)


def pack(st, date):
    """Version 1. Header, 64 bytes: BEOP, 1, how many kinds, a spare byte, how many squares, frequencies and names (2 each), the date (4), the length of everything (4), CRC-32 of what follows the header (4), where the frequencies, the names'
    marks, the names and the squares begin (4 each), spare, CRC-16 of the header (2).
    Frequencies: 3 bytes each in steps of 1.25 kHz, sorted. Names: sorted, letters of 6 bits, each name ends with a zero; the marks say at which bit (3 bytes) every sixteenth one begins.
    Squares of one degree: row * 128 + column (2), where its stations begin (3), and how many (2). Station, bit by bit: kind (4), name (14), north and east in the square (6 each, in 1/64 degree), how many frequencies there are
    besides the first (Rice, 2), the number k (4), and then each frequency's number as the difference to the one before less one (Rice, k). A square begins with a whole byte."""
    table = sorted({hz for s in st for hz in s[4]})
    number = {hz: i for i, hz in enumerate(table)}
    names = sorted({s[1] for s in st})
    assert len(names) < 1 << 14 and len(KINDS) <= 16, len(names)
    index = {n: i for i, n in enumerate(names)}
    letters, marks = Bits(), b""
    for i, n in enumerate(names):
        if i % 16 == 0:
            marks += (8 * len(letters.out) + letters.n).to_bytes(3, "little")
        for c in n:
            letters.put(LETTERS.index(c) + 1 if c != " " else 1, 6)
        letters.put(0, 6)
    squares = collections.defaultdict(list)
    for s in st:
        squares[math.floor(s[2]) - SOUTH, math.floor(s[3]) - WEST].append(s)
    body, heads = b"", b""
    for (y, x), mine in sorted(squares.items()):
        b = Bits()
        heads += struct.pack("<H", y * 128 + x) + len(body).to_bytes(3, "little") + struct.pack("<H", len(mine))
        for kind, name, la, lo, hz in mine:
            v = [number[h] for h in hz]
            steps = [b_ - a_ - 1 for a_, b_ in zip([-1] + v, v)]
            k = min(range(15), key=lambda k: sum((s >> k) + 1 + k for s in steps))
            b.put(kind, 4)
            b.put(index[name], 14)
            b.put(int((la - math.floor(la)) * 64), 6)
            b.put(int((lo - math.floor(lo)) * 64), 6)
            b.rice(len(hz) - 1, 2)
            b.put(k, 4)
            for s in steps:
                b.rice(s, k)
        body += b.whole()
    parts = [b"".join((hz // 1250).to_bytes(3, "little") for hz in table), marks, letters.whole(), heads + body]
    at = [64 + sum(map(len, parts[:i])) for i in range(4)]
    rest = b"".join(parts)
    head = struct.pack("<4sBBBxHHHxxIII4I", b"BEOP", 1, len(KINDS), 0, len(squares), len(table), len(names), int(date), 64 + len(rest), zlib.crc32(rest), *at).ljust(62, b"\0")
    print(f"{len(st)} stations, {sum(len(s[4]) for s in st)} frequencies at them, {len(table)} different ones, {len(names)} names, {len(squares)} squares")
    print("KB:", ", ".join(f"{n} {len(p) / 1024:.0f}" for n, p in zip(("frequencies", "marks", "names", "stations"), parts)), f"= {(64 + len(rest)) / 1024:.0f} of {ROOM / 1024:.0f}")
    return head + struct.pack("<H", binascii.crc_hqx(head, 0xFFFF)) + rest


class Pack:
    """Reads it as the radio will: one square after the other, from the first bit to the last."""

    def __init__(self, b):
        self.b, self.p = b, 0
        magic, v, self.kinds, _, self.squares, self.many, self.names, self.date, size, crc, *self.at = struct.unpack("<4sBBBxHHHxxIII4I", b[:44])
        self.where = {int.from_bytes(h[:2], "little"): (int.from_bytes(h[2:5], "little"), int.from_bytes(h[5:], "little")) for i in range(self.squares) if (h := b[self.at[3] + 7 * i:][:7])}
        assert (magic, v, size) == (b"BEOP", 1, len(b)) and zlib.crc32(b[64:]) == crc and binascii.crc_hqx(b[:62], 0xFFFF) == int.from_bytes(b[62:64], "little")

    def bit(self, n):
        v = int.from_bytes(self.b[self.p >> 3:(self.p + n + 7) >> 3], "big") >> (-(self.p + n) % 8) & (1 << n) - 1
        self.p += n
        return v

    def rice(self, k):
        n = 0
        while self.bit(1):
            n += 1
        return n << k | self.bit(k)

    def name(self, i):
        # Whoever is in the middle of a square goes on there afterwards.
        m, back = self.at[1] + i // 16 * 3, self.p
        self.p, out, skip = 8 * self.at[2] + int.from_bytes(self.b[m:m + 3], "little"), "", i % 16
        while True:
            c = self.bit(6)
            if c:
                out += LETTERS[c - 1] if not skip else ""
            elif not skip:
                self.p = back
                return out
            else:
                skip -= 1

    def hz(self, i):
        return int.from_bytes(self.b[self.at[0] + 3 * i:][:3], "little") * 1250

    def square(self, y, x):
        begins, many = self.where.get(y * 128 + x, (0, 0))
        self.p = 8 * (self.at[3] + 7 * self.squares + begins)
        for _ in range(many):
            kind, name, la, lo, n, k = self.bit(4), self.bit(14), self.bit(6), self.bit(6), self.rice(2), self.bit(4)
            f, v = [], -1
            for _ in range(n + 1):
                v += self.rice(k) + 1
                f.append(v)
            yield kind, name, SOUTH + y + (la + .5) / 64, WEST + x + (lo + .5) / 64, f


def near(p, la, lo, most=25, many=10 ** 6):
    """The nearest first. Who's called the same is there only once, and the radio looks for that among the `many` it has room for."""
    out, mi = [], lambda a, b: 3959 * math.acos(min(1, math.sin(math.radians(la)) * math.sin(math.radians(a)) + math.cos(math.radians(la)) * math.cos(math.radians(a)) * math.cos(math.radians(b - lo))))
    for y in range(-1, 2):
        for x in range(-1, 2):
            out += [(mi(s[2], s[3]), s) for s in p.square(math.floor(la) - SOUTH + y, math.floor(lo) - WEST + x)]
    out, seen = sorted((m, s) for m, s in out if m <= most)[:many], set()
    return [(m, s) for m, s in out if not (s[:2] in seen or seen.add(s[:2]))]


def tests(st):
    """Only what's within a degree of Seattle. And what's near three places there, as plain text, one line for each: the place, how far in miles, in which direction, who, what, and the frequencies in hertz."""
    to, places = HERE.parent / "firmware/core/tests", [(47.606, -122.332), (47.423, -120.310), (48.752, -122.479)]
    b = pack([s for s in st if 46.4 < s[2] < 49.2 and -123.6 < s[3] < -119.2], (CACHE / "date").read_text())
    (to / "seattle-safety.pack").write_bytes(b)
    p, lines = Pack(b), []
    for la, lo in places:
        for m, (kind, name, y, x, f) in near(p, la, lo, 40, MOST):
            way = round(math.degrees(math.atan2((x - lo) * math.cos(math.radians(la)), y - la)) / 45) % 8
            lines.append(f"{la},{lo},{m:.1f},{way},{p.name(name)},{KINDS[kind]},{' '.join(str(p.hz(i)) for i in f)}")
    (to / "seattle-safety.csv").write_text("\n".join(lines) + "\n")
    print(len(b), "bytes,", len(lines), "lines")


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--get", action="store_true")
    a.add_argument("--near", nargs="+", type=float)
    a.add_argument("--tests", action="store_true")
    a.add_argument("--file", type=pathlib.Path, default=HERE / "safety.pack")
    o = a.parse_args()
    if o.near:
        p = Pack(o.file.read_bytes())
        for m, (kind, name, _, _, f) in near(p, *o.near):
            print(f"{m:5.1f} mi  {p.name(name):16}  {KINDS[kind]:8} {len(f):3}: {', '.join(f'{p.hz(i) / 1e6:.4f}' for i in f[:4])}{' ...' if len(f) > 4 else ''}")
        return
    if o.get:
        get()
    st = stations(read())
    if o.tests:
        return tests(st)
    b = pack(st, (CACHE / "date").read_text())
    if len(b) > ROOM:
        raise SystemExit("too large")
    # Everything has to come out again as it went in.
    p, seen = Pack(b), collections.Counter()
    for y in range(64):
        for x in range(128):
            for kind, name, la, lo, f in p.square(y, x):
                seen[kind, p.name(name), tuple(p.hz(i) for i in f)] += 1
    assert seen == collections.Counter((s[0], s[1], tuple(s[4])) for s in st), "it doesn't read back"
    o.file.write_bytes(b)
    print(f"{o.file.name}: {len(b):,} bytes, and all of it reads back")


if __name__ == "__main__":
    main()
