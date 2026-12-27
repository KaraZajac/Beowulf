#!/usr/bin/env python3
"""Can the 1 KB that the dumper overwrites be rebuilt? A blind test on published firmwares.

  python3 rebuild_test.py

It drops the first 1 KB of one factory firmware, rebuilds it from a different version and from the
rest of the first one, and compares the result with the original. Needs the Python package capstone
and the clone in ../reference.
"""
import glob
import os
import struct

from capstone import *
from capstone.arm import *

FILES = os.path.dirname(os.path.dirname(os.path.abspath(__file__))) + "/reference/Baofeng-UV-5RM-5RH-RE/factory_firmware"
BASE, KB = 0x08001000, 0x08001400
md = Cs(CS_ARCH_ARM, CS_MODE_THUMB | CS_MODE_MCLASS)
md.detail = True


def crypt(data):
    """The .BF scrambling; the same operation both ways."""
    n, out = -(-len(data) // 1024), bytearray()
    for i in range(n):
        block = data[i * 1024:(i + 1) * 1024]
        if 2 <= i < n - 2 and i % 3:
            key = b"KDHT" if i % 3 == 1 else b"RBGI"
            block = bytes(v if v in (0, 255, key[j % 4], key[j % 4] ^ 255) else v ^ key[j % 4] for j, v in enumerate(block))
        out += block
    return bytes(out)


def load(name):
    """(application, data block) of a published factory file."""
    raw = open(glob.glob(f"{FILES}/*/{name}.BF")[0], "rb").read()
    _, n1, n2 = struct.unpack_from(">BLL", raw)
    return crypt(raw[16:16 + n1]), crypt(raw[16 + n1:16 + n1 + n2])


def bl_target(h1, h2, at):
    if h1 & 0xF800 != 0xF000 or h2 & 0xC000 not in (0xC000, 0x8000) or not h2 & 0x1000: return None
    s, j1, j2 = h1 >> 10 & 1, h2 >> 13 & 1, h2 >> 11 & 1
    if h2 & 0xC000 == 0x8000 and not h2 & 0x1000: return None
    off = (s << 24) | ((1 ^ j1 ^ s) << 23) | ((1 ^ j2 ^ s) << 22) | (h1 & 0x3FF) << 12 | (h2 & 0x7FF) << 1
    return at + 4 + (off - (1 << 25) if s else off)
def callers(app, data):
    """Addresses inside the first 1 KB that the rest of the firmware calls, with how often."""
    n = {}
    for blob, base, start in ((app, BASE, 0x400), (data, 0x1FFFE400, 0)):
        for i in range(start, len(blob) - 9, 2):
            h1, h2 = struct.unpack_from("<HH", blob, i); t = bl_target(h1, h2, base + i)
            if t is None and h1 & 0xFBF0 == 0xF240:                       # movw ip / movt ip / bx ip
                h3, h4 = struct.unpack_from("<HH", blob, i + 4)
                if h3 & 0xFBF0 == 0xF2C0 and h2 & 0x0F00 == 0x0C00 and h4 & 0x0F00 == 0x0C00:
                    im = lambda a, b: (a & 15) << 12 | (a >> 10 & 1) << 11 | (b >> 12 & 7) << 8 | b & 255
                    t = (im(h3, h4) << 16 | im(h1, h2)) & ~1
            if t is not None and BASE + 0xCC <= t < KB: n[t] = n.get(t, 0) + 1
    return n
def walk(app, entries):
    """Disassemble the first 1 KB from its entry points. Returns instructions and literal words."""
    w = lambda a: struct.unpack_from("<I", app, a - BASE)[0]
    ins, lits, todo = {}, {}, list(entries)
    while todo:
        a = todo.pop()
        while BASE <= a < KB and a not in ins:
            i = next(md.disasm(app[a - BASE:a - BASE + 4], a, 1), None)
            if i is None: break
            ins[a] = i
            if i.id == ARM_INS_LDR and len(i.operands) == 2 and i.operands[1].type == ARM_OP_MEM and i.operands[1].mem.base == ARM_REG_PC:
                la = ((a + 4) & ~3) + i.operands[1].mem.disp; lits[la] = w(la)
            if i.id in (ARM_INS_BL, ARM_INS_B, ARM_INS_CBZ, ARM_INS_CBNZ) and i.operands[-1].type == ARM_OP_IMM:
                todo.append(i.operands[-1].imm)
                if i.id == ARM_INS_B and i.cc in (ARM_CC_AL, ARM_CC_INVALID): break
            if i.id == ARM_INS_BX or (i.id == ARM_INS_POP and "pc" in i.op_str) or (i.id == ARM_INS_LDR and i.op_str.startswith("pc")): break
            a += i.size
    return ins, lits

ISADDR = lambda v: BASE <= v & ~1 < 0x08010000 or 0x1FFFE400 <= v & ~1 < 0x1FFFF400 or 0x20000000 <= v < 0x20004000
def part(fw, a):
    app, data = fw
    return (app, BASE) if a >> 24 == 8 else (data, 0x1FFFE400)
def signature(fw, a, n=80):
    """The routine's bytes at a; None where a number depends on where things were placed."""
    blob, base = part(fw, a); o = a - base; b = list(blob[o:o + n]); i = 0
    while i + 4 <= len(b):
        h1, h2 = struct.unpack_from("<HH", blob, o + i)
        if bl_target(h1, h2, 0) is not None or h1 & 0xFB70 == 0xF240: b[i:i+4] = [None] * 4; i += 4; continue
        i += 4 if h1 >> 11 in (0x1D, 0x1E, 0x1F) else 2
    for i in range(-o % 4, len(b) - 3, 4):
        if ISADDR(struct.unpack_from("<I", blob, o + i)[0]): b[i:i+4] = [None] * 4
    end = next((i + 2 for i in range(0, len(b) - 1, 2) if b[i:i+2] in ([0x70, 0x47], [0xFE, 0xE7]) ), None)
    return b[:end] if end and end <= 6 else b
def locate(P, a, T):
    """Where the routine at a in P sits in T. Looks only at T's bytes after the first 1 KB."""
    sig = signature(P, a & ~1); known = [i for i, v in enumerate(sig) if v is not None]
    blob, base = part(T, a); lo = 0x400 if base == BASE else 0; best = {}
    # Try every run of known bytes near the start as a search key; judge a place by how far it agrees from the start.
    for i in known[:40]:
        j = i
        while j < len(sig) and sig[j] is not None and j - i < 8: j += 1
        if j - i < min(4, len(sig)): continue
        key = bytes(sig[i:j]); at = blob.find(key, lo)
        while at >= 0:
            s = at - i
            if s >= lo and s % 2 == 0 and s not in best:
                best[s] = next((n for n, k in enumerate(known) if s + k >= len(blob) or blob[s + k] != sig[k]), len(known))
            at = blob.find(key, at + 1)
    if not best: return None, 0, 0, len(known)
    n = max(best.values()); top = sorted(s for s, v in best.items() if v == n)
    return base + top[0] | a & 1, n, len(top), len(known)
def scatter(app):
    """The start-up copy table: two 16-byte rows (from, to RAM start, size, routine), (…, next address, size, routine)."""
    for i in range(0x400, len(app) - 31, 4):
        r = struct.unpack_from("<8I", app, i)
        if r[1] == 0x20000000 and r[5] == r[1] + r[2] and 0 < r[2] < 0x4000 and r[5] + r[6] <= 0x20004000: return BASE + i, r[5] + r[6]
def rebuild(P, rest):
    new = bytearray(P[0][:0x400]); notes = []
    put = lambda a, v: new.__setitem__(slice(a - BASE, a - BASE + 4), struct.pack("<I", v))
    vec = struct.unpack("<51I", P[0][:0xCC]); table, sp = scatter(rest[0]); ptable, _ = scatter(P[0])
    cache = {}
    def move(a, what):
        if a not in cache:
            cache[a] = locate(P, a, rest); t, score, same, n = cache[a]
            if same != 1 or score < min(n, 16): notes.append(f"{what}: agrees for {score} of {n} bytes, {same} equal places")
        return cache[a][0] or a
    put(BASE, sp)
    for i, v in enumerate(vec[1:], 1):
        if v and not BASE <= v < KB: put(BASE + 4 * i, move(v, f"interrupt {i}"))
    c = callers(P[0], P[1]); ins, lits = walk(P[0], sorted(set(c) | {v & ~1 for v in vec[1:] if BASE <= v < KB} | {BASE + 0xCC}))
    for a, v in lits.items():
        if v == vec[0]: put(a, sp)
        elif v in (ptable, ptable + 32): put(a, table + v - ptable)
        elif ISADDR(v) and not BASE <= v < KB: put(a, move(v, f"address at {a:#x}"))
    for a, i in ins.items():
        if i.id in (ARM_INS_BL, ARM_INS_B) and i.size == 4 and not BASE <= i.operands[-1].imm < KB:
            off = (move(i.operands[-1].imm, f"call at {a:#x}") - a - 4) & 0x1FFFFFF; s = off >> 24
            h1 = 0xF000 | s << 10 | off >> 12 & 0x3FF; h2 = struct.unpack_from("<H", new, a - BASE + 2)[0] & 0xD000 | (1 ^ s ^ off >> 23 & 1) << 13 | (1 ^ s ^ off >> 22 & 1) << 11 | off >> 1 & 0x7FF
            new[a - BASE:a - BASE + 4] = struct.pack("<HH", h1, h2)
    return bytes(new), notes


def kind(fw, a):
    """What an interrupt entry leads to: an empty routine, an endless loop, or real code."""
    blob, base = part(fw, a)
    return {"7047": "returns", "fee7": "stops"}.get(blob[(a & ~1) - base:][:2].hex(), "real code")


PAIRS = [("5RH_NRF_V0.13_231121", "5RH_BK_V0.13_231120"), ("5RH_BK_V0.13_231120", "5RH_NRF_V0.13_231121"),
         ("5RH_NRF_Fangti_V0.14_231124", "5RH_BK_V0.14_231123"), ("5RH_BK_Fangti_V0.12_231027", "5RH_BK_V0.13_231120"),
         ("5RH_BK_Fangti_V0.11_231006", "5RH_BK_V0.13_231120"), ("5RH_AT1846S_V0.07_FangtiBlueBG_230918", "5RH_BK_V0.13_231120")]
if __name__ == "__main__":
    for t, p in PAIRS:
        T, P = load(t), load(p)
        truth, rest = T[0][:0x400], (b"\0" * 0x400 + T[0][0x400:], T[1])   # the rebuild never sees `truth`
        new, _ = rebuild(P, rest)
        entry = lambda fw, i: struct.unpack_from("<I", fw, 4 * i)[0]
        wrong = [i for i in range(51) if entry(new, i) != entry(truth, i)]
        harmless = [i for i in wrong if kind(T, entry(new, i)) == kind(T, entry(truth, i)) != "real code"]
        code = sum(x != y for x, y in zip(new[0xCC:], truth[0xCC:]))
        fits = T[0][0x400:0x40A] == P[0][0x400:0x40A]           # visible without knowing the truth
        print(f"{t} from {p}")
        print(f"   code wrong: {code} of 820 bytes | table: {51 - len(wrong)} of 51 exact, {len(harmless)} differ without effect, "
              f"{len(wrong) - len(harmless)} wrong | the versions fit together: {'yes' if fits else 'no'}")
