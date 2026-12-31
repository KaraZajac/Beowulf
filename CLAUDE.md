# Beowulf: for the agent that works on it

Kara's own firmware for the Baofeng UV-5RM, on Kestrel's base (GPL-3.0). What it is and what's decided: [docs/PLAN.md](docs/PLAN.md). Read that first, then
[docs/FIRST-RADIO.md](docs/FIRST-RADIO.md): what has been tried on real radios, and what hasn't.

## Where it stands (2026-12-30)

- **0.6.0 is the last release on GitHub** (Kara's yes of 2026-12-30, "with phase 2"): digital voices (P25, [docs/P25.md](docs/P25.md)), 800 and 900 MHz, all three ham exams. **One of Kara's radios runs it since then,** put there with
  the loader from the release's zip file. The other one had 0.4.0 the last we heard, since 2026-12-28.
- **Phase 2 only opens our own test signal.** It needs a real system's three numbers (WACN, system, NAC), and there's no way to type them in yet. That's the next step.
- **A third radio runs Beowulf since 2026-12-28, the first one that isn't Kara's.** A tester put it on with the page in the browser, over Baofeng's own firmware. It says `5RHNRF`, too, and got 0.4.0, in
  the morning, before 0.5.0 was out. "Everything worked perfectly", Kara passed on.
- Kara has two radios. Both say `5RHNRF`, `V0.22`, `Factory`: the board **without** the B, radio chip FD6818. Beowulf fits both boards and asks the chip. **Kestrel doesn't fit Kara's.**
- **Both have the same calibration, byte for byte.** Programs that tell radios apart need more than that ([how](docs/HARDWARE.md#two-real-radios)).
- **The page in `install/` has updated both of Kara's radios, and put Beowulf on the tester's.** The way back worked from the page (`#back`)
  on one of Kara's radios on 2026-12-30; `loader/beowulf.py stock` has only met emulated ones.
  `TRIED` in `install/build.py` names what a real radio has been through, and the page says the rest itself. The last test before a new version goes online is `install/test_whole.py`.
- Baofeng's V0.22 never goes into this repository. It has [one of its own](https://github.com/KaraZajac/baofeng-5rhnrf-stock), which Kara wanted apart from Beowulf ([how it was made](docs/STOCK-DUMP.md)).
- **Two keys do something else since 2026-12-31** (Kara's wish), in `main` and in no release yet ([docs/PLAN.md](docs/PLAN.md#the-keys)). Blue is for one's favorites, up to eight: held, it puts a channel on the watch list, pressed, it shows the
  list, and pressed again it scans it. "Mine" begins with them. Orange opens the extras, and held it's frequency mode. Hearing directly is only in the options now, and the radio doesn't watch channels in the background any more: the scan does that.
  One of Kara's radios has it since the same day. The website and the README get their words when a release has it: "Two channels" on `/features/`, all of `/keys/`, the front page with its button "Listen to two channels", and the chart.
  `site/src/scripts/keys.js` acts out what holding orange does, and that's something else then, too.
- **Also in `main` is what the tester on the third radio found with 0.6.0 and a real P25 station** (2026-12-30): digital voices are louder, the noise at the end of a call is gone, and the NAC stands beside the group
  ([docs/P25.md](docs/P25.md#what-a-real-radio-did)). Ordinary voices were "oddly scratchy/muted" between words, more so if they're weak: that's measured and changed, too,
  and since 2026-12-31 stations with noise around them get a narrower filter ([docs/HARDWARE.md](docs/HARDWARE.md#what-the-plain-chip-does-to-a-voice)). Kara has heard it from the radio's own speaker, much better than before with some hiss left; the tester hasn't yet. Kara wants less hiss by better reception, not by quiet pauses, and improvements before the next release.
- **Three small programs for somebody's first radio are in `main` since 2026-12-31** and in no release yet, the first three lines of the extras: "First steps", fifteen small adventures that the radio ticks off by itself, "What do I say?",
  whose words stay on the screen while one talks, and the spelling alphabet ([docs/PLAN.md](docs/PLAN.md#the-screens)). Kara wants more like that now, rather than work on the radio itself: [the list](docs/IDEAS.md#for-somebodys-first-radio).
  The same radio of Kara's has them, too. With the version that has them, the website's `EXTRAS` (`site/src/lib/stage.js`) begin with these three, and `EXAMPLES.band` in `site/src/scripts/home.js` goes down three more lines.
- **The program is nearly full again:** 0.3 of its 60 KB are free. Digital voices (P25, [docs/P25.md](docs/P25.md)) had filled it to the last ten bytes, and since 2026-12-30 it's built for size as a whole (`firmware/build.sh`). A check that can't fail costs some ten bytes each: `of`, `to` and `some` in `firmware/core/src/p25/mod.rs` leave them out on the radio and look in the tests. What isn't needed all the time is fetched from the memory chip in parts (`firmware/core/src/extra.rs`, and how to add one is in
  `firmware/README.md`): the animation, all of the extras, and now also the settings, the first questions and the lists of groups and channels, which Kara wanted out of the program to make room for them.
  The parts are a file of their own, `apps.pack` at `0x1E8000`, which both loaders write. Besides English there are fifteen languages. No voice.
- **The website and its installer have 0.6.0** since 2026-12-30. The front page, `/features/#digital` and the chart say what it does with digital voices and on 800 and 900 MHz, and the radio there acts it out with two made-up stations
  (`digital` and `secret` in `page/player.js`). The questions of the license exams have a file and a place of their own in the memory chip, `exams.pack` at `0x1B0000`, which both loaders write.
- [The plain chip's modem](docs/HARDWARE.md#the-modem) and [its SSB](docs/HARDWARE.md#ssb-and-morse) work on both radios since 0.4.0: a text went from one to the other, and its receipt back. Nobody has measured either. The installer on the
  website gets a new version once it has passed every test, `install/test_whole.py` included.

- `site/` is the website, beowulf.karazajac.io ([how a new version gets on it](site/README.md)). A push to `main` doesn't put it online: the server has a command of its own for that, which builds it from `main`
  and makes its ten other languages, too. Usually another session runs it; on 2026-12-30 this one did, because Kara asked for the new version. A sentence that's new or changed stands in the other
  languages in English until somebody translates it, and nothing does that by itself. So change several at once rather than one by one.

## What only Kara decides

- **Nothing is written to a real radio before Kara says go,** in so many words, for that radio. `loader/beowulf.py backup` and `check` only read.
- The first flash is `loader/beowulf.py install`, which copies everything first. Never flash a dumper by hand, `dumper/dump.py` does that. Never let any tool "unlock" the chip or remove its
  protection: that erases it, bootloader included. The calibration at `0xF000` is never written.
- An update goes on a radio when Kara says so, too. One radio first, then the other.
- Nobody presses the talk button in the emergency mode for a test, and none without a license.
- What goes public, and when. No forms, emails or requests in Kara's name.

## Rules

- Commit and push to `main` after every finished step, without asking (Kara, 2026-12-26). Before that, look through the change for private things: whatever is pushed may be read by everybody.
- **Nothing private about anybody,** such as where they live, in files, tests, commits or requests to others. Seattle is the example. `channels/` and `letters/` stay out of the repository.
- Limits are defaults that the owner can override, not walls. The exceptions: aircraft and FM frequencies, a missing power table, and a radio chip nobody knows.
- The repeater list takes nothing from RepeaterBook, RadioReference, Feedline or a coordinator without their yes ([lists/README.md](lists/README.md)).
- On the radio: American spelling, short plain words. Every new word goes into all languages (`firmware/languages`): `firmware/tools/languages.py` says which ones are missing.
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
- Kestrel's own firmware runs there, too, and texts with ours (`emu/test_texts_with_kestrel.py`, part of `check.sh`).
- Call signs in tests and pictures are ones that nobody can have: the letters after the digit begin with X, or are QRA to QUZ.
- An emulator that's too kind hides faults. For every new access to the hardware, ask what the emulator makes easier than it is.
- Read a change once more before committing it, and look at the pictures. Both have found faults that no test had caught.

## How Kara likes it

The answer first, in short plain words. Small visible steps, no long silence. Pages and pictures have to look finished: look at them, on a phone, too. Kara isn't the tester. A question that needs a yes
stands alone at the end.
