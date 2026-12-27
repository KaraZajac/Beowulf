# Beowulf

**Beowulf gives your $40 radio the brains of a $500 one.** Free firmware for the **Baofeng UV-5RM** handheld radio.

**Status, 2026-12-27:** the firmware exists, and since today it runs on two real radios. Type a ZIP code and it knows the ham repeaters,
airports and weather stations around you, for the whole US and without a computer. Family radio has its codes, and it finds out
by itself which channel and code a friend's radio is on. It wanders through the bands and finds who's on the air, and asks for a new ZIP code when it seems to be
somewhere else. It can watch two channels, talk hands-free, and lets the receiver sleep while nobody is on the air. It plays the FM stations around you, by name, until a call comes in,
and wakes up when the weather station sends a storm warning. For hams it sends touch tones, and hears who's close enough to talk to without the repeater. Talking is behind a
switch and the licenses. In an emergency five quick taps on the flashlight's key, and a yes, sound an alarm and open every channel until the radio is turned off.
**What has been tried on real radios, and what hasn't:** [docs/FIRST-RADIO.md](docs/FIRST-RADIO.md).

- **The firmware:** [firmware/](firmware/README.md), how to build and test it
- **The loader:** [loader/](loader/README.md), puts it on the radio, copies everything first
- **The page that installs it:** [install/](install/README.md), the same right from the browser, with a pretend radio to try it on
- **A page to press it on:** [page/](page/README.md), the real screens and keys in a browser
- **What it will be, step by step:** [docs/PLAN.md](docs/PLAN.md)
- **Beside the factory firmware and other handhelds, up to $750:** [docs/COMPARISON.md](docs/COMPARISON.md), the sources of the chart on that page
- **The lists of the whole US in 0.6 megabytes:** [docs/LISTS.md](docs/LISTS.md)
- **The first real radio:** the list for that day, [docs/FIRST-RADIO.md](docs/FIRST-RADIO.md)
- **Copying the factory firmware off the radio:** [docs/STOCK-DUMP.md](docs/STOCK-DUMP.md)

![All screens](docs/img/screens.png)

**After a fresh clone:** `reference/get.sh`, then `firmware/build.sh`. The lists are in the repository as the radio takes them (`lists/us.pack`);
`python3 lists/build.py --get` makes new ones.

Chips, pins, memory maps and protocols are in [docs/HARDWARE.md](docs/HARDWARE.md).

## First: which radio is it?

Radios sold as "UV-5RM" have one of at least four different radio chips inside. With the
wrong firmware the radio starts, but it neither receives nor transmits. To check without
opening it: turn it off, hold **8**, turn it on, read the screen, turn it off again.

