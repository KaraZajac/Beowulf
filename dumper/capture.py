#!/usr/bin/env python3
"""Collect the flash that dumper.BF sends, check it and save it.

  python3 capture.py /dev/ttyUSB0 my-dump
  python3 capture.py --file recorded.raw my-dump      (a saved stream, no radio)

The radio sends the same data in a loop, so this can start at any time. Every block
carries a checksum, and each one has to arrive twice with the same contents. This
script only listens. It never sends anything to the radio.

dump.py uses it, and does the rest as well: putting the dumper on, and keeping the two
radios apart. This program is for looking at one dump by itself.
"""
import argparse
import hashlib
import os
import struct
import sys
import time
import zlib

SECTOR = 1024
# name: (start, length, must have it)
REGIONS = {
    "flash": (0x08000000, 0x10000, True),
    "datablock": (0x1FFFE400, 0x1000, False),
    "chipinfo": (0x1FFFF7E0, 0x14, False),
    "options": (0x1FFFF800, 0x200, False),
}
BLOCK = 128
NEED = 2            # identical good copies of each block
QUIET_S = 5         # no data at all for this long: give up
STUCK_S = 15        # data, but no good block for this long: give up
EXTRA_S = 90        # time to wait for the small areas once the flash is done. The radio's loop takes 14 s

# Published UV-5RM bootloader (amoxu's dump of a BK board), to compare with yours.
KNOWN_BOOTLOADER = "e10de0195506f308"


def expected_len(addr):
    """How long the block at this address should be, or 0 if there's no such block."""
    for start, size, _ in REGIONS.values():
        if start <= addr < start + size and (addr - start) % BLOCK == 0:
            return min(BLOCK, start + size - addr)
    return 0


class Collector:
    """Finds good blocks in a byte stream that may start anywhere and have errors in it."""

    def __init__(self):
        self.buf = bytearray()
        self.seen = {}      # address -> {contents: times}
        self.good = self.bad = 0

    def feed(self, data):
        self.buf += data
        at = 0
        while True:
            at = self.buf.find(b"\xA5\x5A", at)
            if at < 0:
                del self.buf[:-1]       # the last byte may be the start of a marker
                return
            if len(self.buf) - at < 10:
                break
            addr, n = struct.unpack_from("<II", self.buf, at + 2)
            if not n or n != expected_len(addr):
                at += 1
                continue
            end = at + 10 + n + 4
            if len(self.buf) < end:
                break
            if zlib.crc32(self.buf[at + 2:end - 4]) != struct.unpack_from("<I", self.buf, end - 4)[0]:
                self.bad += 1
                at += 1
                continue
            block = bytes(self.buf[at + 10:end - 4])
            counts = self.seen.setdefault(addr, {})
            counts[block] = counts.get(block, 0) + 1
            self.good += 1
            at = end
        del self.buf[:at]

    def region(self, name):
        """The region's bytes, or None while any block is still short of NEED copies."""
        start, size, _ = REGIONS[name]
        out = bytearray()
        for addr in range(start, start + size, BLOCK):
            counts = self.seen.get(addr, {})
            sure = [b for b, times in counts.items() if times >= NEED]
            if len(sure) != 1:
                return None
            out += sure[0]
        return bytes(out)

    def share(self):
        """How much of everything is here, from 0 to 1. A block that has arrived once counts half."""
        all_of_them = [a for start, size, _ in REGIONS.values() for a in range(start, start + size, BLOCK)]
        return sum(min(max(self.seen.get(a, {0: 0}).values()), NEED) for a in all_of_them) / NEED / len(all_of_them)

    def conflicts(self):
        return sorted(a for a, c in self.seen.items() if sum(t >= NEED for t in c.values()) > 1)


