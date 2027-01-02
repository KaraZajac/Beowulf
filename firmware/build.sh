#!/usr/bin/env bash
# Builds build/beowulf.bin, the firmware file, and what goes with it into the memory chip: build/apps.pack, the parts of the program that are fetched from there, build/words.pack, their words
# and the large letters,
# build/languages.pack, all languages with their letters, and build/exams.pack, the questions of the license exams. They belong together: a radio doesn't take what was made for another version, and speaks
# English in small letters.
#   ./build.sh --features lab     the version for tests on a real radio goes to build-lab. A computer can look into its memory, and it can't do everything, so it never belongs in a release: those are made of build.
#   ./build.sh --features diary   the version that writes down what "Where am I?" has heard goes to build-diary (src/diary.rs). Not for a release either.
#   ./build.sh --no-default-features     the one without Phase 2 of the digital voices (docs/P25.md) goes to build-one: 2.7 KB more room, and nothing else is different.
set -euo pipefail
cd "$(dirname "$0")"
RUST=1.100.1
OUT=build
[[ " $* " != *no-default-features* ]] || OUT=build-one
[[ " $* " != *lab* ]] || OUT=build-lab
[[ " $* " != *diary* ]] || OUT=build-diary
export RUSTUP_HOME="$PWD/.toolchain/rustup" CARGO_HOME="$PWD/.toolchain/cargo" CARGO_TARGET_DIR="$PWD/.toolchain/target${OUT#build}"
if [ ! -d "$RUSTUP_HOME/toolchains/$RUST-x86_64-unknown-linux-gnu/lib/rustlib/src/rust/library" ]; then
    echo "getting Rust $RUST and the sources of its library, once"
    rustup toolchain install "$RUST" --profile minimal --component rust-src --no-self-update
fi
# Three things make the program 3.8 KB smaller (2026-12-30). Rust's own library is compiled along with it, for size. There are no frame pointers: only a debugger reads them, and they take a register from every function.
# thumbv7em-none-eabi.json is Rust's own description of this processor without them. And a panic is a single instruction that the processor doesn't know (`panic` in .cargo/config.toml): that ends in `HardFault`
# (src/main.rs), which restarts the radio. Rust calls all of this unstable and wants to be asked for it. Its version is fixed here, so it's always the same.
RUSTC_BOOTSTRAP=1 cargo "+$RUST" build --release --locked -Zbuild-std=core -Zbuild-std-features=optimize_for_size -Zjson-target-spec --target thumbv7em-none-eabi.json "$@"
mkdir -p $OUT
python3 -I tools/elf2bin.py "$CARGO_TARGET_DIR/thumbv7em-none-eabi/release/beowulf" $OUT/beowulf.bin $OUT/apps.pack | grep -E "^(image|extra)"
cargo "+$RUST" run --quiet --locked -p beowulf-core --target x86_64-unknown-linux-gnu --features picture --example language -- "$PWD/$OUT/words.pack" "$PWD/$OUT/languages.pack" "$PWD/$OUT/exams.pack"
