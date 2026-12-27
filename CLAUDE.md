# Beowulf: for the agent that works on it

Kara's own firmware for the Baofeng UV-5RM, on Kestrel's base (GPL-3.0). What it is and what's decided: [docs/PLAN.md](docs/PLAN.md). Read that first, then
[docs/FIRST-RADIO.md](docs/FIRST-RADIO.md): that's the next step.

## Where it stands (2026-12-27)

- **Both of Kara's radios run Beowulf 0.1.0 since 2026-12-27.** What was tried there and what's open: [docs/FIRST-RADIO.md](docs/FIRST-RADIO.md).
- Kara has two radios. Both say `5RHNRF`, `V0.22`, `Factory`: the board **without** the B, radio chip FD6818. Beowulf fits both boards and asks the chip. **Kestrel doesn't fit Kara's.**
- **Both have the same calibration, byte for byte.** Programs that tell radios apart need more than that ([how](docs/HARDWARE.md#two-real-radios)).
- Kara has a programming cable, and the complete factory firmware V0.22 of these radios ([how](docs/STOCK-DUMP.md)). It never goes into the repository.
- 0.8 KB of the program's 61,440 bytes are free. The next big feature needs parts that are loaded from the memory chip.

## What only Kara decides

- **Nothing is written to a real radio before Kara says go,** in so many words, for that radio. `loader/beowulf.py backup` and `check` only read.
- The first flash is `loader/beowulf.py install`, which copies everything first. Never flash a dumper by hand, `dumper/dump.py` does that. Never let any tool "unlock" the chip or remove its
  protection: that erases it, bootloader included. The calibration at `0xF000` is never written.
- An update goes on a radio when Kara says so, too. One radio first, then the other.
- Nobody presses the talk button in the emergency mode for a test, and none without a license.
- Nothing goes public before Beowulf has run on a real radio. No forms, emails or requests in Kara's name.

## Rules

- Commit and push to `main` after every finished step, without asking (Kara, 2026-12-26). The repository is private.
- **Never write down where Kara lives,** not in files, tests, commits or requests to others. Seattle is the example. `channels/` stays out of the repository.
- The project had another name before 2026-12-26. It's never used here.
- Limits are defaults that the owner can override, not walls. The exceptions: aircraft and FM frequencies, a missing power table, and a radio chip nobody knows.
- The repeater list takes nothing from RepeaterBook, RadioReference, Feedline or a coordinator without their yes ([lists/README.md](lists/README.md)).
- On the radio: American spelling, short plain words, every new word in English and Spanish (`firmware/core/src/words.rs`).
- What changes in `loader/beowulf.py` has to change in `install/radio.js`, and the main loop in `firmware/src/main.rs` in `page/src/lib.rs`.

## Tests

`$PY` is a Python with `unicorn`, `capstone` and `pillow`: `python3 -m venv .venv && .venv/bin/pip install unicorn capstone pillow`. The browser tests need `playwright-core`, the page `binaryen`, both from
npm, in any folder outside the project. Never build while a test runs: they use the same files.

```sh
cd firmware && PYTHON=$PY ./check.sh             # builds, then everything about the firmware, two minutes; ./check.sh voice for some of it
cd loader && $PY test_loader.py                  # two minutes; test_channels.py needs CHIRP=/path/to/chirp
cd install && $PY test_install.py                # the same tests for the page's own loader; then test_pretend.mjs, test_page.mjs, test_firefox.mjs
cd dumper && $PY test_dump.py                    # a minute
cd page && BINARYEN=.../node_modules/.bin ./build.sh && PLAYWRIGHT=.../ node test_page.mjs FOLDER
```

- `firmware/emu/factory.py` runs Baofeng's own V0.14 for this board and writes down what it tells the radio chip. That's the best source there is; ask it before a forum. Kara's V0.22 runs there,
  too, from Kara's own folder.
- An emulator that's too kind hides faults. For every new access to the hardware, ask what the emulator makes easier than it is.
- Read a change once more before committing it, and look at the pictures. Both have found faults that no test had caught.

## How Kara likes it

The answer first, in short plain words. Small visible steps, no long silence. Pages and pictures have to look finished: look at them, on a phone, too. Kara isn't the tester. A question that needs a yes
stands alone at the end.
