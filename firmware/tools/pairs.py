#!/usr/bin/env python3
"""Finds the pairs of letters that save the most room in the English words, and writes them to core/src/pairs.rs.

    python3 tools/pairs.py        run it again when many words have changed; with old pairs everything still works, it's only a little larger

Each pair becomes one byte from 128 on, and later pairs may be made of earlier ones. The compiler packs the words with them (core/src/words.rs), the radio
unpacks them when it's turned on.
"""
import collections
import pathlib
import re

CORE = pathlib.Path(__file__).resolve().parent.parent / "core/src"
source = (CORE / "words.rs").read_text()
words = [w.replace('\\"', '"') for w in re.findall(r'^    \w+ +(?:HEAD|BODY|NAME) +\d+ +"((?:[^"\\]|\\.)*)";', source, re.M)]
assert len(words) > 100, "the table of words looks different"
text = b"".join(w.encode() + b"\0" for w in words)
assert max(text) < 128
codes, pairs = list(text), []
while len(pairs) < 128:
    count, i = collections.Counter(), 0
    while i < len(codes) - 1:
        count[codes[i], codes[i + 1]] += 1
        # "ooo" has only one pair "oo".
        i += 2 if codes[i:i + 3] == [codes[i]] * 3 else 1
    pair = max(count, key=lambda p: (count[p], p))
    out, i = [], 0
    while i < len(codes):
        hit = tuple(codes[i:i + 2]) == pair
        out.append(128 + len(pairs) if hit else codes[i])
        i += 1 + hit
    codes = out
    pairs.append(pair)
rows = "\n".join("    " + " ".join(f"[{a}, {b}]," for a, b in pairs[i:i + 12]) for i in range(0, 128, 12))
(CORE / "pairs.rs").write_text(f"//! Written by tools/pairs.py. Pairs of letters that are often side by side in the English words; from 128 on it's an earlier pair.\n\n"
                               f"#[rustfmt::skip]\npub const PAIRS: [[u8; 2]; 128] = [\n{rows}\n];\n")
print(f"{len(words)} words, {len(text)} bytes: {len(codes)} packed and {2 * len(pairs)} for the pairs")
