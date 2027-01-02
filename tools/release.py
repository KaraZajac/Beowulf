#!/usr/bin/env python3
"""Makes what a release on GitHub gives away: one zip file with everything that goes on a radio, and the program that puts it there.

    firmware/build.sh && python3 tools/release.py [FOLDER]            default: this folder's build/

The same commit always gives the same zip file, byte for byte. It refuses to pack something that isn't committed: whoever gets the program may have its source, and has to be told which.
"""
import csv
import hashlib
import pathlib
import re
import subprocess
import sys
import time
import zipfile

PROJECT = pathlib.Path(__file__).resolve().parents[1]
SOURCES = ["firmware", "lists/us.pack", "lists/safety.pack", "loader/beowulf.py", "LICENSE", "tools/release.py"]
FILES = {"beowulf.py": "loader/beowulf.py", "beowulf.bin": "firmware/build/beowulf.bin", "words.pack": "firmware/build/words.pack", "languages.pack": "firmware/build/languages.pack", "exams.pack": "firmware/build/exams.pack", "apps.pack": "firmware/build/apps.pack", "us.pack": "lists/us.pack", "safety.pack": "lists/safety.pack", "LICENSE": "LICENSE"}
README = """Beowulf {version}, free firmware for the Baofeng UV-5RM
{line}

https://beowulf.karazajac.io


DOES IT FIT YOUR RADIO?

Turn the radio off, hold 8, turn it on, and read the first line.

  5RHNRF     fits. It runs on three radios that say exactly this.
  5RHNRFB    is made for it, too, also with a space or with something behind it, but it hasn't been on a real one yet.
             Nobody has a copy of the factory firmware for that board, so there's no way back to it.
  Others     no. Beowulf would start, but neither hear nor talk.


PUT IT ON

You need the programming cable for Baofeng radios with the two-pin plug, a full battery, and Python 3.9 or later. Windows
also needs: pip install pyserial

Turn the radio on, push the plug all the way in, open a terminal in this folder, and type:

  python3 beowulf.py install

It copies what's on the radio first and tells you what to do. If the power goes or the cable comes out, start it again.
Later versions go on the same way.


BACK TO BAOFENG'S FIRMWARE

  python3 beowulf.py stock

For radios that say 5RHNRF, without a B. It gets Baofeng's V0.22 from the internet. Your channels stay. This program's way
back has worked in the simulation, and a part of it on a real radio. The one on the website has worked on a real one.


EVERYTHING ELSE IT CAN DO

  python3 beowulf.py --help
  https://github.com/KaraZajac/Beowulf/blob/main/loader/README.md

Part of what Beowulf does has only been tried in an emulator, the storm alert and the emergency mode among it. Don't rely on
those yet: https://github.com/KaraZajac/Beowulf/blob/main/docs/FIRST-RADIO.md


LICENSE

Beowulf is free software under the GPL 3 (see LICENSE), without any warranty. This is its source, exactly as it was used here:
https://github.com/KaraZajac/Beowulf/tree/{commit}
It's built on UV-5RM-Kestrel by polystirenman, which grew from UV-5RM-Radio-Mod by jakegarrett13-afk and bf-5rh-firmware-open
by sophiel-meow. The fonts are Departure Mono, Jersey and Silkscreen, under the SIL Open Font License 1.1.
The lists come from HearHam, Indiana Ham Radio, clubs that run repeaters, the FAA, the National Weather Service, the FCC, CISA
and the Census Bureau.
"""


def out_of_date(safety_pack):
    """The channels that all rescuers share are in one list, and lists/safety.py leaves them out of the other. So if there are any in both, police and fire were packed before one of them was added (it happened, on 2027-01-01)."""
    sys.path.insert(0, str(PROJECT / "lists"))
    import safety
    p = safety.Pack(safety_pack)
    with open(PROJECT / "lists/emergency.csv") as f:
        shared = {round(float(r["mhz"]) * 1e6) for r in csv.DictReader(f)}
    return sorted(shared & {p.hz(i) for i in range(p.many)})


def main():
    git = lambda *a: subprocess.run(["git", "-C", PROJECT, *a], capture_output=True, text=True, check=True).stdout.strip()
    if dirty := git("status", "--porcelain", "--", *SOURCES):
        sys.exit(f"Commit these first:\n{dirty}")
    commit, when = git("log", "-1", "--format=%H %ct").split()
    version = re.search(r'^version = "([^"]+)"', (PROJECT / "firmware/Cargo.toml").read_text(), re.M)[1]
    inside = {name: (PROJECT / path).read_bytes() for name, path in FILES.items()}
    if version.encode() not in inside["beowulf.bin"]:
        sys.exit(f"firmware/build/beowulf.bin isn't version {version}. Run firmware/build.sh")
    if both := out_of_date(inside["safety.pack"]):
        sys.exit(f"lists/safety.pack is older than lists/emergency.csv: {both} are in both. Run lists/safety.py")
    title = f"Beowulf {version}, free firmware for the Baofeng UV-5RM"
    # Windows' own editor shows lines without a carriage return, too, since 2018.
    inside["README.txt"] = README.format(version=version, line="=" * len(title), commit=commit).encode()
    folder = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else PROJECT / "tools/build"
    folder.mkdir(parents=True, exist_ok=True)
    out = folder / f"beowulf-{version}.zip"
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for name in sorted(inside):
            entry = zipfile.ZipInfo(f"beowulf-{version}/{name}", time.gmtime(int(when))[:6])
            entry.compress_type, entry.external_attr = zipfile.ZIP_DEFLATED, (0o100755 if name.endswith(".py") else 0o100644) << 16
            z.writestr(entry, inside[name])
    for name, b in sorted(inside.items()):
        print(f"{name:12} {len(b):9,} bytes  sha256 {hashlib.sha256(b).hexdigest()[:16]}…")
    print(f"{out}  {out.stat().st_size:,} bytes\nsha256 {hashlib.sha256(out.read_bytes()).hexdigest()}")


if __name__ == "__main__":
    main()
