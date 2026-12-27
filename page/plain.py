"""Makes the program wasm2js has written ready for the page: plain.py FROM TO

wasm2js reads `HEAP32[f()]` from the old memory if f() makes the memory grow. So this one has all its memory from the start: growing only counts.
The result is one function, `beowulfRadio()`, that returns what WebAssembly's `instance.exports` would.
"""
import re
import sys

s = open(sys.argv[1]).read()


def sub(pattern, new, count=1):
    global s
    s, n = re.subn(pattern, lambda _: new, s, count=0, flags=re.DOTALL)
    assert n == count, f"{pattern}: found {n} times"


pages = int(re.search(r"new ArrayBuffer\((\d+)\)", s)[1]) // 65_536
sub(r"var buffer = new ArrayBuffer\(\d+\);", f"var pages = {pages}, buffer = new ArrayBuffer(16777216);")
sub(r"function __wasm_memory_size\(\) \{.*?\n ?\}", "function __wasm_memory_size() {\n  return pages;\n }")
sub(r"function __wasm_memory_grow\(pagesToAdd\) \{.*?\n ?\}(?=\n)", "function __wasm_memory_grow(more) {\n  var were = pages;\n  if (pages + more > 256) return -1;\n  pages += more;\n  return were;\n }")
sub(r"var retasmFunc = asmFunc\(\{\s*\}\);.*", "function beowulfRadio() { return asmFunc({}); }\n")
assert "import " not in s[:200] and "export " not in s
open(sys.argv[2], "w").write(s)
