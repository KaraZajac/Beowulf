# The dumper

Gets a complete copy of Baofeng's factory firmware out of two radios of the same version. **It has done that with two real ones** (`5RHNRF`, `V0.22`, 2026-12-27), and both were as before afterwards. On
2027-01-01 a user did the same with two that say `5RHNRF B`, `V0.07`, and that went as well.

**[docs/STOCK-DUMP.md](../docs/STOCK-DUMP.md) has the steps,** why they work, and what could go wrong. Read it first: a radio that's halfway through has no working firmware.

```sh
make                       # the two little programs for the radio. Needs clang; lld comes from the system or from firmware/build.sh
python3 dump.py            # does everything, one radio after the other, and says what to do
```

| File | |
|---|---|
| `dump.py` | the whole way: which radio is it, what goes on it, what does it give, and back to what it was. Never flash the dumpers by hand |
| `dumper.c`, `dumper.ld`, `dumper2.ld` | the program that sends the processor's memory out of the programming port, 466 bytes; once for the beginning of the firmware, once for the data block |
| `make_bf.py`, `capture.py`, `join.py` | make the file for the bootloader, listen to a dumper, and put two halves together |
| `rehearse.py` | plays the second radio's part through on a simulated one, with what the first one has given |
| `rebuild_test.py` | could the missing 1 KB be rebuilt with only one radio? Sometimes |
| `at32emu.py`, `test_dump.py`, `test_dumper.py` | an emulated processor, and the tests with Baofeng's own bootloader and firmwares |

## How a dumper works

1. The bootloader erases one sector of 1 KB for each block of 1 KB that it receives. So one block with the dumper costs 1 KB of the factory firmware, and nothing else.
2. The dumper starts instead of the firmware and sends the flash out of the programming port, again and again, at 115,200 baud. The flashlight blinks as long as it runs. It never writes, and it never touches
   the radio chip.
3. `capture.py` only listens. It needs two good copies of every block that are the same.

A frame: `A5 5A`, the address and the length (32 bits each, low byte first), the data, and the CRC-32 of everything after `A5 5A`. It sends `0x08000000` (64 KB), `0x1FFFE400` (4 KB), `0x1FFFF800`
(512 bytes, the options) and `0x1FFFF7E0` (20 bytes: how large the flash is, and the processor's number), each of them twice.

## The bootloader

What it does was read out of [amoxu's dump](https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE) (sha256 `e10de0195506f308...`), and the bootloaders of two real `5RHNRF` are the same, byte for byte. How to talk to it:
[HARDWARE.md](../docs/HARDWARE.md#flash-mode).

- Blocks have to come in order, from 0 on. A frame is over after some 10 ms of silence.
- It erases a sector whenever a block begins on a multiple of 1 KB. It has no mass erase, no command to read, and checks no signature.
- It starts the firmware if `[0x08001000] & 0x2FFE0000 == 0x20000000`, and jumps to `[0x08001004]` with interrupts off.
- Both small side keys while turning on lead to flash mode. So does `AA 42 00 00 00 83 F4 EF` within some 200 ms after turning on.
- `PF6` keeps the radio powered. It stays low in flash mode, so the knob cuts the power. `PF7` is the flashlight.

The processor is an AT32F421C8T7: 64 KB of flash, 4 KB of it the bootloader, and 16 KB of working memory. The programming port is USART1 on `PA9` and `PA10`, and `PA10` is the talk button's, too.

The firmware has **two** parts: the program at `0x08001000`, and a data block at `0x1FFFE400` with code in it as well. A complete file needs both.
