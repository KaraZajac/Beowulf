"""Packs the lists for the whole United States into one file for the radio's memory chip: ZIP codes, ham repeaters, airports, weather stations.

    python3 lists/build.py --get     downloads the sources into lists/cache (43 MB), then builds
    python3 lists/build.py           builds from what's there
    python3 lists/build.py --around 98101 40 FILE      a small pack with only what's within 40 miles, for tests

It writes lists/us.pack, and the same data as plain tables into lists/us-plain/, which the tests compare the radio's answers with.

Sources
    ZIP codes, towns   US Census Bureau, 2024 gazetteer, and how many people live in each town. Public domain.
    Airports           FAA, 28-day subscription (NASR). Public domain.
    Weather stations   National Weather Service, NOAA Weather Radio. Public domain.
    Ham repeaters      Three lists; where several have a repeater, the later one wins:
                       HearHam.com, "free to use and free to use in your application";
                       indianahamradio.com/data, "Ours. Use it freely", put together from the clubs' pages;
                       and our own lists/repeaters-us.csv.
    Emergencies        lists/emergency.csv, typed in from CISA's National Interoperability Field Operations Guide. Public domain.

The format is described in docs/LISTS.md and read by firmware/core/src/lists.rs.
"""
import collections
import csv
import datetime
import io
import json
import math
import pathlib
import re
import struct
import sys
import urllib.request
import zipfile
import zlib

HERE = pathlib.Path(__file__).resolve().parent
CACHE, PLAIN = HERE / "cache", HERE / "us-plain"
SOURCES = {
    "hearham-repeaters.json": "https://hearham.com/api/repeaters/v1",
    "indiana-repeaters.json": "https://indianahamradio.com/data/repeaters.json",
    "indiana-counties.json": "https://indianahamradio.com/data/countyCentroids.json",
    "nws-ccl.js": "https://www.weather.gov/source/nwr/JS/CCL.js",
    "census-zcta.zip": "https://www2.census.gov/geo/docs/maps-data/data/gazetteer/2024_Gazetteer/2024_Gaz_zcta_national.zip",
    "census-place.zip": "https://www2.census.gov/geo/docs/maps-data/data/gazetteer/2024_Gazetteer/2024_Gaz_place_national.zip",
    "census-people.csv": "https://www2.census.gov/programs-surveys/popest/datasets/2020-2024/cities/totals/sub-est2024.csv",
    "census-cousubs.zip": "https://www2.census.gov/geo/docs/maps-data/data/gazetteer/2024_Gazetteer/2024_Gaz_cousubs_national.zip",
}
FAA_PAGE = "https://www.faa.gov/air_traffic/flight_info/aeronav/aero_data/NASR_Subscription/"

SOUTH, WEST = 17, 181  # the lists' corner: 17 degrees north, 181 west
BANDS = (144e6, 148e6), (222e6, 225e6), (420e6, 450e6)
UNIT = 256             # positions are in 1/256 degree, about a quarter mile
LETTERS = " ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789'"
CALL = "\0ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"
NAME = 16
MUSIC_REACH = 68       # miles: the largest FM stations
# Tones by number: 1 to 121 are the privacy codes of family radios, then the CTCSS tones and digital codes that have none.
CTCSS = [670, 719, 744, 770, 797, 825, 854, 885, 915, 948, 974, 1000, 1035, 1072, 1109, 1148, 1188, 1230, 1273, 1318, 1365, 1413, 1462, 1514, 1567, 1622, 1679,
         1738, 1799, 1862, 1928, 2035, 2107, 2181, 2257, 2336, 2418, 2503]
DIGITAL = """023 025 026 031 032 043 047 051 054 065 071 072 073 074 114 115 116 125 131 132 134 143 152 155 156 162 165 172 174 205 223 226 243 244 245 251 261 263
    265 271 306 311 315 331 343 346 351 364 365 371 411 412 413 423 431 432 445 464 465 466 503 506 516 532 546 565 606 612 624 627 631 632 654 662 664 703 712 723
    731 732 734 743 754""".split()
MORE_CTCSS = [693, 1598, 1655, 1713, 1773, 1835, 1899, 1966, 1995, 2065, 2291, 2541]
MORE_DIGITAL = "036 053 122 145 212 225 246 252 255 266 274 325 332 356 446 452 454 455 462 523 526 645".split()
TONES = [None, *CTCSS, *DIGITAL, *MORE_CTCSS, *MORE_DIGITAL]

