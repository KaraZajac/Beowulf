"""How big is everything a Baofeng can use, for the whole US, packed the way a radio would store it? And what's near one ZIP code?

    python3 -I tools/us_size.py FOLDER ZIP

FOLDER needs: hear/repeaters.json from https://hearham.com/api/repeaters/v1, faa/csv.zip (the CSV set of the FAA's 28-day
NASR subscription), nws/ccl.js from https://www.weather.gov/source/nwr/JS/CCL.js, and zip/zcta.zip (the Census Bureau's
2024 gazetteer of ZIP code areas).
"""
import collections, csv, io, json, math, re, struct, sys, zipfile, zlib
root, want = sys.argv[1], sys.argv[2]
US = lambda la, lo: (24 <= la <= 49.6 and -125.5 <= lo <= -66.5) or (51 <= la <= 71.6 and -180 <= lo <= -129) or (18 <= la <= 23 and -161 <= lo <= -154) or (17.5 <= la <= 18.7 and -67.5 <= lo <= -64.4)
z = zipfile.ZipFile(f"{root}/zip/zcta.zip"); rows = z.open(z.namelist()[0]).read().decode("latin1").splitlines()[1:]
ZIP = {r.split("\t")[0]: tuple(float(x) for x in r.split("\t")[5:7]) for r in rows}; ZIP = {k: v for k, v in ZIP.items() if US(*v)}
b37 = lambda s: sum("\0ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789".index(c) * 37 ** i for i, c in enumerate(re.sub("[^A-Z0-9]", "", s.upper())[:6]))
pos = lambda la, lo: struct.pack("<HH", round((la - 17) * 65535 / 55), round((lo + 181) * 65535 / 117))
# --- ham repeaters
raw = json.load(open(f"{root}/hear/repeaters.json")); ham = []; why = collections.Counter()
for r in raw:
    la, lo, f = float(r["latitude"]), float(r["longitude"]), r["frequency"] / 1e6
    city = r["city"] or ""
    if not US(la, lo) or re.search(r"canada|mexico|, (ON|BC|AB|QC|MB|SK|NS|NB)\b", city, re.I): why["outside the US"] += 1; continue
    if not any(a <= f <= b for a, b in ((144, 148), (222, 225), (420, 450))): why["band the radio doesn't transmit on"] += 1; continue
    if not re.search(r"FM|analog", r["mode"] or "", re.I) : why["digital only: " + str(r["mode"])[:12]] += 1; continue
    if not r["operational"]: why["marked off the air"] += 1; continue
    ham.append((la, lo, f, r["offset"] / 1e6, r["encode"], r["callsign"], re.sub(r",? (USA|United States)$", "", city), r["description"] or "", r["group"] or ""))
ham = list({(round(a[0], 3), round(a[1], 3), a[2], a[5]): a for a in ham}.values())
print("repeaters in the file", len(raw), "| usable in the US:", len(ham), "| left out:", dict(why.most_common(7)))
pack = lambda la, lo, f, off, tone, call, city: pos(la, lo) + struct.pack("<HBBI", int(round((f - 144) * 200)) & 0xFFFF, (off > 0) | (off < 0) << 1, hash(tone) & 0xFF, b37(call)) + re.sub(r",.*", "", city)[:12].encode("ascii", "ignore").ljust(12)
# --- aircraft
air = {}; use = collections.Counter(); z = zipfile.ZipFile(f"{root}/faa/csv.zip")
for r in csv.DictReader(io.TextIOWrapper(z.open("FRQ.csv"), "latin1")):
    if r["SERVICED_COUNTRY"] != "US" or not r["LAT_DECIMAL"]: continue
    m = re.match(r"\d+\.?\d*", r["FREQ"]); f = float(m.group()) if m else 0
    if not 118 <= f < 137: continue
    u = r["FREQ_USE"].upper(); kind = next((k for k, p in (("weather", "ATIS|AWOS|ASOS"), ("tower", "LCL"), ("ground", "GND"), ("approach", "APCH|DEP"), ("clearance", "CD"), ("small field", "CTAF|UNICOM")) if re.search(p, u)), None)
    if not kind: continue
    la, lo = float(r["LAT_DECIMAL"]), float(r["LONG_DECIMAL"])
    if not US(la, lo): continue
    air[(r["SERVICED_FACILITY"], f, kind)] = (la, lo, r["SERVICED_FAC_NAME"], r["SECTORIZATION"])
