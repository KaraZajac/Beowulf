#!/usr/bin/env python3
"""Wrap a dumper as a Baofeng .BF file.

  make_bf.py dumper.bin dumper.BF                   one block for the start of the firmware
  make_bf.py --data-block dumper2.bin dumper2.BF    the whole 4 KB data block, no firmware

A .BF file is a 16-byte header (how many regions, their sizes) and then the data.
The bootloader leaves the first two and the last two 1 KB blocks of a region unscrambled,
so neither file needs scrambling.
"""
import hashlib
import struct
import sys

SECTOR = 1024
DATA_BLOCK, TAIL = 4096, 512        # dumper2.ld puts the code in the last 512 bytes
NOP = b"\x00\xBF"

args = sys.argv[1:]
in_data_block = args[:1] == ["--data-block"]
src, out = args[in_data_block:]
code = open(src, "rb").read()

if in_data_block:
    if not 0 < len(code) <= TAIL:
        sys.exit(f"{src} is {len(code)} bytes, and there is room for {TAIL}.")
    if not code.startswith(b"\x72\xB6"):    # "interrupts off", the first instruction of start()
        sys.exit(f"{src} doesn't begin with the start of the program.")
    block = NOP * ((DATA_BLOCK - TAIL) // 2) + code.ljust(TAIL, b"\xFF")
    bf = struct.pack(">BLL7x", 2, 0, len(block)) + block
else:
    if len(code) > SECTOR:
        sys.exit(f"{src} is {len(code)} bytes. More than {SECTOR} would erase more factory firmware.")
    stack, entry = struct.unpack_from("<II", code)
    if stack & 0x2FFE0000 != 0x20000000 or not 0x08001008 <= entry < 0x08001400 or not entry & 1:
        sys.exit(f"The bootloader wouldn't start this: stack {stack:#x}, entry {entry:#x}")
    block = code.ljust(SECTOR, b"\xFF")
    bf = struct.pack(">BLL7x", 1, SECTOR, 0) + block
open(out, "wb").write(bf)
print(f"{out}: {len(code)} bytes of code in {len(block)} bytes")
print("sha256", hashlib.sha256(bf).hexdigest())
