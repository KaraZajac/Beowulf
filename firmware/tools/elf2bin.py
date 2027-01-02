"""Flatten an ARM ELF into the raw image at 0x08001000 and report sizes (no external tools).

    elf2bin.py ELF [IMAGE [APPS]]

APPS gets the parts of the program that lie in the memory chip (core/src/extra.rs): a table of contents with the program's stamp, then one behind the other. The image gets the same stamp.
"""
import binascii, struct, sys

path, out = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None
BASE, LIMIT = 0x08001000, 60 * 1024
# Not a place, only a mark for what goes into the memory chip (extra.x). All of it runs at RUNS_AT, one part at a time, and errands at the other place.
STORE, RUNS_AT, ROOM = 0x90000000, 0x20000D00, 6_400
ERRANDS_AT, ERRAND = RUNS_AT + ROOM, 1_024
# They have so much room in the chip.
ALL = 24 * 4096
# What belongs to the parts, as it stands in the names of their functions.
MODULES = [b"8our_beep", b"8position", b"2ui4band", b"2ui8matching", b"2ui6finder", b"2ui5quiet", b"two_", b"small_", b"2ui5calls", b"2ui4edit", b"_tongues", b"tongues_", b"2ui5texts", b"5modem", b"2ui8sideband", b"5morse", b"2ui6keying", b"2ui4quiz", b"4exam", b"2ui5share", b"2qr", b"five_", b"2ui8settings", b"2ui5lists", b"2ui4area", b"ears_", b"3two4half", b"3Two", b"3p255group", b"2ui5steps", b"steps_", b"2ui7phrases", b"phrases_", b"2ui5spell", b"spell_", b"lingo_", b"2ui5icons"]


def part_of(name):
    """The number of the part or the errand that a section is, and where it runs, with how much room. None for the program itself."""
    for begins, place in ((".extra", (RUNS_AT, ROOM)), (".errand", (ERRANDS_AT, ERRAND))):
        if name.startswith(begins):
            return int(name[len(begins):]), place


def calls(b, runs_at):
    """The jumps in a part that lead somewhere else: bl and b.w, from and to."""
    at = 0
    while at + 2 <= len(b):
        one = struct.unpack_from("<H", b, at)[0]
        if one >> 11 not in (0x1D, 0x1E, 0x1F) or at + 4 > len(b):
            at += 2
            continue
        two = struct.unpack_from("<H", b, at + 2)[0]
        if one >> 11 == 0x1E and two & 0x9000 == 0x9000:
            s, j1, j2 = one >> 10 & 1, two >> 13 & 1, two >> 11 & 1
            off = (1 - (j1 ^ s)) << 23 | (1 - (j2 ^ s)) << 22 | (one & 0x3FF) << 12 | (two & 0x7FF) << 1
            yield at, two >> 14 & 1, runs_at + at + 4 + off - (s << 24)
        at += 4