for k in air: use[k[2]] += 1
print("aircraft channels:", len(air), dict(use))
# --- weather stations and the counties each one serves
js = open(f"{root}/nws/ccl.js", errors="replace").read(); col = {k: dict((int(i), v) for i, v in re.findall(k + r'\[(\d+)\] = "([^"]*)"', js)) for k in ("CALLSIGN", "FREQ", "LAT", "LON", "SITENAME", "SAME", "SITESTATE")}
wx = {}; same = collections.defaultdict(set)
for i, c in col["CALLSIGN"].items():
    try: wx[c] = (float(col["LAT"][i]), float(col["LON"][i]), float(col["FREQ"][i]), col["SITENAME"][i])
    except (KeyError, ValueError): continue
    same[col["SAME"].get(i)].add(c)
print("weather stations:", len(wx), "| counties with an alert code:", len(same))
# --- packed
def tiles(recs):
    cells = collections.defaultdict(list)
    for la, lo, b in recs: cells[(int(la), int(lo))].append(b)
    plain = sum(len(b) for v in cells.values() for b in v) + 4 * len(cells); small = 0
    for v in cells.values():
        blob = b"".join(b"".join(x[i:i + 1] for x in v) for i in range(max(map(len, v))))
        small += min(len(blob), sum(len(zlib.compress(blob[i:i + 2048], 9)[2:-4]) for i in range(0, len(blob), 2048))) + 4
    return plain, small
parts = {"ham repeaters": tiles([(h[0], h[1], pack(*h[:7])) for h in ham]),
         "aircraft": tiles([(v[0], v[1], pos(v[0], v[1]) + struct.pack("<HB", int(round((k[1] - 118) * 200)), len(k[2])) + k[0].encode()[:4].ljust(4) + v[2].title()[:12].encode("ascii", "ignore").ljust(12)) for k, v in air.items()]),
         "weather stations": (len(wx) * 18 + 2 * sum(map(len, same.values())) + 3 * len(same),) * 2}
zs = sorted(ZIP.items()); d = b"".join(struct.pack("<HH", *struct.unpack("<HH", pos(*p))) for _, p in zs); cols = b"".join(d[i::4] for i in range(4))
parts["ZIP codes"] = (len(zs) * 4 + 100000 // 8, sum(len(zlib.compress(d[i:i + 2048], 9)) for i in range(0, len(d), 2048)) + 100000 // 8)
for n, (a, b) in parts.items(): print(f"  {n:17} {a/1024:7.0f} KB plain {b/1024:7.0f} KB packed")
print(f"  {'all together':17} {sum(a for a, _ in parts.values())/1024:7.0f} KB plain {sum(b for _, b in parts.values())/1024:7.0f} KB packed; the radio's memory chip is 2048 KB")
# --- near one ZIP code
la0, lo0 = ZIP[want]
def far(la, lo):
    a, b = math.radians(la0), math.radians(la); dl = math.radians(lo - lo0)
    d = 3958.8 * math.acos(min(1, math.sin(a) * math.sin(b) + math.cos(a) * math.cos(b) * math.cos(dl)))
    br = math.degrees(math.atan2(math.sin(dl) * math.cos(b), math.cos(a) * math.sin(b) - math.sin(a) * math.cos(b) * math.cos(dl))) % 360
    return d, ("N", "NE", "E", "SE", "S", "SW", "W", "NW")[round(br / 45) % 8]
print(f"\nnear {want}: repeaters")
near = sorted((*far(h[0], h[1]), *h[2:]) for h in ham)
for h in near[:26]: print(f"  {h[0]:5.1f} mi {h[1]:2} {h[2]:8.4f} {h[3]:+.1f} tone {h[4]:6} {h[5]:8} {h[6][:30]}")
json.dump(near[:200], open(f"{root}/near.json", "w"))
a = sorted((*far(v[0], v[1]), k[0], k[1], k[2], v[2]) for k, v in air.items()); seen = []
print("aircraft:"); [print(f"  {x[0]:5.1f} mi {x[1]:2} {x[3]:8.3f} {x[4]:11} {x[5].title()[:34]}") for x in a if x[4] in ("tower", "weather")][:14]
print("weather:"); [print(f"  {x[0]:5.1f} mi {x[1]:2} {x[2]:.3f} {x[4]}") for x in sorted((*far(v[0], v[1]), v[2], c, v[3]) for c, v in wx.items())[:4]]
print("repeaters within 25 / 50 miles:", sum(h[0] <= 25 for h in near), "/", sum(h[0] <= 50 for h in near))