def listen(read, clock, show=lambda share: None):
    """Collects until everything has arrived twice, or until it's clear that it won't.

    read() returns what has come in the last moment. Returns the collector, and why it stopped too early ("" if it didn't)."""
    col, bytes_in, good, done_at = Collector(), 0, 0, None
    heard = fresh = clock()
    while True:
        chunk = read()
        now = clock()
        if chunk:
            col.feed(chunk)
            bytes_in += len(chunk)
            heard = now
        if col.good != good:
            good, fresh = col.good, now
        show(col.share())
        if all(col.region(r) is not None for r in REGIONS):
            return col, ""
        if now - heard > QUIET_S:
            if not bytes_in:
                return col, ("Nothing arrives. Is the flashlight blinking? If not, the dumper isn't running: turn the radio off and on. "
                             "If it is, push the plug all the way in.")
            if not good:
                return col, f"It fell silent after {bytes_in} bytes. So the dumper runs, but the chip doesn't let it read there."
            return col, "It fell silent in the middle. Is the battery full, and the plug all the way in? Turn the radio off and on."
        if now - fresh > STUCK_S:
            return col, f"{bytes_in} bytes have arrived, but nothing that makes sense: another speed, or a bad contact." if not good else "The rest never arrives in one piece. Is the plug all the way in?"
        done_at = done_at or (now if col.region("flash") is not None else None)
        if done_at and now - done_at > EXTRA_S:
            return col, "The firmware is complete, but one of the small areas never arrives in one piece."


def blank(data):
    return data.count(0xFF) == len(data) or data.count(0x00) == len(data)


def is_dumper(first_kb):
    """dumper.BF is less than half as long as its block, and the rest of that is empty. A factory firmware has no gap there."""
    return not first_kb[512:].strip(b"\xFF")


def is_dumper2(data):
    """The slope of instructions that do nothing, before the program at the end of the data block."""
    return data[:512] == b"\x00\xBF" * 256


def mentions(code):
    """How often the firmware mentions an address in the data block. That's how it gets there: 32 to 52 times in the published versions."""
    im = lambda a, b: (a & 15) << 12 | (a >> 10 & 1) << 11 | (b >> 12 & 7) << 8 | b & 255
    n = 0
    for i in range(0, len(code) - 7, 2):
        a, b, c, d = struct.unpack_from("<4H", code, i)
        if a & 0xFBF0 == 0xF240 and c & 0xFBF0 == 0xF2C0 and b & 0x0F00 == d & 0x0F00:
            n += 0x1FFFE400 <= im(c, d) << 16 | im(a, b) < 0x1FFFF400
    return n


def examine(parts):
    """`parts`: the regions by name, None for one that never arrived. Returns what's wrong with this dump, and what's worth knowing. The marks are those that
    all seven published firmwares have in common."""
    flash, data, options = parts["flash"], parts.get("datablock"), parts.get("options")
    if flash is None:
        return ["the firmware is incomplete"], []
    boot, first, rest = flash[:0x1000], flash[0x1000:0x1400], flash[0x1400:]
    bad, notes = [], []
    used = [i + 1 for i in range(59) if not blank(rest[i * SECTOR:(i + 1) * SECTOR])]
    holes = [i for i in range(1, max(used, default=0)) if i not in used]
    if not used:
        bad.append("the factory area is blank: this bootloader erased all of it, or the chip blocks reading")
    elif holes:
        bad.append(f"{len(holes)} KB in the middle of the firmware are empty, from {0x08001000 + holes[0] * SECTOR:#x} on: this bootloader erases more than one block")
    elif used[-1] + 1 < 56:
        bad.append(f"only {used[-1] + 1} KB of the firmware are in use, the published ones use 58 or 59: this bootloader erases more than one block")
    if used and b"PROGRAMBFNORMALU" not in rest:
        bad.append("the greeting of Baofeng's firmware isn't in it, so it's another one")
    if used and mentions(rest) < 10:
        bad.append("the firmware hardly ever uses the data block, so the second radio's dumper might never start")
    if data is None:
        bad.append("the data block never arrived")
    elif blank(data):
        bad.append("the data block is blank")
    if is_dumper(first) and data and is_dumper2(data):
        bad.append("both dumpers have been on this radio, so its first 1 KB and its data block are gone")
    notes.append("Bootloader: " + ("the same as the published one" if hashlib.sha256(boot).hexdigest().startswith(KNOWN_BOOTLOADER)
                                   else "DIFFERENT from the published one. So the tests with the published one don't count: they have to run with this one"))
    if used:
        notes.append(f"Firmware: {used[-1] + 1} KB in use, the data block is used in {mentions(rest)} places")
    if options:
        notes.append("Read protection: " + ("off. Then another radio like this can probably be read over its debug pins, with nothing overwritten" if options[:2] == b"\xA5\x5A" else "on"))
    return bad, notes


