# The firmware

Beowulf for the Baofeng UV-5RM with the radio chip FD6818 or FD6818B (the screen says `5RHNRF` or `5RHNRFB` when it's turned on with 8 held). What it is and where it's going: [the plan](../docs/PLAN.md).
**It runs on real radios since 2026-12-27,** on three by now ([what has been tried there](../docs/FIRST-RADIO.md)).

## Build and test

```sh
./build.sh          # makes build/beowulf.bin; takes Linux on an ordinary PC, rustup, a C compiler and Python 3. The first run downloads Rust 1.100.1 into .toolchain/, about 1 GB, nothing outside this folder
./check.sh          # builds and runs every test; needs Python with unicorn (pip install unicorn), and ../reference/get.sh once
./check.sh voice    # only the emulator tests with "voice" in their name
./check.sh lint     # only Rust's strict checker; what it may not say stands in Cargo.toml
```

`PYTHON=/path/to/python ./check.sh` uses another Python.

## What's where

| Folder | What's in it |
|---|---|
| `core/` | Everything that isn't hardware: channels, codes, who may talk where, words, screens, keys, what's remembered. Runs and is tested on any computer |
| `src/` | The hardware around it. `main.rs` starts the chips and connects them to the screens |
| `emu/` | The emulated radio that runs the real firmware file, the tests with it, and `film.py`, which makes GIFs of it |
| `at32f421-pac/` | Names for the processor's registers |

What everything goes through:

- **Talking:** `core/src/rules.rs` hands out a permit, and `transmit` in `src/drivers/fd6818b.rs` is the only code that switches the
  transmitter on. It doesn't work without a permit.
- **The memory chip:** `src/memory.rs` is the only code that writes to it, and only from `0x14C000` on. The factory's settings and
  calibration can't be reached. A channel the owner wants to keep goes into a blank place among the channels, never over one that's there. Into that only the mark of the watch list is written, four bytes that the factory leaves blank. Only `core/src/ui/edit.rs` erases a sector with channels, and
  only when the whole new one is in a place of our own, with a mark: whenever the power goes, it's all of a change or nothing of it. Messages have their place at `0x1A0000`.
  A computer at the cable may write channels, lists, languages, the large letters, the license questions and the apps, and nothing else (`may_erase` in `core/src/cable.rs`).
- **What's fetched from the memory chip:** whatever isn't needed all the time lies in the memory chip, in parts of up to 6,400 bytes, and one of them at a time is fetched into the working memory when somebody wants it
  (`core/src/extra.rs`, `core/src/ui/extras.rs`, `extra.x`). That takes some 9 ms. They're compiled together with everything else, and call the rest like any other function does. The program calls a part
  through the table it begins with, its doors. Every function of a part says `link_section = ".extra1"`, or whatever its number is; closures and tables can't say that, so there are none. What a part
  remembers is in it, too (`room!`), and new whenever it's fetched. `./build.sh` asks the linker who refers to whom, and refuses a part that needs something out of another one: both run at the same place,
  so it would jump into the middle of itself. Then it makes `build/apps.pack` of them: a table of contents with the program's stamp, and then one behind the other. The radio doesn't run any that carry another stamp.
- **There are two kinds.** An app is opened by its owner from their list, which only has those that are in the memory chip. A screen of the program itself has a house: `Screen::house` says which part it
  lives in, and `at_home` fetches that whenever the screen is shown or gets a key and something else is there. So nobody notices. The settings live in `ui/settings.rs`, groups, channels and the bars in `ui/lists.rs`,
  and the first questions and places in `ui/area.rs`, which also looks around when the radio is turned on or gets to another place (`Ui::around`). What has to work without the memory chip stays in the program: the channel, talking, scanning, the emergency, notices, and the computer at the cable.
- **A part never fetches another one:** that would take its own place, and it would come back to something else. It says `wants`, or `done` after one of the first questions, and the program goes on from there (`goes_on`).
- **A new part** takes these steps: a name in `extra::Part` and its number in `Part::number`, a file in `core/src/ui/` with the five functions, a line in `Doors::of` and in the five functions
  below it, one each in `src/parts.rs` and `extra.x`, and the file's name in `MODULES` in `tools/elf2bin.py`. Its words go into `core/src/extra_words.rs`: they lie in the memory chip as well and cost the program nothing. An app also needs a line in `LIST` in
  `core/src/ui/extras.rs`, and at the same place a drawing of twelve by twelve dots in `core/src/ui/icons.txt`, under its name in `extra::Part`, in small letters. The same name goes into `APPS` in `page/player.js`, `WALK` in `loader/beside.py` counts the lines of the list, and the website
  wants a text in `site/src/lib/apps.js`. Something small better shares a part with another one, as "Find a transmitter" does with "Match a radio" (`two_open` and the four after it).
- **An errand** is something small that the main loop sends for now and then, such as our own beeps: up to 1,024 bytes, which are fetched in two milliseconds into the lowest kilobyte of the stack, run there once and are forgotten. Whatever part
  is in the other place stays. The stack only gets down there while the radio starts, and close to it while a digital voice is worked out, when there are no errands. Otherwise there are 1.7 KB between them, and the emulated radio complains
  if it's less than 0.6. So only the main loop sends for one, and not from deep inside. The one exception is who somebody in the list of police and fire is (`around::tell`): the book of channels asks that itself, with 1 KB left in the deepest place. Its functions
  say `link_section = ".errand17"`, with the number it has in `extra::Part`, it has one door at its beginning (`src/parts.rs`), and its own section in `extra.x`. It saves far more than words do: with the beeps the program got smaller than it had been without them.
- **The questions of the license exams** are in `exam/`, a text file for each exam, as the examiners wrote them, with their source. `core/src/exam.rs` packs them into `build/exams.pack` and unpacks one at a time on the
  radio. New questions, for General in July 2027, are a new text file and new dates in `FILES`: what somebody has practiced so far counts only for the questions it was made with, and nothing of the other exams gets lost.
- **First steps:** `core/src/ui/steps.rs`. While one of them is waiting for something, `Ui::goal` says what: somebody in a group, a scan that stops, an answer. The program only compares that when somebody is heard (`tick`), and opens
  the part again; what has been done is worked out in there, from who was heard, the owner's name, the channels and the letters of Morse. The other apps tick off what only they can know with `steps::mark`. Their bits are in the
  order of the list, for good. A new one goes to the end of it and needs three words and a picture of 16 by 16 dots.
- **What one says:** `core/src/ui/phrases.rs`, with the words in `phrases.txt`, a line for each page. It's the only part that also paints while somebody talks: `talk` notes in `Ui::reads` that somebody begins in here, and then the
  talking screen is its own (`draw`), and it's this part again afterwards. It's still in the working memory then, because only a beep is fetched while the radio sends, and that has a place of its own.
- **Ham lingo:** the words are in `core/src/lingo.rs`, a line for each: the term, how it's used, and what it means. Only the last one is translated, in the part `[ham lingo]` of each language. It's one text there, and the radio breaks it into at most
  three lines at the spaces; Japanese and Chinese have none, so a `/` says where the next line begins. The test wants the terms in the order of the alphabet.
- **Morse out of the radio:** `core/src/ui/keying.rs` says in every round whether the key is down, and `Radio::key`, behind that part's sixth door, makes a tone of it, on the air or in the speaker. `Ui::hides` is a radio that's
  hidden: the main loop leaves the transmitter's sound to the part then, and the display dark.
- **The QR code:** `core/src/qr.rs` makes the one kind this radio needs, 33 dots wide, and its test reads it like a phone, without knowing how it was made.
- **Digital voices (P25):** `core/src/p25/` makes a voice of the bits that the radio chip's modem hears, and `src/digital.rs` has the two interrupts that bring them, and the speaker's pin. How it works and why so is in
  [docs/P25.md](../docs/P25.md). `Radio::poll` notices that somebody begins, `Ui::lends` gives the place in the working memory if the screen itself doesn't live there, and `Status::digital` says to the scan and to the screen what it is. The
  program is always there, and what it needs besides (tables, the net's weights, what it remembers) is part 10. **While it's on nobody else may talk to the radio chip:** whoever does ends it first (`digital::halt`, in
  `read_reg` and `write_reg`), and the chip gets its usual speed back before anything else. The music chip hangs on the same wire, so the quick interrupt steps aside for it (`digital::aside`). `python3 tools/p25_net.py` trains the net
  again, and `python3 tools/p25_group.py` makes the table that finds out who's called. `python3 tools/position.py learn` makes what "Where am I?" goes by ([docs/POSITION.md](../docs/POSITION.md)), and `./build.sh --features diary` a version that writes down what it has heard at each place. `./build.sh --features lab` is only for tests on a real radio: a computer can look into its memory then, and `src/lab.rs` counts every gap in a voice and keeps the last words of the modem. It can't transmit, and it's silent until the computer asks for the sound. It goes to a folder of its own, `build-lab/`, and never into a release.
- **Finding a transmitter:** `core/src/ui/finder.rs` asks for the receiver in every round, and `Radio::trace`, behind that part's sixth door, does what it wants: a frequency, the speaker on or off, a beep. Everything that has to
  be decided is in the core, where the tests walk to a transmitter with six different receivers.
- **Short texts:** `core/src/ui/texts.rs` decides what goes out and when, and keeps what comes in. The chip's modem has a driver of its own, `src/modem.rs`, which lies in the same part, behind a sixth door that the main loop goes
  through in every round while the messages are open. A text sets `Ui::texting`, and that only asks for the transmitter: it comes with a permit or not at all. The questions around it are in the part with the small
  ones (`core/src/ui/asks.rs`), because this one is full to the last hundred bytes.
- **SSB and Morse:** `core/src/ui/sideband.rs` asks for the receiver in every round, and `Radio::sideband`, behind that part's sixth door, sets the chip up for it. `listen` puts everything back. `core/src/morse.rs` makes text of how
  strong the signal is, and its tests say how good it has to be.
- **The keys:** `look` in `src/keys.rs` reads them. Everything that takes longer than a few milliseconds calls it in between, or a quick finger is missed.
- **The cable:** its receiving wire is the talk button's, too. `button` in `src/radio.rs` doesn't believe the button while bytes arrive; without
  that, data can switch the transmitter on, and the tests show it.
- **Words:** the English ones are in `core/src/words.rs`, packed into the program, and in `core/src/extra_words.rs`, which lie in the memory chip. A word that only screens from there need belongs in the second file: that's how there was room for the tone of whoever talks. Then come all others in `languages/`, a text file for each language with the English beside every word. After a new or
  changed word run `python3 tools/languages.py`: it brings the files up to date and says what's to translate, and the tests don't pass before everything is, and fits. English is packed while compiling:
  the pairs of letters that turn up most are one byte each. `python3 tools/pairs.py` chooses the pairs again (`core/src/pairs.rs`), which is worth it after many new words.
- **A new language** is a file in `languages/`, begun with its name, its number, which it keeps for good, and its alphabet, and a line in `core/src/tongues.rs`. In here text isn't UTF-8: a letter is one byte,
  and what our fonts haven't got lies in the memory chip with the words, in every size (`core/src/letters.rs`). So the program doesn't grow. `tools/languages.py` draws those letters.
- **Letters:** the small font is in the program, the three large ones are in the memory chip (`core/src/font.rs`); `tools/make_fonts.py` makes both. `./build.sh` puts
  them behind the words of the parts, into `build/words.pack`, which the loader writes, and all languages into `build/languages.pack`. Without them, or with those of another version, the radio speaks
  English in small letters.
- **The transmitter without a finger:** `voice` in `core/src/ui/mod.rs` decides when a loud microphone counts as the talk button. It's off unless the owner
  switches it on, it goes through the same permit, and holding the red key ends it.

The lists of repeaters, airports and weather stations come from [lists/](../lists), their format is in [docs/LISTS.md](../docs/LISTS.md). The tests
of the lists need the plain tables, which [lists/README.md](../lists/README.md) says how to get; without them they are skipped.

## What the tests check

- **In the core:** every frequency from 18 to 1300 MHz with every kind of owner; every screen in all sixteen languages, painted bit by bit and
  compared with the same screen painted at once; three radios that text each other while up to two thirds of it get lost; six people who press anything at any time, 48,000 steps; a power cut at every moment of saving; every ZIP code, and what's near 1,000 of them,
  against a plain calculation.
- **In the emulated radio:** it listens before it paints; twelve keys a second, and none is lost; every channel and all 121 codes; every transmission's frequency, width, power and
  tone; the two-minute limit, a stuck button, an empty battery, a missing power table; the battery saver, the watch list and its scan, talking hands-free, and the
  loudest noise there is without it; the emergency mode, its light and alarm as Morse code, and that it's gone after turning off; FM stations, and calls that interrupt them; a weather station's alarm, and beeps that are none; touch tones, as a repeater's decoder hears them; short texts, also while somebody types, damaged ones, and what's left of the modem afterwards; a beacon's Morse, which has to turn up as text; the first start in four places, with
  the lists of the whole country; scanning, the busy view, frequency mode; finding out what another radio is set to; stations that are in no list; a drive
  to another city; random keys; noise, zeros and
  text on the cable; a memory chip full of garbage.
- **Against Kestrel:** both firmwares get the same channel, and every register of the FD6818B must be the same, listening, talking, and asleep.
- **With Kestrel:** its own firmware with its own Messages runs in a second emulated radio, and the two text each other (`emu/test_texts_with_kestrel.py`).
- **Against Baofeng:** the same for the FD6818, with what their own firmware for that board says to it (`emu/factory-5rhnrf.json`, written by `emu/factory.py`). What Beowulf does differently is
  in a list, each with its reason.

The emulated radio has the FD6818, as Kara's has. The tests that look at the chip closely run a second time on the FD6818B, and `CHIP=4829 emu/test_firmware.py` runs all of them there.

The emulated radio takes the time a real one takes: for the display's wire, the memory chip and waiting, and with `works=True` for the processor's own work, too. What it does millions of times,
the dots for the display and the time of the processor's work, is in C (`emu/fast.c`). The first test makes that with the computer's own C compiler, and without one Python does it, exactly as well and six times slower.
It sleeps as the manual says, and stops the test when a wake-up call could get lost. Its radio chip isn't too kind either: it needs its time for a level, a carrier
and a tone, hears nothing while it sleeps, and complains when somebody transmits before its supplies are steady, or, for the FD6818, writes to a register that neither Baofeng's firmware nor Quansheng's modem needs. The modem has room for eight words, and what isn't fetched in time is lost. The chip for FM stations takes its time to tune, and doesn't answer when it's off.

What an emulator can't show: sound, range, heat, and how the keys feel. For the rest, [`loader/beside.py`](../loader/README.md) compares a real radio with it.

## Whose work this is

GPL-3.0, see [LICENSE](LICENSE). Built on [UV-5RM-Kestrel](https://github.com/polystirenman/UV-5RM-Kestrel) 2.0 (GPL-3.0), which grew from
[UV-5RM-Radio-Mod](https://github.com/jakegarrett13-afk/UV-5RM-Radio-Mod) and
[bf-5rh-firmware-open](https://github.com/sophiel-meow/bf-5rh-firmware-open). From Kestrel: `at32f421-pac/`, `src/board`,
`src/drivers`, `src/hal`, how the keys are read, the way the chips are started, the squelch's timing, what the factory's calibration bytes mean,
`tools/elf2bin.py` and `emu/screen_emu.py`. The radio chip's driver is cut down and rearranged, the rest is as it was or nearly so.
Everything else was written for Beowulf.

The fonts are Departure Mono by Helena Zhang, Jersey by the Soft Type Project Authors and Silkscreen by the Silkscreen Project Authors. The Japanese, Chinese and Korean letters are from
Fusion Pixel by TakWolf and GNU Unifont by Roman Czyborra, Paul Hardy and others, and the larger Cyrillic ones from Unifont, too. All are under the SIL Open Font License 1.1. The files and
licenses are in [design/fonts](../design/fonts).
