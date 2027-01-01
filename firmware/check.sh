#!/usr/bin/env bash
# Builds the firmware and runs every test: the screens and rules on the computer, the real firmware file in the emulated radio, and a
# comparison of the radio chip's registers with Kestrel's (FD6818B) and with those of Baofeng's own firmware (FD6818). Short texts go back and forth with Kestrel's own firmware.
#   ./check.sh            everything
#   ./check.sh voice      only the emulator tests with "voice" in their name
#   ./check.sh lint       only Rust's strict checker, clippy. It has to be silent: the rules that don't count here stand in Cargo.toml, each with its reason
# PYTHON names a Python with unicorn (pip install unicorn).
set -euo pipefail
cd "$(dirname "$0")"
if [ "${1:-}" != lint ]; then ./build.sh; fi
export RUSTUP_HOME="$PWD/.toolchain/rustup" CARGO_HOME="$PWD/.toolchain/cargo" CARGO_TARGET_DIR="$PWD/.toolchain/target"
# The core for the computer, with its tests and examples, and then all of it for the radio, built as build.sh does it.
lint() {
    export CARGO_TARGET_DIR="$PWD/.toolchain/lint"
    rustup component add clippy --toolchain 1.100.1 2>/dev/null
    cargo +1.100.1 clippy --quiet --locked -p beowulf-core --target x86_64-unknown-linux-gnu --features picture --lib --tests --examples -- -D warnings &&
        RUSTC_BOOTSTRAP=1 cargo +1.100.1 clippy --quiet --release --locked -p beowulf -Zbuild-std=core -Zbuild-std-features=optimize_for_size -Zjson-target-spec --target thumbv7em-none-eabi.json -- -D warnings &&
        echo "clippy has nothing to say"
}
if [ "${1:-}" = lint ]; then
    lint
    exit
fi
CORE=(--quiet --locked -p beowulf-core --target x86_64-unknown-linux-gnu)
export PICTURES="$PWD/build"
cargo +1.100.1 run "${CORE[@]}" --features picture --example screens -- --raw "$PICTURES"
cargo +1.100.1 test "${CORE[@]}" --lib --tests >build/core-tests.txt 2>&1 &
CORE_TESTS=$!
BAD=0
if [ $# = 0 ]; then
    "${PYTHON:-python3}" emu/test_same_as_kestrel.py >build/same-as-kestrel.txt 2>&1 &
    KESTREL=$!
    "${PYTHON:-python3}" emu/test_same_as_factory.py >build/same-as-factory.txt 2>&1 &
    BAOFENG=$!
    "${PYTHON:-python3}" emu/test_texts_with_kestrel.py >build/texts-with-kestrel.txt 2>&1 &
    TEXTS=$!
    lint >build/lint.txt 2>&1 &
    LINT=$!
fi
"${PYTHON:-python3}" emu/test_firmware.py "$@" || BAD=1
wait $CORE_TESTS && grep 'test result' build/core-tests.txt || { cat build/core-tests.txt; BAD=1; }
if [ $# = 0 ]; then
    wait $KESTREL && tail -1 build/same-as-kestrel.txt || { cat build/same-as-kestrel.txt; BAD=1; }
    wait $BAOFENG && tail -1 build/same-as-factory.txt || { cat build/same-as-factory.txt; BAD=1; }
    wait $TEXTS && tail -1 build/texts-with-kestrel.txt || { cat build/texts-with-kestrel.txt; BAD=1; }
    wait $LINT && tail -1 build/lint.txt || { cat build/lint.txt; BAD=1; }
fi
exit $BAD
