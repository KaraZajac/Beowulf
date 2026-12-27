#!/usr/bin/env python3
"""Copy the whole flash of an opened UV-5RM over its debug pins, with an ST-LINK. Only reads.

  python3 tools/read_chip.py [FOLDER]            default: backup/chip

Start it first and then make contact, so both hands are free for the wires: it keeps trying until
they touch, and says when it's done. The radio has to be in flash mode. See docs/STOCK-DUMP.md.

The reading itself is in read-chip.cfg, which stops at a protected chip. Nothing here can write.
"""
import hashlib
import os
import re
import shutil
import struct
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
PARTS = ("flash_full", "datablock", "chipinfo", "options")


def attempt(folder):
    """One try. Returns what happened, and OpenOCD's own words."""
    cmd = ["openocd", "-f", "interface/stlink.cfg", "-c", "set OUT {" + folder + "}", "-f", HERE + "/read-chip.cfg"]
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=180)
    except FileNotFoundError:
        sys.exit("openocd is not installed: sudo dnf install openocd")
    except subprocess.TimeoutExpired:
        return "no contact", "took too long"
    text = r.stdout + r.stderr
    for words, result in (("Read protection is ON", "protected"), ("not an AT32F421", "other chip"),
                          ("open failed", "no ST-LINK"), ("Done. Now compare", "copied")):
        if words in text:
            return result, text
    return "no contact", text


def steady(folder):
    """Whether both copies of every part are the same."""
    read = lambda name: open(os.path.join(folder, name), "rb").read()
    return all(read(p + ".bin") == read(p + ".again") for p in PARTS)


def report(folder):
    flash = open(folder + "/flash_full.bin", "rb").read()
    app = flash[0x1000:]
    stack, start = struct.unpack_from("<II", app)
    print(f"\a\nDone: {folder}. Nothing in the radio was changed.")
    if len(set(flash)) == 1:
        print("PROBLEM: every byte is the same, so the chip didn't really let us read it.")
        return 2
    whole = 0x20000000 < stack <= 0x20004000 and 0x08001000 < start < 0x08010000 and start & 1
    print("Factory firmware: " + ("complete, from its first byte" if whole else "PROBLEM: it doesn't begin like a firmware"))
    labels = re.findall(rb"%s([A-Z][A-Z0-9 \-]{1,12})\0", app) + sorted(set(re.findall(rb"V\d\.\d\d", app)))
    print("Labels inside:", ", ".join(x.decode() for x in labels[:6]) or "none")
    for p in PARTS:
        data = open(f"{folder}/{p}.bin", "rb").read()
        print(f"  {p + '.bin':16} {len(data):6} bytes  sha256 {hashlib.sha256(data).hexdigest()[:16]}")
    return 0 if whole else 2


def main():
    folder = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else "backup/chip")
    if len(sys.argv) > 2 or sys.argv[1:2] in (["-h"], ["--help"]):
        sys.exit(__doc__)
    if os.path.exists(folder + "/flash_full.bin"):
        sys.exit(f"{folder} already has a dump in it. Pick another folder.")
    trying = folder + ".trying"
    said = None
    print("Waiting for contact. Ctrl-C stops.")
    try:
        while True:
            shutil.rmtree(trying, ignore_errors=True)
            what, text = attempt(trying)
            if what == "copied":
                if steady(trying):
                    break
                what = "the contact wobbled while copying"
            if what == "protected":
                sys.exit("\a\nRead protection is ON, so this way is closed. Nothing was changed.\n"
                         "Turn the radio off and on. Don't let any tool 'unlock' it: that erases the chip.")
            if what == "other chip":
                sys.exit("\a\nThat answered, but it isn't this radio's processor:\n" + text[-400:])
            # OpenOCD's own complaint too: an ST-LINK whose firmware is too old sounds different from a wire that has no contact.
            complaint = next((line.strip() for line in text.splitlines() if line.startswith("Error:") and len(line) > 8), "")
            if (what, complaint) != said:
                print({"no ST-LINK": "The ST-LINK isn't plugged in, or this user may not use it.",
                       "no contact": "ST-LINK found, no answer from the radio yet. Check ground, flash mode, and try pads 2 and 3 swapped."
                       }.get(what, what + ". Trying again.") + (f"\n   OpenOCD says: {complaint}" if what == "no contact" and complaint else ""), flush=True)
                said = what, complaint
            time.sleep(0.5)
    except KeyboardInterrupt:
        sys.exit("\nStopped. Nothing was saved.")
    finally:
        if sys.exc_info()[0]:
            shutil.rmtree(trying, ignore_errors=True)
    for p in PARTS:
        os.remove(f"{trying}/{p}.again")
    os.makedirs(os.path.dirname(folder), exist_ok=True)
    os.rename(trying, folder)
    sys.exit(report(folder))


if __name__ == "__main__":
    main()