# The first three digits of a ZIP code say the state (US Postal Service, Publication 65). Checked below against the states of airports.
STATES = """005 NY 006-007 PR 008 VI 009 PR 010-027 MA 028-029 RI 030-038 NH 039-049 ME 050-054 VT 055 MA 056-059 VT 060-062 CT 063 CT 064-069 CT 070-089 NJ 100-149 NY
    150-196 PA 197-199 DE 200 DC 201 VA 202-205 DC 206-219 MD 220-246 VA 247-268 WV 270-289 NC 290-299 SC 300-319 GA 320-349 FL 350-369 AL 370-385 TN 386-397 MS
    398-399 GA 400-427 KY 430-459 OH 460-479 IN 480-499 MI 500-528 IA 530-549 WI 550-567 MN 570-577 SD 580-588 ND 590-599 MT 600-629 IL 630-658 MO 660-679 KS
    680-693 NE 700-714 LA 716-729 AR 730-732 OK 733 TX 734-749 OK 750-799 TX 800-816 CO 820-831 WY 832-838 ID 840-847 UT 850-865 AZ 870-884 NM 885 TX 889-898 NV
    900-961 CA 967-968 HI 970-979 OR 980-994 WA 995-999 AK"""
STATE_NAMES = """Alabama Alaska Arizona Arkansas California Colorado Connecticut Delaware Florida Georgia Hawaii Idaho Illinois Indiana Iowa Kansas Kentucky Louisiana
    Maine Maryland Massachusetts Michigan Minnesota Mississippi Missouri Montana Nebraska Nevada Ohio Oklahoma Oregon Pennsylvania Tennessee Texas Utah Vermont
    Virginia Washington Wisconsin Wyoming USA US""".split() + ["New Hampshire", "New Jersey", "New Mexico", "New York", "North Carolina", "North Dakota",
                                                                "Rhode Island", "South Carolina", "South Dakota", "West Virginia"]
SHORTER = {"North": "N", "South": "S", "East": "E", "West": "W", "Mount": "Mt", "Saint": "St", "Springs": "Spgs", "Heights": "Hts", "Beach": "Bch", "Township": "Twp",
           "Mountain": "Mtn", "Mountains": "Mtns", "Island": "Isl", "County": "Co", "Junction": "Jct", "Village": "Vlg", "Harbor": "Hbr", "University": "Univ",
           "Center": "Ctr", "Northern": "N", "Southern": "S", "Central": "Ctl", "Hospital": "Hosp", "National": "Natl"}
# What people call the large airports.
KNOWN = dict(x.split("=") for x in """ATL=Atlanta BOS=Boston_Logan BWI=BWI_Marshall DCA=Reagan_National IAD=Dulles JFK=Kennedy LGA=LaGuardia EWR=Newark ORD=O'Hare
    MDW=Midway LAX=Los_Angeles SFO=San_Francisco DFW=DFW IAH=Houston_Bush HOU=Houston_Hobby MSP=Minneapolis DTW=Detroit_Metro DEN=Denver SEA=Seattle_Tacoma
    PDX=Portland PHX=Phoenix LAS=Las_Vegas SLC=Salt_Lake_City SAN=San_Diego MIA=Miami FLL=Fort_Lauderdale MCO=Orlando TPA=Tampa CLT=Charlotte PHL=Philadelphia
    STL=St_Louis MCI=Kansas_City MKE=Milwaukee MEM=Memphis BNA=Nashville MSY=New_Orleans AUS=Austin SAT=San_Antonio CVG=Cincinnati CMH=Columbus CLE=Cleveland
    PIT=Pittsburgh IND=Indianapolis RDU=Raleigh_Durham BDL=Bradley PVD=Providence SDF=Louisville OAK=Oakland SJC=San_Jose SMF=Sacramento SNA=John_Wayne
    ONT=Ontario BUR=Burbank LGB=Long_Beach ANC=Anchorage HNL=Honolulu SJU=San_Juan DAL=Dallas_Love ABQ=Albuquerque BUF=Buffalo RSW=Fort_Myers RIC=Richmond
    ORF=Norfolk HEF=Manassas DJT=Palm_Beach PBI=Palm_Beach ISP=Long_Island MHT=Manchester SWF=Stewart LIT=Little_Rock VPS=Eglin""".split())
DROP = set("INTL RGNL MUNI MUNICIPAL AIRPORT FLD FIELD MEML AIRPARK AIRFIELD NTL EXEC AAF AHP METRO JETPORT GREATER INTCNTL PUB AIRSTRIP TRML".split())
ABBREVIATIONS = set("NAS AFB MCAS MCAF USFS LRRS NAWS NOLF NAF NS II III".split())
AIR = ["Tower", "Traffic", "Approach", "Weather", "Ground"]  # the kinds of an airport's channels, in the order they're kept


def get():
    CACHE.mkdir(exist_ok=True)
    def load(url):
        with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 (list builder)"}), timeout=120) as f:
            return f.read()
    for name, url in SOURCES.items():
        print("getting", url)
        (CACHE / name).write_bytes(load(url))
    # The FAA's page links to one page for each 28 days, and that one to the file with the tables.
    now = re.findall(r'href="([^"]*NASR_Subscription/\d{4}-\d\d-\d\d[^"]*)"', load(FAA_PAGE).decode())[0]
    page = load(urllib.request.urljoin(FAA_PAGE, now)).decode()
    url = next(u for u in re.findall(r'href="([^"]+\.zip)"', page) if "CSV" in u.upper())
    print("getting", url)
    (CACHE / "faa-csv.zip").write_bytes(load(url))


