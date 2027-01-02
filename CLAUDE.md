# Beowulf: for the agent that works on it

Kara's own firmware for the Baofeng UV-5RM, on Kestrel's base (GPL-3.0). What it is and what's decided: [docs/PLAN.md](docs/PLAN.md). Read that first, then
[docs/FIRST-RADIO.md](docs/FIRST-RADIO.md): what has been tried on real radios, and what hasn't.

## Where it stands (2027-01-01)

- **0.9.0 is the last release on GitHub** (Kara's yes of 2027-01-01, in the evening of the day of 0.8.0 and 0.8.1). She wants Beowulf to be for people who want to get into ham radio: it lets them listen, practice and learn, and the website says so first. **One of Kara's radios runs it since then,**
  put there with the loader. The other one had 0.4.0 the last we heard, since 2026-12-28. What's new since 0.6.0:
  - **Beeps of our own** ([docs/PLAN.md](docs/PLAN.md#the-keys)), in 0.8.0. A user wished for them, and Kara wanted ones that no other radio has: a start beep that only the owner hears, an end beep for everybody, four of each, and **none until somebody
    chooses one** (Kara). She has tried them on her radio. Nobody has measured what's on the air ([docs/FIRST-RADIO.md](docs/FIRST-RADIO.md#whats-open)): for that the HackRF's antenna has to come off, because a radio that sends beside it can destroy it.
  - **Two keys** ([docs/PLAN.md](docs/PLAN.md#the-keys)): blue is for one's favorites, up to eight: held, it puts a channel on the watch list, pressed, it shows the list, and pressed again it scans it. Orange opens the apps, and held it's frequency
    mode. Hearing directly is only in the options now, and the radio doesn't watch channels in the background any more: the scan does that. Kara: "It works well. I like it."
  - **What was called extras is called apps,** each with a picture (`firmware/core/src/ui/icons.txt` has the drawings and the order), and those for beginners come first: "First steps", fifteen small adventures that the radio ticks off by itself,
    "What do I say?", whose words stay on the screen while one talks, "Ham lingo", 80 words (`firmware/core/src/lingo.rs`), and the spelling alphabet ([docs/PLAN.md](docs/PLAN.md#the-screens)). Since 0.7.1
    "What do I say?" begins with a page that says that others will hear you, and on which channel (Kara): the talk button sends from every app, and a beginner could take it for a practice. [More like that](docs/IDEAS.md#for-somebodys-first-radio).
  - **In frequency mode it shows the tone or the code of whoever talks** (the tester's wish). On Kara's radio it was right for eight voices out of eight, after a repair ([docs/HARDWARE.md](docs/HARDWARE.md#finding-a-tone)).
  - **What the tester on the third radio found with 0.6.0 and a real P25 station** (2026-12-30): digital voices are louder, the noise at the end of a call is gone, and the NAC stands beside the group
    ([docs/P25.md](docs/P25.md#what-a-real-radio-did)). Ordinary voices were "oddly scratchy/muted" between words, more so if they're weak: that's measured and changed, too,
    and since 2026-12-31 stations with noise around them get a narrower filter ([docs/HARDWARE.md](docs/HARDWARE.md#what-the-plain-chip-does-to-a-voice)). Kara has heard it from the radio's own speaker, much better than before with some hiss left; the tester hasn't yet.
    Kara wants less hiss by better reception, not by quiet pauses.
- **A search for faults** (Kara, 2027-01-01: "looking for bugs, optimizing code, fixing those bugs"), **released as 0.8.1.** Four readers went through all of it, and a strict checker and a hundred simulated users besides. Some thirty faults are repaired, and each has a test that says
  what happened until 0.8.0 (`firmware/core/src/ui/tests/found.rs` has the radio's own). The worst ones:
  - **Both loaders, also the one online:** in flash mode a copy of *any* radio was enough to replace the firmware without a question. A board with a B could lose Baofeng's that way, for good. They always ask now. That's why it was released the same day.
  - After "Hear directly" a hidden radio and the short texts could send into a repeater. A key and the talk button at the same moment could send on the old channel. A search through the FM stations stood still after the weather.
  - The first call in P25 on a channel rattled, a weak one nearly always ([docs/P25.md](docs/P25.md#what-a-real-radio-did)).
  - With the squelch at 1 or 2 it may have stayed open after a station with noise around it. No radio has shown that, and nobody has tried it ([docs/FIRST-RADIO.md](docs/FIRST-RADIO.md#whats-open)).
- **What's new in 0.9.0** (2027-01-01). One of Kara's radios runs exactly this program:
  - **The search for FM stations goes from hill to hill** ([docs/HARDWARE.md](docs/HARDWARE.md#the-fm-chip)). It went by strength alone, and on Kara's desk 205 of 206 frequencies were strong enough. Now her radio stops 28 times on its way around the dial, and 21 of the 28 stations in its list are among them.
  - **Digital and ordinary calls are equally loud, wherever the knob is** (Kara: "can we make analog softer so they at least match across the board"). On 2027-01-01 she held the radio, the HackRF played the same sentences as FM and as P25, and the computer's microphone listened: 16 dB were between them. Now the radio chip's sound
    converter is off during a digital voice (+4 dB), ordinary voices have the volume 29 and not 55 (-11.5), and it's 0.6 dB ([docs/HARDWARE.md](docs/HARDWARE.md#how-loud-what-is)). "That price is fine, these radios get really loud." Before that, digital voices had got 3 dB louder below their peaks.
    Kara has also ordered an AIOC, a cable for the side jack with a sound card in it. It presses the talk button while its DTR is set and its RTS isn't, and our loaders touch neither.
  - **The storm alert doesn't fall for a beep any more.** A forecaster's beep of 0.7 seconds was enough for an alarm, if a look began with it. The test for that had only passed by luck: it tries every moment of a beep now.
  - **"Police & Fire"** ([docs/PLAN.md](docs/PLAN.md#police-and-fire), [docs/LISTS.md](docs/LISTS.md#police-fire-and-towns)) is group 8 now, where "Emergency" was. Kara: more "things around us", since the radio hears P25 and 800 MHz, and Baofeng's voices may go for it.
    35,443 stations come from the FCC's licenses, with their names (`lists/safety.py`, `lists/safety.pack`). They lie where the factory has its start picture and its voices, from `0x0C0000` to `0x14C000`. One picks who, not a frequency: the nearest come first, and the radio looks through all
    of a station's frequencies by itself, going by strength, 73 of them in half a second (`around.rs`, and `scan_on`, `answer` and `learn` in `ui/mod.rs`). Behind them are the channels that all rescuers share, and the emergency mode still begins there (`Book::shared`).
    **One of Kara's radios has it since the same day,**. It works there, and it showed what no test had found: a buzzing channel where the scan got stuck, and persons in the list. Whether it stays with a real call nobody knows yet ([docs/FIRST-RADIO.md](docs/FIRST-RADIO.md#whats-open)).
  - **The way back to Baofeng's firmware needs a third file since then,** the voices. Both loaders get it from [Kara's other repository](https://github.com/KaraZajac/baofeng-5rhnrf-stock). It's there since 2027-01-01, and so are the whole memory chips of both boards, as they were before Beowulf (Kara: "there is no actual user data, that is factory data from the chips").
- **"Where am I?"** (Kara, 2027-01-01: "RPS, radio positioning system"), [docs/POSITION.md](docs/POSITION.md), in no release yet: an app that finds the ZIP code by how strong the FM stations and weather stations come in. Its lime key is also on every question for a ZIP code. On 2027-01-02 it was 5.5 to 7.5 miles
  off on one of Kara's radios, three times in a row, at her desk. That radio has the version with a diary (`./build.sh --features diary`), which writes down what it hears, for her to take to other places. Release it if about half of those are within some 8 miles. With it came: the memory chip is read twice as fast, `us.pack` has
  1,900 towns and the large FM stations first, and the program has 276 bytes free. Its own part (19) is full, and so is `apps.pack`: no other app fits into the memory chip's place for them.
- **A picture over the cable** (`loader/beowulf.py screen`, `loader/beside.py`) makes the radio paint its whole screen anew. Whoever watches it sees that, and it isn't a fault. While the radio transmits it sends none.
- **Phase 2 only opens our own test signal.** It needs a real system's three numbers (WACN, system, NAC), and there's no way to type them in yet. That's still to do.
- **A third radio runs Beowulf since 2026-12-28, the first one that isn't Kara's.** A tester put it on with the page in the browser, over Baofeng's own firmware. It says `5RHNRF`, too, and got 0.4.0, in
  the morning, before 0.5.0 was out. "Everything worked perfectly", Kara passed on.
- **A fourth radio, and the first one with a B, runs 0.8.1 since 2027-01-01:** a user's, who has also given us Baofeng's V0.07 for that board, made with our dumper out of two new radios ([issue 2](https://github.com/KaraZajac/Beowulf/issues/2)). It's in [Kara's other repository](https://github.com/KaraZajac/baofeng-5rhnrf-stock) since then. It's only the firmware that's different:
  letters, start picture and voice are the same as in V0.22. Both loaders put it back since 0.9.0, by what the radio chip says it is. **Baofeng turns digital codes (DCS) around on that chip, and Beowulf doesn't:** one of them may be wrong, and that user has been asked (`ASKED` in `firmware/emu/test_same_as_factory.py`, which compares both boards with Baofeng's own firmware now).
- Kara has two radios. Both say `5RHNRF`, `V0.22`, `Factory`: the board **without** the B, radio chip FD6818. Beowulf fits both boards and asks the chip. **Kestrel doesn't fit Kara's.**
- **Both have the same calibration, byte for byte.** Programs that tell radios apart need more than that ([how](docs/HARDWARE.md#two-real-radios)).
- **The page in `install/` has updated both of Kara's radios, and put Beowulf on the tester's.** The way back worked from the page (`#back`)
  on one of Kara's radios on 2026-12-30; `loader/beowulf.py stock` has only met emulated ones.
  `TRIED` in `install/build.py` names what a real radio has been through, and the page says the rest itself. The last test before a new version goes online is `install/test_whole.py`.
- Baofeng's V0.22 never goes into this repository. It has [one of its own](https://github.com/KaraZajac/baofeng-5rhnrf-stock), which Kara wanted apart from Beowulf ([how it was made](docs/STOCK-DUMP.md)).
- **The program is full:** 276 bytes of its 60 KB are free since 2027-01-02, and the part that knows places (11) has 300 of its 6,400. A word that only an app or a setting needs belongs in `extra_words.rs`, which lies in the memory chip, not in `words.rs`. Digital voices (P25, [docs/P25.md](docs/P25.md)) had filled it to the last ten bytes, and since 2026-12-30 it's built for size as a whole (`firmware/build.sh`). A check that can't fail costs some ten bytes each: `of`, `to` and `some` in `firmware/core/src/p25/mod.rs` leave them out on the radio and look in the tests. What isn't needed all the time is fetched from the memory chip in parts (`firmware/core/src/extra.rs`, and how to add one is in
  `firmware/README.md`): the animation, all of the apps, and also the settings, the first questions and the lists of groups and channels, which Kara wanted out of the program to make room for them.
  Something small that's only needed for a moment, like those beeps, or whose frequency that is, is an **errand:** it's fetched into the lowest kilobyte of the stack, whatever part is there.
  The parts are a file of their own, `apps.pack` at `0x1E8000`, which both loaders write. Besides English there are fifteen languages. No voice.
- **beowulf.karazajac.io has 0.9.0** since 2027-01-01, with a page for the apps. Its installer is a copy in `site/public/installer/`, and gets a new version once that has passed every test, `install/test_whole.py` included. With a release
  `RELEASED` and `ON_RADIOS` in `site/src/lib/stage.js` get the new number, and `UNTRIED` there loses what a real radio has done meanwhile. Whatever is in `main` can go online at any time: so what the site says about a version that isn't out yet
  stays out of `main` until it is. The questions of the license exams have a file and a place of their own in the memory chip, `exams.pack` at `0x1B0000`, which both loaders write.
- [The plain chip's modem](docs/HARDWARE.md#the-modem) and [its SSB](docs/HARDWARE.md#ssb-and-morse) work on both radios since 0.4.0: a text went from one to the other, and its receipt back. Nobody has measured either.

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
npm, in any folder outside the project. Never build while a test runs: they use the same files. With a copy of the project for the tests one can do both, and all suites can run beside each other: `JOBS=7` says how many processes
each may have.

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
