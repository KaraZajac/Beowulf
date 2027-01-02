# Hardware and formats

Two boards, the same but for the radio chip: `5RHNRF`, like Kara's, has an [FD6818](#the-other-radio-chip-fd6818), and `5RHNRFB-YP07`, or `5RHNRF B` with `V0.07`, an FD6818B. Everything
else here holds for both. Collected
on 2026-12-25 from Kestrel's source at `010f67d`, the
[teardown of this version](https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE/issues/18) and
[amoxu's notes](https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE). What was measured on a radio of
our own says so, with its date. Everything else is what others have found out.

## Chips

| Part | Chip | Notes |
|---|---|---|
| Processor | Artery AT32F421C8T7, marked `SYN2A-000` | Cortex-M4 at 120 MHz, no floating point unit, 64 KB flash, 16 KB RAM. Read-protected on both of Kara's radios ([how one reads it all the same](STOCK-DUMP.md)) |
| Radio | FD6818B, or FD6818 | FD6818B: chip ID `0x4829`; BK4829 drivers work, FD6818 and BK4819 firmware doesn't. FD6818: [below](#the-other-radio-chip-fd6818) |
| FM broadcast | RDA5807 | Shares its data line with the radio chip |
| Memory chip | XMC 25QH16C | 2 MB SPI flash: channels, settings, calibration, apps |
| Display | ST7735-compatible | 160 × 128, RGB565 |

The AT32F402 is said to fit the same pads, with 256 KB flash and 102 KB RAM. Nobody has
confirmed that on this board.

## Pins

| Pin | Use |
|---|---|
| PA0, PA1 | Microphone level, battery voltage (ADC) |
| PA2, PA3, PC13 | Radio chip clock, data, latch. PA3 is also the RDA5807's data line |
| PC15 | RDA5807 clock |
| PA4 | Display backlight, PWM on TMR14 |
| PA5, PA6, PA7, PA8 | Memory chip: SPI1 clock, MISO, MOSI, chip select |
| PB13, PB15, PB2, PB14, PB12 | Display: SPI2 clock, MOSI, chip select, data/command, reset |
| PA9, PA10 | Serial TX and RX at the programming jack. **PA10 is also PTT** |
| PA11 | Voice prompts (stock firmware), digital voices (Beowulf): the fourth channel of TMR1, second function |
| PA13, PA14 | Red TX and green RX light. **Also the SWD debug pins** |
| PB3 to PB6, PB8 to PB11 | Keypad inputs, keypad outputs |
| PA15 | Side key 2, small and black, below the talk button (flashlight). Side key 1, orange, above it, is on the keypad: PB6 with no output driven |
| PB7 | Speaker amplifier |
| PB0, PF6, PF7 | Power switch, power latch, flashlight |
| PA12 | Unused |
| PB1, PC14 | Unknown |

The radio chip switches the antenna path with its own GPIOs (register `0x33`): GPIO3 and
GPIO4 to transmit below and above 300 MHz, GPIO5 and GPIO6 to receive.

## The other radio chip, FD6818

On boards that say `5RHNRF`. It calls itself `0x4819` and has the registers of a BK4819. **Where the numbers come from:** Baofeng's own firmware for this board, V0.14, runs on a simulated radio
(`firmware/emu/factory.py`) and says them itself. V0.13 sets the chip exactly the same way, and so does the firmware for the `5RHBK` board, except for the detector of dialing tones.

- **The same as on the FD6818B:** pins, the antenna switches, frequency, squelch and power tables in the calibration, tones, the display's start.
- **Different:** the values at the start; the supplies (`0x37`: `1D0F`, `1F0F` while it listens); the output stage (`0x36`), whose lower byte goes by the power, `FF` for high and medium,
  `D7` for low, `C3` for low between 155 and 175 MHz; the microphone (`0x7D`), `E940` and the first byte of the calibration at `0xF210`; aircraft voices leave it another way (`0x47`: `6740`, with
  volume `B3AA`).
- **Its own bits stay:** the upper four of `0x40`, or the voice wouldn't go out, and in `0x33` all but the four antenna switches.
- With the squelch at 0 it never says that somebody is there ([seen on a real one](https://github.com/dhartmann1979/N8-Baofeng-K5Plus/issues/4)). Beowulf opens the speaker itself then.
- Where its meter ends, and what its narrow filter holds back 10 and 25 kHz beside a signal, nobody has measured. "Find a transmitter" needs both, and finds them out while it's used. On the frequency itself
  the chip's cleanness tells it noise from somebody, however strong the noise is; beside it nothing does, so it looks at the frequency itself once a second.
- Below 174 MHz it reads signals 20 to 25 dB too strong, as [UV-K5 firmware](https://github.com/egzumer/uv-k5-firmware-custom) corrects it. Not measured on this board yet.

### What Baofeng tells the one with the B

V0.07 runs in our emulator since 2027-01-01 ([where it's from](STOCK-DUMP.md)). Until then only Kestrel said how an FD6818B wants to be set, and that's what Beowulf has. On ten channels, listening and talking, Baofeng's own firmware sets some 55 registers, and does about half of them in another way: gain (`0x13`), the filters
(`0x1C` to `0x1F`, `0x2C`), the sound of a voice that's sent and heard (`0x44`, `0x45`, `0x54`, `0x55`, `0x74`, `0x75`), the squelch (`0x4D` to `0x4F`), the microphone (`0x7D`). Kestrel runs on real radios with that chip, so its way works. Which one is better nobody has measured. `firmware/emu/factory-5rhnrf-b.json` has all the
numbers, and `test_same_as_factory.py` says where the two differ.

**Digital codes may be upside down.** Bit 13 of `0x51` turns a code around. For the same channel Baofeng has it the other way round on this chip than on the plain one, while it listens and while it talks. Beowulf and Kestrel have it the same on both. Two radios with the same firmware understand each other either way, so nobody would have
noticed. [Asked on 2027-01-01](https://github.com/KaraZajac/Beowulf/issues/2).

### The UV-5RM Plus

It says `5RHNRF` as well. **Read in the source of [UV-5RM-PLUS-Radio-Mod](https://github.com/jakegarrett13-afk/UV-5RM-PLUS-Radio-Mod) on 2026-12-28, not tried:** it's the same board with a 10-watt output stage. Its pins are those of the ordinary radio with this board, one by one
([AR-5RM-Radio-Mod](https://github.com/Pyrodrifter/AR-5RM-Radio-Mod) has them), and it takes how strong it sends from the radio's own calibration, in the same tables, with the same lower bytes for `0x36` as Beowulf. So Beowulf should run on one. Two things may be different: its factory firmware speaks to CHIRP with
another veil, so the first copy of the channels may not be readable, and nobody knows whether V0.22, the way back, is its own firmware.

### The modem

The radio chip has one of its own, 1,200 bits a second, for data like short texts. Baofeng's firmware never touches it. **On this board, with the plain chip, it works:** on 2026-12-28 a text went from one of Kara's two radios to the other, and the receipt came back. As far as we know nobody had tried it there before. Nobody has measured how far it carries or how many texts get lost.
What it takes was known from three sides that agree.
[Fudan's list of registers](https://github.com/cnt7/BAOFENG-UV-K6-Firmware/issues/1) is for the FD6818B; [k5njm](https://github.com/k5njm/uv-5rm-research) went through it with a real one; and Quansheng's UV-K5, whose chip
calls itself `4819` like the plain one, copies its channels from radio to radio with the very values that Kestrel uses for its texts, and Beowulf, too.

| Register | What goes in | What it means |
|---|---|---|
| `0x70`, `0x72` | `00E0`, `3065` | the modem's oscillator on, and its speed: 1,200 times 10.32444 |
| `0x58` | `00C1` | on, and the simplest of its modes: two frequencies, without tones that one could hear |
| `0x5C`, `0x5D`, `0x5E` | `5665`, `6300`, `3204` | a checksum of its own, 100 bytes, and when to call: with 4 words waiting |
| `0x59` | `3068` to listen, `28F8` to send | four bytes to know the beginning by, 7 or 16 bytes of run-up, the bits mixed with a fixed pattern. `4000` and `8000` empty the two queues |
| `0x5F` | | words in and out. 8 fit in on the way in, 128 on the way out |
| `0x3F`, `0x02` | `3000` or `8000`, then 0 | what it may call for: 4 words are there, all is there, all is sent. The lowest bit of `0x0C` says that it calls, a zero in `0x02` fetches the reason, and then it can be read there |

It needs 30 ms after it's set up. Four words come every 53 ms, so whoever looks less often than every hundred loses some. While it's on it hears along beside the voice. Its oscillator has to be off again before
anybody talks, or it would be in their voice.

### The modem at P25's speed

**Measured on 2026-12-29 on one of Kara's radios,** with the plain chip: with a signal of the crystal's own, with stations on the air, and with a HackRF three feet away. As far as we know nobody had written any of this down before.
What Beowulf makes of it is in [P25.md](P25.md).

- **At its usual speed** it does 4,800 bits a second and more, though 1,200 and 2,400 are what it's made for (`0x72` is the speed times 10.32444, `0x58` = `00C9`). With two frequencies not one of 1,984 bits was wrong. With P25's four it
  swallows some of the weak symbols between strong ones. But the beginning of a P25 frame has only strong ones, and the modem finds it by itself, either way up, with `04CF` in `0x5A` and `0x5B`.
- **Twice as fast:** the upper two of the lower eight bits of `0x3C` say which crystal the chip has. `4F88` is its own, 26 MHz. With `4F08` it believes in 13, and everything digital in it runs twice as fast. It still receives, a
  weather station as well as before. Everything lies 8 to 10 kHz lower then, on every band, and a step of `0x3D` is 6.2 Hz instead of 3.1.
- **What the modem does then,** with `0x72` = `FFFF`: it looks at the signal 50,781 times a second. When the signal changes sides it begins to count anew: the first bit comes three looks later, and then one after every four. Each bit is
  the side of seven looks added up, and shows what was there some nine looks before. That's up to 12,695 bits a second. A model with this rule gives 99.6 percent of the real chip's bits (`firmware/emu/p25_signal.py`).
- **Byte by byte:** bit 1 of `0x5C` has it hand over every byte at once, and each comes twice, as the upper half of one word and the lower half of the next. The lowest bit of `0x0C` says that something is there.
- **It only calls when the first word is waiting.** If somebody comes so late that there are two, it never calls again, and nothing more arrives until it's told to begin anew.
- **Now and then it hands out an old word.** Once in some 380 times, when a word is fetched from `0x5F` at a bad moment, the chip believes that there's one more, and that's what lay in this place eight words before. That shows, because it
  doesn't fit to its neighbor. At double speed it's there right behind the good one: 50 of 50 were there at a first look after 60 microseconds, and the next real one came at its usual time. At the usual speed (11 in 8,000) the old one comes when the
  next real one is due, and from then on everything is one word late. It only seems to happen to somebody who fetches a word right after it's ready:
  [short texts](#the-modem) are fetched four words at a time and some milliseconds later, and in 5,600 words read like that there wasn't one. (All measured on 2026-12-30.)
- **How a packet ends and the next one begins.** With `0x5D` = `FFE0` it has 2,048 bytes, and that's 1.4 seconds. Then bit 13 of `0x02` says that it's full, and the modem looks for the next beginning by itself: whoever tells it to begin anew only
  disturbs it. It waits for the sixteen bits in `0x5A`, either way up, and it starts that with nothing but zeros, as if they had just come. So with `0001` the first bit that's set is the beginning, and the next word is there 0.9 to 1.9 milliseconds
  after the last one, in 42 of 42 cases. With `0007` or `0000` that's so in two of three, and in the others it takes 14 milliseconds in the mean and up to 45. With `1FFF` it's hardly ever quick. In the first word behind it, the lower half is that of
  `0x5A`, moved by one bit. (Measured on 2026-12-30. Writing `0x5D` again in the middle doesn't make a packet longer.)
- **The squelch has to be held shut** (`0x4F` = 0, `0x4E` = `4700`, `0x4D` = `A000`). On a strong signal an open one keeps the modem busy, and nothing readable comes.
- The filters of the sound don't touch what the modem hears. The one for the channel does (`0x43`), but how wide it is hardly matters. With a strong signal whose symbols were known, all widths from `0048` to `7E48` were tried on 2026-12-30, some
  3,000 to 4,000 symbols each: of Phase 2's symbols 0.2 to 0.5% were heard on the wrong side, of the kind of Phase 1 that simulcast sends none, and of the other (C4FM) 1.2 to 2.9%, nearly all of them weak ones between strong ones. That's
  how C4FM is made, and no filter helps. It stays at the narrowest, `0048`.
- **None of its registers shows the received signal itself.** During a tone that went up and down 400 times a second all 128 were read a hundred times each, in its usual mode. Three moved at all, `0x62`, `0x65` and `0x66`, and those are slow
  means. So the modem's bits are all there is. (Measured on 2026-12-30.)

### How fast it can be read

**On its data wire (PA3) the chip pulls down only weakly, and only while the clock is low.** Baofeng's firmware and Kestrel give each half of a bit a microsecond, and so they never notice. Whoever is quicker reads a one that has become a zero as
another one: with the clock low for a tenth of a microsecond the strength `00A8` was read as `00FC`, and with some three tenths every sixth word was still wrong. With seven tenths all is well. Writing is no problem: there the processor drives
the wire. (Measured on 2026-12-29.)

### Finding a tone

With `0x0300` in `0x51` the plain chip looks for any tone instead of one certain tone. Measured on one of Kara's radios on 2026-12-31, with our own signal from a HackRF:

- `0x68` counts 20.65 for each hertz. 103.5 Hz is `0x0855` to `0x085C`, so 103.3 to 103.6, and it's there an eighth of a second after the chip was told to look. Bit 15 says that there's none, and behind it stands the last one.
- `0x69` and `0x6A` have a digital code, twelve bits each. 023 is found, and upside down it's 047, which is the same row of bits.
- **A tone looks like a digital code, too:** with 103.5 Hz these two say `0x4555` and `0x0555`, one and zero in turns, as if there were a code. So a code counts only if it's one that radios use, and otherwise the tone does. Until then a tone never counted
  on a real radio, neither in frequency mode nor in "Match a radio", and the emulator was too kind to show it.
- With a voice over it the count wanders: by 0.3 Hz at 67.0, by 1.0 at 103.5, by 1.1 at 162.2, and by 1.4 at 254.1. The program wants the same tone three times in a row, each time within 0.9 Hz, so high ones can take a few more looks. The neighbors are 2.3 Hz
  away at least, so there's room for more.
- While a digital code is there, or a voice without any tone, `0x68` never said that there's one: of two deep voices, one of them 5 seconds long and not cut off at 300 Hz, none was taken for a tone.

### The beep at the end

Baofeng's own firmware has one, "Roger" in its menu. V0.14 plays it in the emulator (`firmware/emu/factory.py`, 2026-12-31): 1,000 Hz, and after 106 ms 850 Hz, until 220 ms after the button was let go. The chip's first tone makes both, with
`0x70` = `E0E0`, which is strength 96, and the microphone stays open. Our own beeps (`core/src/beeps.rs`) have the same strength, with the microphone closed: `0x70` = `E000` and `0x30` = `C3FA`, as for touch tones and Morse. The [open firmware for the UV-K5](https://github.com/DualTachyon/uv-k5-firmware/blob/main/driver/bk4819.c),
whose chip is a sister of this one, writes the same two values for its beep (`BK4819_PlayRoger`). `test_same_as_factory.py` looks after the strength.

### SSB and Morse

The chip has no receiver for a single sideband, but it can mix what's there down to sound directly, and then a voice in SSB can be understood and Morse is a tone. Kestrel does that on real radios with the FD6818B, and UV-K5
firmwares do it on the chip that calls itself `4819`. **On this board the app for it works, too** (Kara, 2026-12-28). How well a voice can be understood nobody has written down yet. `0x3D` is the way from the receiver to the sound, `2AAB` usually, and 0 for this; `0x47` = `6540` puts it on the speaker; `0x73`
bit 4 switches off the frequency control, which would look for a carrier; `0x43` = `2058` is the narrowest filter, 3 kHz to each side. The chip tunes in steps of 10 Hz. Mixed down like that, one probably hears both sidebands at once.

Morse is read from the strength in `0x67`, not from the sound, which never reaches the processor. Open: does the chip still say it right with `0x3D` at 0? If not, the usual way will do for reading, and the radio's own tone for the ears.

Below 50 MHz the way from the antenna isn't made for it, so shortwave takes a long wire and a strong station.

## Power and charging

From the [5RM manual](https://www.miklor.com/5RM/DOC/5RM%20Manual.pdf) (section 2.7) and
[Miklor's review](https://miklor.com/COM/Review_5RM.php), 2026-12-26. Not tried on our radios.

- The USB-C port is on the back of the battery pack. It only charges; data goes through the side jack, so charging and
  a computer cable should work at the same time.
- **What the side jack carries, tried on 2026-12-28:** data in both directions (flashing and CHIRP), the received sound, and a microphone (the headset from the box, heard by another radio). The talk button is on the wire that data comes in on, `PA10`, so while it's down the
  radio hears nothing from a computer. An all-in-one cable ([AIOC](https://github.com/skuep/AIOC)) needs just these. Not tried with one yet: whether its levels fit, and sound and data at the same time.
- The radio works while it charges, and can transmit once the battery has one bar. The manual still recommends turning
  it off: with the radio on, the charger can't tell when the battery is full and the light never turns green.
- Empty to full takes about 4 hours. Unplug within 6. Charge between 5 and 40 °C (40 to 105 °F).
- The firmware gets no signal from the charger. Kestrel guesses it from a small step in the battery voltage.

## Processor memory

The working memory (`0x20000000` and up) is as Kestrel uses it. How Beowulf does is in [the plan](PLAN.md#inside-the-radio), and in `firmware/memory.x`.

| Address | Size | Use |
|---|---|---|
| `0x08000000` | 4 KB | Bootloader (KDH). Flashing never overwrites it |
| `0x08001000` | 60 KB | Firmware, in sectors of 1 KB that can be erased one by one |
| `0x1FFFE400` | 4 KB | Factory data block, with some code in it. Erasing any of it erases all of it. Kestrel leaves it alone |
| `0x20000000` | 464 bytes | Kestrel's variables |
| `0x200001D0` | 8 KB | The running app |
| `0x200021D0` | 7.5 KB | Stack. An app part of up to 12 KB may borrow from it |

**What the bootloader leaves behind,** seen on a real radio on 2026-12-29 and in its code (`0x08000F10`): it starts a program with all interrupts locked (`cpsid i`), one of its own ticks may still be waiting (`ICSR`, bit 25 clears it), and the
priority group is 7 (`AIRCR` reads `FA050700`), so no interrupt can interrupt another one. A program that needs interrupts has to set all three right, or nothing comes, or it comes too late.

## Memory chip

As the factory and Kestrel use it. What Beowulf keeps where is in [the plan](PLAN.md#inside-the-radio): it erases none of the first 64 KB, except a sector with channels when one of them is changed on the radio.

| Address | Use | Erased at Kestrel's first start |
|---|---|---|
| `0x000000` | 1,000 channels of 32 bytes, then 16 band records | |
| `0x008000` | VFOs | yes |
| `0x009000` | Settings | yes |
| `0x00A000` | DTMF contacts | yes |
| `0x00B000` | "First start done" marker (`AURA`) | rewritten |
| `0x00C000` | FM presets | yes |
| `0x00D000` | Scratch, overwritten when a channel or contact is edited on the radio | |
| `0x00E000` | Last used channel and mode: [a list](#two-real-radios) that gets two lines longer at every start | yes |
| **`0x00F000`** | **Factory calibration: power, squelch, battery, crystal** | |
| `0x010000` | Factory Chinese font; Kestrel's app slots 16 to 31 | |
| `0x090000` | Blank from the factory | |
| `0x0C0000` | Start-up logo, then voice prompts | |
| `0x14C000` | App slots 0 to 8, 32 KB each | |
| `0x194000` | App data, starting with the satellite list | |
| `0x1B0000` | Kestrel's app slots 9 to 15 | |
| `0x1E8000` | App data, to the end at `0x200000` | |

A radio that already ran Radio-Mod or Kestrel has the marker, so its settings are kept.

The usual stock backup (`radio_read.py`) reads `0x0000` to `0x803F`, `0x9000` to `0x903F`, `0xA000`
to `0xA2BF` and `0xD000` to `0xD03F`, and nothing else. The factory firmware answers for all of
`0x0000` to `0xFFFF`, though, calibration included (found by k5njm on a real `5RHNRFB-YP07`).

**How fast it can be read.** All three of Baofeng's firmwares that we have for these boards, V0.14 and V0.22 without a B and V0.07 with one, set the wires to it to 13 million bits a second (seen in the emulator, 2027-01-02: 104 MHz, divided by 8). Beowulf had 3.75 until 0.9.0, "slow enough for any of them", and has 7.5 since then.
So a part of the program is there in 9 ms and not in 15, and the lists are searched almost twice as fast. The emulator goes by what the program sets, and stops it at more than 13.

### The factory's voice

Beowulf doesn't speak ([why](PLAN.md)), and since 0.9.0 it has [police, fire and towns](LISTS.md#police-fire-and-towns) in this place. Both loaders put the voice back on the way to Baofeng's firmware. In case somebody wants to know how the factory firmware does it: V0.14 played these recordings in the emulator, from a copy of a real radio's memory chip, and every
register was written down (2026-12-27).

- **122 recordings from `0x0D0000` on,** the same in both of Kara's radios: a table with 8 bytes for each, its length and where it begins behind `0x0D0000`, and from `0x0D0800` the recordings, one behind the
  other, up to `0x14B6C9`. Two minutes in all: 8,000 samples a second, 4 bits each, IMA ADPCM with the high half of a byte first. The first 52 are Chinese, the others English: the digits (52 to 61), numbers
  up to twenty and the tens, and phrases like "channel mode" and "low voltage".
- **The sound comes out of PA11,** channel 4 of timer 1: pulses at 48 kHz, 11 bits wide, 1024 is the middle. Every sixth pulse the DMA (channel 5) brings the next value from a ring of 1,024, and the program fills it
  again at each end. The speaker's amplifier (PB7) is on, and the radio chip is off meanwhile (`0x30` is 0).

### Two real radios

Kara's two, `5RHNRF` with `V0.22`, were copied on 2026-12-27 with `loader/beowulf.py backup`, each of them twice. That only reads.

- **The factory's cable language is the same as in the other versions.** All 64 KB come over in seconds. To `F` they answer `01 36 01 74 04 00 05 20 02 20 02 60 01 03 50 03`,
  to `M` `5RH     +L00000`.
- **Both have the same calibration, byte for byte,** and many of its numbers are round. So the calibration doesn't tell one radio from another, and it may never have been measured on each of
  them.
- **The factory firmware writes by itself.** At `0xE000` it keeps a list of the last channel: 32 bytes with a bit for every line that's over, then up to 254 lines of 16 bytes. There were
  two more in every second copy, and nothing else had changed. Baofeng's V0.14 does the same in the emulator (`loader/stock.py`): two lines at every start, and it starts anew when a computer
  is done with it. **That list is how the loader tells two radios apart:** in a newer copy of the same radio it goes on where it stopped in the older one. No firmware but the factory's
  writes there, except that Radio-Mod and Kestrel erase it once.
- **What it hands out at `0x8000` and `0x9000` isn't the raw memory** but the frequencies and settings that count now, laid out for Baofeng's program. The raw sectors are in the whole
  copy that the loader makes once Beowulf runs. All the rest is as it stands in the chip.
- **Their bootloader is the published one, byte for byte** (sha256 `e10de019...`), so what the simulation does with it is what they do: one block costs 1 KB, no more. Read protection is on (the
  option bytes read `FF 00`). A program in the data block may read the whole flash all the same.
- **With their calibration Beowulf sets the radio chip as Baofeng's V0.14 does,** both in the emulator: in all 36 states that `test_same_as_factory.py` compares, every register but the
  few that differ on purpose, which are listed there. The transmitter's strength is the same everywhere. The crystal's number (`0xF216`) is 9, a step up from the middle, so channel 5 is
  tuned 230 Hz higher.
- **V0.22, their own version, differs from V0.14 only in how a voice sounds that's sent:** `0x44`, `0x45` and `0x74` are `935A`, `2EFF` and `FEF0` instead of `8F88`, `3201` and `FA02`, a little less at
  300 Hz and at 3 kHz. It also writes the chip's own values into `0x54`, `0x55` and `0x75`, for what's heard. The processor's pins are set up the same.
- **Asked over the cable while Beowulf runs,** the real chip gives back what was written to it, with two exceptions: `0x07` always reads 0, and in `0x33` the three bits `0700` are set, which are its
  own.

### What the plain chip does on the air

Measured on 2026-12-27 on one of Kara's radios, over the cable, listening only. The emulator (`firmware/emu/radio.py`) has these habits since then.

- **Strength (`0x67`) is right 12 ms after tuning.** In the first 12 it reads less, on average 4 dB for a station and 8 dB for noise, also right after a strong station: it leaves no trail. Noise on 344 frequencies between 120 and 870 MHz (2027-01-01): 8.5 dB less at the first look, after some 4 ms, 1.5 dB less after 10, and right after 15. **It makes no difference whether the last frequency was beside it or 700 MHz away,** so a scan can look everywhere after 4 ms. But always at the same moment, or noise after the longer wait looks like somebody. **Cleanness** (`0x65`
  noise, `0x63` glitches) is right after 12 ms, too, but when a station was there just before only after 36.
- **The squelch is slow.** With the chip's own delays (`0x4E` = `6F08`, which Baofeng leaves as they are) it opened on a clear weather station within 0.9 s in one of seven tries. So a scan went past
  everybody, and the battery saver, watching two channels and the storm alert missed them, too. Bits 13 to 11 are the wait before it opens: with 0 it takes 41 to 49 ms, with 1 mostly 47, with 2
  some 300 or never. Bits 10 and 9 are the wait before it closes: with 0 it flutters, 3 is right. **Beowulf 0.2.0 uses 0 and 3** (`4708`).
- **Something that buzzes can look like somebody.** On Kara's desk one channel was 17 dB stronger than those beside it, for an hour and more, and nobody talked there. `0x65` read 51 to 58 and `0x63` 2 to 11, right where Baofeng's squelch (level 3) opens, below 50, and shuts, above 55: a scan stayed there for good. One
  level stricter, 46 and 51, and it went past it, 45 seconds long. How loud it is says it even more clearly (`0x6F`): noise reads 88 to 91 all the time, as this did, and a voice 67 to 86, up and down with every word. (Measured on 2027-01-01.)
- **Whoever asks it all the time shuts its squelch.** With some 200 reads a second over the cable, of any register, it closed on a clear weather station after 0.2 s and stayed shut, although strength and cleanness were good. With 50 a second it
  stayed open. So a measurement has to take its time (2026-12-30).
- **Bit 11 of `0x0C` is the tone of 55 Hz that some radios end with,** as on Kestrel's chip. With that tone from a HackRF it was there at every one of 192 looks. In 3,080 others it never was, with bare carriers from -64 down to
  -100 dBm, with speech that pauses, and with a tone of 100 Hz that jumps by a third of a turn, and in 400 more it wasn't with hum of 50 and 60 Hz, tones of 67 to 100 Hz and a digital code. So noise doesn't set it, and Beowulf doesn't go silent between two words because of it. Baofeng's firmware for this board (V0.13, V0.14 and V0.22 in
  the emulator) never looks at it on a channel without a tone, only at bit 12. (Measured on 2026-12-30.)
- **Between 630 and 840 MHz it's deaf.** The data sheet of the BK4819 has a gap there, too: 18 to 660 and 840 to 1,300 MHz. From 630 MHz on, strong broadcasts were gone at once, and at 770 MHz there was nothing by either way in, while a second
  receiver beside it had steady signals 20 dB above the noise. **At 850 to 870 and at 940 MHz it hears,** digital voices, too. In between nobody has tried it: cell phones are there.
- **Up there the way in for the lower bands is the better one** (GPIO5 in `0x33`). Everything's some 25 dB stronger than by the usual one for UHF. A steady signal at 940 MHz stood out by 8.5 dB instead of 3, one at 854 MHz by 3.4 instead of
  0.2, and noise didn't open the squelch in 24 seconds at either. No factory has ever measured the transmitter there, so Beowulf only listens. (Measured on 2026-12-30.)
- **Noise can be as strong as a voice, but it's never clean.** Noise alone: `0x65` 52 to 80, `0x63` 15 to 140. A station: 16 to 43, and 0 to 3.
- **The factory's squelch levels do nothing in a noisy place.** They're limits for the strength (`0x78`, in the units of `0x67`), 85 to 107, close to what the radio reads without an antenna. With one,
  on Kara's desk, noise alone reads 116 to 212. So on this chip Beowulf's levels say how clean it has to be; the third is Baofeng's for all of them.

| Noise alone reads in `0x67` | without an antenna | with one, on Kara's desk |
|---|---|---|
| Aircraft | 91 to 94 | 150 to 212 |
| 2 m to weather | 87 to 115 | 143 to 173 |
| 1.25 m, 350 to 390 MHz | 78 to 89 | 153 to 158 |
| 70 cm, family radio | 79 to 97 | 116 to 150 |

  Half the number, less 160, is about the strength in dBm; `radio.rs` has a correction for each band.
- **Among the aircraft the noise there is almost 50 dB above the radio's own,** so nobody gets through. Turning the receiver down doesn't make it better, which speaks against a receiver
  that's overloaded by FM stations, and for noise that comes in. Perhaps it's the computer's; a look far away from it would tell. On 130.000 MHz there's a steady signal, probably the radio's own: five times 26 MHz.
- **The FM chip hardly ever says "that's a station":** for about one in three of those that came in with 33 to 57 and more decibels above a microvolt. Without an antenna it reads 24 to 32. So Beowulf plays what has 33. For a search that isn't enough ([below](#the-fm-chip)).

### The FM chip

Measured on 2027-01-01 on one of Kara's radios, beside a computer, with the version for tests, listening only.

- **It's there 10 ms after it was tuned, but its strength climbs for half a second:** after 20 ms it has reached 12 percent of what it will be, after 50 ms 36, after 120 ms 70, after 200 ms 88. In the first 10 it's still that of the frequency before. So two frequencies can
  only be compared at the same moment after tuning. Then it's very reliable: twice over half of the dial, back and forth, it never differed by more than 2 dB.
- **Strength alone says nothing in a noisy place.** With an antenna, 205 of the 206 frequencies from 87.5 to 108.0 read more than the 33 that a station needs, and until 0.8.1 the search stopped at each of them.
- **But stations stand out as hills.** Beside a strong one it reads 5 to 9 dB less after 100 kHz, and 9 to 23 after 200.
- **So the search stops on top of a hill** (`finds` in `ui/mod.rs`): 5 dB above the lowest place since the last station, and 3 dB down again behind it. A strong one that the lists know counts without a hill, too: something louder may be right beside it. On that dial it stops 31 times instead of
  205, and 22 of the 28 stations that the lists have around there are among them. That was in the emulator. The radio itself stopped 28 times an hour later on its way up and 30 times on its way down, each time where something plays, and at 21 of the 28. Most of the others are stations farther away. In America it takes the odd tenths only, so the whole dial takes some 25 seconds.
- **Its own "that's a station"** (bit 8 of register `0x0B`) goes by how clean it is, not how strong. It's decided once, within 30 ms after tuning, and stays like that. Bits 11 to 8 of register `0x05` say how clean: 8 is some 32 dB (the data sheet), and that's what Baofeng, Kestrel and Beowulf have. Ten
  times on each of the 28, it was nearly always the same answer: with 8 yes for 11 of them, with 4 for 14, and no for strong ones among the rest. On 28 empty frequencies 4 was wrong once. Good to know, but too few for a search. The chip's own search goes by it and takes 13 seconds for the dial.
- **On 88.0, 96.0, 100.0 and 108.0 it's fooled:** there's something clean without a voice. They're all multiples of 4 MHz, so it's a clock in the radio, or in the computer.
- **The stations' own names and words (RDS) come in,** with bit 3 of register `0x02` and the registers `0x0C` to `0x0F`. On a clean station it was in step at once and brought some 11 groups a second, as many as there are. With noise there are wrong letters among them, so whoever shows them has to wait until the same ones come twice.
- **What tells a station from noise** is less its strength than its hill. Of all pairs of a channel where the lists expect a station and one where they don't, strength alone had 89 percent right, and how much stronger it is than what's 100 kHz beside it 94. Stations stood out by 4 to 5 dB. That's what
  ["Where am I?"](POSITION.md) goes by. The strongest thing on that dial, 67 dB, was no station at all.
- **The radio chip hears FM stations, too,** in "See the band" from 88 MHz on, 11 to 21 dB over the noise, and it's 30 times as fast. But it only had 75 percent of those pairs right (2027-01-02, on the same desk).
- And about the radio chip: its own three bits in `0x33` (`0700`) make no difference to what it hears, neither at the weather stations nor on family radio.


### What the plain chip does to a voice

A listener said that between two words it was "oddly scratchy/muted", more so with weak stations, beside a UV-82 (2026-12-30). So in the night after it, voices, tones and bare carriers from a HackRF were measured on one of Kara's radios, over
the cable. In Baofeng's V0.22 and in Beowulf every register on the way from the receiver to the speaker is the same, but for the frequency control. So the first point here is how the chip is by itself, and Baofeng leaves it like that.

- **It turns soft sounds down,** although nobody has told it to. The lower half of `0x6F` is how loud the sound comes in, in decibels, at its loudest within 40 ms: a tone of 1 kHz with a swing of 1 kHz reads 72, a voice some 80 to 90. The
  upper half is what the chip takes away, and 26 is nothing. From 57 dB on nothing is taken away. Below that it's more and more, although `0x31` is 0:

  | Comes in at | 56 | 53 | 50 | 47 | 44 dB |
  |---|---|---|---|---|---|
  | Turned down by | 0 | 5 | 10 | 16 | 23 dB |

  It looks every 40 ms, turns down at once, and takes some 60 ms to come back. The noise of the room behind somebody lies right there. With noise 32 dB below the voice it was turned down by 1 to 16 dB in every pause, never the same, and the first
  moment of the next word with it. The loudness where that begins stands in the lower seven bits of `0x28`, 56 after a reset. **With 0 there (`6B00`) nothing is turned down any more, and that's what Beowulf has.** Neither the bits for how much nor those of
  `0x29`, and not bit 5 of `0x4B` either, change anything about it. For what the microphone hears the same number stands in `0x29`, and it's 64. Nobody has tried that yet.
- **Its expander does what the UV-K5's firmwares say.** With bit 3 of `0x31`, and 1:2 in `0x28` from 86 dB down, a sound of 81 dB gets 5 dB softer and one of 64 dB 22, 26 at the most. What's louder than that point gets louder, by 5 dB at the most.
  Pauses get very quiet like that, and so does the first moment of each word.
- **Both only matter where the gaps are soft.** A weak station's own hiss is louder than 57 dB in every gap: 64 to 67 dB at -88 dBm, and 70 to 82 at -96, crackles included (its own meter, a bare carrier). There the chip never turned anything down,
  so `6B00` changes nothing for a weak station that's right on its frequency.
- **What could be done about that hiss** was only worked out so far (2026-12-31): a computed receiver that crackles as often as the real one at -96 dBm, eight voices of a speech program, and a recognizer that writes down what it understands.

  | A weak station | Hiss in the gaps, against the words | Words understood |
  |---|---|---|
  | as it is | -13 dB | 91 % |
  | the chip's expander, 1:2 from 76 dB | -22 dB | 75 % |
  | a softener in the processor, and 8 dB less at 3 kHz | -22 dB, and -27 after the first third of a second | 89 % |

  The softener would look at `0x6F` 25 times a second, learn how loud the hiss is, and turn the volume (`0x48`) down by 12 dB, step by step, once nobody has spoken for 0.16 seconds. Three loud looks in a row are a voice again, and the first
  one already opens it halfway: a single one is a crackle. Under the words the hiss stays, but for the treble.
- **A station beside its channel crackles between two words.** With a weak one (-96 dBm) noise and crackles (`0x65`, `0x63`) were 22 and 0 in the middle, 34 and 2 when it was 2 kHz beside it, 42 and 11 at 3 kHz. With the chip's frequency control on
  they were 24 and 0 to 2 everywhere. Weaker still, 2.5 kHz beside the channel, the squelch was open 9 percent of the time without it, and always with it.
- **The frequency control is `0x73`.** Bit 4 switches it off. Bit 0 makes it quick: a quarter of a second for 2 kHz, or half of one if it may not go so far. Without it, and that's how the chip wakes up (`4682`) and how Baofeng leaves it, it goes some 100 Hz further in a second. Bits 13 to
  11 are how far it goes: more than 7,600 Hz with 0, then 5,980, 4,485, 2,990, 2,240, 1,495, 1,120 and 750. How far it is stands in `0x6D`, 2.92 Hz each. It doesn't run after a voice (7 Hz), stays where it is down to -101 dBm, and a strong
  station 12.5 or 15 kHz away doesn't pull it over. One 8 kHz away does. It keeps what it has even while it's off, and only forgets when the receiver begins anew (`0x30`).
- **So Beowulf switches it on while an ordinary voice is in the speaker,** quickly and up to 3 kHz (`5E81`), and lets the receiver begin anew when they're gone. Before, it was always off on this board, because of a hint in somebody else's
  modification, and on the board with the B always on, as in Kestrel.
- **How wide it listens stands in `0x43`.** Bits 14 to 12 are the usual filter and 11 to 9 the one for weak stations. The chip changes over by itself, at some -91 dBm of its own count. What a strong carrier loses beside the middle:

  | | 3 kHz | 4 kHz | 5 kHz | 6 kHz | 7 kHz |
  |---|---|---|---|---|---|
  | wide channel, `3028`, as Baofeng has it | 0 | 0 | 0 | 0 | 21 dB |
  | `1028` | 0 | 4 | 9 | 14 | 20 dB |
  | `0028`. `3028` has the same number for weak stations | 0 | 2 | 6 | 12 | 20 dB |
  | narrow channel, `4048`, as Baofeng has it | 0 | 24 dB | | | |

- **With noise around a station the wide one crackles, however strong the station is.** The same carrier at -81 dBm, once with noise 11 dB below it (in 12 kHz) and then with more and more, and how loud the gaps came in (`0x6F`, 36 looks each):

  | The noise below the station | `3028` | `1028` |
  |---|---|---|
  | 11 dB | 68 dB | 67 dB |
  | 8 dB | 71 dB, and a third of the time 80 | 70 dB |
  | 6 dB | 81 dB | 71 dB |
  | 4 dB | 83 dB | 75 dB |

  A weak station in clean surroundings gains 1 to 3 dB, and a strong one nothing. Worked out with these filters, the recognizer understood 46 percent of a voice's words with the wide one where the noise is 4 dB below it, and 78 to 82 with the two narrower
  ones. With a strong station it's 98, and 96 to 97.
- **So Beowulf takes `1028` on a wide channel as soon as it hears noise,** and goes by what the chip says about that (`0x65`), eight times a second: from 32 on, and back below 11. A loud voice of a strong station reads 15 to 28 with the wide filter, and its
  pauses 17. With the other one it's 7 to 16, and 8. With nobody there it's always `3028`: the squelch opens below 50, and nobody reads 61 with it, but only 57 with the other one. So at its two lowest levels, where the squelch closes above 63 and 59, it could stay open and hiss after such a station was gone.
  (That was found by reading on 2027-01-01, no radio has shown it.) Since then the wide filter comes back as soon as the other one reads 50, and that one says whether somebody is still there. Narrow channels stay as they are: `2448` was a little less noisy, but the
  recognizer understood fewer words.
- **More amplification doesn't help.** With the first amplifier (`0x13`, bits 7 to 5) at 9 dB less than the most it can, at 4 dB less as Baofeng has it, or at the most, there was as much noise, as long as the filter stayed the same. With more of it the chip
  takes a weak station for a strong one, and changes over to the wide filter: 60 instead of 29.
- **Less treble** is a smaller number in `0x75`: with `E000` instead of `F50B` 1 kHz is 5 dB louder, 2 kHz 3, and 3 kHz 1. That would be some 2 dB less hiss against a voice. Beowulf leaves it.
- **The radio only disturbs its own receiver while it paints.** With the whole display painted again and again a weak station's noise (`0x65`, wide filter) went up by 4 to 9 and its hiss by 2 to 5 dB. The light, the display's own refresh, the speaker's
  amplifier, a processor that never sleeps and a hundred questions a second to the chip change nothing, each measured in turns with the usual state. So nothing should move on the screen while somebody talks.
- **No other setting of the receiver makes a weak station clearer.** Forty values in 20 registers were tried on one, Baofeng's against the chip's own and Kestrel's: the gain and where it changes (`0x7E`, `0x49`, `0x7B`, `0x14`), oscillators (`0x1C`, `0x1E`,
  `0x1F`, `0x3E`), supplies (`0x37`), the intermediate frequency (`0x3D`), and what nobody has described (`0x26`, `0x2A`, `0x2C`, `0x2F`, `0x42`, `0x46`, `0x4A`, `0x4B`, `0x53`, `0x77`). The best five, eight times each in turns with the usual
  ones, were within 0.8 dB of them, and none was better.
- **The chip is too slow to squeeze and stretch a voice.** With a sender that makes soft sounds louder, 2:1, and a receiver that makes them soft again, the hiss in the gaps would be 14 dB lower. But the chip only looks every 40 ms. Worked out with that, a recognizer
  understood 83 percent of the words of a clean station instead of 97, and 77 instead of 88 with noise 11 dB below it. With a look every 5 ms it would be 95 and 91.
- **The modem that waits for digital voices changes nothing about that:** noise, crackles and loudness are the same with it and without it. At the edge of the squelch it flutters as much with Baofeng's delay as with ours, and only within 3 dB.

What the chip has in its registers right after a reset, before anybody has told it anything (those that move by themselves are left out):

```
05=7812 0B=CD02 0F=6FDE 10=0038 11=025A 12=037B 13=03DE 15=8005 18=4525 19=9041 1A=5850 1B=2200
1E=4C51 1F=5454 21=06D8 22=4D08 23=8410 24=8C5E 25=C1BA 26=33B0 27=1430 28=6B38 29=AB40 2A=4711
2B=C000 2C=5B05 2D=1038 2E=0204 2F=F49B 32=0244 33=FF00 36=003F 37=1D0F 38=3A98 39=0271 3A=049A
3B=5880 3C=4F88 3D=2AAB 3E=8E6A 40=34D0 41=81C3 42=6B5C 43=4048 44=9009 45=31A9 46=A050 47=6140
48=33CF 49=2830 4A=5450 4B=7100 4C=A520 4D=A020 4E=6F08 4F=2F2E 50=3B20 52=028F 53=E66C 54=9009
55=31A9 56=1021 5A=85CF 5B=AB45 5C=56F9 5D=0F00 5E=3204 71=8517 72=2854 73=4682 74=F50B 75=F50B
76=A126 77=A8FF 78=4846 79=4040 7A=889A 7B=AE34 7C=8000 7D=E550 7E=302E
```

### How loud what is

Three things hang on the wire that goes to the knob: the radio chip's sound output, a pin of the processor, which makes digital voices and the beeps, and the FM chip. Measured on 2027-01-01 with a laptop's microphone beside one of Kara's radios, which she held, without a cable: the same sentences as an ordinary call and as
a digital one from a HackRF, weighted as the ear does it, each step two or three times. Give or take 1 dB. 0 is an ordinary call with the factory's volume, which is 55 in bits 9 to 4 of `0x48` on both of Kara's radios.

| | |
|---|---|
| An ordinary call, volume 55, 35, 25 | 0, -8.4, -13.6 dB. So a step is half a decibel, as the chip's maker says, and the loudest ones are held down a little |
| A digital voice, 3 dB louder already than in 0.8.1 | -15.8 dB, and in a first test -16.5 to -17.2 |
| The same with the radio chip's sound converter off (`0x30` = `BDF1` instead of `BFF1`) | -11.5 dB. That converter holds the processor's pin down. The chip goes on receiving without it |
| And with the FM chip's output let go (`1264` instead of `9264`) | -11.3 dB, so that makes no difference |
| An FM station, with that chip's volume at its highest | -10 to -8 dB |

**So since 0.9.0 all of them are equally loud, wherever the knob is** (Kara's idea): the converter is off during a digital voice, and an ordinary one has the volume 29 at most. Then there were 0.6 dB between them, and the knob does the same for both (Kara). At its loudest an ordinary call is a little less than half as loud as
before. The emergency siren has every gain of the chip at the top, as ever, and the beeps are as they were. Aircraft got the same 26 steps less, and nobody has measured those, nor the other board. The emulator knows these numbers (`loudness` in `firmware/emu/radio.py`), and a test holds all voices together.

## Flash mode

Hold both small side buttons, the orange one and the black one, while turning the radio on; the screen stays black. Serial at
115200 baud. It can't read the radio, only write.

Frame: `AA`, command, argument, length (2 bytes), data, CRC-16/XMODEM (2 bytes), `EF`.
Numbers are big-endian. A reply with argument `06` means OK.

| Command | Meaning |
|---|---|
| `01` | Hello, with the data `BOOTLOADER` |
| `04` | Number of 1,024-byte blocks to come |
| `03` | One block; the argument is its number |
| `05` | From here on, blocks go to the data block at `0x1FFFE400` |
| `45` | Done, restart |

Errors: `E1` command, `E2` order or length, `E3` flash write failed, `E5` unknown command.

**`.BF` file:** a 16-byte header (number of regions, length of region 1, length of region 2,
7 unused bytes), then the image in 1,024-byte blocks. The first two and last two blocks are
plain. Of the others, block number mod 3 decides: 0 is plain, 1 is XORed with `KDHT`, 2 with
`RBGI`. Bytes that are or would become `00` or `FF` stay as they are. There is no signature.

## Programming port

With Kestrel or Radio-Mod running and the main screen showing: send `PROGRAMBF-5RH`, get `06`. Beowulf doesn't answer that. It has a language of its own, and the head of `firmware/core/src/cable.rs` explains it.

Frame: `A6`, command, address (2), length (2), data, CRC-16/XMODEM (2), big-endian. The radio
restarts after two seconds without data.

| Command | Meaning |
|---|---|
| `R`, `W` | Read or write one record: channel, VFOs, settings, contact, FM presets |
| `D` | Read 64 bytes anywhere in the memory chip; the address counts in 64-byte steps |
| `A`, `a` | Erase an app slot, write 512 bytes of it |
| `S` | Write the satellite list |
| `E` | End and restart |

No command can write to the calibration.

## App file

These are Kestrel's apps. Beowulf's are parts of its own program ([how](../firmware/README.md)).

A `.app` file starts with `OVL1`, the interface hash (the CRC-32 of `firmware/abi/src/lib.rs`),
the number of parts (1 to 4) and a 16-byte name. Then 20 bytes per part: offset, size, zeroed
memory, entry point, CRC-32. Kestrel 2.0 and the current Radio-Mod share the hash `DEC616E9`
and the load address, so each loads the other's apps. Whether an app then works depends on
the functions below.

### App functions that do nothing

They keep their place in the table of 75 but were emptied to save space.

| | Kestrel 2.0 | Radio-Mod |
|---|---|---|
| Drawing | `draw_line`, `draw_circle` | |
| Sound | `tone_on`, `tone_off`, `read_mic_level` | `tone_off`, `read_mic_level` |
| Receiver | `set_monitor`, `read_rf_gains`, `adjust_rf_gain`, `squelch_open` | `set_monitor`, `read_rf_gains`, `adjust_rf_gain` |
| Frequency search | `freq_scan_enable`, `freq_scan_disable`, `check_freq_scan`, `tune_search_candidate` | |
| VFO | `get_master_wide`, `save_master_subaudio` | |
| Clock | | `utc_get`, `utc_set` |

Kestrel's own apps do these jobs by writing the radio chip's registers themselves; the
shared code for that is in `firmware/apps/kit.rs`.