def table(name):
    z = zipfile.ZipFile(CACHE / "faa-csv.zip")
    return csv.DictReader(io.TextIOWrapper(z.open(name), "latin1"))


def in_us(lat, lon):
    """Within the 50 states, Puerto Rico and the Virgin Islands, roughly. Canada and Mexico are sorted out by name and by ZIP code."""
    return ((24 <= lat <= 49.6 and -125.5 <= lon <= -66.5) or (51 <= lat <= 71.6 and -180 <= lon <= -129) or (18 <= lat <= 23 and -161 <= lon <= -154)
            or (17.5 <= lat <= 18.7 and -67.5 <= lon <= -64.4))


def place(lat, lon):
    """1/256 degrees from the corner."""
    return round((lat - SOUTH) * UNIT), round((lon + WEST) * UNIT)


def title(s):
    s = " ".join(w if any(c.islower() for c in w) and not w.islower() or w in ABBREVIATIONS else w.capitalize() for w in s.replace("-", " ").split())
    return re.sub(r"\bMc ?([a-z])", lambda m: "Mc" + m[1].upper(), s)


def fit(s):
    """At most 16 letters: shorter words first, then fewer, then cut."""
    s = " ".join("".join(c if c in LETTERS else " " for c in s.replace("’", "'").replace("é", "e").replace("ü", "u").replace("Á", "A").replace(".", "")).split())
    if len(s) <= NAME:
        return s
    words = s.split()
    for i in sorted(range(len(words)), key=lambda i: -len(words[i])):
        words[i] = SHORTER.get(words[i], words[i])
        if len(" ".join(words)) <= NAME:
            return " ".join(words)
    while len(words) > 1 and len(" ".join(words)) > NAME:
        words.pop()
    return " ".join(words)[:NAME].strip()


def town(s):
    """A place name out of what people typed into the field."""
    s = re.split(r"[,(\[/=#>\\]| - ", (s or "").strip(" *.!_-").replace("_", " "))[0].strip(" *.-")
    if not re.search(r"[a-z]", s):
        s = title(s)
    states = "|".join(sorted(STATE_NAMES, key=len, reverse=True))
    s = re.sub(rf"(?<=\w)\s+({states})$", "", s, flags=re.I) if not re.match(r"(New York|Kansas|Oklahoma) ", s) else s
    s = re.sub(r"(?<=\w{3})\s+[A-Z]{2}$", "", s)
    if not re.search(r"[A-Za-z]{3}", s) or re.search(r"\d{3}|uplink|hot ?spot|echo|irlp|varies|tone|server|states", s, re.I):
        return ""
    return fit(title(s) if s.islower() else s)


def plain(name):
    name = re.sub(r"[^A-Z ]", "", name.upper().replace("-", " ").replace("SAINT ", "ST ").replace("MOUNT ", "MT ").replace("FORT ", "FT "))
    return " ".join(name.split())


def towns():
    """Every town and township of the US with its position: (NAME, STATE) to (lat, lon), all capitals. None if the state has two of them, far apart."""
    # Of the same name a real town wins over a place that only the Census calls one (CDP), and that over a township.
    ranks = [{}, {}, {}]
    for kind in ("cousubs", "place"):
        z = zipfile.ZipFile(CACHE / f"census-{kind}.zip")
        for r in csv.DictReader(io.StringIO(z.read(z.namelist()[0]).decode("utf-8-sig")), delimiter="\t"):
            r = {k.strip(): v.strip() for k, v in r.items()}
            name = re.sub(r"\s+(city and borough|consolidated government|metro(politan)? government|unified government|charter township|city|town|village|borough|CDP|township|municipality|"
                          r"plantation|UT|gore|district|precinct|\(balance\)|corporation)( \(balance\))?$", "", r["NAME"])
            at, found = (float(r["INTPTLAT"]), float(r["INTPTLONG"])), ranks[0 if kind == "cousubs" else 1 if r["NAME"].endswith("CDP") else 2]
            for k in {(plain(n), r["USPS"]) for n in (name, name.split("-")[0], name.split("/")[0])}:
                found[k] = at if k not in found or found[k] and miles(found[k], at) < 20 else None
    return ranks[0] | ranks[1] | ranks[2]


def tone_number(s):
    """HearHam's field holds 100.0, 100, DCS023, D023, 88.5/71.9, NAC293/100.0, CC1, 0 and nothing."""
    for part in re.split(r"[/ ,;]+", s.strip().upper().replace("DCS ", "DCS")):
        if m := re.fullmatch(r"(?:DCS|DPL|D)?(\d{3})N?", part):
            if m[1] in TONES:
                return TONES.index(m[1])
        if re.fullmatch(r"\d+(\.\d+)?", part) and 60 < float(part) < 260:
            near = min((t for t in TONES if isinstance(t, int)), key=lambda t: abs(t - float(part) * 10))
            if abs(near - float(part) * 10) <= 6:
                return TONES.index(near)
    return 0


