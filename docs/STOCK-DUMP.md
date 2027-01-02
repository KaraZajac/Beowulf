# Getting the factory firmware out

The goal is a complete copy of Baofeng's firmware, so that a radio can go back to stock. **It's reached for both boards,** and nobody needs a dump of `5RHNRF` with `V0.22` or of `5RHNRF B` with `V0.07` any more. This is how it was done, and
how it would be done with the next version. Neither was public when we looked ([2026-12-25](#is-it-online)).

**For `5RHNRF B` it's done since 2027-01-01, with way 4, by a user of Beowulf** ([the story](https://github.com/KaraZajac/Beowulf/issues/2)) with two radios that came out of the box. The second one got its data block back and runs, and the complete V0.07 went back on the first one and runs, too. It's in
[the same repository](https://github.com/KaraZajac/baofeng-5rhnrf-stock) as V0.22. In that radio's memory chip the letters, the start picture and the voice are the same as in Kara's, byte for byte. So only the firmware is different. Since 0.9.0 `loader/beowulf.py stock` and the page in the browser put it back, and take by themselves the one that fits.

**For `5RHNRF` it's done, 2026-12-27, with way 4.** Two radios with `V0.22` gave their part, and both were as before afterwards: the second one got its data block back, and the first one the complete
V0.22. The file isn't part of Beowulf, because it's Baofeng's. It has [a repository of its own](https://github.com/KaraZajac/baofeng-5rhnrf-stock), and [`loader/beowulf.py stock`](../loader/README.md#back-to-the-factory-firmware)
puts it on a radio.

| | Way | Gets | Costs |
|---|---|---|---|
| 1 | ID screen, both radios | Whether a dump is needed, and whether both have the same version | Nothing |
| 2 | Programming cable, both radios | Channels, settings, calibration | Nothing |
| 3 | Debug pins, one radio | All of it, if read protection is off | Nothing written, but that radio has to be opened |
| 4 | **Two radios, two dumpers** | **All of it, exact** | The first radio has no factory firmware until the complete file puts it back. The second one gets back what it gave, right away |

**Another version than V0.22?** For `5RHNRF`, V0.13 and V0.14 are in amoxu's collection:

```sh
python3 dumper/dump.py stock reference/Baofeng-UV-5RM-5RH-RE/factory_firmware/NRF_FD6818/5RH_NRF_Fangti_V0.14_231124.BF
```

puts V0.14 on a radio that has Beowulf, and the memory chip back as it was before, from the copy that the loader made. That works in the simulation, with the bootloader's real code; on a real radio nobody has
said yet that it does.

## 1. ID screen

Radio off, hold **8**, turn it on. If it says `5RHBK`, or `5RHNRF` without the B, factory files are published, though only old versions, and a dump is a matter of taste.

Way 4 needs the **same text and the same version** on both radios.

## 2. Programming cable

The factory firmware hands out channels, settings and the calibration. Radio on, on its normal
screen:

```sh
python3 loader/beowulf.py backup
```

It only asks for reading, and keeps a folder for each radio in `~/beowulf-backup`. **It has read two real radios with
`V0.22`** (2026-12-27, [what they showed](HARDWARE.md#two-real-radios)). If it finds nobody
although the plug is all the way in, there's k5njm's program, which has read a real `5RHNRFB-YP07`.
Give each radio its own file names, or the second copy replaces the first:

```sh
python3 reference/uv-5rm-research/firmware/source-changes/radio_read.py /dev/ttyUSB0 backup/ONE.img --cal backup/ONE-calibration.bin
```

It should print `ident ack: 06`. If it prints `50`, the plug isn't all the way in.

## 3. Debug pins

Everyone writes that this processor is read-protected. The evidence is mixed:

- amoxu wrote that protection was on. But the option bytes in amoxu's own dump of a real radio
  read `A5 5A`, which is the manual's value for protection **off**.
- Neither the bootloader nor any published factory firmware contains code that turns it on. It
  could only have been set when the chip was first programmed.

Checking costs nothing: a protected chip simply refuses to be read.

> **Never let a tool "unlock" the chip or "remove read protection".** That erases everything,
> bootloader included, and without it the radio takes in no firmware through the cable any more.

### What it takes

- An ST-LINK and three jumper wires. The small USB stick needs nothing more. The full-size box also
  wants its VREF pin on the radio's 3.3 V, and we don't know a good place for that yet.
- A small Phillips screwdriver, and tweezers or similar for the two ring nuts.
- Something to keep the wires on the pads: solder them, or use a 5-pin spring clip with 2.0 mm
  spacing. Without either, two wires can be held by hand; see below.
- Tape or a rubber band for the battery.

Only one of the two radios has to be opened.

### Opening it

![Opening the radio, and the five pads](img/open-radio.jpg)

The photos are [amoxu's](img/open-radio-LICENSE.txt), of a 2023 BK4819 board; yours may differ. The speaker wires were unsoldered
for the photo. The pads can be reached without that.

1. Note which side button is PTT; the switches on the board are in the same order. Radio off,
   battery and antenna off.
2. Pull off the knob, lift out the black plate, undo the two ring nuts.
3. Undo the two screws in the bottom corners, where the battery was.
4. Lift the metal back out of the front, bottom end first. The board and the screen come with it.
   Go slowly: the speaker wires and a flat ribbon still connect both halves. Open it like a book,
   with the side of the headset sockets as the spine.
5. The pads are next to the lower ribbon connector. They are about 2 mm long, 0.8 mm wide and
   2 mm apart.

### Connecting

| ST-LINK | Radio |
|---|---|
| GND | Pad 1 or 4, or the metal back |
| SWDIO | Pad 2 or 3 |
| SWCLK | The other one of the two |
| 3.3 V, 5 V, RST | Nothing |

Pads 2 and 3 are **probably** the debug pins: they go to the front-panel connector, and the
processor's debug pins also drive the red and green status lights there. The order isn't known.

By hand: clamp ground to the metal back, so only pads 2 and 3 are left to hold. Keep the wires away
from the battery contacts.

### Reading

1. From the project folder: `python3 tools/read_chip.py`. It waits for contact, so both hands are free.
2. Put the battery on the metal back **the way it normally sits**, and hold it there with tape.
3. Press the two side switches that are **not PTT** and turn the knob on. The screen stays black and
   the flashlight should come on: that's flash mode. Let go. The factory firmware would take the debug
   pins over for the lights; the bootloader leaves them alone. If the radio starts normally, turn it
   off and try again. Don't press PTT: there's no antenna on it.
4. Hold the wires on. The computer beeps when it's done.

| It says | Meaning |
|---|---|
| `Factory firmware: complete` | We have everything, in `backup/chip`, and the radio is unchanged |
| `Read protection is ON` | This way is closed. Nothing was changed. Go on with way 4 |
| `no answer from the radio yet` | Check ground and flash mode, then swap pads 2 and 3 |

It copies everything twice and starts over if the copies differ. The script runs in the real OpenOCD,
with a stand-in for the radio: it copies an open chip and stops at a protected one, or at any other
chip. `python3 dumper/join.py backup/chip backup/factory.BF` then makes the file for putting a radio
back to stock.

## 4. Two radios, two dumpers

A small program on the radio sends the processor's flash out of the programming port. It has to
sit somewhere, and whatever was there is lost. So each radio gives up a different part:

| | First radio | Second radio |
|---|---|---|
| Program | `dumper.BF` | `dumper2.BF` |
| Goes into | The first 1 KB of the firmware | The separate 4 KB data block |
| Still has | The other 59 KB, and the data block | The whole firmware |

The 59 KB that both dumps contain have to be identical. Then the complete file is the second radio's
firmware and the first one's data block.

The first radio's program starts because the bootloader starts whatever is at the beginning of the
firmware. The second one's starts because the factory firmware calls something in the data block
right after it starts, in all seven published versions, before it has touched the radio chip, the
memory chip or the display. The block is filled with instructions that do nothing and lead to the
dumper, so it doesn't matter where the call lands.

### Steps

`dump.py` does all of it, and decides what goes on which radio. The two look alike, and the wrong
program on the wrong one would cost the last copy. So it recognizes each radio by its calibration and, because
two radios can have the same one, by the list of channels that the factory firmware goes on with at every
start ([how](HARDWARE.md#two-real-radios)). After an interruption it asks for the tape, too: that can't look the same on both.

```sh
cd dumper
make                                              # once; needs clang. lld comes from the system or from firmware/build.sh
python3 dump.py                                   # with the first radio. Put tape on it
python3 rehearse.py ~/beowulf-backup/radio-.../firmware      # needs unicorn and capstone
python3 dump.py                                   # with the second radio, another day if you like
```

- **The first radio** has no working firmware afterwards. Beowulf may go on it at once.
- **The rehearsal** plays the second radio's step through on a simulated radio, with the bootloader,
  the firmware and the data block that the first real one has given. `dump.py` won't touch the second
  radio before.
- **The second radio** gives its part and gets the first one's data block back at once. Then it's as
  it was, every byte. If its part can't be read, it gets the data block back all the same.
- The complete file is then `~/beowulf-backup/factory.BF`. Give it a name that says what it is. The firmware is Baofeng's: whether you pass it on is up to you.

**Putting the first radio back to stock:** `python3 dump.py stock ~/beowulf-backup/factory.BF`. It says which board the
radio has, if it can see that, and asks whether the file is from the same kind: no factory firmware runs on the other one. If
Beowulf is on it, this puts the memory chip back first: the factory firmware has its letters where
Beowulf's lists are, and only Beowulf can write there.

**If anything breaks off:** the same command again, with the same radio, never with the other one.
The program knows where it was, and refuses the other radio.

| It says | Usually |
|---|---|
| `Nothing arrives` | Is the flashlight blinking? If not, turn the radio off and on. If it is, push the plug all the way in |
| `Let go of the two buttons` | The radio restarts so quickly that it finds them still held |
| `STOP HERE` | This bootloader erased more than it should. Leave both radios as they are |
| `The two parts don't make a whole` | The versions differ although the screens say the same. Both parts are kept |

### Simulated

`python3 test_dump.py` in `dumper/` (it needs `unicorn` and `capstone`) puts two simulated radios on a
table, with the real code of the published bootloader and of published factory firmwares. In all 25 cases
nothing is lost that shouldn't be:

| Case | Result |
|---|---|
| **The whole way**, with three different versions | The file is complete and exact, and both radios end up as they were, every byte |
| The same, with one byte in 2,000 disturbed | The same |
| The first radio had Beowulf meanwhile | `stock` puts back firmware, data block and memory chip |
| The first radio once more, or the other one after an interruption, or one in flash mode | Refused, nothing changed |
| Different versions, on the screens or only in the firmware | Refused, or both parts kept |
| Power cut, turned off, cable pulled out, at five moments | The next start goes on from there |
| A chip that doesn't let the second dumper read | No complete file, but the second radio is as it was |
| A bootloader that erases 4 KB, half of it, everything, or the data block | Noticed after the first radio. The second one stays as it is |

`python3 test_dumper.py CASE dumper.BF` tests the parts by themselves, with the two published flash
tools instead of our own code: 23 cases, among them all seven published firmwares both ways.

### Checked by reading

- The published bootloader erases one 1 KB sector per firmware block, and has no mass erase. It takes
  a file with only a data block. Its answer has the command first and then how it went. Both published
  flash tools look for errors in the wrong place, so they give up after a single damaged answer.
- Reference manual: sectors are 1 KB (5.1). A chip that has started from its own flash may read it
  although it's protected (5.5.1, table 5-5). Erasing any of the data block erases all of it (5.2.2). While
  protection is on, the first 4 KB, the bootloader, can't be erased (5.5.2).
- The dumpers don't write to flash, and touch neither the radio chip nor the memory chip. All 17
  registers they use, and their bits, are as in Artery's own register file.
- amoxu's dumper, which ran on a real UV-5RM, uses the same pin, clock and speed, and read the
  bootloader, the data block and the option bytes the same way. The data block was intact afterwards.

### What was open, and what two real radios said

- **Is our bootloader the published one?** Yes, byte for byte, although that one comes from a 2023 BK4819 board. It erased 1 KB for the one block, and nothing else.
- **Does a protected chip let code in the data block read the firmware?** Yes, as the manual says. Both radios are protected, and the second one gave all 64 KB.
- **Is the data block the same in every radio?** The firmware can't change it: it has no code that unlocks the flash. And there's nothing in it from this chip or its calibration.
- **Which keys?** The two small side keys are enough.

### With only one radio

Then the missing 1 KB has to be rebuilt: 820 of its 1,024 bytes are standard C library code, and the
rest is a table of addresses that point into the part we'd have.
[`dumper/rebuild_test.py`](../dumper/rebuild_test.py) tries this on published firmwares.

| Rebuilt | From | Code | Table of 51 addresses |
|---|---|---|---|
| NRF V0.13, BK V0.13, NRF V0.14 | Their closest relative | **All exact** | 43 exact; 8 lead to a different but identical empty routine |
| BK V0.11, BK V0.12 | BK V0.13 | 81 and 266 bytes wrong | No harmful errors |
| AT1846S V0.07 | BK V0.13 | 744 bytes wrong | 4 wrong |

So with a close relative the result does the same as the original, though not byte for byte.
Without one it takes work by hand and stays uncertain.

## Is it online?

Not in public, as far as a search on 2026-12-25 shows. Public factory files exist only for `5RHBK`
(V0.11 to V0.14), `5RHNRF` without the B (V0.13, V0.14) and the AT1846S version (V0.07), all from
2023. Even for plain `5RHNRF`, radios ship with V0.21 and V0.22, and those weren't public either.

| Looked at | Found |
|---|---|
| [Baofeng's own download server](https://baofeng.s3.amazonaws.com/), all 240 files | UV-5RM: programming software, manuals and certificates only. Firmware only for other radios |
| Distributors in Russia (baofeng.ru) and Ukraine (baofeng-ukraine.com.ua), Abbree | Programming software |
| GitHub: files, issues, attachments, forks | Only the files above. Several projects for this version say no factory file exists |
| kholdfuzion's archive, "all FW for 5RH Pro" | For the 5RH Pro, a different radio |
| Web searches in English, Chinese and Russian | Nothing for this version |

Not checked:

- [TIDRADIO's portal](https://walkietalkiesoftware.com/portal/index/software_detail/id/75.html), which
  has a page for the 5RM. The download needs an email address and a code. The title doesn't mention
  firmware, while others on the site do. TIDRADIO sold k5njm a `5RHNRFB-YP07`.
- The firmware thread on [4PDA](https://4pda.to/forum/index.php?showtopic=931233) (too many requests) and
  a [Hellocq thread](https://www.hellocq.net/forum/read.php?tid=376181) (timed out). A search summary
  says the second one has BK files.

The public files came from sellers who sent them to customers, so asking is the realistic way to get
one. A factory file contains its version label (`%sNRF` and `%sBK` in the known ones), so a file can be
checked for the right version before anybody flashes it.

## Looked at and dropped

- **A flaw in the factory programming port.** Judging by the published NRF V0.14 firmware, the
  read command doesn't check its length, but that only leaks about 190 bytes of working memory.
  The receive buffers are bounded.
- **The second protocol in the factory firmware**, with frames that begin with `A5`. It's for loading
  fonts and voices: it can erase and write the memory chip, and its read command does nothing.

## After a dump

A full restore file needs both parts: the firmware at `0x08001000` and the data block at
`0x1FFFE400`. The factory firmware also needs its letters in the memory chip, from `0x010000` on, where Beowulf has its lists. Only Beowulf can write there, so they go back before the firmware does. Since 0.9.0 the same goes for the picture it starts with and its voice, from `0x0C0000` to `0x14BFFF`: they were the same in all three copies of Kara's two radios, and police, fire and towns are there now.

Manual: [RM_AT32F421 V2.04](https://www.arterychip.com/download/RM/RM_AT32F421_EN_V2.04.pdf).