def report(parts):
    """The text for report.txt, and what's wrong."""
    bad, notes = examine(parts)
    names = {"flash": "All 64 KB of processor flash, from 0x08000000", "datablock": "The 4 KB data block, from 0x1FFFE400",
             "chipinfo": "Flash size and this chip's ID, from 0x1FFFF7E0", "options": "Option bytes, from 0x1FFFF800"}
    if parts["flash"] and is_dumper(parts["flash"][0x1000:0x1400]):
        names["flash"] += ". Its first 1 KB from 0x08001000 on is our dumper"
    if parts["datablock"] and is_dumper2(parts["datablock"]):
        names["datablock"] = "The 4 KB at 0x1FFFE400: our dumper, not the factory's data block"
    lines = [f"PROBLEM: {b}" for b in bad] + notes + [""]
    for name, data in parts.items():
        lines.append(f"{FILES[name]:16} never arrived" if data is None else f"{FILES[name]:16} {len(data):6} bytes  sha256 {hashlib.sha256(data).hexdigest()}\n    {names[name]}")
    return "\n".join(lines) + "\n", bad


FILES = {"flash": "flash_full.bin", "datablock": "datablock.bin", "options": "options.bin", "chipinfo": "chipinfo.bin"}


def save(parts, folder):
    """Writes everything that has arrived, and the report. Returns the report's text, and what's wrong."""
    os.makedirs(folder, exist_ok=True)
    text, bad = report(parts)
    for name, data in [*((FILES[n], d) for n, d in parts.items() if d is not None), ("bootloader.bin", parts["flash"][:0x1000]), ("report.txt", text.encode())]:
        with open(os.path.join(folder, name), "wb") as f:
            f.write(data)
    return text, bad


def from_port(port):
    import serial
    s = serial.Serial(port, 115200, timeout=0.2)
    return lambda: s.read(4096)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("port", nargs="?", help="serial port, such as /dev/ttyUSB0")
    p.add_argument("out", help="folder for the results")
    p.add_argument("--file", help="read a recorded stream instead of a port")
    a = p.parse_args()
    if bool(a.port) == bool(a.file):
        p.error("give a serial port or --file, not both")
    if os.path.exists(os.path.join(a.out, "flash_full.bin")):
        sys.exit(f"{a.out} already has a dump in it. Pick another folder.")
    if a.file:
        col, stopped = Collector(), ""
        with open(a.file, "rb") as f:
            while chunk := f.read(4096):
                col.feed(chunk)
    else:
        try:
            col, stopped = listen(from_port(a.port), time.monotonic, lambda share: print(f"\r{share:4.0%}", end="", flush=True))
        except KeyboardInterrupt:
            sys.exit("\nStopped. Nothing was saved.")
        print()
    if stopped:
        print(stopped)
    if col.conflicts():
        sys.exit(f"These blocks arrived intact, but with different contents each time: {[hex(x) for x in col.conflicts()][:8]}\nNothing was saved. Charge the battery and run this again.")
    parts = {r: col.region(r) for r in REGIONS}
    if parts["flash"] is None:
        sys.exit("The dump is incomplete. Nothing was saved." + (" Leave the radio on and run this again." if col.good else ""))
    text, bad = save(parts, a.out)
    print(text)
    sys.exit(2 if bad else 0)


if __name__ == "__main__":
    main()
