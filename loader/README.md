# The loader

Puts Beowulf on the radio through a programming cable, and brings it up to date. **It has put Beowulf on two real radios
(2026-12-27), and updated both, without any buttons.** Channels from a file, `restore` and `stock` have only met simulated ones so far. On a real radio the way back has worked from [the page](../install/README.md).

```sh
python3 beowulf.py install             # the firmware, the apps, the lists, letters, languages and license questions; also for updates
python3 beowulf.py check               # what's on the radio
python3 beowulf.py channels FILE.csv   # adds channels from a CHIRP or RepeaterBook file to "Mine"; those that are there already stay as they are
python3 beowulf.py save FILE.csv       # writes the channels in "Mine" to such a file, never over one that's there
python3 beowulf.py backup              # copies everything the radio gives away, whichever firmware it has, and changes nothing
python3 beowulf.py restore FILE        # puts back what was where the lists are now, and the channels of that day; today's are kept in a file first
python3 beowulf.py screen FILE.png     # a picture of the radio's screen
python3 beowulf.py stock               # Baofeng's own firmware back: V0.22, or V0.07 if the radio says 5RHNRF B
```

[The page in `install/`](../install/README.md) does the same as `install` in the browser. **What changes here has to change in its `radio.js`**; both pass the same tests.

Linux and macOS need nothing but Python 3.9 or later. Windows also needs `pip install pyserial`. The cable is the one for Baofeng radios with
the two-pin plug (K1); the USB-C port on the battery only charges.

## What `install` does, in this order

1. **Copies what the factory firmware gives away:** channels, settings and the calibration from the factory. If the
   calibration doesn't look right in the copy, it stops.
2. **Asks what the radio's own screen says** (hold 8 while turning it on). Beowulf fits `5RHNRF` and `5RHNRFB`; on any other board it would neither hear nor
   talk.
