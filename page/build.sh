#!/usr/bin/env bash
# Makes the page: build/index.html with radio.js, plain.js, lists.js, player.js and beside.js beside it. The website (site/) has copies of these, taken when a version is out.
# Uses the firmware's own compiler. plain.js, the same program as JavaScript for browsers that don't run the first, needs wasm-opt and wasm2js from
# binaryen (npm install binaryen); BINARYEN names the folder they're in. The lists come from lists/build.py and lists/safety.py, the languages from firmware/build.sh.
set -euo pipefail
cd "$(dirname "$0")"
T="$PWD/../firmware/.toolchain"
export RUSTUP_HOME="$T/rustup" CARGO_HOME="$T/cargo" CARGO_TARGET_DIR="$T/target"
[ -d "$RUSTUP_HOME/toolchains/1.100.1-x86_64-unknown-linux-gnu/lib/rustlib/wasm32-unknown-unknown" ] || rustup target add wasm32-unknown-unknown --toolchain 1.100.1
# No names of this computer's folders in the program.
export RUSTFLAGS="--remap-path-prefix=$(realpath "$PWD/..")=beowulf --remap-path-prefix=$CARGO_HOME=cargo"
env -u RUSTFLAGS ../firmware/build.sh > /dev/null  # for the languages and the license questions
cargo +1.100.1 build --release --locked --target wasm32-unknown-unknown
mkdir -p build
cp "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/beowulf_page.wasm" build/radio.wasm
B="${BINARYEN:-node_modules/.bin}"
"$B/wasm-opt" build/radio.wasm --all-features -Oz -o build/small.wasm
"$B/wasm-opt" build/radio.wasm --all-features -Oz --alignment-lowering -o build/aligned.wasm
"$B/wasm2js" build/aligned.wasm --all-features -Oz -o build/raw.js
python3 -I plain.py build/raw.js build/plain.js
python3 -I - <<'PY'
import base64, json, pathlib, re, sys
sys.path.insert(0, "../install")
from build import count
b = pathlib.Path("build")
numbers = {"en": 0} | {f.stem: int(re.search(r"^number: (\d+)$", f.read_text(), re.M)[1]) for f in sorted(pathlib.Path("../firmware/languages").glob("??.txt"))}
pack = lambda name, f: f'window.{name} = "{base64.b64encode(pathlib.Path(f).read_bytes()).decode()}";\n'
(b / "radio.js").write_text("// Beowulf's core, built from firmware/core and page/src. GPL-3.0.\n" + pack("BEOWULF", b / "small.wasm"))
(b / "lists.js").write_text("// The lists of ZIP codes, repeaters, airports and weather stations, the one of police, fire and towns (docs/LISTS.md), all languages with their letters, and the questions of the license exams.\n" + pack("LISTS", "../lists/us.pack") + pack("SAFETY", "../lists/safety.pack") + pack("LANGUAGES", "../firmware/build/languages.pack") + pack("EXAMS", "../firmware/build/exams.pack")
    + "// The numbers they have for the radio (language() in its program).\n" + f"window.LANGUAGE_NUMBERS = {json.dumps(numbers)};\n")
def fill(name, pieces):
    text = pathlib.Path(name).read_text()
    for old, new in pieces.items():
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    return text
n, read = count(pathlib.Path("../lists/us.pack").read_bytes()), lambda name: pathlib.Path(name).read_text().rstrip("\n")
(b / "index.html").write_text(fill("page.html", {"/*RADIO.CSS*/": read("radio.css"), "/*BESIDE.CSS*/": read("beside.css"), "<!--RADIO.HTML-->": read("radio.html")}))
(b / "beside.js").write_text(fill("beside.js", {"/*REPEATERS*/0": str(n["repeaters"]), "/*AIRPORTS*/0": str(n["airports"])}))
(b / "player.js").write_text(pathlib.Path("player.js").read_text())
for f in ("index.html", "radio.js", "plain.js", "lists.js", "player.js", "beside.js"):
    print(f, (b / f).stat().st_size, "bytes")
PY
rm build/small.wasm build/aligned.wasm build/raw.js
