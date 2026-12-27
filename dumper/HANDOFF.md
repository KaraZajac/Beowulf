# UV-5RM flash dumper: handoff notes (Dec 25, 2026)

> **Update, Dec 26:** the emulator test below is done and passes (`test_dumper.py`). The untried idea at
> the end works too: `dumper2.BF` goes into the data block of a second radio, and `join.py` puts both
> dumps together. Since the evening, `dump.py` does all of it and keeps the two radios apart; don't
> flash the dumpers by hand any more. The current plan is in [docs/STOCK-DUMP.md](../docs/STOCK-DUMP.md).

**Goal:** get Baofeng's factory firmware out of a UV-5RM, so flashing custom firmware such as Kestrel
stops being one-way. No factory image is known for the board Kestrel supports.

## Status

| Piece | State |
|---|---|
| `dumper.c`, `dumper.ld`, `Makefile`, `make_bf.py` | Builds with clang 18: 466 bytes. **Never run**, in an emulator or on a radio |
| `capture.py` | Compiles. **Never run on any data** |
| Emulator test | Not written yet. It's the next step |

**Don't flash the dumper onto a radio until the emulator test passes.** Flashing it is one-way: the radio
stops being stock at that moment. Use a spare. The ready-made `.BF` is left out on purpose; `make` builds it.

Fedora: `sudo dnf install clang lld llvm make python3-pyserial`, and `pip install unicorn` for the emulator.

## The radio

A UV-5RM in a clear case. The board inside isn't known yet. To check: radio off, hold 8, turn it on, read the screen.

| Screen | Board |
|---|---|
| `5RHNRF B` + `V0.07`, or `5RHNRFB-YP07` | Kestrel fits. No factory image is known, so the dumper is worth it |
| `5RHNRF` (no B) | UV-5RM Plus board. Has its own mod: jakegarrett13-afk/UV-5RM-PLUS-Radio-Mod |
| `5RHBK`, or a yellow BK sticker under the battery | Kestrel doesn't fit. Factory files are published in amoxu's repo |

## How the dumper works

1. The bootloader erases one 1 KB sector for each 1 KB block it receives.
2. So one block, holding the dumper, should cost only the first 1 KB of factory firmware.
3. The dumper starts at the next boot and sends the flash out of the programming port in a loop, at 115200.
   The flashlight blinks while it runs. It never writes flash or touches the radio chip.
4. `capture.py` only listens. It needs two identical good copies of every block.

Frame: `A5 5A`, address (u32 LE), length (u32 LE), data, CRC-32 (zlib) of everything after `A5 5A`.
Sent: 0x08000000 (64 KB, twice), 0x1FFFE400 (4 KB), 0x1FFFF7E0 (32 bytes), 0x1FFFF800 (512 bytes).

To flash the `.BF`, use `tools/flash_bf.py` from Kestrel, unmodified. Its checks accept a one-block file.

## Bootloader facts

From disassembling `reverse_engineering/dumped_btldr.bin` in amoxu's repo (sha256 `e10de0195506f308...`).
**It came from a 2023 BK board. The bootloader on a `5RHNRF B` board may differ.**

- Frame: `AA cmd arg lenHi lenLo data crcHi crcLo EF`. CRC-16, polynomial 0x1021, start 0, over cmd to data.
  A frame ends after about 10 ms of silence.
- Commands: `01` handshake, `04` block count, `03` one 1 KB block, `05` switch to the data block area, `45` end and reset.
- Blocks must come in order from 0, so block 0 can't be skipped.
- Block handler at 0x080007A4. It erases one sector when the offset is a multiple of 1 KB. No mass erase found.
- No signature check and no read command.
- It boots the application if `[0x08001000] & 0x2FFE0000 == 0x20000000`, then jumps to `[0x08001004]` with interrupts off.
- Both side buttons at power-on enter flash mode. So does `AA 42 00 00 00 83 F4 EF` sent within about 200 ms of power-on.
- Blocks 0, 1 and the last two are plain. Others are XORed with `KDHT` (index % 3 == 1) or `RBGI` (== 2),
  skipping bytes that are 00, FF, the key byte or its inverse.
- PF6 is the power latch and stays low in flash mode, so the knob cuts power. PF7 is the flashlight.

## Processor: AT32F421C8T7

64 KB flash (4 KB bootloader, 60 KB application), 16 KB RAM, 1 KB sectors. The serial port is USART1 on PA9 and PA10.
PA10 is also PTT. Artery's SVD is in Kestrel at `firmware/at32f421-pac/svd/`.

amoxu's bootloader dumper ran on a real UV-5RM with the same port setup (8 MHz internal clock, divider 69),
and shows that code in main flash can read protected flash.

## After a dump

- Factory firmware has **two** parts: the application, and a data block at 0x1FFFE400 (1.1 to 2.1 KB in the
  published files). The block holds code too. A full restore image needs both.
- The missing 1 KB is the vector table and startup code. In the published BK V0.13 and NRF V0.13 files it differs
  by 57 of 1024 bytes, so rebuilding it by comparison looks possible.
- Keep the dump as a personal backup. Baofeng's firmware is copyrighted.

## Next steps

1. Emulator test with Unicorn: load the published bootloader, a decoded factory file as a stand-in, and the data block.
   Run Kestrel's `flash_bf.py` and `capture.py` unmodified against a fake `serial` module. Check that:
   - only the first 1 KB of the application changed
   - the bootloader starts the dumper, and the dump matches byte for byte
   - Kestrel can still be flashed afterwards
2. Test `capture.py` with noise, missing bytes, a mid-stream start and an all-FF flash.
3. Before any real flash, on stock firmware: k5njm's `firmware/source-changes/radio_read.py PORT OUT.img --cal CAL.bin`
   saves the channels, settings and calibration. Kestrel's web flasher skips calibration.
4. Do the hold-8 check. Then try it on a spare radio.

**Untried idea for a complete image:** command `05` writes only the data block area. A dumper placed there would leave
all 60 KB of the application intact, and run when the factory firmware calls into that area. It costs the data block
instead, which a first dump would already have saved. That needs two spare radios on the same firmware version.
Not checked: whether the factory firmware calls that area at startup.

## Repos read

| Repo | Commit |
|---|---|
| github.com/polystirenman/UV-5RM-Kestrel (v1.1.7) | d94412b |
| github.com/jakegarrett13-afk/UV-5RM-Radio-Mod | dff3703 |
| github.com/k5njm/uv-5rm-research | 8c31e4c |
| github.com/amoxu/Baofeng-UV-5RM-5RH-RE | cc03870 |

## Other findings, from reading code only

- Kestrel's core has 264 bytes free, so new features have to be apps.
- Kestrel's repeater finder uses European offsets: `PLANS` in `firmware/apps/rptfind/src/logic.rs`. US needs 144-148 MHz
  and +/-5 MHz on 70 cm. The band lists are `LISTS` in `firmware/apps/bandscan/src/main.rs`.
- Radio Mod's main screen never passes a channel's narrow setting to the radio chip (`push_watching_config` in
  `side_ops.rs`). Kestrel fixed the same bug in v1.1.7.
