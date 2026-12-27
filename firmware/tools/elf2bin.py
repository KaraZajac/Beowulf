"""Flatten an ARM ELF into the raw image at 0x08001000 and report sizes (no external tools).

    elf2bin.py ELF [IMAGE [EXTRA]]

EXTRA gets the part of the program that lies in the memory chip (core/src/extra.rs), and the image that part's checksum.
"""
import binascii, struct, sys

path, out = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None
BASE, LIMIT = 0x08001000, 60 * 1024
# STORE in memory.x: not a place, only a mark for what goes into the memory chip.
STORE, SECTOR = 0x90000000, 4096
d = open(path, "rb").read()
assert d[:4] == b"\x7fELF" and d[4] == 1, "expected ELF32"
phoff, shoff = struct.unpack_from("<II", d, 28)
phentsize, phnum, shentsize, shnum, shstrndx = struct.unpack_from("<HHHHH", d, 42)

secs = []
stroff = struct.unpack_from("<I", d, shoff + shstrndx * shentsize + 16)[0]
for i in range(shnum):
    name, typ, flags, addr, off, size, _, _, align, _ = struct.unpack_from("<10I", d, shoff + i * shentsize)
    nm = d[stroff + name:d.index(b"\0", stroff + name)].decode()
    if flags & 2 and size:
        secs.append((nm, addr, size, align, typ))
print("alloc sections:")
for nm, addr, size, align, typ in secs:
    print(f"  {nm:18} addr={addr:#010x} size={size:6} align={align} {'NOBITS' if typ == 8 else ''}")

image, extra = bytearray(), b""
for i in range(phnum):
    typ, off, vaddr, paddr, filesz, memsz, flags, align = struct.unpack_from("<8I", d, phoff + i * phentsize)
    if typ != 1 or filesz == 0:
        continue
    if paddr < BASE:  # linker's own ELF-header segment; nothing the radio loads
        assert filesz < 0x1000, hex(paddr)
        continue
    if paddr >= STORE:
        extra = d[off:off + filesz]
        continue
    rel = paddr - BASE
    if len(image) < rel:
        image += b"\xff" * (rel - len(image))
    image[rel:rel + filesz] = d[off:off + filesz]
sp, reset = struct.unpack_from("<II", image, 0)
print(f"image {len(image)} bytes of {LIMIT} ({LIMIT - len(image)} free); SP={sp:#x} reset={reset:#x}")
assert len(image) <= LIMIT, "too big"
assert 0x20000000 < sp <= 0x20004000 and BASE <= reset < BASE + LIMIT and reset & 1
if extra:
    # Where the program keeps its checksum: that's only known now.
    names = {}
    for i in range(shnum):
        name, typ, flags, addr, off, size, link, _, _, entry = struct.unpack_from("<10I", d, shoff + i * shentsize)
        if typ == 2:
            strings = struct.unpack_from("<I", d, shoff + link * shentsize + 16)[0]
            for k in range(size // entry):
                n, value = struct.unpack_from("<II", d, off + k * entry)
                names[d[strings + n:d.index(b"\0", strings + n)]] = value
    at = names[b"EXTRA_SUM"] - BASE
    assert image[at:at + 2] == b"\xff\xff" and len(extra) <= SECTOR
    image[at:at + 2] = binascii.crc_hqx(extra, 0xFFFF).to_bytes(2, "little")
    room = names[b"__extra_state"] - names[b"__extra_start"]
    # Closures can't say that they belong to the part. If one has ended up in the program, it takes room there that nobody meant to give. The linker's bridges from the program to
    # the part have its names, too, and belong there.
    lost = [n.decode() for n, value in names.items() if b"2ui4band" in n and not n.startswith(b"__Thumb") and BASE <= value < BASE + LIMIT]
    assert not lost, f"of the extra part, but in the program: {lost}"
    print(f"extra {len(extra)} bytes of {room} ({room - len(extra)} free), from the memory chip")
if out:
    open(out, "wb").write(image)
    if len(sys.argv) > 3:
        open(sys.argv[3], "wb").write(extra)
    print("wrote", out)