def text(s):
    v = 0
    for c in s.ljust(NAME)[:NAME]:
        v = v << 6 | LETTERS.index(c)
    return v.to_bytes(NAME * 6 // 8, "big")


def call_number(s, letters):
    v = 0
    for c in re.sub("[^A-Z0-9]", "", s.upper())[:letters].ljust(letters, "\0"):
        v = v * 37 + CALL.index(c)
    return v


def checksum(b):
    """CRC-16/CCITT, as the radio checks its other records too."""
    crc = 0xFFFF
    for x in b:
        crc ^= x << 8
        for _ in range(8):
            crc = (crc << 1 ^ 0x1021 if crc & 0x8000 else crc << 1) & 0xFFFF
    return crc


def miles(a, b):
    la, lb, d = math.radians(a[0]), math.radians(b[0]), math.radians(b[1] - a[1])
    return 3958.8 * math.acos(min(1, math.sin(la) * math.sin(lb) + math.cos(la) * math.cos(lb) * math.cos(d)))


def squares(records, first_ones=None):
    """Records sorted into squares of one degree: a table of the squares that have any, then the records.
    `records`: (row position, column position, bytes); each record's first two bytes are its place inside the square. `first_ones` says which ones of a square come first."""
    by = collections.defaultdict(list)
    for y, x, b in records:
        by[(y // UNIT) << 7 | x // UNIT].append(bytes([y % UNIT, x % UNIT]) + b)
    head, body = b"", b""
    first = 2 + 5 * (len(by) + 1)
    for square in sorted(by):
        head += struct.pack("<H", square) + (first + len(body)).to_bytes(3, "little")
        body += b"".join(sorted(sorted(by[square]), key=first_ones or (lambda b: 0)))
    head += b"\xff\xff" + (first + len(body)).to_bytes(3, "little")
    return struct.pack("<H", len(by)) + head + body


def zips():
    z = zipfile.ZipFile(CACHE / "census-zcta.zip")
    rows = z.open(z.namelist()[0]).read().decode("latin1").splitlines()[1:]
    every = {r.split("\t")[0]: tuple(float(x) for x in r.split("\t")[5:7]) for r in rows}
    return {k: v for k, v in every.items() if in_us(*v)}


def zip_table(every):
    state = {}
    for part in re.findall(r"(\d{3})(?:-(\d{3}))? ([A-Z]{2})", STATES):
        for p in range(int(part[0]), int(part[1] or part[0]) + 1):
            state[p] = part[2]
    table, bits, where, rough = b"", bytearray(100_000 // 8 + 1), b"", collections.Counter()
    for p in range(1000):
        mine = sorted((k, place(*every[k])) for k in every if int(k[:3]) == p)
        n = len(where) // 2
        if not mine:
            table += struct.pack("<HHHB2sB", 0, 0, n, 0, b"  ", 0xFF)
            continue
        ys, xs = [v[0] for _, v in mine], [v[1] for _, v in mine]
        y0, x0 = (min(ys) + max(ys)) // 2, (min(xs) + max(xs)) // 2
        k = next(k for k in range(8) if max(abs(v - c) for vs, c in ((ys, y0), (xs, x0)) for v in vs) >> k < 127)
        rough[k] += len(mine)
        table += struct.pack("<HHHB2sB", y0, x0, n, k, state[p].encode(), 0xFF)
        for code, (y, x) in mine:
            bits[int(code) // 8] |= 1 << int(code) % 8
            where += struct.pack("<bb", round((y - y0) / 2 ** k), round((x - x0) / 2 ** k))
    print(f"{len(every)} ZIP codes; places to the nearest", ", ".join(f"{2 ** k * 69 / UNIT:.1f} mi for {n}" for k, n in sorted(rough.items())))
    return table + bytes(bits) + where, state


# Where the Census counts no towns: in Hawaii there are only counties, and Puerto Rico and the Virgin Islands aren't in that file. So many people live there, about.
ISLANDS = """1571550 345000 Honolulu, 1514650 44000 Hilo, 1523000 20000 Kailua Kona, 1523150 40000 Kailua, 1522700 28000 Kahului, 1542950 12000 Lahaina, 1545200 8000 Lihue, 1531100 3000 Kaunakakai,
    7276770 340000 San Juan, 7263820 130000 Ponce, 7210334 76000 Caguas, 7252431 70000 Mayaguez, 7203368 40000 Arecibo, 7200745 14000 Aguadilla, 7235532 17000 Humacao, 7227964 28000 Fajardo, 7232221 20000 Guayama"""
ISLANDS_TOWNS = [(8_000, 18.342, -64.931, "Charlotte Amalie"), (3_000, 17.747, -64.703, "Christiansted")]
# Islands far out belong to it, so its middle lies in the sea.
ASHORE = {"0667000": (37.77, -122.43)}
TOWNS = 1_900


def named_from(people):
    """From how far away a town is named, compared with others. Beyond two million that doesn't grow any more: at the far end of Long Island nobody says "near New York"."""
    return min(people, 2_000_000) ** 0.25


def near_where(zip_places):
    """The towns that say where somebody is, so that everybody has one that they know: how many people live there, where, and the name. Each ZIP code names one. A large town is named from farther away than a small one: whose people, to the
    power of 1/4, are twice as much is as near at twice the distance (`named_from`). Then those go that are missed least."""
    z = zipfile.ZipFile(CACHE / "census-place.zip")
    rows = [[x.strip() for x in r.split("\t")] for r in z.open(z.namelist()[0]).read().decode("latin1").splitlines()]
    number, lat, lon = (rows[0].index(x) for x in ("GEOID", "INTPTLAT", "INTPTLONG"))
    at = {r[number]: (float(r[lat]), float(r[lon])) for r in rows[1:]} | ASHORE
    every = list(ISLANDS_TOWNS)
    for r in csv.DictReader(open(CACHE / "census-people.csv", encoding="latin1")):
        people, where = int(r["POPESTIMATE2024"]), at.get(r["STATE"] + r["PLACE"])
        if r["SUMLEV"] == "162" and where and people >= 300:
            # "Louisville/Jefferson County metro government (balance)" is Louisville, and "San Buenaventura (Ventura) city" is Ventura.
            n = re.sub(r"^.*\((\w+)\)", r"\1", re.sub(r" \(balance\)$", "", r["NAME"]))
            n = re.sub(r" (city|town|village|borough|municipality|city and borough|urban county|(metro|metropolitan|unified|consolidated) government)$", "", n)
            every.append((people, *where, fit(re.sub(r"[-/](Davidson|Fayette|Jefferson County|Clarke County|Richmond County|Bibb County|Silver Bow|Muscogee|Cusseta.*)$", "", n))))
    for number, people, n in re.findall(r"(\d{7}) (\d+) ([^,]+)", ISLANDS):
        every.append((int(people), *at[number], n.strip()))
    near = collections.defaultdict(list)
    for i, (people, a, o, _) in enumerate(every):
        near[int(a), int(-o)].append((i, a, o, named_from(people) ** -2))
    # The best dozen for each ZIP code: how far, in miles, and which.
    choice = []
    for la, lo in zip_places.values():
        narrow, mine = math.cos(math.radians(la)), []
        for i in (-1, 0, 1):
            for j in (-1, 0, 1):
                for n, a, o, less in near[int(la) + i, int(-lo) + j]:
                    far = (a - la) ** 2 + ((o - lo) * narrow) ** 2
                    mine.append((far * less, 69.09 * math.sqrt(far), n))
        choice.append([(d, n) for _, d, n in sorted(mine)[:12]])
    left = {n for c in choice for _, n in c[:1]}
    while len(left) > TOWNS:
        # How much farther the next one is for all who name it. Squared: a long way out in the country is worse than many short ones among suburbs.
        missed = collections.Counter()
        for c in choice:
            first, second = ([x for x in c if x[1] in left] + [(150, None)] * 2)[:2]
            missed[first[1]] += max(1, second[0] ** 2 - first[0] ** 2)
        # A name that everybody knows stays, however close the next one is.
        for n, _ in sorted(((n, missed[n]) for n in left if every[n][0] < 100_000), key=lambda x: x[1])[:max(1, min(len(left) - TOWNS, len(left) // 12))]:
            left.discard(n)
    off = sorted(next((d for d, n in c if n in left), 150) for c in choice)
    print(f"{len(left)} towns; half of all ZIP codes have one within {off[len(off) // 2]:.0f} miles, nine of ten within {off[len(off) * 9 // 10]:.0f}, {100 * sum(d > 40 for d in off) / len(off):.1f}% none within 40")
    return [every[n] for n in sorted(left, key=lambda n: every[n][1:3])]


def town_near(t):
    """A town: where it is, from how far away it's named, and what it's called."""
    people, la, lo, name = t
    return struct.pack("<HHB", *place(la, lo), round(4 * named_from(people))) + text(name)


def hearham(zip_places):
    out, why = [], collections.Counter()
    grid = collections.defaultdict(list)
    for la, lo in zip_places.values():
        grid[int(la), int(lo)].append((la, lo))
    for r in json.loads((CACHE / "hearham-repeaters.json").read_text()):
        la, lo, hz, shift, where = float(r["latitude"]), float(r["longitude"]), r["frequency"], r["offset"], r["city"] or ""
        if not in_us(la, lo) or re.search(r"canada|mexico|\b(ontario|quebec|qc|sonora|baja|chihuahua)\b|, (ON|BC|AB|QC|MB|SK|NS|NB)\b", where, re.I):
            why["outside the US"] += 1
        elif not any(a < hz < b for a, b in BANDS):
            why["on a band without talking"] += 1
        elif not re.search("FM|analog|P25", r["mode"] or "", re.I):
            why["digital only"] += 1
        elif not r["operational"]:
            why["off the air"] += 1
        elif not shift:
            why["no shift, so an internet node"] += 1
        elif hz % 2500:
            why["odd frequency"] += 1
        elif not any(miles((la, lo), z) < 60 for i in (-1, 0, 1) for j in (-1, 0, 1) for z in grid[int(la) + i, int(lo) + j]):
            why["no ZIP code within 60 miles"] += 1
        else:
            call = re.sub(r"[^A-Z0-9].*", "", (r["callsign"] or "").upper().strip())[:6]
            # One that only speaks P25 is heard since 0.6.0, but nobody can talk there: the radio sends FM. With a shift that isn't the usual one it's only to listen.
            deaf = not re.search("FM|analog", r["mode"], re.I)
            out.append((la, lo, hz, 1 if deaf else shift, 0 if deaf else tone_number(r["encode"] or ""), call, town(where)))
    print(f"{len(out)} repeaters from HearHam; left out:", dict(why.most_common()))
    # One entry each: the same call on the same frequency at the same place, whatever it's written twice for. Where one of them says that it speaks FM, too, that one counts.
    return list({(round(a[0], 1), round(a[1], 1), a[2], a[5]): a for a in sorted(out, key=lambda a: a[3] != 1)}.values())


def indiana(known):
    """`known`: every town's position. Where the list only knows the county, it's the county's middle."""
    out, why, middles = [], collections.Counter(), json.loads((CACHE / "indiana-counties.json").read_text())
    for r in json.loads((CACHE / "indiana-repeaters.json").read_text())["repeaters"]:
        hz, name, county = round(r["mhz"] * 1e6), r["city"], r["county"] + " County"
        # "north Fort Wayne" and "NE of Greenfield", but South Bend is a town.
        names = [name, re.sub(r"^((north|south|east|west)+|[ns][ew]?|[ew])( of)? ", "", name, flags=re.I), re.sub(r"^La(?=[A-Z])", "La ", name)]
        name = next((n for n in names if known.get((plain(n), "IN"))), county)
        at = known.get((plain(name), "IN")) or middles.get(r["countySlug"])
        usual = 0.6 if hz < 200e6 else 1.6 if hz < 300e6 else 5.0
        shift = {"+": usual, "-": -usual}.get(r["offset"]) or float(r["offset"] or 0)
        call = (r.get("call") or re.findall(r"\b[A-Z]{1,2}\d[A-Z]{1,3}\b", r["owner"]) or [""])[0]
        if "FM" not in r["mode"] or not any(a < hz < b for a, b in BANDS):
            why["digital only, or another band"] += 1
        elif r.get("status"):
            why["off the air"] += 1
        elif not r["tone"] or r.get("toneSource"):
            why["tone not said by the club"] += 1
        elif r.get("outOfState") or not at or not shift or hz % 2500:
            why["in another state, or not clear how"] += 1
        else:
            out.append((*at, hz, round(shift * 1e6), tone_number(r["tone"]), call, town(name)))
    print(f"{len(out)} from Indiana's list; left out:", dict(why.most_common()))
    return out


def own():
    """Our own list: the ones on the air, and the ones off the air."""
    on, off = [], []
    for r in csv.DictReader(open(HERE / "repeaters-us.csv")):
        if r["mode"] == "FM":
            (on if r["status"].startswith("on") else off).append((float(r["lat"]), float(r["lon"]), round(float(r["output"]) * 1e6), round(float(r["shift"]) * 1e6), tone_number(r["tone"]), r["call"], fit(r["place"])))
    return on, off


def merged(worse, better):
    """`better`, and what of `worse` it doesn't have. One and the same: on the same frequency within 20 miles, or 40 if the call sign is the same, because one
    list names the town and another the mountain."""
    at = collections.defaultdict(list)
    for b in better:
        at[b[2]].append(b)
    return [a for a in worse if not any(miles(a, b) < (40 if a[5] and a[5] == b[5] else 20) for b in at[a[2]])] + better


def repeaters(zip_places):
    out, (ours, gone) = hearham(zip_places), own()
    print(f"{len(out)} from HearHam after removing doubles")
    for name, better in (("Indiana's", indiana(towns())), ("our own", ours)):
        before = len(out)
        out = merged(out, better)
        print(f"{len(better)} of {name}, {before + len(better) - len(out)} of them instead of others")
    # What its owners say is off the air goes too, if it's under their call sign.
    before = len(out)
    out = [a for a in out if not any(a[2] == o[2] and a[5] == o[5] and miles(a, o) < 40 for o in gone)]
    print(f"{before - len(out)} are off the air, say their owners")
    return out


def repeater(a):
    """Where it's heard, in steps of 2.5 kHz counted through the three ham bands, and the kind of shift."""
    la, lo, hz, shift, tone, call, name = a
    base, usual = next((b, u) for lo_, hi, b, u in ((144e6, 148e6, 0, 600_000), (222e6, 225e6, 1600, 1_600_000), (420e6, 450e6, 2800, 5_000_000)) if lo_ <= hz <= hi)
    step = base + int(hz - {0: 144_000_000, 1600: 222_000_000, 2800: 420_000_000}[base]) // 2500
    kind = 1 if shift == -usual else 2 if shift == usual else 3
    assert step < 1 << 14
    y, x = place(la, lo)
    return y, x, struct.pack("<HBI", step | kind << 14, tone, call_number(call, 6)) + text(name)


def airports():
    public = {r["ARPT_ID"] for r in table("APT_BASE.csv") if r["FACILITY_USE_CODE"] == "PU" and r["SITE_TYPE_CODE"] != "H"}
    every = {}
    for r in table("FRQ.csv"):
        if r["SERVICED_COUNTRY"] != "US" or not r["LAT_DECIMAL"] or not re.match(r"\d", r["FREQ"]):
            continue
        la, lo, khz = float(r["LAT_DECIMAL"]), float(r["LONG_DECIMAL"]), round(float(re.match(r"\d+\.?\d*", r["FREQ"])[0]) * 1000)
        if not 118_000 <= khz < 137_000 or not in_us(la, lo):
            continue
        use, kind = r["FREQ_USE"].upper(), None
        for k, pattern in enumerate((r"^LCL", r"^(CTAF|UNICOM)", r"^(APCH|DEP)/", r"ATIS|ASOS|AWOS", r"^GND")):
            if re.search(pattern, use):
                kind = k
                break
        if kind is None:
            continue
        # 121.07 in the table is 121.075.
        a = every.setdefault(r["SERVICED_FACILITY"], {"la": la, "lo": lo, "name": "", "city": "", "use": {}})
        a["name"], a["city"] = a["name"] or r["SERVICED_FAC_NAME"], a["city"] or r["SERVICED_CITY"]
        hz = math.ceil(khz / 25) * 25_000
        a["use"][hz] = min(kind, a["use"].get(hz, 9))
        a["ctaf"] = a.get("ctaf") or use.startswith("CTAF")
    out = []
    for ident, a in every.items():
        tower = 0 in a["use"].values()
        if not (ident in public or tower):
            continue
        channels = sorted((k, hz) for hz, k in a["use"].items() if not (k == 1 and tower))[:12]
        if channels:
            out.append((a["la"], a["lo"], ident, airport_name(ident, a["name"], a["city"], tower), channels))
    print(f"{len(out)} airports with {sum(len(a[4]) for a in out)} channels")
    return out


def airport_name(ident, name, city, tower):
    if ident in KNOWN:
        return KNOWN[ident].replace("_", " ")
    first = re.split(r"[/,(]| - | AT ", name)[0]
    words = [w for w in re.split(r"[ \-]", first) if w and w not in DROP]
    s = title(" ".join(words)).replace(" County", " Co")
    if (len(s) > NAME and tower or not s) and city:
        s = title(city)
    return fit(s or ident)


def airport(a):
    la, lo, ident, name, channels = a
    y, x = place(la, lo)
    return y, x, call_number(ident, 4).to_bytes(3, "little") + bytes([len(channels)]) + text(name) + b"".join(struct.pack("<H", (hz - 118_000_000) // 25_000 | k << 10) for k, hz in channels)


def weather():
    js = (CACHE / "nws-ccl.js").read_text(errors="replace")
    col = {k: dict(re.findall(k + r'\[(\d+)\] = "([^"]*)"', js)) for k in ("CALLSIGN", "FREQ", "LAT", "LON", "SITENAME", "SITESTATE")}
    order = [162_550, 162_400, 162_475, 162_425, 162_450, 162_500, 162_525]
    out = {}
    for i, call in col["CALLSIGN"].items():
        try:
            la, lo, khz = float(col["LAT"][i]), float(col["LON"][i]), round(float(col["FREQ"][i]) * 1000)
        except (KeyError, ValueError):
            continue
        if in_us(la, lo) and khz in order:
            out[call] = (la, lo, order.index(khz) + 1, call, town(col["SITENAME"][i]) or fit(call))
    print(f"{len(out)} weather stations")
    return list(out.values())


def music():
    """FM stations, relays with the call sign of the station they repeat. A handheld hears a little farther than the FCC protects a station."""
    out = []
    for r in csv.DictReader(open(CACHE / "fcc-fm.csv")):
        la, lo = float(r["lat"]), float(r["lon"])
        if in_us(la, lo):
            out.append((la, lo, round((float(r["mhz"]) - 87.9) / 0.2), min(float(r["reach"]) * 1.15, MUSIC_REACH), r["call"].split("-")[0][:4]))
    print(f"{len(out)} FM stations")
    return out


def station(a):
    la, lo, channel, reach, call = a
    # How far it reaches, in 1/128 degree of latitude: about half a mile.
    return *place(la, lo), bytes([channel, max(1, round(reach / 69.09 * 128))]) + text(call)[:3]


def emergency():
    """The channels that all rescuers share, in the form the radio keeps its owner's channels in: 32 bytes each, a name of 12 letters."""
    out = []
    for r in csv.DictReader(open(HERE / "emergency.csv")):
        hz, tone = round(float(r["mhz"]) * 1e6), round(float(r["tone"] or 0) * 10)
        assert len(r["name"]) <= 12 and r["name"].isascii() and hz % 2_500 == 0 and (118e6 < hz < 470e6 or 851e6 <= hz < 869e6), r
        bcd = bytes.fromhex(f"{hz // 10:08}")[::-1]
        # Everybody is heard, with a tone or without. Whoever talks there sends it. At 800 MHz the radio only listens.
        out.append(bcd + (bcd if hz < 470e6 else b"\xff" * 4) + struct.pack("<HH", 0, tone) + bytes([0, 0, 0, 4 | 0x40 * (r["wide"] != "wide")]) + b"\xff" * 4 + r["name"].encode().ljust(12, b"\xff"))
    return out


def pack(name, zip_places, names, ham, air, wx, fm):
    zip_part, state = zip_table(zip_places)
    parts = [zip_part, squares(map(repeater, ham)), squares(map(airport, air)),
             squares((*place(la, lo), bytes([n]) + struct.pack("<I", call_number(call, 6)) + text(name)) for la, lo, n, call, name in wx),
             # The ones that reach farthest first: whoever only wants those needn't read the others.
             squares(map(station, fm), lambda b: -b[3]),
             struct.pack("<H", len(names)) + b"".join(map(town_near, names))]
    today = int(datetime.date.fromtimestamp((CACHE / "hearham-repeaters.json").stat().st_mtime).strftime("%Y%m%d"))
    # Right after the header, so nobody has to look for them.
    calls = emergency()
    body, starts, at = b"".join(calls), [], 64
    for p in parts:
        starts.append(at + len(body))
        body += p
    head = b"BEOL" + bytes([3, len(parts), len(calls), 0xFF]) + name.encode().ljust(16)[:16] + struct.pack("<III6I", today, 64 + len(body), zlib.crc32(body), *starts)
    head = head.ljust(62, b"\xff")
    head += struct.pack("<H", checksum(head))
    print("the pack:", ", ".join(f"{n} {len(p) / 1024:.0f} KB" for n, p in zip(("ZIP codes", "repeaters", "airports", "weather", "FM", "towns"), parts)), f"= {(64 + len(body)) / 1024:.0f} KB of 640")
    return head + body, state


def main():
    if "--get" in sys.argv:
        get()
    PLAIN.mkdir(exist_ok=True)
    zip_places = zips()
    names, ham, air, wx, fm = near_where(zip_places), repeaters(zip_places), airports(), weather(), music()
    if "--around" in sys.argv:
        code, reach, file = sys.argv[sys.argv.index("--around") + 1:][:3]
        near = lambda a: miles(zip_places[code], a[:2]) < float(reach)
        some = {k: v for k, v in zip_places.items() if near(v)}
        return pathlib.Path(file).write_bytes(pack(f"near {code}", some, names, *(list(filter(near, x)) for x in (ham, air, wx, fm)))[0])
    data, state = pack("United States", zip_places, names, ham, air, wx, fm)
    (HERE / "us.pack").write_bytes(data)
    # The same data, plain.
    def save(name, columns, rows):
        with open(PLAIN / name, "w", newline="") as f:
            w = csv.writer(f, lineterminator="\n")
            w.writerow(columns.split())
            w.writerows(rows)
    save("zips.csv", "zip lat lon state", ((k, *v, state[int(k[:3])]) for k, v in sorted(zip_places.items())))
    save("towns.csv", "people lat lon town", names)
    save("repeaters.csv", "lat lon hz shift tone call town", sorted(ham))
    save("airports.csv", "lat lon ident name channels", ((la, lo, i, n, " ".join(f"{hz}:{k}" for k, hz in c)) for la, lo, i, n, c in sorted(air)))
    save("weather.csv", "lat lon channel call name", sorted(wx))
    save("fm.csv", "lat lon channel reach call", sorted(fm))
    # Do the states fit? Every ZIP code's nearest airport should mostly be in the same state.
    where = [(float(r["LAT_DECIMAL"]), float(r["LONG_DECIMAL"]), r["STATE_CODE"]) for r in table("APT_BASE.csv") if r["COUNTRY_CODE"] == "US" and r["LAT_DECIMAL"]]
    near = collections.defaultdict(list)
    for w in where:
        near[int(w[0]), int(w[1])].append(w)
    odd = []
    for p in range(1000):
        mine = [v for k, v in zip_places.items() if int(k[:3]) == p][:40]
        votes = collections.Counter(min((w for i in (-1, 0, 1) for j in (-1, 0, 1) for w in near[int(a) + i, int(b) + j]), key=lambda w: miles((a, b), w), default=(0, 0, "?"))[2] for a, b in mine)
        if votes and votes.most_common(1)[0][0] != state[p]:
            odd.append(f"{p:03} is {state[p]}, airports say {dict(votes.most_common(2))}")
    print("states:", odd or "all fit")


if __name__ == "__main__":
    main()
