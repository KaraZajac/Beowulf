#!/usr/bin/env bash
# Builds build/beowulf.bin, the firmware file, and build/words.pack, the Spanish words and the large letters for its memory chip. The two belong together: a
# radio doesn't take words or letters that were made for another version, and speaks English in small ones. build/es.lang are the Spanish words alone.
# The compiler lives in .toolchain/ next to this file, one fixed version, so nothing on the computer is changed and everybody gets the
# same bytes. The first run downloads it.
set -euo pipefail
cd "$(dirname "$0")"
RUST=1.100.1
export RUSTUP_HOME="$PWD/.toolchain/rustup" CARGO_HOME="$PWD/.toolchain/cargo" CARGO_TARGET_DIR="$PWD/.toolchain/target"
if [ ! -d "$RUSTUP_HOME/toolchains/$RUST-x86_64-unknown-linux-gnu/lib/rustlib/thumbv7em-none-eabi" ]; then
    echo "getting Rust $RUST for the radio's processor, once"
    rustup toolchain install "$RUST" --profile minimal --target thumbv7em-none-eabi --no-self-update
fi
cargo "+$RUST" build --release --locked "$@"
mkdir -p build
python3 -I tools/elf2bin.py "$CARGO_TARGET_DIR/thumbv7em-none-eabi/release/beowulf" build/beowulf.bin | grep image
cargo "+$RUST" run --quiet --locked -p beowulf-core --target x86_64-unknown-linux-gnu --features picture --example language -- es "$PWD/build/es.lang" "$PWD/build/words.pack"
