#!/usr/bin/env python3
"""The tables of Phase 2's voice for core/src/p25/two/half.rs, as the radio hears it: of each number only the bits it hears, and where it doesn't, the mean of what the others would be.

    python3 tools/p25_two_tables.py ambe3600x2450_const.h          # writes core/src/p25/two/tables.bin

The header is mbelib's (https://github.com/szechyjs/mbelib, ISC), which has them as the standard does. In tables.bin, one after the other: the pitch's logarithm at both ends of each of 15 groups
(i16, 2048ths of a power of two), the voice's sixteen groups of bands that are tones (a byte each), the 16 gains (i16), 256 x 3 and 16 x 4 strengths (i8, 64ths), the higher ones for the four blocks (16, 8, 1 and
1 rows of 4, i8), and for each count of harmonics from 9 to 56 how long its four blocks are, and half its logarithm (u8 x 4, i16).
"""
import re
import struct
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parents[1]


def table(src, name):
    m = re.search(r"const (?:float|int) %s((?:\[\d+\])+) = \{(.*?)\n?\};" % name, src, re.S)
    dims = [int(x) for x in re.findall(r"\[(\d+)\]", m[1])]
    body = re.sub(r"/\*.*?\*/|//[^\n]*", "", m[2], flags=re.S)
    return np.array([float(x) for x in re.findall(r"-?\d+\.?\d*(?:e-?\d+)?", body)]).reshape(dims)


def mean(t, k):
    """Each run of k rows becomes their mean: the bits that tell them apart aren't heard."""
    return t.reshape(-1, k, *t.shape[1:]).mean(1)


def main():
    src = Path(sys.argv[1]).read_text()
    out = Path(sys.argv[2]) if len(sys.argv) > 2 else HERE / "core/src/p25/two/tables.bin"
    w0, vuv, dg, p24, p58 = (table(src, n) for n in ("AmbeW0table", "AmbeVuv", "AmbeDg", "AmbePRBA24", "AmbePRBA58"))
    hoc = [table(src, "AmbeHOCb%d" % i) for i in (5, 6, 7, 8)]
    lm = table(src, "AmbeLmprbl").astype(int)
    log = np.log2(w0[:120]).reshape(15, 8)
    i16 = lambda v: np.round(np.asarray(v) * 2048).astype("<i2").tobytes()
    i8 = lambda v: np.clip(np.round(np.asarray(v) * 64), -127, 127).astype(np.int8).tobytes()
    b = i16(np.stack([log[:, 7], log[:, 0]], 1))                                         # 60
    b += bytes(int("".join(str(int(x)) for x in row), 2) for row in vuv[::2])            # 16: the low bit of b1 isn't heard
    b += i16(mean(dg, 2))                                                                # 32
    b += i8(mean(p24, 2)) + i8(mean(p58, 8))                                             # 768 + 64
    b += i8(mean(hoc[0], 2)) + i8(mean(hoc[1], 2)) + i8(mean(hoc[2], 16)) + i8(mean(hoc[3], 8))   # 64 + 32 + 4 + 4
    b += bytes(lm[9:57].ravel().tolist()) + i16(.5 * np.log2(np.arange(9, 57)))          # 192 + 96
    out.write_bytes(b)
    print(f"{out.name}: {len(b)} bytes")


if __name__ == "__main__":
    main()
