# The first real radio

**It was on 2026-12-27.** Kara wanted the second radio to have Beowulf on the same day. In the evening both got 0.2.0, with everything repaired that the first hours had shown.

| | How it went |
|---|---|
| 1 ✓ | Both radios were copied, again and again. [What they showed](HARDWARE.md#two-real-radios) is in the programs |
| 2 ✓ | Kara wanted the dump after all, from both radios: `V0.22` is complete, and has gone back on a real radio ([how](STOCK-DUMP.md)) |
| 3 ✓ | The rehearsals with the real files passed. The bootloader is the one from the simulation |
| 4 ✓ | Beowulf went on both at the first try, by the two small side keys. Each has its whole copy of the memory chip |
| 5 ✓ | 52 of 55 screens are the same as in the emulator, dot by dot, and so is what the radio wrote down. In the busy view, noise looked like voices, at least at the computer's cable. And the FM radio showed what's in the next line |
| 6 | Kara: weather, FM and everything else works, but strong FM stations stay silent, the busy view says "Talking now" where nobody talks, and nothing comes from aircraft. [What was behind it](HARDWARE.md#what-the-plain-chip-does-on-the-air): see below |
| 7 | Talking works. Nobody has measured it yet: frequency, width, tone |

**What the real radio taught, and 0.2.0 does about it.** The emulator had been too kind; now it has the real chip's habits, and 0.1.0 fails in it.

| In 0.1.0 | In 0.2.0, tried on the real radio |
|---|---|
| The squelch took up to a second to open. Scans went past everybody; the battery saver, watching two and the storm alert missed them | It opens after 45 ms, and a scan stops at a real station. The battery saver, watching two and the alert are only tried in the emulator |
| Most FM stations stayed silent | Everything strong enough plays |
| The busy view took noise for voices, and the bars were green with nobody there | No voice where there's none, and the bars are gray until somebody talks |
| Squelch 1 to 9 all did the same | Each level takes a cleaner voice than the one before. Tried in the emulator only |
| A sent voice was shaped as in Baofeng's V0.14 | As in V0.22, the version these radios came with. Nobody has listened to it yet |

**Open:** aircraft, away from the computer. A call while the battery saver sleeps, and on the second of two channels. The storm alert on a Wednesday. How a voice sounds that's sent. The frequency and
width of what's sent, with an SDR.

Below is the list as it was for that day.

## Before that day

1. **Both radios: what's inside?** Turn it off, hold the key **8**, and turn it on. The first line has to say `5RHNRF`, with or without a B at the end. Anything else:
   stop, Beowulf fits no other board. **Done: both say `5RHNRF`, `V0.22`** (2026-12-27). That's the FD6818, and Beowulf fits it since that day.
2. The programming cable (Kara has one), both batteries full, antennas on.
3. Is there a ham or a GMRS license? Without one, step 7 waits.

## The day

| | What happens | What Kara does | The radio afterwards |
|---|---|---|---|
| 1 ✓ | Both radios are copied: channels, settings, calibration | plugs the cable in | unchanged |
| 2 | The first radio hands out its factory firmware, all but 1 KB of it, and its bootloader | puts tape on it, and holds both small side buttons, orange and black, while turning it on | **no factory firmware any more**; it only wakes up in flash mode |
| 3 | Rehearsals in the simulation with what it has given: step 4, and the second radio's part for later | nothing | the same |
| 4 | Beowulf goes on it | the two buttons once more | runs Beowulf |
| 5 | The same keys on the radio and in the emulator: 60 screens compared dot by dot, the radio chip's settings, and what was written down | nothing, three minutes | is set up for Seattle |
| 6 | Hands, eyes and ears | the list below | ready to use |
| 7 | Talking | the list below | |

**Up to step 1 nothing has changed.** Step 2 can't be taken back, and **it isn't needed any more**: an older factory firmware for this board is public. It would only get exactly V0.22,
which nobody has made public. Kara was told that it can be left out. It would be worth doing because the missing 1 KB is in the second radio: with it the factory
firmware can be completed on any later day, and the second radio gets back what it gave ([how](STOCK-DUMP.md#4-two-radios-two-dumpers)). If Beowulf went on
straight away, that chance would be gone. **Step 4 only if step 2 says that the first radio has given everything it has.** Beowulf wipes what's left.

### 6. Hands, eyes and ears

First turn it on with the **red key held**: all settings are new again.

1. The picture is the right way round, light on black, the marked line light blue, the battery green. It looks like the one on the computer. Names and headings are large: those letters
   come from the memory chip.
2. Tick all three answers and type your ZIP code. Is what it finds near you right?
3. Lime: groups. Green: options. Red: back. Orange: frequency. Blue: last channel. Arrows: next channel. `*`: weather. `#`: the list.
4. `1` and `5`, quickly: channel 15. Hold `0`: squelch.
5. The orange side key: busy view. The small black one: flashlight. Then tap the black one five times, quickly: it asks. Green: how loud is the alarm, and does the light say SOS with it? A key ends it. **Nobody
   touches the talk button now,** those channels are for real emergencies. Turned off and on, it has to be over: no orange "Emergency" at the top.
6. `*`: is the weather station clear, and does the knob change how loud it is?
7. Hold the orange side key: noise. Again: quiet. With nothing but noise the bars have to stay near the left end, on 2 m as well as on 70 cm. If noise alone lights half of them, this chip
   reads signals differently from what UV-K5 firmware says, and I change a number.
8. Fifteen seconds without a key: the light goes out. Any key: it's back.
9. Off and on: the same channel.
10. `BAND 0`, the group "Heard", for five minutes: what does it find? And `BAND 7` near a railroad, an arrow held.
11. Leave it alone for ten seconds, then talk to it from another radio: how much of the first word is missing? Hold `3`: the battery saver off, and once more.
12. Two channels: `BAND 1 5`, `1 2`, hold the blue key. The bottom line says "Channel 5". Talk on 5 from another radio: it shows it, within a second.
13. With ordinary walkie-talkies, if there are any: green key, "Match a radio", and hold down talk on one of them right beside it.
14. FM radio: `BAND 5`. Are the stations right, and does a strong one sound clear, without a hum or a whistle? Is it as loud as a channel, and quiet between two stations? Then
    a call from another radio on the channel beside the blue key: the music has to stop for it, and come back.
15. The storm alert: hold the green key, "Storm alert" on. The channel must stay quiet, without a click every four seconds. On a Wednesday between 11 and noon the weather
    station tests its alarm: does the radio go there? Until it has done that once, nobody should rely on it.
16. On a repeater's channel, hold orange: "Direct" on the screen, and its other frequency. Hold it again: back.
17. **The talk button: it has to say that talking is off, and the red light stays dark.** Then hold `4` for hands-free and shout: still dark.

### 7. Talking, with a license

Antenna on, low power, a free frequency, for a ham 446.000 for example, and the call sign. Five seconds are enough.

1. The second radio hears it, still with its factory firmware. Does the voice sound natural, and as loud as others?
2. Let go: it stops at once, and the green light may come on again.
3. The SDR on Kara's computer can listen along and measure the frequency, the width and the tone.
4. A repeater nearby: does it answer?
5. Hold `4`, hands-free, medium: does it hear a normal voice at arm's length, and does it keep quiet when nobody talks? The three steps are Kestrel's numbers, and this is where they show. Holding the red key ends it.
6. Touch tones: hold the talk button and press `1`, `4`, `6`. The second radio hears three clear tones, this one's speaker plays them softly, and in between the voice is back. A
   phone's keypad app shows whether they're right; a repeater that answers to one shows it best.

## If something's wrong

| What you see | What we do |
|---|---|
| You want the factory firmware back | For a radio that says `5RHNRF`: Baofeng's public V0.14 with `dumper/dump.py stock` ([how](STOCK-DUMP.md)). It works in the simulation; yours would be the first real one |
| Step 1 finds nobody | Push the plug in, it takes some force. Is the radio on its normal screen? Otherwise k5njm's program, which has read a real one ([how](STOCK-DUMP.md#2-programming-cable)) |
| Flash mode doesn't come up with orange and black held | Once more, with the big talk button held as well. That's how [somebody with this board](https://github.com/dhartmann1979/N8-Baofeng-K5Plus/issues/2) got there |
| Step 2 breaks off, or nothing arrives | The same command again, with the same radio. Never with the other one; the program refuses it, too |
| Step 2 says `STOP HERE` | We stop. No Beowulf on this radio, and the other one stays as it is, until I know why |
| Dark screen after step 4 | Hold both side buttons, turn it on, install again. If it stays dark: [N8-K5Plus](https://github.com/dhartmann1979/N8-Baofeng-K5Plus), its file for `NRF`, is known to run on a board with V0.22. (Kestrel is only for boards with a B.) The bootloader is never touched, so this always works |
| A mirrored picture, wrong colours, a key that does something else | We fix the program and install again, a minute |
| Nothing heard, or noise all the time | `beside.py` shows which setting of the radio chip is different |
| It restarts by itself | Remember what you did last, and tell me |
| It gets hot, or sends without the button | Battery off. Then we look for the reason in the simulation |

## The commands

From the project's folder, with the cable at `/dev/ttyUSB0`. `$PY` is a Python with `unicorn` and `capstone`, for the simulation; the programs that talk to a radio need nothing but Python.

```sh
python3 -m venv .venv && .venv/bin/pip install unicorn capstone && PY=$PWD/.venv/bin/python

# 1, each radio, turned on as usual
python3 loader/beowulf.py backup

# 2, the first radio, turned on as usual
LLD=$PWD/firmware/.toolchain/rustup/toolchains/1.100.1-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-unknown-linux-gnu/bin/gcc-ld
(cd dumper && PATH=$LLD:$PATH make)
python3 dumper/dump.py

# 3
GIVEN=$(echo ~/beowulf-backup/radio-*/firmware)
BOOTLOADER=$GIVEN/bootloader.bin $PY loader/test_loader.py       # does Beowulf go on with this bootloader?
$PY dumper/rehearse.py $GIVEN                                    # and is the second radio's part safe, for later?

# 4, in flash mode again
python3 loader/beowulf.py install

# 5
$PY loader/beside.py /dev/ttyUSB0 backup/beside
```

The second radio's part, on another day: `python3 dumper/dump.py` once more, with that radio at the cable.
