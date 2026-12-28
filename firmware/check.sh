#!/usr/bin/env bash
# Builds the firmware and runs every test: the screens and rules on the computer, the real firmware file in the emulated radio, and a
# comparison of the radio chip's registers with Kestrel's (FD6818B) and with those of Baofeng's own firmware (FD6818). Short texts go back and forth with Kestrel's own firmware.
#   ./check.sh            everything
#   ./check.sh voice      only the emulator tests with "voice" in their name
# PYTHON names a Python with unicorn (pip install unicorn).
set -euo pipefail
cd "$(dirname "$0")"
./build.sh
export RUSTUP_HOME="$PWD/.toolchain/rustup" CARGO_HOME="$PWD/.toolchain/cargo" CARGO_TARGET_DIR="$PWD/.toolchain/target"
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
fi
"${PYTHON:-python3}" emu/test_firmware.py "$@" || BAD=1
wait $CORE_TESTS && grep 'test result' build/core-tests.txt || { cat build/core-tests.txt; BAD=1; }
if [ $# = 0 ]; then
    wait $KESTREL && tail -1 build/same-as-kestrel.txt || { cat build/same-as-kestrel.txt; BAD=1; }
    wait $BAOFENG && tail -1 build/same-as-factory.txt || { cat build/same-as-factory.txt; BAD=1; }
    wait $TEXTS && tail -1 build/texts-with-kestrel.txt || { cat build/texts-with-kestrel.txt; BAD=1; }
fi
exit $BAD
