# Ideas

Collected with Kara on 2026-12-26 and sorted out since. **Nothing here is decided,** except that Kara wants the data link one day. What has been built is in [the plan](PLAN.md).

What isn't needed every day is fetched from the memory chip instead of filling up the program ([how](../firmware/README.md)). Where they lie there's room for two more like the ones there are, and elsewhere in the chip 80 KB are free. The place of the languages has 32 KB left, and a new program with some forty words takes 10 to 15 of those, for its words and their letters in fifteen languages. In front of it another 28 KB are free. The program itself hardly notices a new one, but it has only 0.2 KB left ([English words that only screens from the memory chip need](../firmware/README.md) can still move there, some 500 letters of them), so one that has to know what the radio is doing, as "First steps" does, has to be frugal there.

"License" means sending, which takes a ham license. Listening takes none.

## Sending and receiving

| Idea | License | Needs | State |
|---|---|---|---|
| **Data link (wanted):** messages and files from one radio to another, or to everyone who listens | yes | firmware | short texts are built, ["Messages"](PLAN.md#short-texts); the rest is to build. [More](#the-data-link) |
| **Home base:** a radio on the computer at home, and texts to it from the other one. It answers, or passes a message on | yes | data link, programming cable | to build |
| **Pager:** the computer texts the radio one carries: storm warning, doorbell, server down | yes | home base | to build |
| **Switches:** lights or the garage by text, with a one-time code so that nobody can fake it | yes | home base | to build |
| **Quick messages:** "On my way", "Need help" with one key and a receipt | yes | firmware | built, with a few keys: eight phrases in "Messages" |
| **Messages that arrive while something else is on the screen** | no | firmware | to build: the modem works on real radios since 2026-12-28. Does it disturb what one hears? |
| **Car mode:** big letters, a loud tone for a new message, one key to answer, no typing | yes | quick messages | to build |
| **Robot voice:** reads messages aloud | yes | quick messages | not wanted (Kara, 2026-12-27); the factory firmware plays its voice through `PA11`, so the hardware could speak |
| **Find my car:** one radio stays in the car, the other shows warmer or colder | yes | firmware | built, "Hide a radio" and "Find a transmitter", for an hour at a time |
| **Range test:** one radio sends a tiny message now and then, the other one is carried away and shows how many arrive | yes | firmware | to build, on top of "Messages" |
| **Buddy alert:** two radios check on each other, and warn when one is out of range | yes | data link | Kestrel's Range check comes close |
| **Sensors:** a small board on the radio's port sends temperature, a leak, an open door | yes | data link | to build |
| **Serial cable without the cable:** what goes into one radio's port comes out of the other's | yes | data link | to build |
| **Relay, coverage map, two-player game, hide and seek** | yes | data link; the relay takes a third radio | to build |
| **APRS:** position on a public map, 67-character messages to email or phones, replies come back | yes | AIOC, Direwolf | exists, not tried on this radio |
| **Email by radio** (Winlink) | yes | AIOC, a gateway nearby | exists |
| **Radio voicemail:** the computer records the calls one misses | no | AIOC | to build |

## For somebody's first radio

Kara, 2026-12-31: the radio itself is done, and what it needs now are small programs that fit a first radio, like the exams, learning Morse and the questions about licenses that are there already. No games.

| Idea | Needs | State |
|---|---|---|
| **First steps:** fifteen small adventures. It says what to do, goes there, and notices by itself when it has happened | firmware | built on 2026-12-31, ["First steps"](PLAN.md#the-screens) |
| **What do I say?** The words for the first call, an answer, a radio check, a goodbye, an emergency and so on, with one's own call sign in them, for hams and for families. They stay on the screen while one talks | firmware | built on 2026-12-31, ["What do I say?"](PLAN.md#the-screens) |
| **Spelling alphabet:** type a name, and there stands "Kilo, Alfa, Romeo, Alfa". And to practice: the radio shows a K, one thinks "Kilo", and the next key says whether that's right. | firmware | built on 2026-12-31, ["Spelling alphabet"](PLAN.md#the-screens). The Q codes are in "Ham lingo" |
| **Ham lingo (Kara, 2026-12-31):** what hams say and what it means, for whoever hears it for the first time | firmware | built on 2026-12-31, ["Ham lingo"](PLAN.md#the-screens), 80 words |
| **The lingo as a quiz:** the radio shows what a word means, and one picks the word from three, as in the license practice. What one doesn't know comes back | firmware | to build |
| **Only a star when a channel goes on the watch list (Kara, 2026-12-31):** once people are used to the blue key, holding it doesn't need a screen that explains it. A star on the channel's own screen would do, and it would also show later that this one is on the list. For now the explanation stays, because somebody new wouldn't know what the star means | firmware | later |
| **How far can I talk?** What's realistic in town, in the open, from a hill, for the channel one is on, and what helps: outside, higher, the antenna upright | firmware | to build |
| **They can't hear me:** checks battery, channel, shift and tone, and repairs what's wrong | firmware | to build |
| **Which license do I need?** Three questions, and what fits: none, GMRS or ham, what it costs, whether there's an exam, and a QR code to the official page | firmware, and somebody who looks the rules up again now and then | to build |
| **Which repeaters work here?** The radio lies on the windowsill for an hour, listens to the nearest ones in turn, and then shows which ones it has really heard, and how strong | firmware | to build |
| **Sending Morse, to practice (Kara, 2026-12-28):** the other half of "Learn Morse". One keys a letter or a word with a side key and hears it, and the radio writes down what it understood, and whether the dashes are long enough. With one key by hand, or with two, one for dots and one for dashes, whose lengths the radio makes. Not the talk button, so that nobody gets used to pressing it without meaning to talk | firmware | to build. The keys are looked at every 4 ms and a dot lasts 100 or more, and what reads Morse is there: some 500 bytes, and that part has 1,500 left |
| **Lend mode:** locked to one channel with a huge name, so that anybody can use the radio | firmware | to build |

## Listening only

| Idea | Needs | State |
|---|---|---|
| **Antenna test:** a weather station sends all day with the same strength. Measured with one antenna, then with the other, and the difference is on the screen | firmware | to build; the meter of "Find a transmitter" is there |
| **Morse from a repeater:** they give their call sign that way, as a tone in an ordinary FM channel. "SSB and Morse" reads only what switches the wave itself on and off | firmware | to build, if the chip says how loud a tone is |
| **P25,** the digital voice of many police and fire departments, and of some hams (Kara, 2026-12-28) | nothing after all | **built in on 2026-12-29:** [P25.md](P25.md). The radio chip's modem brings half of the signal to the processor, and that's enough. Still ideas: following a large system from its control channel to the voice, and learning a Phase 2 system's three numbers there. Without them its calls stay closed, so Phase 2 only opens our own test signal so far ([where it stands](P25.md#phase-2-where-it-stands)) |
| **Less hiss** between two words of a weak station. The radio chip could do it by itself, but it swallows the soft sounds of the words with it. The processor could do it better: 12 dB lower, and nearly every word is still understood ([worked out](HARDWARE.md#what-the-plain-chip-does-to-a-voice)). First comes better reception (Kara, 2026-12-31): a filter against noise is built, and a little less treble would be possible | firmware | later, if it's still wanted |
| **Weather alarm** for one county | firmware | the chip lists the mode for the alert codes, unproven here |
| **Where am I?** from the FM stations that come in, instead of the weather stations | firmware | the radio has the driver and the list |
| **What the FM stations play:** their own text, RDS | firmware | the FM chip should be able to read it |
| **Emergency channels in the radio's own language:** on a Spanish radio they still say "Rescue teams" and "Coast Guard", because the list has only one name for each | the lists, firmware | to build |
| **Share a channel:** a QR code with name, frequency, shift and tone, for any phone | firmware | built, "Share this channel" |
| **Missed calls:** who called meanwhile, by name. Ordinary Baofengs can send an ID number | firmware | Kestrel shows the digits |
| **Quiet channel:** listens to all family channels for a minute, and suggests a free one | firmware | built, "A quiet channel", for hams as well |
| **What's that?** a best guess at an unknown signal, from its frequency, width, rhythm and tones | firmware | to build |
| **Train detector:** freight trains' rear units on 457.9375 MHz, 1,200 baud | firmware | the chip lists a mode that looks right, unproven; packets in [PyEOT](https://github.com/ereuter/PyEOT) |
| **Trucker mode:** CB channel 19 (27.185 MHz, AM) for road talk | firmware | Kestrel tunes 26.965 to 27.405; the small antenna won't hear far |
| **Long-distance alarm:** a station that one normally can't hear | firmware | to build |
| **Meteor counter:** the moments when a meteor's trail reflects a far-away FM station | firmware, an empty FM frequency | known method |
| **Ghost alarm:** somebody moves in the room, seen in the wobble of a steady station's strength | firmware | shown in research with FM stations, unproven here |
| **Key check:** does a car key transmit, and how strong against last time | firmware | to build; 315 or 433.92 MHz |
| **License trainer:** the 409 questions of the Technician exam (public domain, valid to 2030-06-30) | firmware | built, "License practice", without the twelve that need a drawing. Since 0.5.0 with General and Extra, too, and one chooses which exam it's for |
| **Radio to text:** the computer writes down what's said | AIOC | to build |
| **Plane picker:** click a plane, and the radio tunes to its controller | a computer at the cable | to build |

## The data link

- The radio chip has a modem: 1,200 baud, by its list of registers also 2,400. That's about 100 to 200 bytes a second. A text takes about a second, a page of text 20, a picture of 10 KB nearly two minutes.
- Kestrel's Messages uses it for texts of up to 36 characters with receipts. Radio-Mod's TEXT has run between two real radios, at 450 baud.
- Beowulf's Messages does the same with the same packets, and in the emulator the two understand each other. Neither has been tried on the plain chip.
- To build: any data instead of short texts, big things in numbered pieces with the missing ones sent again, and the link to the computer.
- The rules (47 CFR 97.111, 97.113 and 97.119, read on 2026-12-26): telecommand, telemetry and information bulletins are allowed. Hiding what a message means, business, and broadcasting to the public are not. A code that
  proves who sent something is fine, as long as the message itself can be read. The call sign at least every ten minutes.

## A radio that a computer controls

As [Quansheng Dock](https://github.com/nicsure/QuanshengDock) does it for the UV-K5.

- Control, a live spectrum and data can go over the programming cable. Pressing keys, copying the screen and reading the radio chip already do (`firmware/core/src/cable.rs`).
- Voice can't. The processor only measures the microphone's level and the battery; what's heard goes from the radio chip straight to the speaker. That takes a cable with sound, such as the
  [AIOC](https://github.com/skuep/AIOC): sound card, serial port and talk button in one, tried with Quansheng Dock on a UV-K5, not on this radio.
- The radio has to stop transmitting by itself when the computer goes quiet.
- **Kara's idea of 2026-12-28:** one more app that a program on the computer starts over the cable. Then the computer has the radio: frequency, tones, talking, texts, and through the AIOC the sound, so it can do APRS and pictures by itself. The radio keeps three reflexes: it stops
  sending when the computer goes quiet, it knows where it may send and how strong, and a key takes it back. Tried with an empty app: it takes 68 of the program's last 112 bytes, and there's room for it in the memory chip. **It waits for an AIOC:** first it has to show that the radio's
  answers and its sound come through one.
- What such a program can't be is a receiver of its own: the radio gives away the sound it hears, not the signal. A receiver stick beside it could, with 2.4 MHz at once, and the radio would do the talking.
- **What Kara has in mind (2026-12-28):** type a ZIP code or click the exact spot, and a map shows what's nearby. A click tunes the radio, and one sees it on the picture of the radio in the program and on the radio itself. The program keeps the lists up to date, and there's room for messages, APRS, email and talking.
  **The click works with 0.4.0 as it is,** without any app in the radio: over the normal cable a computer presses the orange key (since 2026-12-31 it has to hold it) and types the frequency. On the emulated radio that takes a tenth of a second, the picture of the screen half a second more, and the radio adds shift, tone and AM from its own lists.
  Talking, APRS and email need the sound, so the AIOC. The map should be drawn from shapes of its own, so it works without the internet, and nobody else learns where one is.

## Apps that one chooses (Kara, 2026-12-28)

"I only want these 5 apps and nothing else." Today all apps are made together with the program, which knows by heart where each one lies and its checksum.

1. **Hiding:** ticks in the settings say which apps are in the list. All of them stay in the memory chip.
2. **Choosing in the installer:** the memory chip gets a directory of its apps, with name, place, length and checksum, and the program reads that instead of its own table. The installer writes what's chosen. If every app also gets the same doors, the sixth one included, a new one costs the program nothing, and
   that's the larger gain: the 150 KB that are free hold some 25 of them. They're still made for one version of the firmware, and an update brings all of them anew.
3. **Apps by others,** that run with any version: that takes a list of functions which never changes, and somebody who looks at each app, because one could transmit wherever it likes. Kestrel and Radio-Mod load apps this way, and theirs have to be made again whenever the interface changes.

The questions of the license exams were the beginning, in 0.5.0: they're only data, in a place of their own with a directory, and one chooses on the radio. In the installer one can't choose yet.

## Small faults that are known

Found by reading on 2026-12-28, and not repaired yet. None of them does any harm.

- **Two weather stations on one channel:** the group shows that channel twice, once under each name. The nearer one is what's heard. Leaving out the other takes 112 bytes of the program.
- **Steps of 12.5 kHz above 851 MHz, from the start.** Channels there are that far apart, but the arrows go by 5 kHz as everywhere else. So a scan from a typed frequency takes longer than it has to, and it passes every other channel
  2.5 kHz beside its middle, where a digital voice may not be understood any more. Until then one can set the step by hand: hold 1 (`Vfo::NEW` and `usual` in `firmware/core/src/`; seen on 2026-12-30).
- **Holding 1 or 5 on an ordinary channel** (step and width) does nothing, because they're for frequency mode, and the radio doesn't say so. That takes a new word in all languages.
- **While one of one's own channels is being changed in frequency mode,** the talk button uses the band's usual shift, as the screen says. A satellite's channel, or a GMRS repeater's, has its own frequency to talk on again
  once it's back in "Mine".
- **The storm alert during a scan:** it doesn't look then, and nothing on the screen says so.
- **CHIRP's Settings page** can't read the factory's settings from a radio with Beowulf ([why](../loader/README.md#chirp)). Handing out the newest entry as the factory does would open the page, but nothing changed there would have any effect. Worth more: that page setting
  Beowulf's own squelch, light, beep and the like.
- **Two radios fresh from one box** can have the same calibration and the same list of channels, and then the loader and the page take them for one: the second one gets no copy of its own memory chip, and `restore` doesn't
  ask whose copy it is. The processor's own number (`Hello.number`) would tell them apart as soon as Beowulf runs. Kara's two radios have the same calibration too, but their lists differ, so they're never mixed up.
- **A copy made under the factory firmware** comes over the cable without a checksum, and each block is read only once. The copy that counts is the one made after that, by Beowulf, and that one is compared with the radio.
- **The first ordinary voice on a channel loses its first moment,** 0.17 seconds in the emulator (2026-12-30): the radio finds out first that it's no digital one ([how](P25.md#how-thats-possible-without-a-wire)). It
  remembers only one channel where that's over, and for half a minute. So when two are watched, whoever talks on the other one than the last pays for it again.
- **"Back at" one of the places, and the green key does nothing,** if the memory chip has no part for the places: after an update that was broken off. Everything else that needs a part says so then (`Ui::around`, 2026-12-29).
- **Digital voices, small things for the next change** (the sixth reader, 2026-12-30, all calculated). Nobody would hear most of them, so the program stayed as it had been tried on the real radio:
  - Behind a fade that muted the voice there can be a gap of 4 to 7 milliseconds, because the speaker's reserve isn't filled again: `first = true` where `piece` returns early (`core/src/p25/mod.rs`).
  - One in 25 of the chip's old words fits to its neighbor by chance and is taken, every six or seven seconds, and then two to four signs are wrong. At the first look right behind a word, whatever is there could be thrown away unseen
    (`TMR17` in `src/digital.rs`).
  - When nothing comes, the speaker's ring isn't always looked after every two milliseconds, because the looks are 21 microseconds apart and the window has 16: `2_048 - 2 * AGAIN`.
  - An encrypted station that takes over is heard some 6 milliseconds longer, 46 at most, while the ring runs empty: `follow` could ask whether it's secret (`src/radio.rs`).