| Screen | Radio chip | Beowulf | Others |
|---|---|---|---|
| `5RHNRF`, no B. **Kara's says this, with `V0.22`** (photo, 2026-12-27) | FD6818 (calls itself `0x4819`, works like a BK4819) | **fits.** Set like Baofeng's own firmware for this board | [N8-K5Plus](https://github.com/dhartmann1979/N8-Baofeng-K5Plus) has a file for it, [tried on one with V0.22](https://github.com/dhartmann1979/N8-Baofeng-K5Plus/issues/2). [Radio-Mod for the PLUS](https://github.com/jakegarrett13-afk/UV-5RM-PLUS-Radio-Mod). Not Kestrel |
| `5RHNRFB-YP07`, or `5RHNRF B` with `V0.07` | FD6818B (`0x4829`, like a BK4829) | **fits.** Set like Kestrel | Kestrel, Radio-Mod |
| `5RHBK` | BK4819 | not yet. Baofeng's firmware sets it like the first one, so it could | Radio-Mod has an unmerged [build for it](https://github.com/jakegarrett13-afk/UV-5RM-Radio-Mod/pull/9) |
| Anything else | For example AT1846S, the "L" models | no | |

Beowulf asks the chip which one it is. One that it doesn't know never gets to transmit.

## The way back

**A radio that says `5RHNRF` can have its factory firmware back at any time:** `python3 loader/beowulf.py stock`, or the same in the browser ([how](loader/README.md#back-to-the-factory-firmware)). For
the board with a B it's a one-way street.

For boards that say `5RHNRF` two old factory versions are public, V0.13 and V0.14. The way back to V0.14 works in the simulation ([how](docs/STOCK-DUMP.md)). On a real radio the same way has worked with a complete V0.22, which isn't public.
For the FD6818B version there's nothing at all. Whether it can be copied off
the radio first is what [docs/STOCK-DUMP.md](docs/STOCK-DUMP.md) is about; try that before
flashing anything. According to both projects, an interrupted flash can be repeated, because
the part that does the flashing is never overwritten.

Two things the guides don't spell out, found by reading the code:

- **The first start erases** the settings, VFOs, FM presets and DTMF contacts. Channels stay.
- **The usual backup leaves out the calibration**: the radio's own factory power and squelch
  tables, at `0xF000` in the memory chip. The web flasher's backup reads the same ranges.
  Kestrel never writes there, but a mistake in our own firmware could. k5njm's version of the
  backup tool saves it, so step 2 uses that one.

### Flashing Kestrel, step by step

**Only for a radio that says `5RHNRFB`. Not for Kara's.** Beowulf has [its own loader](loader/README.md), which does all of this by itself. These are the steps for Kestrel.
Use the command line for the first one: the web flasher installs an app before the memory
chip can be copied. It needs Python with `pyserial`, a Baofeng programming cable and a full
battery. Run everything from this folder, one step at a time; `/dev/ttyUSB0` is the cable.
None of this has been run on a radio from here yet.

1. **Check the ID screen** (above).
2. **Back up the stock channels, settings and calibration**, with the radio on its main screen.
   This only reads.

   ```sh
   python3 reference/uv-5rm-research/firmware/source-changes/radio_read.py /dev/ttyUSB0 backup/stock.img --cal backup/calibration.bin
   ```

3. **Enter flash mode:** radio off, hold both small side buttons (not PTT), turn it on. The
   screen stays black. This asks if it's ready and writes nothing:

   ```sh
   python3 reference/UV-5RM-Kestrel/tools/bootloader_probe.py /dev/ttyUSB0
   ```

4. **Flash. This is the point of no return.**

   ```sh
   python3 reference/UV-5RM-Kestrel/tools/flash_bf.py reference/UV-5RM-Kestrel/release/firmware.BF /dev/ttyUSB0 43be980013fa0608
   ```

5. **Copy the whole memory chip before installing any app**, calibration included. Radio on
   its main screen; expect 5 to 15 minutes. It never overwrites an older copy.

   ```sh
   python3 reference/UV-5RM-Kestrel/tools/cps_tool.py /dev/ttyUSB0 dump 0 200000 backup/memory-chip.bin
   ```

6. **Install the apps**, Settings first and in slot 0. The full command is in Kestrel's
   [INSTALL.md](reference/UV-5RM-Kestrel/docs/INSTALL.md#4-install-the-apps).

## What's in `reference/`

Other people's projects. They aren't in this repository: **`reference/get.sh` fetches them**, each at the version Beowulf was written with. The tests
need them, and so do the steps for Kestrel above.

| Folder | What it is | Commit |
|---|---|---|
| [UV-5RM-Kestrel](https://github.com/polystirenman/UV-5RM-Kestrel) | Firmware 2.0 with 24 apps, an emulator, a CHIRP driver and the [web flasher](https://polystirenman.github.io/UV-5RM-Kestrel/web/) (`web/index.html`, same as the live page) | `010f67d` |
| [UV-5RM-Radio-Mod](https://github.com/jakegarrett13-afk/UV-5RM-Radio-Mod) | The firmware Kestrel grew from, with 12 apps for 9 slots, a simulator and a channel editor page | `dff3703` |
| [Baofeng-UV-5RM-5RH-RE](https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE) | amoxu's reverse engineering: a bootloader dump and factory files for other versions. Without its photos and flashing program | `cc03870` |
| [uv-5rm-research](https://github.com/k5njm/uv-5rm-research) | k5njm's fork of Radio-Mod, with notes from flashing a real `5RHNRFB-YP07` | `8c31e4c` |

Kestrel and Radio-Mod descend from [bf-5rh-firmware-open](https://github.com/sophiel-meow/bf-5rh-firmware-open).
There is also a [teardown of this version](https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE/issues/18).

## Why it's built on Kestrel

| | Kestrel 2.0 | Radio-Mod |
|---|---|---|
| Published firmware matches its source | **Yes, byte for byte** (Rust 1.100.1) | Not reproduced: Rust 1.97 to 1.100 all differ. Its author builds on Windows, which may be why |
| Testing without a radio | Emulator that runs the real firmware | Simulator for the apps only |
| Transmit out of the box | Off, and limited to the FCC plan; never in the airband | On, no limits |
| An app writing past the end of the memory chip | Refused | Allowed: it wraps round to the channels and the calibration |
| CHIRP | Own driver | No |
| Free space in the firmware | **152 bytes** | 1,364 bytes |

Against Kestrel: that free space, and it's young. It began on 17 December 2026 and has one
developer.

## Building and testing

Checked here on 2026-12-25, in a sandbox: Kestrel's firmware builds, its emulator runs, and
Radio-Mod's sample app `hello` builds and runs on Kestrel in the emulator.

- **Rust 1.100.1** with the `thumbv7em-none-eabi` target gives the published firmware exactly.
  1.99 and 1.101 also build it, but the bytes differ.
- **Packing apps** also needs `rust-objcopy`, `rust-nm`, `rust-size` and `rust-objdump`
  (cargo-binutils and the `llvm-tools` component). Kestrel's build guide leaves them out.
- **The emulator** needs the Python package `unicorn`. One screen takes seconds:

  ```sh
  cd reference/UV-5RM-Kestrel
  python3 tools/screenshots.py release/firmware.BF release/apps OUT_DIR "" main_single
  ```

## Traps in Kestrel

1. **The firmware is full.** Anything new belongs in an app, or something has to go. An app
   is up to four parts of 8 KB, loaded from the memory chip one at a time.
2. **One new variable in the firmware can break every installed app.** Apps are linked to a
   fixed address (`0x200001D0`) right behind the firmware's variables. The radio checks an
   app's interface hash and checksum, not that address. `check_app.py` does check it, so
   rebuild and reinstall all apps after changing the firmware.
3. **Some app functions do nothing.** They were emptied to save space, and an app that calls
   one still loads. The list is in [docs/HARDWARE.md](docs/HARDWARE.md#app-functions-that-do-nothing).
4. **Apps can reach all the hardware.** Band lock, "No TX" and the airband block only hold
   for apps that transmit through the firmware's `set_ptt`, so ours always should.

## Licence

The firmware is GPL-3.0, because Kestrel is. The repeater list is separate and will be free for everybody
([lists/](lists/README.md)).

## Open

- [x] What the radios' ID screens say: `5RHNRF`, `V0.22`, `Factory`, both (2026-12-27)
- [ ] A copy of the factory firmware ([docs/STOCK-DUMP.md](docs/STOCK-DUMP.md))
- [ ] All ideas: [docs/IDEAS.md](docs/IDEAS.md). **Not decided (Kara, 2026-12-26):** a radio
      the computer controls completely, voice and data included, like
      [Quansheng Dock](https://github.com/nicsure/QuanshengDock) does for the UV-K5.
      - Control, live spectrum and data can go over the programming cable. An app looks possible: it
        can take the serial port over with DMA (channel 3), which Kestrel doesn't use. Not proven yet.
      - Voice can't. The processor only measures the microphone level and the battery; received sound
        goes from the radio chip straight to the speaker amplifier. It takes a cable with audio, such
        as the [AIOC](https://github.com/skuep/AIOC): sound card, serial port and PTT in one, tested
        with Quansheng Dock on a UV-K5, not yet on this radio.
      - The radio has to stop transmitting by itself when the computer goes quiet.
- [ ] **Wanted (Kara, 2026-12-26): data from one radio to another**, sent to everyone listening or to one
      radio, from the computer or the keypad.
      - The radio chip has a modem: 1,200 baud, also 2,400 by its register list. That is roughly 100 to
        200 bytes a second. Kestrel's Messages app uses it for texts of up to 36 characters with receipts;
        Radio-Mod's TEXT has run between two real radios, at 450 baud.
      - To build: any data instead of short texts, big things in numbered pieces with the missing ones
        sent again, and the link to the computer.
      - US ham rules (47 CFR 97.113, 97.119): no encryption, no broadcasting to the public, station
        identification at least every 10 minutes.
