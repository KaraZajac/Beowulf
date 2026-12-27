#!/usr/bin/env python3
"""The FM stations of the United States, from the FCC's own license database (LMS, public domain): cache/fcc-fm.csv, a line for each station.

    python3 lists/fcc.py          about 200 MB in five to ten minutes, once for each new list

The FCC offers the whole database as one zip file of 1.7 GB. This reads its table of contents and then only the six tables it needs, so it's kinder to
their server than either the whole file or thousands of questions to their search page (which programs shouldn't ask, says its robots.txt).

Relays (service FX) get the call sign of the station they repeat: W249BC says nothing, WTLA does.
"""
import collections
import csv
import io
import math
import pathlib
import subprocess
import zipfile

URL = "https://enterpriseefiling.fcc.gov/dataentry/api/download/dbfile/Current_LMS_Dump.zip"
CACHE = pathlib.Path(__file__).resolve().parent / "cache"
TABLES = "facility application_facility license_filing_version app_location app_antenna app_antenna_frequency".split()
CHUNK = 8 << 20
csv.field_size_limit(10 ** 9)


class Far(io.RawIOBase):
    """A file on a server, read in parts."""

    def __init__(self, url):
        self.url, self.at, self.start, self.have = url, 0, 0, b""
        head = self.curl("-D", "-", "-o", "/dev/null", "-r", "0-0").decode().lower()
        if "content-range:" not in head:
            raise SystemExit("the server doesn't send parts of the file any more")
        self.size = int(head.split("content-range:")[1].split("/")[1].split()[0])

    def curl(self, *how):
        return subprocess.run(["curl", "-sSf", "-m", "1200", *how, self.url], capture_output=True, check=True).stdout

    def seekable(self):
        return True

    def readable(self):
        return True

    def tell(self):
        return self.at

    def seek(self, to, whence=0):
        self.at = to + (0, self.at, self.size)[whence]
        return self.at

    def read(self, n=-1):
        n = self.size - self.at if n < 0 else min(n, self.size - self.at)
        if n > 0 and not self.start <= self.at <= self.at + n <= self.start + len(self.have):
            self.start = self.at
            self.have = self.curl("-r", f"{self.at}-{min(self.size, self.at + max(n, CHUNK)) - 1}")
        out = self.have[self.at - self.start:][:n]
        self.at += len(out)
        return out


def rows(name):
    """A table, line by line. Its columns are parted by bars, and nothing is quoted."""
    with open(CACHE / f"fcc-{name}.dat", encoding="utf-8", errors="replace", newline="") as f:
        lines = csv.reader(f, delimiter="|", quoting=csv.QUOTE_NONE)
        head = next(lines)
        for x in lines:
            if len(x) >= len(head) - 2:
                yield dict(zip(head, x))


def degrees(x, which):
    d, m, s = (float(x[f"aloc_{which}_{part}"] or 0) for part in ("deg", "mm", "ss"))
    return (d + m / 60 + s / 3600) * (-1 if x[f"aloc_{which}_dir"] in "SW" else 1)


def reach(kw, height):
    """How many miles from the transmitter there's a millivolt per meter (60 dBu, what the FCC protects), from its power and its height over the land
    around it. The numbers fit the distances of the FCC's own classes, from A to C, within 4 percent."""
    return 17.6 * (max(kw, 0.001) / 6) ** 0.2257 * (max(height, 20) / 100) ** 0.31


def main():
    CACHE.mkdir(exist_ok=True)
    missing = [t for t in TABLES if not (CACHE / f"fcc-{t}.dat").exists()]
    if missing:
        dump = zipfile.ZipFile(Far(URL))
        for t in missing:
            data = dump.read(f"{t}.dat")
            (CACHE / f"fcc-{t}.dat").write_bytes(data)
            print(f"{t}: {len(data) / 1e6:.0f} MB")
    call, stations = {}, []
    for x in rows("facility"):
        call[x["facility_id"]] = x["callsign"]
        # Licensed, also while the license is being renewed. FL are small community stations, FX relays.
        if x["service_code"] in ("FM", "FL", "FX") and x["facility_status"] in ("LICEN", "LICRP") and x["frequency"]:
            stations.append(x)
    ids = {x["facility_id"] for x in stations}
    asked = collections.defaultdict(list)
    for x in rows("application_facility"):
        if x["afac_facility_id"] in ids:
            asked[x["afac_facility_id"]].append(x["afac_application_id"])
    every = {a for some in asked.values() for a in some}
    # Granted licenses, and when.
    granted = {x["filing_version_id"]: x["status_date"] for x in rows("license_filing_version")
               if x["filing_version_id"] in every and x["current_status_code"] == "GRA" and x["auth_type_code"] == "L"}
    where = {x["aloc_aapp_application_id"]: (degrees(x, "lat"), degrees(x, "long"), x["aloc_loc_record_id"]) for x in rows("app_location")
             if x["aloc_aapp_application_id"] in every and x["aloc_lat_deg"] and x["aloc_long_deg"]}
    places = {w[2] for w in where.values()}
    antenna = {x["aant_aloc_loc_record_id"]: (x["aant_antenna_record_id"], x["aant_rc_haat"] or x["aant_horiz_rc_haat"] or x["aant_vert_rc_haat"] or x["max_haat"])
               for x in rows("app_antenna") if x["aant_aloc_loc_record_id"] in places}
    ours = {a[0] for a in antenna.values()}
    powers = ("aafq_power_erp_kw", "aafq_horiz_erp_kw", "aafq_vert_erp_kw", "aafq_horiz_max_erp_kw", "aafq_vert_max_erp_kw")
    power = {x["aafq_aant_antenna_record_id"]: max((float(x[k]) for k in powers if x[k]), default=0) for x in rows("app_antenna_frequency") if x["aafq_aant_antenna_record_id"] in ours}
    out, lost = [], collections.Counter()
    for x in stations:
        # The newest license says where the station is and how strong.
        known = sorted((granted.get(a, ""), a) for a in asked[x["facility_id"]] if a in where)
        if not known:
            lost["no position"] += 1
            continue
        lat, lon, place = where[known[-1][1]]
        record, height = antenna.get(place, ("", ""))
        kw = power.get(record, 0)
        if not kw:
            lost["no power"] += 1
            continue
        mhz = round(float(x["frequency"]), 1)
        if not math.isclose((mhz - 87.9) / 0.2 % 1, 0, abs_tol=1e-6) and not math.isclose((mhz - 87.9) / 0.2 % 1, 1, abs_tol=1e-6) or not 87.9 <= mhz <= 107.9:
            lost["between the channels"] += 1
            continue
        name = call.get(x["primary_station"], "") if x["service_code"] == "FX" else x["callsign"]
        out.append((round(lat, 4), round(lon, 4), f"{mhz:.1f}", name or x["callsign"], round(reach(kw, float(height or 30)), 1), x["service_code"], x["community_served_city"].title(), x["community_served_state"]))
    with open(CACHE / "fcc-fm.csv", "w", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow("lat lon mhz call reach service town state".split())
        w.writerows(sorted(out))
    print(f"{len(out)} FM stations,", dict(collections.Counter(o[5] for o in out)), "left out:", dict(lost))


if __name__ == "__main__":
    main()
