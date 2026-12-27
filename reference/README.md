# Other people's projects

Beowulf is built on the first one and has learned from the others. They aren't in this repository: **`reference/get.sh` fetches them**, each at the version Beowulf was written with. The firmware can be
built without them. Its tests need them, because they run Baofeng's published bootloader and firmwares and compare Beowulf with Kestrel.

| Folder | What it is | Commit |
|---|---|---|
| [UV-5RM-Kestrel](https://github.com/polystirenman/UV-5RM-Kestrel) | Firmware 2.0 with 24 apps, an emulator, a CHIRP driver and a [web flasher](https://polystirenman.github.io/UV-5RM-Kestrel/web/) | `010f67d` |
| [UV-5RM-Radio-Mod](https://github.com/jakegarrett13-afk/UV-5RM-Radio-Mod) | The firmware Kestrel grew from, with 12 apps for 9 slots, a simulator and a channel editor | `dff3703` |
| [Baofeng-UV-5RM-5RH-RE](https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE) | amoxu's reverse engineering: a bootloader dump, and factory files for other versions | `cc03870` |
| [uv-5rm-research](https://github.com/k5njm/uv-5rm-research) | k5njm's fork of Radio-Mod, with notes from flashing a real `5RHNRFB-YP07` | `8c31e4c` |

Kestrel and Radio-Mod descend from [bf-5rh-firmware-open](https://github.com/sophiel-meow/bf-5rh-firmware-open). There's also a
[teardown of the version with a B](https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE/issues/18).

## Other firmware for the board without a B

[N8-K5Plus](https://github.com/dhartmann1979/N8-Baofeng-K5Plus) has a file for `5RHNRF`, [tried on one with V0.22](https://github.com/dhartmann1979/N8-Baofeng-K5Plus/issues/2).
[UV-5RM-PLUS-Radio-Mod](https://github.com/jakegarrett13-afk/UV-5RM-PLUS-Radio-Mod) is made for a UV-5RM Plus that says `5RHNRF`. Kestrel and Radio-Mod are only for boards with a B. For `5RHBK`, Radio-Mod
has an unmerged [build](https://github.com/jakegarrett13-afk/UV-5RM-Radio-Mod/pull/9).

## Why Beowulf is built on Kestrel

As of 2026-12-25:

| | Kestrel 2.0 | Radio-Mod |
|---|---|---|
| The published firmware can be built from its source | **yes, byte for byte** (Rust 1.100.1) | not with Rust 1.97 to 1.100 on Linux |
| Testing without a radio | an emulator that runs the real firmware | a simulator for the apps |
| Transmits out of the box | no, and later only within the FCC's plan, never among aircraft | yes, without limits |
| An app that writes past the end of the memory chip | is refused | gets to the channels and the calibration |
| CHIRP | a driver of its own | no |
| Room left for the program | 152 bytes | 1,364 bytes |

What Beowulf took from it, and what it changed, is in [firmware/README.md](../firmware/README.md#whose-work-this-is).

## Good to know about Kestrel

- **Its firmware is full.** Something new belongs in an app: up to four parts of 8 KB, loaded from the memory chip one at a time.
- **One new variable in the firmware can break every installed app.** Apps are linked to a fixed address (`0x200001D0`), right behind the firmware's variables. The radio checks an app's interface hash and
  its checksum, not that address. `check_app.py` does.
- **Some functions for apps do nothing.** They were emptied to save room, and an app that calls one still loads: [the list](../docs/HARDWARE.md#app-functions-that-do-nothing).
- **Apps can reach all the hardware.** Band lock and "No TX" only hold for apps that transmit through the firmware's `set_ptt`.
- **Its usual backup leaves out the calibration**, the factory's tables for power and squelch at `0xF000` in the memory chip. k5njm's version of the backup program saves it, and so does Beowulf's loader.
