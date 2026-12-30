#!/usr/bin/env bash
# Builds build/beowulf.bin, the firmware file, and what goes with it into the memory chip: build/apps.pack, the parts of the program that are fetched from there, build/words.pack, their words
# and the large letters,
# build/languages.pack, all languages with their letters, and build/exams.pack, the questions of the license exams. They belong together: a radio doesn't take what was made for another version, and speaks
# English in small letters.
#   ./build.sh --features lab     the version for tests on a real radio goes to build-lab. A computer can look into its memory, and it can't do everything, so it never belongs in a release: those are made of build.
set -euo pipefail
cd "$(dirname "$0")"
RUST=1.100.1
export RUSTUP_HOME="$PWD/.toolchain/rustup" CARGO_HOME="$PWD/.toolchain/cargo" CARGO_TARGET_DIR="$PWD/.toolchain/target"
if [ ! -d "$RUSTUP_HOME/toolchains/$RUST-x86_64-unknown-linux-gnu/lib/rustlib/thumbv7em-none-eabi" ]; then
    echo "getting Rust $RUST for the radio's processor, once"
    rustup toolchain install "$RUST" --profile minimal --target thumbv7em-none-eabi --no-self-update
fi
cargo "+$RUST" build --release --locked "$@"
OUT=build
[[ " $* " != *lab* ]] || OUT=build-lab
mkdir -p $OUT
python3 -I tools/elf2bin.py "$CARGO_TARGET_DIR/thumbv7em-none-eabi/release/beowulf" $OUT/beowulf.bin $OUT/apps.pack | grep -E "^(image|extra)"
cargo "+$RUST" run --quiet --locked -p beowulf-core --target x86_64-unknown-linux-gnu --features picture --example language -- "$PWD/$OUT/words.pack" "$PWD/$OUT/languages.pack" "$PWD/$OUT/exams.pack"