3. **Asks for a yes.** On a `5RHNRF` the factory firmware can come back at any time, [see below](#back-to-the-factory-firmware). So it can
   on a `5RHNRFB`, since 0.9.0.
4. **Installs the firmware** and checks it on the radio.
5. **Copies the whole memory chip,** checks the copy, and compares the calibration with the one from before.
6. **Writes the large letters, the apps, the lists, the languages and the license questions,** only what's new, and checks them. The settings are among the apps. Until then the radio does with its small letters, and without all of that.

An update needs no questions and usually no buttons: the radio restarts into flash mode by itself.

Copies go to `beowulf-backup` in the home folder, in a folder for each radio, named after its calibration. Two radios can have the same one: then the second one's name ends in `-2`
([how they're told apart](../docs/HARDWARE.md#two-real-radios)). Nothing there is ever overwritten.

## Back to the factory firmware

`beowulf.py stock` puts Baofeng's firmware on a radio that has Beowulf, V0.22, or V0.07 if it's a board with a B, and in the memory chip the letters, the start picture and the voice that belong to it, because Beowulf's lists are in their place. Channels and calibration
stay as they are. It takes no copy of one's own, and no buttons.

**Messages and settings stay in the memory chip,** where Baofeng's firmware doesn't look. If the radio goes to somebody else, erase the messages first: "Apps", "Messages", the lime key.

All four files are Baofeng's, not part of Beowulf, so they're in [a repository of their own](https://github.com/KaraZajac/baofeng-5rhnrf-stock). The loader gets them once, checks that they're exactly
the ones it knows, and keeps them in `beowulf-backup`. First it asks the radio which chip is inside, and goes by that:
each of the two boards has a firmware of its own, and the letters and the voice are the same. In flash mode it can't see that, so it asks for the first line of the screen.

If it's interrupted while the letters go back, Beowulf is still there, only without its lists. If it's interrupted while the firmware is being replaced, hold both small buttons on the side while
turning the radio on. Start it again in both cases, and it goes on.

## Channels from a file

Before a channel is written, the ones that are there go into a file `channels-DATE.csv` in the radio's folder in `beowulf-backup`, and the loader says where. The radio writes 128 of them at a time, so if the power goes in that
moment, those are missing, and `channels` puts them back from that file.

A line that doesn't fit is left out, and the loader says why: a digital mode, a repeater on a band without any, a tone that no radio has, or one that the file promises and doesn't name. Nothing is guessed. It doesn't matter whether
the file has commas, semicolons or tabs, and which program saved it.

## If something goes wrong

Start it again. The part of the radio that takes in a firmware is never touched, so an interrupted installation can always be finished: hold both small
buttons on the side, orange and black, while turning the radio on. If only the lists were interrupted, the radio works without them.

In flash mode nobody can see which radio it is. So the program asks before it goes on: say `go on` if the radio was just getting Beowulf or had it before, and not if its factory firmware is still on it. Until 0.8.0 it didn't ask as soon
as it had a copy of any radio, and a board with a B, for which there was no way back then, could lose its factory firmware.

| It says | Usually |
|---|---|
| The computer hears only itself | the plug isn't all the way in; it takes some force |
| The radio doesn't answer | it's off, or not on its normal screen |
| I may not use /dev/ttyUSB0 | Linux wants permission; the message has the command |

A cable that makes the radio transmit as soon as it's plugged in is made for another radio. Unplug it.

## CHIRP

**Beowulf works with [CHIRP](https://chirpmyradio.com),** in both directions, tried on a real radio on 2026-12-28. It speaks the factory's language, and in CHIRP it's a **Baofeng 5RM**: download, edit, upload. The channels are
the ones in "Mine". Choose "5RM", not "UV-5RM Plus": that one speaks differently, and Beowulf doesn't answer it.

**CHIRP's Settings page stays empty or shows an error, and that does no harm.** It's made for the factory firmware. That one keeps its settings as a running list in the memory chip and hands out the newest entry; Beowulf hands out the list as it lies there, and CHIRP
can't read that. Beowulf doesn't use those settings and never writes there, whatever CHIRP sends. It has its own: hold the green key.

## Tests

```sh
python3 test_loader.py                 # two minutes; needs unicorn (pip install unicorn), and ../reference/get.sh once
CHIRP=/path/to/chirp python3 test_channels.py
```

`simulated.py` is a whole radio: the real code of the published bootloader, the real firmware file, and a stand-in for the factory firmware that answers as
a real 5RHNRFB-YP07 did ([k5njm's notes](https://github.com/k5njm/uv-5rm-research)). For two tests Baofeng's own code runs instead (`stock.py`). It showed that the
stand-in had been too kind: the real one goes into its computer mode at the letters `PR`, and then wants exactly the rest of its greeting. `test_loader.py`
installs, updates, pulls the cable, cuts the power
at bad moments, adds noise to the wire, says no, and brings the wrong radio. With `CHIRP` set to a copy of its source, CHIRP's own driver reads and
writes the simulated radio, and 4,000 random channels go through it and the loader both ways.

What only a real radio could show: its bootloader is the published one, byte for byte, although that came from an older board, and the cable is good. Once its
bootloader is copied, the tests can run with it: `BOOTLOADER=bootloader.bin python3 test_loader.py`.

## A radio and its emulated twin

```sh
python3 beside.py /dev/ttyUSB0 FOLDER      # needs unicorn, and a radio with the Beowulf from firmware/build
```

`beside.py` copies the radio's memory chip into an emulated one, presses the same keys on both, and compares 60 screens dot by dot, the radio chip's
registers and what was written down. What shows what's going on around the radio, such as the strength of a signal, it leaves out: a second twin hears a voice
everywhere, and where the two twins differ nothing is compared. FOLDER gets a picture of every screen with the differences in pink. It can't make the
radio transmit: the talk button isn't among the keys a computer can press.

How the radio and the loader talk is described in [`firmware/core/src/cable.rs`](../firmware/core/src/cable.rs).
