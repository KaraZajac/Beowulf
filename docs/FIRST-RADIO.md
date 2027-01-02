# Beowulf on real radios

**Beowulf 0.8.1 runs on one of our two radios since 2027-01-01,** and a few hours later a version for a test came after it, which says 0.8.2 and isn't released. 0.8.0, 0.7.1 and 0.7.0 came on the same one the evening before, 0.6.0 on 2026-12-30, 0.4.0 on both on 2026-12-28, and 0.2.0 on 2026-12-27. Both say `5RHNRF`, `V0.22`, `Factory`. Everything else here is what has been tried on them, what hasn't, and what to look at on another one.

**A third one has it since 2026-12-28, too, the first that isn't Kara's.** It says `5RHNRF` as well, and it still had Baofeng's own firmware. Its owner put Beowulf 0.4.0 on it from the browser and says that everything worked
perfectly. What exactly was tried on it we don't know.

## What has been tried

| | How it went |
|---|---|
| Copying what the factory firmware gives away | Again and again, on both. [What the copies showed](HARDWARE.md#two-real-radios) |
| Getting the factory firmware out | Complete, `V0.22`, from the two together ([how](STOCK-DUMP.md)). Both radios were as before afterwards |
| Putting the factory firmware on | It went back on one radio and runs, with the program for the dump. From Beowulf back to it, from the browser: on one of Kara's radios, on 2026-12-30. With `loader/beowulf.py stock`: only in the simulation |
| Installing Beowulf | On both at the first try, holding the two small side keys. Updates go on without any keys |
| The installer in the browser | It brought both from 0.2.0 to 0.4.0, on 2026-12-28, and the same day it put Beowulf on the third radio, over Baofeng's own firmware. The way back, on 2026-12-30, on one of Kara's |
| The screens | A program pressed the same keys on the radio and in the emulator. 52 of 55 screens were the same, dot by dot, and so was what the radio wrote down. The other three led to two faults, and those are repaired |
| What came after 0.2.0: the apps, called extras then, the languages, the call sign | On 2026-12-28, the morning they went on both radios, Kara tried them: everything works, the license practice, the Morse lessons, the messages and the QR code by name. Nobody has measured anything yet |
| Messages | A text from one radio showed up on the other, and the first one said "delivered" (Kara, 2026-12-28). So the modem of the plain chip works, in both directions |
| CHIRP | It works in both directions, as a Baofeng 5RM: it read the 22 channels of a real radio, and wrote the list back without them (Kara, 2026-12-28). Its Settings page doesn't work with Beowulf ([why](../loader/README.md#chirp)) |
| The headset from the box, in the side jack | The weather station is heard in it, and another radio heard its microphone (Kara, 2026-12-28) |
| Receiving | Weather and FM stations come in clearly. A scan stops at a real station. With all channels shown at once, noise isn't taken for a voice |
| Between two words | With 0.6.0 it's "oddly scratchy/muted" there, beside a UV-82, and more so with weak stations (the owner of the third radio, 2026-12-30). Measured in the night after it, and changed in the source ([what it was](HARDWARE.md#what-the-plain-chip-does-to-a-voice)). The day after, a filter against noise came to it, measured on one of Kara's radios: a station that crackled all the time with noise 6 dB below it hardly does any more. Kara has listened to it from that radio's own speaker: much better than before, with some hiss left. The owner of the third radio hasn't heard it yet |
| Talking | It works. Nobody has measured it yet: the frequency, the width, the tone, how a voice sounds |
| Digital voices (P25) | On one of Kara's radios, on 2026-12-29 and in the night after it, with a version for tests, and with our own signal from a HackRF: twelve calls of 20 seconds, six of each kind, without a single gap. Encrypted ones stayed closed, and a scan stopped for the one and passed the other. The version for everybody has been on that radio since, and in the morning Kara listened to both kinds on it, from the HackRF again: "pretty decent". The first real station came in well, too, but with a loud noise or a pop right before the voice now and then: that's repaired in the source, and nobody has heard the repaired version yet ([more](P25.md#what-a-real-radio-did)). **On the third radio, with 0.6.0, a real station in another place can be understood, too** (its owner, 2026-12-30). It was quiet, and there was a loud noise at the end of each call: both are repaired in the source. The noise is gone on one of Kara's radios, with our own signal, and nobody has heard the louder voice from a radio yet |
| How surely it knows a digital voice | On one of Kara's radios, in the evening of 2026-12-30, with our own signal from a HackRF: it followed 22 of 22 short calls, eleven of each kind, and of Phase 2 26 of 26, half of them 24 dB weaker. Of 47 looks at a real weather station it took none for one. An ordinary voice is let through after a sixth of a second, a digital one after a quarter |
| Phase 2 of the digital voices | Only of the made-up system that our own signal has: it can't open a real one yet. In the afternoon of 2026-12-30 a voice came out of the speaker in some of five tries, and it wasn't good. [Why, and what's been done about it](P25.md#phase-2-where-it-stands) |
| The keys since 2026-12-31 | Blue for one's favorites, their list and its scan, orange for the apps, held for a frequency: on one of Kara's radios the same day. She has used them, and they work well |
| Which tone somebody has, in frequency mode | On one of Kara's radios, on 2026-12-31, with our own signal from a HackRF. At the first try it knew both digital codes, and no tone at all: to the chip a tone looks like a code, too, and the program believed that ([more](HARDWARE.md#finding-a-tone)). Repaired on the same evening, it was right for eight voices out of eight, each a real one: 67.0, 103.5, 162.2 and 254.1 Hz, the codes 023 and 754, and two deep voices with nothing under them. It takes the radio about a second |
| The beeps of its own | On one of Kara's radios. In the evening of 2026-12-31 a computer at the cable chose all eight, and each took exactly as long as it should. Then Kara tried them: "it looks like its working" (2027-01-01). The notes of the end beep go out as strong as those of [Baofeng's own](HARDWARE.md#the-beep-at-the-end) |
| 0.8.1 | On one of Kara's radios, on 2027-01-01, from the release file. Channels, settings, messages and the calibration were the same afterwards, byte for byte. Then a computer at the cable pressed its keys, listening only: the search for FM stations goes on after the weather now, "Heard" went through the bands and stopped where something stood out, and its own frequency and the channel came back as they were. Where the radio was, at the computer, noise hid the weather station most of the time |
| The search for FM stations | On one of Kara's radios, at a computer, where noise alone is strong enough for a station: with 0.8.1 it stopped at the very next step each time. The one that came after it, on the same day (2027-01-01), went once around the dial in 28 stops and back in 30, and something played at each of them. 21 of the 28 stations in its list were among them ([how](HARDWARE.md#the-fm-chip)) |
| 800 and 900 MHz | Listening only, on 2026-12-30: it hears what's there, a digital voice at 850 to 860 MHz among it, but weaker than a receiver made for it. Between 630 and 840 MHz it's deaf ([measured](HARDWARE.md#what-the-plain-chip-does-on-the-air)) |

## What's open

- **Digital voices** in the version for everybody, and of real stations, above all of systems with several towers. And talking right after one: the radio chip gets its usual speed back and two milliseconds to settle, and nobody has measured yet whether that's enough.
- **Police and fire** (since 0.9.0) has been on one of Kara's radios since 2027-01-01: a round through 53 channels takes 1.15 seconds there, beside a computer. It got stuck on a channel where something buzzed ([what that was](HARDWARE.md#what-the-plain-chip-does-on-the-air)), and since then this scan wants to hear one step cleaner. That went past it, and ten minutes of looking through everybody around never got stuck. What's open: whether it stays with a real call, in P25 above all, and how much there is to hear around here at all.
- **"Where am I?"** (in no release yet) is on one of Kara's radios since 2027-01-02, in the version that writes down what it hears. At one place, in a house beside a computer, it was 5.5 to 7.5 miles off, three times in a row ([docs/POSITION.md](POSITION.md)). How it is outside, among hills and far from any city, nobody knows yet.
- **The memory chip is read twice as fast** since then, on the same radio: 7.5 MHz, where Baofeng has 13. Nothing has gone wrong there so far.
- **The storm alert,** and **the emergency mode:** until they've worked on a real radio, nobody should rely on them. Every Wednesday between 11 and noon the weather stations test their alarm.
- **How loud everything is** ([since 0.9.0](HARDWARE.md#how-loud-what-is)): digital and ordinary calls are equal now, with a voice from a HackRF on one of Kara's radios, and the knob does the same for both. What's open: a real station, and aircraft beside the others.
- **Aircraft:** none have been heard so far. The noise there was too strong, at least beside a computer ([measured](HARDWARE.md#what-the-plain-chip-does-on-the-air)).
- A call while the battery saver sleeps, and in the scan of the watch list. And one that has to stop the music.
- **First steps, "What do I say?", the spelling alphabet and the ham lingo:** they've passed every test in the emulator, and nobody has said yet what they're like on a radio.
- **The beeps on the air:** that nothing of the first one gets out, and how strong the last one arrives. Nobody has measured either. And beside music the key's beep may click: since 0.8.0 it comes out of the processor, and not out of the radio chip any more.
- A privacy code: that the radio opens for somebody with the right one, and stays silent for everybody else.
- The nine steps of the squelch, touch tones, hands-free talking. With the squelch at 1 or 2: does it close when a station with noise around it goes off? Until 0.8.0 it may not have ([why](HARDWARE.md#what-the-plain-chip-does-to-a-voice)).
- Matching a friend's radio (its search for the tone works since 2026-12-31, the rest of it nobody has tried), searching the bands, hearing others without the repeater, noticing that it's somewhere else.
- Channels from a file, with `loader/beowulf.py`.
- **The license practice with three exams** to choose from, and its questions in a new place in the memory chip. It has passed every test in the emulator and is on a radio with 0.6.0, but nobody has said yet how it works there.
- **The new functions in depth.** They work, and nobody knows more than that: how far a message carries and how many get lost, how well a voice in SSB can be understood, whether the Morse is written down right.
- "Find a transmitter" with a real one: where the chip's meter ends, and what its filter holds back beside a signal. One radio with "Hide a radio" and the other one looking for it shows both.
- What it sends, measured with a receiver on a computer.
- **Radios whose first line ends with a B:** one runs 0.8.1 since 2027-01-01, a user's ([their words](https://github.com/KaraZajac/Beowulf/issues/2)), and that's all we know. Whether it hears and talks as well as the others, nobody has said yet.

## What the first two radios taught

The emulator had been too kind. Now it has the real chip's habits, and 0.1.0 fails in it.

| In 0.1.0 | In 0.2.0 |
|---|---|
| The squelch took up to a second to open. Scans went past everybody; the battery saver, watching two channels and the storm alert missed them | It opens after 45 ms, and a scan stops at a real station. The battery saver, watching two and the alert are only tried in the emulator |
| Most FM stations stayed silent, because the chip hardly ever says "that's a station" | Everything strong enough plays |
| With all channels shown at once, noise looked like voices, and the bars were green with nobody there | No voice where there's none, and the bars are gray until somebody talks |
| Squelch 1 to 9 all did the same | Each step takes a cleaner voice than the one before. Tried in the emulator only |
| A voice that's sent was shaped as in Baofeng's V0.14 | As in V0.22, the version these radios came with |

## Trying it on another radio

For somebody with a `5RHNRFB`, or anybody who wants to know. Install it as [the loader's page](../loader/README.md) says, then turn it on with the **red key held**: all settings are new.

1. The picture is the right way round, light on black, the marked line light blue, the battery green. Names and headings are large: those letters come from the memory chip.
2. Tick all three answers and type your ZIP code. Is what it finds near you right?
3. Lime: groups. Green: options. Red: back. Orange: apps. Blue: your favorites. Arrows: next channel. `*`: weather. `#`: the list.
4. `1` and `5`, quickly: channel 15. Hold `0`: squelch.
5. The orange side key shows all channels, the small black one is the flashlight.
6. `*`: is the weather station clear, and does the knob change how loud it is?
7. Hold the orange side key: noise. Again: quiet.
8. Fifteen seconds without a key: the light goes out. Any key: it's back.
9. Turn it off and on: the same channel.
10. `BAND 0`, the group "Heard", for five minutes: what does it find? And `BAND 7` near a railroad, an arrow held.
11. Leave it alone for ten seconds, then talk to it from another radio: how much of the first word is missing? Hold `3`, then green: the battery saver is off. Once more.
12. Your favorites: `BAND 1 5`, hold the blue key: "On your list: 1". `1 2`, hold it again, and on a third channel. Press blue: are they all there? Press it again: the radio scans them. Talk on each of them from another radio, also after half a minute without a key: it
    stops there within a second, and your talk button answers.
13. With an ordinary walkie-talkie: green key, "Match a radio", and hold down talk on the other one right beside it.
14. FM radio: `BAND 5`. Are the stations right, without a hum or a whistle? A call from another radio on the channel beside the red key has to stop the music, and then it comes back.
15. The storm alert: hold the green key, "Storm alert" on. The channel must stay quiet, without a click every four seconds. On a Wednesday between 11 and noon: does the radio go to the weather station?
16. On a repeater's channel: green key, "Hear directly": "Direct" on the screen, and its other frequency. Red: back.
17. On a ham channel: orange key, "See the band". Within two seconds every signal is a bar, and the mark is at the strongest one. Does the name fit? The arrows go to the next one, lime zooms, green
    goes there. Is every station a single thin bar, or does a strong one smear over its neighbors?
18. Then orange, "Who was on the air". Is every call in the list, on the right channel, about as long as it was? Leave it open while somebody talks: the seconds count up, without a click in the speaker.
19. With a channel in Mine: orange, "My channels". Give it another name, move it, and look whether everything else is as it was. Read them with CHIRP, too. The screen says "Saving" for a moment.
20. Orange, "SSB and Morse": does it hiss, without a click for every picture? Now another radio talks on 146.520, and this one is typed to that: a whistle that changes with every 100 Hz. Is a real beacon or a voice
    on 144.200 to be heard? What does it make of Morse? With a long wire, `2 0 0 0 0`: WWV ticks every second.
21. Hold the green key, "Language": Japanese, and a look at a few screens. Do the words change at once, and are the letters whole? Then back, to English at the top of the list.
22. **The talk button has to say that talking is off, and the red light stays dark.** Then hold `4`, press green until it says "high", then red, and shout: still dark.
23. Tap the small black side key five times, quickly: it asks. Green: how loud is the alarm, and does the light say SOS with it? A key ends it. **Nobody touches the talk button now,** those channels are for
    real emergencies. Turned off and on, it has to be over: no orange "Emergency" at the top.

**With a license,** on low power and a free frequency, 446.000 for example, with the call sign, five seconds at a time:

1. Another radio hears it. Does the voice sound natural, and as loud as others?
2. Let go: it stops at once, and the green light may come on again.
3. A repeater nearby: does it answer?
4. Hold `4`, hands-free, medium: does it hear a normal voice at arm's length, and does it keep quiet when nobody talks? Holding the red key ends it.
5. Touch tones: hold the talk button and press `1`, `4`, `6`. The other radio hears three clear tones, this one's speaker plays them softly, and in between the voice is back.
6. Messages, with two radios that have them: both on the same channel, orange key, "Messages", and the call sign. One of them sends "OK" (green, down, green). Does it say "delivered" within four seconds,
   and does the other one show it? Then the other way round, ten times, and from the next room. If nothing arrives, what does another radio hear, a short rattle or
   nothing at all?

`python3 loader/beside.py /dev/ttyUSB0 FOLDER` presses the same keys on a radio and on an emulated one, and compares every dot and what the radio chip was told ([more](../loader/README.md#a-radio-and-its-emulated-twin)).
What it writes into FOLDER helps to find a fault. The pictures show the place that's set up, though, so look at them before you send them to anybody.

## If something's wrong

| What you see | What to do |
|---|---|
| The computer finds no radio | Push the plug in, it takes some force. Is the radio on its normal screen? |
| Flash mode doesn't come up with both side keys held | Once more, with the big talk button held as well. That's how [somebody with this board](https://github.com/dhartmann1979/N8-Baofeng-K5Plus/issues/2) got there |
| A dark screen after installing | Hold both side keys, turn it on, install again. The bootloader is never touched, so this always works |
| A mirrored picture, wrong colors, a key that does something else, or it restarts by itself | [Tell us](https://github.com/KaraZajac/Beowulf/issues): what the first line of your radio says, and what you did last |
| Nothing heard, or noise all the time | `beside.py` shows which setting of the radio chip is different |
| It gets hot, or transmits without the button | Take the battery off, and tell us |
| You want the factory firmware back | A radio that says `5RHNRF`: [`loader/beowulf.py stock`](../loader/README.md#back-to-the-factory-firmware) |