def strangers(symbols):
    """All parts run at the same place, so whoever calls something out of another part ends up in the middle of its own. The addresses don't tell: functions of two parts may begin at the same one. But
    the linker leaves a note for every place where something refers to something else (--emit-relocs)."""
    seen = 0
    for i in range(shnum):
        _, typ, _, _, off, size, _, where, _, entry = struct.unpack_from("<10I", d, shoff + i * shentsize)
        if typ != 9 or not struct.unpack_from("<I", d, shoff + where * shentsize + 8)[0] & 2:
            continue
        me = secname(where)
        for k in range(size // entry):
            at, what = struct.unpack_from("<II", d, off + k * entry)
            name, _, there = symbols[what >> 8]
            other = secname(there) if 0 < there < shnum else ""
            seen += 1
            assert not part_of(other) or other == me, f"{me} needs something that's in {other}, at {at:#x}: {name.decode() or 'without a name'}"
    assert seen > 1000, "the linker left no notes about who refers to whom"


def check(parts, symbols, functions):
    """All parts run at the same place. So a jump out of one part mustn't lead to where another one has something, and the program may only come in through the doors."""
    sections = {part_of(secname(i))[0]: i for i in range(shnum) if part_of(secname(i))}
    places = {part_of(secname(i))[0]: part_of(secname(i))[1] for i in range(shnum) if part_of(secname(i))}
    mine = {n: {v & ~1 for name, v, w in symbols if w == sections[n] and not name.startswith(b"$")} for n in parts}
    for n, b in parts.items():
        runs_at, room = places[n]
        for at, call, to in calls(b, runs_at):
            # What's in the other place right then nobody knows.
            assert runs_at <= to < runs_at + room or not RUNS_AT <= to < ERRANDS_AT + ERRAND, f"part {n} jumps from {runs_at + at:#x} to {to:#x}, into the other place"
            # A long jump inside a function is its own business, also if another part has something that begins at the same place.
            inside_one = not call and any(v <= runs_at + at < v + size and v <= to < v + size for v, size, w in functions if w == sections[n])
            if runs_at <= to < runs_at + room and to not in mine[n] and not inside_one:
                others = [name.decode() for name, v, w in symbols if v & ~1 == to and w in sections.values() and w != sections[n]]
                assert not others and not (call and to >= runs_at + len(b)), f"part {n} jumps from {runs_at + at:#x} into another part: {others[:2]}"
    inside = {name for name, _, w in symbols if w in sections.values()}
    for name, v, _ in symbols:
        if BASE <= v < BASE + LIMIT:
            assert not (name.startswith(b"__Thumb") and name.split(b"_", 3)[-1] in inside), f"the program jumps into a part, and not through its doors: {name.decode()}"
            # Closures and tables can't say that they belong to a part, and take room in the program then.
            assert not any(m in name for m in MODULES), f"of a part, but in the program: {name.decode()}"


d = open(path, "rb").read()
assert d[:4] == b"\x7fELF" and d[4] == 1, "expected ELF32"
phoff, shoff = struct.unpack_from("<II", d, 28)
phentsize, phnum, shentsize, shnum, shstrndx = struct.unpack_from("<HHHHH", d, 42)

def secname(i):
    at = struct.unpack_from("<I", d, shoff + i * shentsize)[0] + struct.unpack_from("<I", d, shoff + shstrndx * shentsize + 16)[0]
    return d[at:d.index(b"\0", at)].decode()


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

image, parts = bytearray(), {}
for i in range(phnum):
    typ, off, vaddr, paddr, filesz, memsz, flags, align = struct.unpack_from("<8I", d, phoff + i * phentsize)
    if typ != 1 or filesz == 0:
        continue
    if paddr < BASE:  # linker's own ELF-header segment; nothing the radio loads
        assert filesz < 0x1000, hex(paddr)
        continue
    if paddr >= STORE:
        continue
    rel = paddr - BASE
    if len(image) < rel:
        image += b"\xff" * (rel - len(image))
    image[rel:rel + filesz] = d[off:off + filesz]
for i in range(shnum):
    if part_of(secname(i)):
        number, (runs_at, room) = part_of(secname(i))
        _, _, _, addr, off, size, *_ = struct.unpack_from("<10I", d, shoff + i * shentsize)
        # One that only a version with more has (Phase 2's).
        if size == 0:
            continue
        assert addr == runs_at and size <= room, f"{secname(i)} at {addr:#x}, {size} bytes"
        parts[number] = d[off:off + size]
sp, reset = struct.unpack_from("<II", image, 0)
print(f"image {len(image)} bytes of {LIMIT} ({LIMIT - len(image)} free); SP={sp:#x} reset={reset:#x}")
assert len(image) <= LIMIT, "too big"
assert 0x20000000 < sp <= 0x20004000 and BASE <= reset < BASE + LIMIT and reset & 1
if parts:
    symbols, functions = [], []  # name, address, section; address, size, section
    for i in range(shnum):
        name, typ, flags, addr, off, size, link, _, _, entry = struct.unpack_from("<10I", d, shoff + i * shentsize)
        if typ == 2:
            strings = struct.unpack_from("<I", d, shoff + link * shentsize + 16)[0]
            for k in range(size // entry):
                n, value, long, kind, _, where = struct.unpack_from("<IIIBBH", d, off + k * entry)
                if kind & 15 == 2:
                    functions.append((value & ~1, long, where))
                symbols.append((d[strings + n:d.index(b"\0", strings + n)], value, where))
    strangers(symbols)
    check(parts, symbols, functions)
    # The program's stamp: the checksum of all of it while there's no stamp in it yet. The table of contents has the same one.
    at = next(value for n, value, _ in symbols if n == b"APPS_STAMP") - BASE
    assert image[at:at + 4] == b"\xff" * 4
    stamp = struct.pack("<I", binascii.crc32(image))
    image[at:at + 4] = stamp
    table, body = b"", b""
    first = -(-(12 + 8 * len(parts)) // 16) * 16
    for n, b in sorted(parts.items()):
        assert len(b) % 4 == 0
        table += struct.pack("<BBHHH", n, 0, (first + len(body)) // 16, len(b), binascii.crc_hqx(b, 0xFFFF))
        body += b.ljust(-(-len(b) // 16) * 16, b"\xff")
    # Whole sectors, and at the very end a checksum for the loader.
    extra = (b"BEOA" + stamp + bytes([len(parts), 0, 0, 0]) + table).ljust(first, b"\xff") + body
    extra = extra.ljust(-(-(len(extra) + 2) // 4096) * 4096 - 2, b"\xff")
    extra += binascii.crc_hqx(extra, 0xFFFF).to_bytes(2, "big")
    assert len(extra) <= ALL, f"the parts take {len(extra)} of {ALL} bytes in the memory chip"
    print(f"extra {len(extra)} bytes of {ALL}: " + ", ".join(f"part {n} takes {len(b)} of {ROOM}" for n, b in sorted(parts.items())))
if out:
    open(out, "wb").write(image)
    if len(sys.argv) > 3:
        open(sys.argv[3], "wb").write(extra)
    print("wrote", out)
