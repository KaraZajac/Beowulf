#!/usr/bin/env python3
"""Make one complete factory file out of dumps, for putting a radio back to stock.

  python3 join.py FIRST SECOND factory.BF      from two radios
  python3 join.py CHIP factory.BF              from one complete copy, over the debug pins (tools/read_chip.py)

FIRST:  capture.py's folder from the radio that got dumper.BF. It lost the first 1 KB of the
        firmware and still has the data block.
SECOND: the folder from the radio that got dumper2.BF. It lost the data block and still has
        the whole firmware.

Both radios need the same firmware version. That is checked: the 59 KB that both dumps have
must be identical. This only reads the folders and writes the new file.
"""
import hashlib
import os
import re
import struct
import sys

FIRMWARE, BLOCK = 0x1000, 1024


def scramble(data):
    """Baofeng's .BF scrambling: the first and last two blocks plain, the others by number mod 3."""
    n, out = len(data) // BLOCK, bytearray()
    for i in range(n):
        block = data[i * BLOCK:(i + 1) * BLOCK]
        if 2 <= i < n - 2 and i % 3:
            key = b"KDHT" if i % 3 == 1 else b"RBGI"
            block = bytes(b if b in (0, 255, key[j % 4], key[j % 4] ^ 255) else b ^ key[j % 4]
                          for j, b in enumerate(block))
        out += block
    return bytes(out)


def load(folder):
    parts = []
    for name, size in (("flash_full.bin", 0x10000), ("datablock.bin", 0x1000)):
        path = os.path.join(folder, name)
        if not os.path.exists(path):
            sys.exit(f"{path} is missing. Copy that radio again.")
        data = open(path, "rb").read()
        if len(data) != size:
            sys.exit(f"{path} is {len(data)} bytes, not {size}.")
        parts.append(data)
    return parts


def has_dumper(flash):
    """dumper.BF is less than half as long as its block, the rest of which is empty. A factory firmware has no gap there."""
    return not flash[FIRMWARE + 512:FIRMWARE + BLOCK].strip(b"\xFF")


def has_dumper2(data):
    return data[:512] == b"\x00\xBF" * 256


def main():
    if len(sys.argv) not in (3, 4):
        sys.exit(__doc__)
    *folders, out = sys.argv[1:]
    if os.path.exists(out):
        sys.exit(f"{out} exists already. Pick another name.")
    (flash1, data1), (flash2, data2) = load(folders[0]), load(folders[-1])

    if len(folders) == 1:
        if has_dumper(flash1) or has_dumper2(data1):
            sys.exit(f"{folders[0]} is from a radio with a dumper on it, so a part is missing. It takes the other radio's dump as well.")
    else:
        if has_dumper2(data1) and not has_dumper2(data2):
            sys.exit("The folders are the wrong way round: the first one is from the radio with dumper2.BF.")
        if not has_dumper2(data2):
            sys.exit(f"{folders[1]} is not from a radio that ran dumper2.BF.")
        chips = [open(p, "rb").read()[8:20] for p in (os.path.join(f, "chipinfo.bin") for f in folders) if os.path.exists(p)]
        if len(chips) == 2 and chips[0] == chips[1]:
            sys.exit("Both dumps are from the same radio: its chip has the same number in both. It takes the other radio, too.")
    stack, start = struct.unpack_from("<II", flash2, FIRMWARE)
    if has_dumper(flash2) or not 0x20000000 < stack <= 0x20004000 or not 0x08001000 < start < 0x08010000 or not start & 1:
        sys.exit(f"The firmware in {folders[-1]} doesn't begin like a firmware ({stack:#x}, {start:#x}).")
    if len(set(data1)) == 1:
        sys.exit(f"The data block in {folders[0]} is empty.")
    rest1, rest2 = flash1[FIRMWARE + BLOCK:], flash2[FIRMWARE + BLOCK:]
    if not rest1.strip(b"\xFF"):
        sys.exit(f"{folders[0]} has no factory firmware in it.")
    differ = sum(a != b for a, b in zip(rest1, rest2))
    if differ:
        sys.exit(f"The two radios don't have the same firmware: {differ} of {len(rest1)} bytes differ. "
                 "Nothing was written. Keep both dumps.")
    if flash1[:FIRMWARE] != flash2[:FIRMWARE]:
        print("Note: the two bootloaders differ. That doesn't matter for this file.")

    # All of both parts, the empty end too: it wipes what another firmware may have left there.
    app, data = flash2[FIRMWARE:], data1
    bf = struct.pack(">BLL7x", 2, len(app), len(data)) + scramble(app) + scramble(data)
    assert scramble(scramble(app)) == app and scramble(scramble(data)) == data
    open(out, "wb").write(bf)
    label = [m.decode() for m in re.findall(rb"%s([A-Z][A-Z0-9 \-]{1,12})\0", app)]
    version = sorted({m.decode() for m in re.findall(rb"V\d\.\d\d", app)})
    print(f"{out}: complete. Firmware {len(app)} bytes, data block {len(data)} bytes")
    print(f"labels found inside: {', '.join(label[:4] + version[:4]) or 'none'}")
    print("sha256", hashlib.sha256(bf).hexdigest())


if __name__ == "__main__":
    main()
