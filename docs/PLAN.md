# Beowulf: the plan

What Beowulf is, what's decided, and why. Kara said "start building and emulating this firmware" on 2026-12-26, planning first. **Everything up to step 7 is built**
([firmware/](../firmware/README.md)), **and since 2026-12-27 it runs on two real radios,** since 2026-12-28 with 0.4.0 and on a tester's, too ([what has been tried there](FIRST-RADIO.md)).

## What it is

Firmware for the Baofeng UV-5RM that an average person enjoys: simple enough for a newbie, right for an old hat who just wants a
radio to work. You type a ZIP code and the radio sets itself up.

**Rules we build by**

1. One channel at a time. Whoever wants to hear several starts a scan.
2. Names and channel numbers first, frequencies and tones second.
3. A key does the same thing everywhere. The red key always leads back.
4. Nothing the owner entered is ever overwritten by a list.
5. When something doesn't work, the screen says why.
6. It receives from the first second. No animation, menu or list may stand in the way of the radio.

**Left out on purpose:** games, big pictures, a pet that lives in the radio.

## Decided

| What | Decided by Kara |
|---|---|
| FRS and GMRS channels with their codes are built in | 2026-12-26 |
| Talking on FRS and GMRS is off until the owner switches it on, after one plain sentence about the rule | 2026-12-26 |
| Outside the loaded area the radio asks before it loads new channels | 2026-12-26 |
| Busy view is in the first version | 2026-12-26 |
| A short turn-on animation is welcome, nothing that takes much space | 2026-12-26 |
| Radio firmware first, computer program later | 2026-12-26 |
| Beowulf is free and open source | 2026-12-26 |
| A free and open repeater list of our own, rather than somebody else's | 2026-12-26 |
| Packs to download for a region, perhaps languages too | 2026-12-26 |
| Built on Kestrel, so Beowulf is GPL-3.0 (see [inside the radio](#inside-the-radio)) | 2026-12-26, "start building" |
| The name: Beowulf | 2026-12-26 |
| Weather, aircraft, boats, trains and so on are lines of their own in the list of groups | 2026-12-27 |
| Every family channel is as strong as the FCC allows, low or medium, and the owner can set any of them to high | 2026-12-27 |
| The orange side key shows all channels at once, although it's the FM radio on the factory firmware | 2026-12-27 |
| Emergency by five quick taps on the flashlight's key: held, it would be too easy by accident | 2026-12-27 |
| A group of emergency channels, and an emergency mode: until the radio is turned off it can talk with full power on every channel it's capable of | 2026-12-27 |
| Baofeng's V0.22 is there for the way back, in [a repository of its own](https://github.com/KaraZajac/baofeng-5rhnrf-stock), apart from Beowulf | 2026-12-27 |
| Our own list of repeaters is free for everyone and any use (CC0) | 2026-12-27 |
| Extras (since 0.7.0: apps) from the memory chip, for whoever looks for them: first a picture of the band | 2026-12-27 |
| The places are in the settings, too: held down, the lime key alone was too well hidden | 2026-12-27 |
| No voice that reads channels aloud: most people turn that off. The room goes to languages, twelve and more, Japanese and French among them | 2026-12-27 |
| Police, fire, towns and counties around, by name, from the FCC's licenses. They get the place where the factory has its recorded voice, which Beowulf doesn't use, and the way back puts it there again | 2027-01-01 |
| The blue key is for one's favorites: held, it puts a channel on the watch list, pressed, it shows the list, and pressed again it scans it. And the orange key opens the apps, because more people want those than a frequency; held, it's frequency mode | 2026-12-31 |
| Beowulf is for people who want to get into ham radio: it lets them listen, practice and learn. What it calls apps was called extras until 0.6.0. Each one has a picture beside its name, and those for learning come first | 2026-12-31 |
| "What do I say?" begins with a page that says that others will hear you when you hold the talk button, and on which channel. Whoever has their first radio must not take it for a practice | 2026-12-31 |
| The radio itself is done, and now come small programs that make it a good first radio, as the exams and Morse do already: [the ideas](IDEAS.md#for-somebodys-first-radio). "First steps" is the first of them | 2026-12-31 |

## How it works

[All screens](img/screens.png) as the firmware paints them, with Seattle as the example, [turning on](../design/turning-on.gif) and [the keys](../design/keys.png). To press
on: [the page](../page/README.md).

### The first start

1. **Which language?** A list, each one by the name it gives itself, since 0.3.0. The questions after it are in that language.
2. **What's it for?** Family and friends, ham radio, just listening. Any of them. Family or ham channels that aren't ticked stay hidden and can be
   switched on later. Each group keeps its number, though, and that leads there all the same. What there is to listen to is for everybody.
3. **Where are you?** Five digits. Red key deletes, green key accepts, or skips it.
4. **Found near you:** how many of each and the nearest one, to see that it's the right place.
5. **Which licenses do you have?** GMRS, ham, both or none.
6. **Your call sign?** Only if ham radio is ticked, and since 0.4.0. A radio that had an older version asks once, right after it's turned on.

Every step can be skipped, and holding the red key skips all of them: family channels and
no talking. The radio listens all the while, and the talk button works.

### The groups

The lime key shows them, five on each of two pages. The arrows go through all ten, and so do the numbers `1` to `9` and `0`.

| | Group | What's in it | Loaded by |
|---|---|---|---|
| 1 | **Family** | FRS and GMRS 1 to 22, and the 8 GMRS repeater pairs. Hidden if it isn't ticked | always there |
| 2 | **Ham** | repeaters nearest first, the calling channels 146.520 and 446.000. Hidden if it isn't ticked | place |
| 3 | **Weather** | the nearest weather stations, or the seven channels | place |
| 4 | **Aircraft** | the airports nearby, and what's the same everywhere: emergencies, plane to plane, helicopters, small airfields, the space station | place |
| 5 | **FM radio** | the FM stations that reach the place, by call sign, in the order of the dial. Without a ZIP code it asks for one | place |
| 6 | **Boats** | all marine channels by their usual numbers, 1 to 28 and 60 to 88. It opens on 16, where everybody calls | worked out |
| 7 | **Trains** | the railroads' channels by their usual numbers, 7 to 97. Which one is in use nearby, a scan finds out: hold an arrow | worked out |
| 8 | **Police & Fire** | police, fire, 911, ambulances, towns, counties, schools, buses: whoever is around, by name, the nearest first. [One line each, however many channels they have](#police-and-fire). Behind them what was the group "Emergency" until 0.8.1: where hams call, rescue teams, boats 16, the Coast Guard, and the channels that teams from different places share in a disaster; the federal ones; MURS | place, the lists |
| 9 | **Mine** | whatever the owner keeps, and all channels written by CHIRP | the owner |
| 0 | **Heard** | who's on the air, on whatever frequency, in a list or not | radio sense |

The numbers of the boats are those of the [FCC's rules](https://www.ecfr.gov/current/title-47/part-80/section-80.373) (47 CFR 80.371 and 80.373), where ships and shore have a
frequency each, the ships' one. The trains' are the [railroads' own](https://www.qsl.net/n4jri/aar_ch.htm) (AAR). A scan leaves out boats 70, which is for computers.

**FM radio** comes from the radio's other chip, and that's a receiver of its own. So while it plays, the radio waits for calls on the last channel, whose name
stands beside the red key, and that's where this one leads back to. A call goes first: the music stops at once, on every screen. When it's more than a crackle and no finger is at the keys, that channel is on
the screen, and the talk button answers there. Six seconds after the last word the music is back. The talk button calls that channel, too. The weather in between changes nothing: it's still the same channel, and from the weather the red key leads there as well. In frequency mode, `8 8 5` is
88.5, and holding an arrow goes on to the next station: to the top of the next hill in the strength, silently, and with a ZIP code only on the odd tenths, where American stations are.

#### Police and fire

One picks who, not a frequency. "Seattle, Town" is one line in the list, and it has 102 channels. So the radio looks through them by itself as soon as nobody has talked for 0.7 seconds, with the name on the screen and how many there are. When
somebody talks it stays with them, like every scan, and shows on which frequency that is. The green key stays there for good. An arrow goes to the next one of the list, and an arrow that's held scans all of them together. Every other key does
what it does on a channel: the looking began by itself, so nobody has to end it first. Side key 1 shows all channels of the station at once, as bars.

**It looks by strength,** and only listens where there's somebody: that takes 8 ms for a channel and not 100. In the emulator it's once around 73 channels in 0.6 seconds, and around everybody near Seattle, 302 channels, in 4. Beside a
computer, noise alone can be stronger than somebody far away ([measured](HARDWARE.md#what-the-plain-chip-does-on-the-air)): the radio learns how strong it usually is, for each 20 MHz of the dial, and stops for what's 6 dB above that. On Kara's desk the noise stays within 1 dB on each channel, but differs by 10 and more from one to the next (344 channels, 2027-01-01). Worked out with that, it stops for nothing at 4 or 5 channels of 53, and a round takes a second. Other rules, such as smaller parts of the dial, were no better. While it looks, the squelch is
one step stricter than the owner's, and 4 at least, or it would get stuck where something only buzzes (one did, on a real radio). If a clean one never stops, such as an older network's own data, the star key leaves out that one channel until the radio is turned off. What calls itself data in P25 is left out without a key.

In frequency mode, under "Heard" and wherever else a frequency is known to belong to somebody around here, their name stands beside it now and not "Unknown". Nobody can talk there, as ever. [Where the list is from, and what it can't know](LISTS.md#police-fire-and-towns):
above all, who's encrypted.

In an emergency nothing of this happens by itself: the radio begins on the hams' calling channel, as before, and stays on whatever channel it's on, because that's where the answer comes.

**Storm alert:** when it's switched on in the settings, the radio looks at a weather station every four seconds, for less than half a second and without a sound. It's the one that was on last: `*`
goes to the nearest one, and on to the others if that can't be heard. If nobody is there any more, because the radio has traveled, for example, it tries that one and the nearest in turn, and stays with whichever
it can hear. A station sends its alarm, 1,050 Hz, for ten seconds before a warning; when the radio is sure, after two of them, it goes to
the station and says so. It doesn't look while somebody talks, or within two seconds after that. **And not during a scan, unless it's that of the watch list or of one station of police and fire, while all channels are shown at once, or in an app that has the receiver
for itself,** like messages, the picture of the band or SSB. In the others, like the practice for the license, it does. Every Wednesday between 11 and noon the stations test their alarm.

**An open squelch** (0 in the settings) means noise all the time, for whoever wants to hear the weakest ones. Music, scans and hands-free have to know
when it's quiet, so for them it's 1.

**Radio sense** has two halves.

- **Heard:** entering the empty group starts it, holding an arrow there starts it again. The receiver looks at 3,210 frequencies between 118 and 470 MHz, 5 ms each, so
  a round takes some 17 seconds. Where something stands out of the noise it stops, finds the exact frequency and the tone, and plays it for up to 8
  seconds. It remembers 16 finds until the radio is turned off. "Keep in Mine" keeps one for good. A repeater from the lists
  comes with its own shift and tone, any other one with the band's usual shift and the tone that was heard. Where a repeater listens there's no shift.
- **Somewhere new?** Every four minutes, while nothing else goes on, it reads the seven weather channels, which takes a twentieth of a second. It learns what they're
  like at each of the owner's places. When that no longer fits three times in a row it asks for a new ZIP code, or "Back again? Home" if another
  place fits. Red means no, and it learns. **How sure that is,** worked out with the real stations and a model of their range: at home one or two spots in a hundred
  seem strange; far away two of three are noticed at the first spot, and every other spot is another chance. Many large cities have their main station
  on the same channel, 162.550. FM stations tell far more, and that's what ["Where am I?"](POSITION.md) is for: the lime key on that question.

### The keys

Tap and hold for every key are in the [picture](../design/keys.png). The idea: five colored or marked keys, five jobs.

| Key | Tap | Hold |
|---|---|---|
| Lime, `BAND` | groups | places |
| Green, `MENU` | what you can do here | settings |
| Red, `EXIT` | back; from the weather and from music to the channel from before | everything back to normal |
| Orange, `VFO/MR` | the apps, and closes them again | frequency mode and back |
| Blue, `A/B` | the watch list, one's favorites; pressed again it scans just those | puts this channel on it; in the list it takes the marked one off |
| Up, down | next channel | scan the group |
| 1 to 9, 0 | channel number; in frequency mode, type | what's printed on the key in blue: step, power, battery saver, hands-free, width, backlight, scan the watch list, beep, talk limit, squelch |
| `*` | weather; in a scan, leave this channel out | key lock |
| `#` | near me: the channels of this group as a list, nearest first; each is heard while you choose | scan |
| Side key 1: orange, above the talk button | Busy view | open the squelch |
| Side key 2: small and black, below it | flashlight; five quick taps: [emergency](#in-an-emergency), a loud alarm and leave to talk everywhere | |
| With the talk button down | touch tones: `0` to `9`, `*`, `#`, and green, up, down, red for A, B, C, D | the tone lasts as long as the key is down |

**Touch tones** (DTMF) are how hams talk to a repeater's controller: switching it on, or linking it to another one far away. The tone goes out instead of the voice, at least a
tenth of a second long, whoever dials hears it, and the last eight stand on the screen. Not with locked keys, and not hands-free, where any key ends the transmission.

**Beeps of our own** (a user's wish; that they should sound like nobody else's was Kara's idea, 2026-12-31). Nobody has them who didn't turn them on: two lines in the settings, and each choice is heard right away.
"Start beep" says that one can talk now. Only the owner hears it: the transmitter has been on for 0.15 seconds by then, so whoever is far away, or a repeater, has opened, and the microphone opens behind the beep. Beginners often speak
too early, and their first word is lost. "End beep" comes when the button is let go, for everybody: over to you. Not in a text, a hidden radio's call, or an alarm, and hands-free has no first one, because whoever talks there is talking already.
There are four pairs (`firmware/core/src/beeps.rs`), and they can be mixed: **Morse,** R for ready and K for "over to you", which is the first letter that "Learn Morse" teaches; the horn of the king's hall; the dragon; and the sword.
MDC-1200, which was wished for, too, isn't planned for now: only radios with MDC could show its number, and on the family channels the rules allow data only for short texts and places.

**Hearing them directly** (hams call it reverse): the radio listens on the frequency the others use to talk to the repeater. Whoever can be heard that way is close enough to talk
without it. It's in the options of a channel with a repeater: only hams need it, and only now and then, so it has no key of its own any more (Kara, 2026-12-31). The same line, the red key or another channel ends it, and so does the talk button: the answer comes through the repeater.

**In frequency mode** every frequency comes with what usually goes with it: a repeater from the lists with its name, its shift and its tone, and elsewhere the usual shift of the band. Where a repeater listens there's none,
so nobody talks over it by accident. Shift, tone and width, each for itself, go along with the arrows and with a scan if the owner has set them by hand, and only give way to a repeater from the lists. Typing a frequency begins anew. A scan that's
called off puts everything back as it was.

**Which tone somebody has** (the wish of the third radio's owner, 2026-12-31): in frequency mode it stands at the bottom right, a good half second after they've begun to talk, T103.5 for example, or D023 for a digital code. It stays there until the next one begins, so two
people on one frequency can be told apart. Whoever opens "Tone" in the options finds the mark at it: green, and it's sent, which is what a repeater wants to hear. The radio chip looks for any tone in that moment, and it can't notice the short one then that ends a transmission
silently. So it only looks where no tone is set, for 1.6 seconds at most, and only in frequency mode.

**The watch list** is a small list beside the big one: up to eight channels, one's favorites (a listener's wish of 2026-12-30, and since 2026-12-31 as Kara wants it). It has a key of its own, the blue one:

- **Go to a channel and hold blue:** it's on the list, and the radio says so. Go to the next one and hold it again. That works in every list, too, and when a scan has stopped on somebody. Whoever is on it already stays there.
- **Press it:** all eight at a glance, with a number each. The arrows choose, and each one is heard; green goes there, 1 to 8 go there at once. As long as nobody chooses, the radio stays on its channel. Holding blue takes the marked one off.
- **Press it again:** a scan of just those, like any other: a tenth of a second for each, it stops when somebody talks, waits two seconds for more, and the talk button answers them. Holding 7, "TDR", on a channel starts it at once. Unlike the others this scan may go on all day:
  after ten quiet seconds the receiver sleeps 0.3 seconds, and then everybody has a turn, so with six on the list a call is heard within a second. And it looks out for storms. Weather and FM stations can be on the list, but as they never stop talking the scan
  passes them.
- **"Mine" opens as a list** and begins with them. Each one has a star there, and then come all the other channels of one's own.

Until 2026-12-31 the radio could watch this list in the background instead, or this channel and the last one, while one channel stayed on the screen. The scan does all of that, so there's only one way now, and half a kilobyte more room.

**The talk button in a scan** answers whoever has just talked. While the radio is on its way it sends nothing: nobody means whichever channel that is just now. It leads back to the channel from before, and works there the next time.

- **Only the owner's own channels are on it.** Any other one is kept in "Mine" first, because the lists have others in the next town, and a family channel gets a name there, "FRS 15". If the same one is there already, that's the one.
- **The mark lies in the channel itself,** in four bytes that the factory leaves blank ([below](#inside-the-radio)). So it goes along when the channel is moved, and it's gone with it. CHIRP leaves it alone, unless that very channel is changed there.

**Hands-free:** a voice switches the transmitter on, 1.5 seconds of silence switch it off. Off unless the owner chooses one of three sensitivities, and only where talking is
allowed anyway. While it's ready, the screen says "Speak" instead of "Quiet". It never talks into somebody else's words. The talk limit ends an endless noise, and so does
any key, because nobody's finger is on the talk button then.

**Battery saver:** on by default. After ten quiet seconds the receiver sleeps more than two thirds of the time, 0.3 seconds at a stretch, so the first syllable of a call may be missing. On a station of police and fire all of its channels have a turn in between: with 73 of them it sleeps a quarter of the time.
Not together with hands-free.

#### In an emergency

Five quick taps on side key 2, the flashlight's, on any screen and also with locked keys. The radio asks: "Loud alarm. Talk on any channel, only to save a life." The green key
starts it. Holding the key would be too easy to do by accident (Kara, 2026-12-27); five taps are what many phones take as a call for help.

- **The alarm:** the light on top and a loud tone say SOS. In between the radio listens, and as long as somebody talks there's only them. On a weather station or an FM station it goes to 146.520 first, and an open squelch closes. Any key ends it, or the talk
  button; five more taps start it again.
- **Talking:** on every channel and frequency the radio is capable of, with full power. "Emergency" stands at the top in orange on every screen, until the radio is turned off. It
  begins where hams listen for calls, 146.520. The arrows lead on to the rescue teams, boats 16 and the others.
- **Not to aircraft,** 108 to 137 MHz: they only understand AM, and this radio can't send that. Nor among the FM stations, where nobody listens for calls.
- Hands-free rests as long as it's on: rescuers may be on the channel. An empty battery doesn't stop anybody from trying, but then it sends as softly as it
  can: a strong transmission could switch the radio off.

**What the rules say:** a ham in distress may use any means there is, and so may one who helps where lives are in danger and nothing else works (47 CFR 97.403 and 97.405). On
GMRS any of its channels may be used in an emergency (95.1731). For everybody else nothing is written down. That's why it asks, and why it's over when the radio is turned off.

"Everything back to normal" stops scanning and frequency mode, turns an open squelch and hands-free off, and returns to the last
channel of the last group. A radio that jumps between channels or starts to talk by itself is quiet again after this one key. It doesn't delete anything.

### The screens

| Screen | What it does |
|---|---|
| Channel | the home screen. Family shows a big number and the code, the others a name, with frequency, shift and tone small. Green edge while hearing, red while talking |
| Groups, Places, Near me | lists. Near me has four channels a page with distance, direction, frequency and what it's for, and a green mark where somebody was heard. Five places: home, work, weekend, vacation, on the way |
| Busy view | one bar per channel of the group, refreshed in turn; go to the one that's talking |
| Watch list | the blue key: up to eight channels, all on one page, with their numbers and frequencies, and a green mark where somebody was heard |
| Apps | the orange key, or a line in the options: sixteen small programs, each with a picture and its name ([the drawings](../firmware/core/src/ui/icons.txt)). First come those for somebody's first radio and for the license |
| First steps | the first of the apps: fifteen small adventures for whoever has their first radio. Hear the weather, a pilot, a ham, catch a voice with the scan, know how to call for help, keep a channel, talk to a friend, tell two Morse letters apart, pass a practice exam. Each one says in two lines what it's about, and the green key goes straight there. The radio ticks it off by itself once it has happened: somebody was heard for two seconds, an answer came, enough questions were right. Then it says "Done!", shows how many there are, and green goes on to the next one. Whoever was heard stays in the speaker meanwhile, and the talk button works. What's done stays done when the radio is turned off |
| What do I say? | the second, for whoever has never talked on a radio: the words for the first call, an answer, a radio check, "I hear you", "say again", small talk, a goodbye, joining in, one's own name spelled out, and an emergency. They're large, the owner's call sign or name is in them, and they fit the channel: other ones for families than for hams, and fewer over a repeater. **While the talk button is held they stay on the screen,** to be read aloud, and afterwards the same page is there again. Always in English, because that's what whoever answers understands, and call signs have to be; the headings and the hints below are in the owner's language. The first time it asks for the name, once. **The button really sends there,** and somebody with their first radio could take it for a practice. So where one may talk, the app begins with a page that says it: others will hear you, and on which channel. That channel stands below all the words, too. While music plays it's the one from before, because that's where the button sends (Kara, 2026-12-31) |
| Ham lingo | the third (Kara, 2026-12-31): 80 words one hears on the air or finds in the exam, from 73 and CQ to Elmer, Kerchunk and Zulu. Each one has a page: the word, large, what it means in two or three lines in the owner's language, and how it's really said, in English. In the order of the alphabet, and the number keys jump to their letters as on a telephone: 7 goes to P, once more to Q. The voice in the speaker goes on meanwhile. [The words](../firmware/core/src/lingo.rs) |
| Spelling alphabet | the fourth: whatever is typed stands there as "Kilo, Alfa, Romeo, Alfa", beginning with the owner's own call sign, and it, too, stays on the screen while one talks. Green asks for one letter after the other: one says the word, and looks Below the words stands the channel where the talk button sends, as in "What do I say?" |
| Learn Morse | the fifth: the radio plays a letter, and one picks it from up to four with the keys 1 to 4. It begins with K and M and adds the next one after eight right answers; a wrong one costs half of them. The letters come at full speed from the first day, in the order that Ludwig Koch found in the 1930s. Up and down change the speed. The radio remembers how far one has got, and nothing goes on the air |
| License practice | the sixth: the official questions of the ham exams. Since 0.5.0 one chooses which exam it's for (Kara, 2026-12-28): Technician, General or Extra, 397 of 409, 418 of 423 and 571 of 599 questions. The others need a drawing. Behind each exam stands how far one is, and below them how many right answers it takes and from when to when its questions are asked: Technician until June 2030, General until June 2027, Extra until June 2028. Keys 1 to 4 answer, the arrows go on to answers that are further down. What one knew doesn't come up again, and what one didn't comes back after three others, for each exam by itself. Lime begins an exam as it really is: one question of each group, 35 of them, and 26 right ones pass, for Extra 37 of 50. In English only, because the exams are |
| Where am I? | the seventh (Kara, 2027-01-01; in no release yet): for half a minute the radio listens to the FM stations and weather stations around it, draws the dial as it goes, and says which town that's near, the ZIP code, and how far off it may be. Green gives that to one of the five places, "On the way" unless somebody chooses another. If it isn't sure it says so, and no place. Nothing is in the speaker meanwhile. [How it works](POSITION.md) |
| See the band | the eighth: every signal between 144 and 148 MHz, for example, whether a list knows it or not, and how that was in the last half minute. The mark goes to the strongest one, finds its exact frequency and says who it is. The arrows go to the next one, lime zooms from 8 MHz down to 1, green goes there |
| Who was on the air | the ninth: every call the radio has heard since it was turned on, the newest first, with its channel, how long ago and for how long. A pause of less than half a minute doesn't end a call. Green goes there. It's gone when the radio is turned off, and it can't know who talked |
| My channels | the tenth: all of the owner's channels. Each one can get another name, written with the number keys as on a telephone, another frequency and tone, another place in the list, be left out of scans, or be deleted. "Change it" on one's own channel leads there, too. If the power goes in the middle, it's all of the change or nothing of it |
| Messages | the eleventh: short texts, 36 letters at most, to everybody who has this open on the same channel, Kestrel's Messages included. The other radio confirms by itself, and then it says "delivered". Up and down go through eight phrases that are ready to send. [What the rules say](#short-texts) |
| SSB and Morse | the twelfth, for listening only: what hams with large antennas do beside the repeaters, and shortwave from 18 MHz on. Green goes through 14 places worth a visit, voices, beacons and the time station WWV; the arrows tune by 10 Hz to 10 kHz; digits type a frequency. **Morse is written down as text:** the sender switches the wave on and off, the radio reads 200 times a second how strong it is, and works out the speed by itself. With made-up senders, noise and a shaky hand included, one or two letters of a hundred are wrong up to 20 words a minute, three or four at 30 |
| Find a transmitter | the thirteenth, since 0.4.0: how strong the signal on this channel is, as a large number and as a picture of the last 15 seconds. Hold the radio to your chest and turn around once: where it's weakest, the transmitter is behind you. It beeps faster and higher the closer you get, or lime puts what's heard into the speaker. Close by, where the receiver has more than it can measure, it listens 10 or 25 kHz beside the frequency and finds out by itself how much its filter holds back there. For fox hunts, and for a radio that lies somewhere with its talk button down |
| Hide a radio | the fourteenth, and the other half of it: this radio sends "FOX DE" and its owner's call sign in Morse, as a tone in an ordinary FM channel, again and again, and others look for it. The arrows choose the pause, from 15 seconds to 5 minutes. Only on ham channels where radios talk directly, with the license and a call sign, never into somebody else's words. It stays dark and silent, its microphone is off, and it ends by itself after an hour, when the battery is low, or with any key. Whoever hides it stays in charge of it (97.7) |
| A quiet channel | the fifteenth: listens to the 22 family channels for a minute, a moment each, over and over, with a bar for how often somebody was on each of them, and suggests the one with the least going on. Among equals it's never 1, where every radio begins, nor 8 to 14, which allow only little power. For a ham on a ham channel it's the 22 usual frequencies in the 2-meter band where radios talk directly, never 146.520, where everybody calls. Green goes there, lime does it once more. It can't know who comes later |
| Share this channel | the sixteenth: a QR code for the camera of any phone, with the frequency and what else has to be set on another radio. Plain text, so it takes no app and no internet, and always in English |
| Options here | the green key: code, power, talking (the switch for family radio), licenses, squelch, watch it, hear directly, apps, match a radio, keep in Mine, change it |
| Match a radio | hold down talk on the other radio, close by: this one finds its frequency and tone in a second or two and says which channel and code that is. No table of brands |
| Frequency | type a frequency. Shift, tone and name come from the lists if they know the repeater, the rest from the band. All of it can be changed. Which tone somebody has stands at the bottom right |
| Scan | 100 ms a channel; stops when someone talks, goes on two seconds after |
| Talking is off | says which kind of channel it is, and that you can listen |
| High power | "Power" in the options goes up from what the rules allow on this channel. The last step, to high, is the owner's own choice where that's more, and this says so, once |
| Settings | places, light, key beep, start beep, end beep, talk limit, battery saver, hands-free, storm alert, language, my call sign, set up again, about |
| My call sign | in the settings, or a name. It stands under BEOWULF when the radio is turned on, and every message carries it. Whoever has told it theirs is reminded to say it after ten minutes of talking on ham channels (97.119). The radio never says it by itself |

### Turning on

A line runs across, and the name lights up behind it, letter by letter. One second, drawn by calculation, so it needs a few hundred bytes and no picture. The
receiver starts first, and any key ends it.

## The lists

Whole US, packed into 0.6 megabytes. The format, the numbers and what's left out: [LISTS.md](LISTS.md).

| List | Source | Free to include |
|---|---|---|
| ZIP codes | Census Bureau | yes, public domain |
| Aircraft | FAA, new every 28 days | yes, public domain |
| Weather stations | National Weather Service | yes, public domain |
| FM stations | FCC, its license database | yes, public domain |
| Police, fire, towns | FCC, its license database, a file of its own | yes, public domain |
| Emergency | CISA, its guide for teams that have to talk to each other ([NIFOG](https://www.cisa.gov/sites/default/files/2023-02/NIFOG%202.01%20508%20FINAL.pdf)) | yes, public domain |
| Family, trains, boats | fixed channel plans | yes |
| Repeaters | see below | |

The lists are sorted into squares of one degree. The radio looks up the ZIP code, reads the squares around it and keeps the nearest 40
repeaters, 16 airports, 4 weather stations, and up to 48 FM stations and 48 of police, fire and towns in its working memory. That takes the memory chip 30 to 90 ms (in the
emulator, at ten places from Montana to New York), so it simply does it again at every start. The owner's channels are elsewhere and aren't touched.

### The repeater list

**The goal stays: the whole US in the radio, no computer needed (Kara, 2026-12-26).** There's room for it. The question is whose list.
Looked up on 2026-12-26:

| List | US repeaters | May it come inside the radio? |
|---|---|---|
| [HearHam](https://hearham.com/repeaters) | 10,075 usable, 8,887 after removing doubles and internet nodes; uneven: Washington 496, California 1,724, some states a few dozen | **yes**, "free to use in your application", offline too |
| [Indiana Ham Radio](https://indianahamradio.com/data) | 157 in Indiana, from the clubs' pages, each with source and date | **yes**, "Ours. Use it freely." |
| [Feedline Labs](https://developer.feedlinelabs.com/), once the Amateur Repeater Directory | not known, needs a free key | not without asking: "no resale or bulk redistribution". Its data is meant for radios and apps, and loading what's near one place looks allowed |
| [RepeaterBook](https://www.repeaterbook.com/wiki/doku.php?id=api) | the most complete one there is | not without written permission |
| [Open Repeater](https://www.openrepeater.org) | about none; 1,821 entries, most of them Australian | yes, given away (CC0) |
| [OpenRepeaterDB](https://github.com/OpenRepeaterDB/OpenRepeaterDB) | 12 entries in all | yes, with conditions (CC BY-SA) |

**Our own open list (Kara, 2026-12-26).** Rules and entries: [lists/](../lists/README.md).

1. **Start:** HearHam's 8,887 and Indiana's 119, allowed. ✓ In the pack since 2026-12-26.
2. **Clubs and owners:** their own pages, read one by one, each entry with its source and date. A tool collects candidates, a person looks
   at them before they go in. In work since 2026-12-26 ([lists/collect.py](../lists/collect.py)).
3. **Coordinators:** the regional councils have the official lists. All 47 looked at on 2026-12-26: hardly any says that its list may be used, 13 forbid it, and
   the others say nothing. So nothing of theirs is in here, unless one of them says yes.
4. **The radios:** radio sense reports what it hears, if the owner agrees. That's what the other open lists don't have, and why they stay
   small: OpenRepeaterDB has 12 entries.
5. **Give back:** what we find goes to HearHam too. One good free list is better than five thin ones.

Owners can always add their own RepeaterBook export to their own radio.

### Packs

One firmware for everybody, tested once. What differs comes as a pack that the loader puts into the memory chip:

- **Region:** the lists for the US fit as a whole, so there's one US pack. Other countries get their own, with their channel plans (PMR446
  instead of FRS and GMRS in Europe) and their rules about who may talk where.
- **Languages:** English is in the program, fifteen others are in the memory chip, all in one file of 224 KB: Chinese, Dutch, Filipino, French, German, Indonesian, Italian, Japanese, Korean, Polish,
  Portuguese, Russian, Spanish, Turkish and Ukrainian. Each brings the letters along that the radio hasn't got, in every size, so it costs the program nothing. A new radio asks for the language first, in a
  list where each one has the name it gives itself, and speaks it at once. The words are [text files](../firmware/languages) that anybody can correct. **Nobody who grew up with any of them has read them
  yet.** Vietnamese needs letters with two accents, which the small font has no room for, and Arabic is written from right to left: both would be new work.
- **The large letters** are in the memory chip, too. The program has only the small ones. As long as the large ones aren't there, or belong to another version, the radio does with the small ones.

## Who may talk where

One function decides, and every transmission goes through it. The owner ticks the licenses they have, GMRS and ham; some have both.

| Owner | Talks |
|---|---|
| no license | nowhere, until they switch family radio on; then channels 1 to 22, narrow and on low power |
| GMRS | the same switch, because the UV-5RM isn't certified for GMRS or FRS either. Then also the 8 repeater channels, and more power and width where the rules allow it: medium on 1 to 7, high on 15 to 22 |
| ham | 144.1 to 148, 222 to 225, 420 to 450 MHz, at any power. Below 144.1 the rules leave only Morse (97.305), which this radio can't send |

**Power is what the rules allow on each channel, until the owner wants more** (Kara, 2026-12-27). "Power" in the options goes over that to high, for this one channel. The radio
says once that it's more than the rules allow, and remembers the choice. Who may talk where doesn't change by that.

Low power is about 2 W on this radio (measured by Kestrel's author), which is still more than the half watt of channels 8 to 14. No transmission is longer than the
talk limit: two minutes, unless the owner sets it, from one to five. The radio refuses with an empty battery, and when the factory's power table is missing: a blank table would mean full power.

Whatever is set, never outside those bands: aircraft, weather, boats, trains, public safety. The one exception is [an emergency](#in-an-emergency), after a question,
until the radio is turned off, and it's never remembered.

### Short texts

They go out where one may talk, and through the same permit. The packet is Kestrel's: 0.9 s on the air in all, with the call sign or name of whoever writes in every one of them, as hams have to (97.119). Nothing
in it is hidden (97.309). A radio that gets one sends a receipt after 0.8 to 3 s, by itself, and as long as nobody else is talking. Without one the text goes out once more after 6 s, and that's all.
Several texts wait in line. What still waits when "Messages" is closed stays "not sent".

- **Ham channels:** with the license, anywhere it talks.
- **Family channels:** the rules allow short texts there, a second at most and one in thirty (95.587, 95.1787), but only from radios whose antenna can't come off. This one's can. So the radio asks first, says why, and
  remembers the answer. Before that it sends no receipts there either. It keeps to the second and the thirty, also when "Messages" is closed and opened again, and right after it's turned on, because it can't know what
  went out just before. So a text may have to wait there for half a minute.
- **Not over a repeater:** the modem's signal has parts that are too low for one, so it would hardly get through (nobody has tried). And where GMRS repeaters listen nobody may send data at all.

They arrive only while "Messages" is open. The keys make no sound there, even if they do elsewhere: a beep holds everything else up for a moment, and a text that's just coming in could lose words. The last 192 at least stay in the memory chip, until the owner erases them: lime, in the list. The hash key there changes the name.

**The rule for family radio.** Only certified transmitters may be used on FRS, GMRS and MURS (47 CFR 95.335), and a radio that also works on the ham bands can't be certified for GMRS (95.1761(c)). So talking
there with a UV-5RM isn't allowed, even with a GMRS license. Listening is. That's why talking there is off until the owner switches it on, after one plain sentence about the rule.

## Inside the radio

**Base: Kestrel 2.0.** Its radio part (tuning, tones, transmitting, squelch, AM, battery, calibration) runs on real radios, and it can be
built from its source byte for byte. Writing that part again would have taken long and couldn't have been tested without a radio. Its license is GPL-3.0, so
Beowulf's is, too.

**Room for the program: 61,440 bytes.** Kestrel uses 61,288, Beowulf 0.5.0 61,340. On 2026-12-29 Kara wanted room for digital voices, and the settings, the first questions and the lists of groups and channels moved
into the memory chip. The [digital voices](P25.md) took all of the 8 KB that were free then, and it was full again, **to the last ten bytes.** The large letters had gone there on 2026-12-27, and after them the apps. The English words are packed, two letters in a byte, and so are the fonts' widths.
With the digital voices 8 bytes were left, and every repair became a puzzle. So on 2026-12-30 Kara wanted more of it out of the program: helpers that only parts need went into those, and the busy view's measuring to its screen.
That made 1 KB, and nothing that the radio does has changed. For Phase 2 of the digital voices radio sense's search went to the part with the lists, reading another language than English to the
part with the languages, and the lookup of a digital call's group into the kit of the digital voices: 2 KB more. Then the program as a whole was made smaller without moving anything, by building it for size
(`firmware/build.sh` says how): 3.8 KB. The check that recognizes digital voices took some of that again. In 0.6.0 2 KB are free, and without Phase 2 it would be 4.8. The watch list took 620 bytes of them. The narrower filter for noisy stations, what digital voices needed after 0.6.0 and the first steps took most of the rest. Then the watch list's scan took the place of watching it in the background, and 0.2 KB are left in 0.7.0 and 0.8.0. On 2027-01-01 that became 1.5 KB, although some twenty faults were repaired: what only the parts need lies with them now, so do the words of the notices that only somebody with lists or channels of their own ever sees, the tones are in one list instead of three, and what the chips are told at the start stands in tables. Our own beeps cost nothing of that: what plays them is an errand (below), and for the two lines in the settings most of the
settings' words moved to the memory chip. What has to stay is whatever a radio with an empty memory chip needs: starting, the cable, and the talk button with its screen. CHIRP's language stays, too: while a computer works on the radio,
the stack needs the place of the parts.

**What isn't needed all the time lies in the memory chip,** and is fetched into the working memory when somebody wants it, in some 9 ms (until 0.9.0 it was 15: the memory chip is read twice as fast since then, [docs/HARDWARE.md](HARDWARE.md)). Of the 16 KB of working memory the program always remembers 3.25, 2.75 of them the
words of a language (2,816 bytes; the longest, Español, takes 2,186 since 0.7.0, so there's half a KB to be had). The stack goes 5.5 KB deep while the radio starts, almost as deep while a digital voice is worked out and somebody presses keys, and 4.7 at most otherwise (measured in the emulator, 2026-12-29 and 2026-12-31). So 6.25 KB are free for one part at a time,
its program and what it remembers. Until 2026-12-30 it was 6 KB, and the words had 256 bytes more: Phase 2 needed them.
Something small that's only needed for a moment is an **errand** (since 2026-12-31): it's fetched into the lowest kilobyte of the stack, runs once and is forgotten, while the part beside it stays. Our own beeps were the first one, 0.8 KB, and since 0.9.0 whoever asks who somebody in the list of police and fire is sends for the second. There are none during a digital voice.
There are two kinds. The apps are opened from their list: "First steps", "What do I say?" together with the spelling alphabet, "Ham lingo", the picture of the band together with who was on the air, "Match a radio" together with "Find a transmitter" and "A quiet channel", "My channels", "Messages", "SSB and Morse" together with
"Share this channel", "Hide a radio" together with "Learn Morse", "License practice", "Where am I?", and in one part together the animation, the list of the apps with its pictures, "About", the languages and the call sign. The
others are screens of the program itself: options and settings in one part, groups, channels and bars in the second, the ZIP code and places in the third. The first question of all and the check whether it's still the same place are in one part with the first steps, because there's room. One more has no program in it, only what digital voices need beside theirs. All parts are compiled together with the firmware and carry its stamp: one
that's missing, damaged or made for another version isn't run. Without them the radio works on its channels and scans, and says that a computer can bring what's missing. The list of the apps has only those
that are there, so a radio could do without some of them. They take all 24 sectors they have, 96 KB, and 1.5 KB of the last one are free.

**The memory chip, 2,048 KB:**

| From | Size | Use |
|---|---|---|
| `0x000000` | 64 KB | as from the factory: channels, settings, **calibration, never written**. Channels change when the owner changes them: with "Keep in Mine", "My channels", the loader or CHIRP. "Watch it" clears one bit in bytes 16 to 19 of a channel, and an odd number of cleared ones means that it's on the watch list. That takes no erasing, and after 32 changes the channel is written anew |
| `0x010000` | 640 KB | the lists, 606 KB of them; before, the factory's Chinese font and empty space |
| `0x0B0000` | 32 KB | free since the parts have moved |
| `0x0B8000` | 20 KB | the parts' English words, 7 KB of them: first where each one begins, then one behind the other, and at the end what the ham lingo means |
| `0x0BD000` | 12 KB | the large letters |
| `0x0C0000` | 560 KB | police, fire and towns, 464 KB. Until 0.8.1 the factory's start-up logo and its voice prompts were left alone here |
| `0x14C000` | 16 KB | what the owner set: record after record, the newest counts, so a power cut costs the last change at most |
| `0x150000` | 36 KB | "My channels": the channels' sectors as they'll be, until they're in their place, and a mark that says so. A radio that finds the mark when it's turned on finishes the work |
| `0x159000` | 28 KB | free. Only the version with a [diary](POSITION.md#learning-and-trying) writes here, 16 KB |
| `0x160000` | 256 KB | the languages with their letters, 224 KB of them. Since 0.7.0 no word takes more room than it needs, and no letter more than its width: that saved 52 KB |
| `0x1A0000` | 20 KB | messages: the last 192 to 256, and behind them the owner's name or call sign |
| `0x1A5000` | 20 KB | how far one has got: in Morse, and with the questions of each license exam. The last sector says which exam was chosen |
| `0x1AA000` | 4 KB | which of the first steps are done: a sign, and a bit for each that's cleared then, so nothing is erased for it |
| `0x1AB000` | 20 KB | free |
| `0x1B0000` | 224 KB | the questions of the three license exams, 324 KB of text packed into 200 |
| `0x1E8000` | 96 KB | the parts of the program that are fetched: a table of contents, then one behind the other |

The factory's font is gone after that, and its firmware needs it. The chip can only be copied with our firmware already running, so the loader makes a copy first and refuses to write the lists without it. For a
radio that says `5RHNRF` the font is also in [the repository with Baofeng's V0.22](https://github.com/KaraZajac/baofeng-5rhnrf-stock): it's the same in every one of them we've seen.

**The cable.** Beowulf answers its loader in frames with checksums (`firmware/core/src/cable.rs`), and CHIRP in the factory's language. While a computer
works on it the radio does nothing else and shows how far the work is; four seconds after the last word it starts anew. Data comes in on the
talk button's wire. Tried in the emulator: a steady stream of bytes looks like a pressed button, so the button doesn't count while bytes
arrive. Turning the radio on with the red key held makes all settings new, whatever is in the chip.

## Emulator and tests

Kestrel has an emulator that runs the real firmware file: processor, memory chip, display, keys, radio chip registers. On top of it Beowulf has:

- **Stations on the air:** a script says who talks when, on which frequency, how strong, with which tone.
- **A transmit log:** every transmission with its frequency, width, power, tone and length.
- **Power cuts:** the power goes at every moment of a write.
- **Real time:** what the display's wire, the memory chip and, for some tests, the processor itself take. And a processor that sleeps the way the manual says. Before
  that the emulator hid two faults that a real radio would have had: it would have stood still for 6.5 seconds now and then, because a wake-up call got
  lost, and quick keys would have been missed while a new picture was painted. Both are repaired, and changing the screen got a third faster.

- **A page to press it on:** the firmware's own screen code, built for the browser, with a made-up band around it ([page/](../page/README.md)). So each step can be
  tried on a phone.

Tests that must always pass (all of them run now, by `firmware/check.sh` and `loader/test_loader.py`):

1. Every frequency the chip can tune, in 2.5 kHz steps, with every license setting: it only transmits where the table above says so.
2. Every screen: no text cut off or overlapping, for the longest names in the lists.
3. Random keys for hours: no crash, and holding red always leads home.
4. 1,000 random ZIP codes: the radio finds the same nearest stations as a plain calculation on the computer. All 100,000 numbers a ZIP code can be give the right place, or the nearest one.
5. A power cut at any point leaves a radio that starts. So does anything else in the memory chip: noise, or lists that are half gone.
6. The radio chip gets the same settings as from Kestrel, or, on the other board, as from Baofeng's own firmware, for the same channel.
7. Short texts go back and forth with Kestrel's own firmware, which runs in a second emulated radio.

## Steps

Each step ends with something to look at, in the emulator. No radio is touched before step 7.

| | Step | Done when |
|---|---|---|
| 1 ✓ | **Base.** Our own copy of Kestrel, builds by one command, all words in one table, turn-on animation, empty channel screen | done 2026-12-26 |
| 2 ✓ | **Family radio.** Channel screen, keys, groups, codes, who may talk where, talking, licenses, the owner's own channels from CHIRP | done 2026-12-26; tests 1 and 6 pass |
| 3 ✓ | **Set up by ZIP code.** Packed lists, near me, places, languages as packs | done 2026-12-26; test 4 passes |
| 4 ✓ | **Every day.** Busy view, scan, options, match a radio, frequency mode, settings | done 2026-12-26; tests 2, 3 and 6 pass |
| 5 ✓ | **Loader.** A program that installs the firmware, copies the memory chip, writes the lists, and takes a CHIRP file with RepeaterBook's repeaters ([loader/](../loader/README.md)) | done 2026-12-26; test 5 passes |
| 5a ✓ | **The page that installs it.** The same from the browser, for people who don't use Python, with a pretend radio to try it on ([install/](../install/README.md)) | done 2026-12-26; passes the loader's tests. It writes to real radios since 2026-12-28, after a whole emulated radio had been through it in two browsers, and updated two of them that morning. The same day a tester put Beowulf on a radio with it that still had Baofeng's firmware |
| 6 ✓ | **Radio sense.** Finds what's on the air, and shift and tone; notices being somewhere else and asks | done 2026-12-26; it finds scripted stations that are in no list, and a drive to another city |
| 6a ✓ | **What every radio has.** Battery saver, hands-free (VOX), watching two channels in turn (Kara, 2026-12-26) | done 2026-12-26; asleep it's set like Kestrel, register by register, and noise alone never transmits |
| 6b ✓ | **FM radio and storm alert** (Kara, 2026-12-26) | done 2026-12-26; the stations of 1,000 random places fit a plain calculation, a call interrupts the music, and only a real alarm is one |
| 6c ✓ | **Touch tones, and hearing others without the repeater** (Kara, 2026-12-27) | done 2026-12-27; a repeater's decoder in the emulator understands all sixteen tones, also from quick fingers |
| 6d ✓ | **Weather, aircraft, FM radio, boats, trains as groups of their own** (Kara, 2026-12-27) | done 2026-12-27; boats and trains fit the FCC's and the railroads' tables |
| 6f ✓ | **The other radio chip.** Kara's radio says `5RHNRF`, not `5RHNRFB`: another chip inside. Beowulf asks which one it is and fits both ([hardware](HARDWARE.md#the-other-radio-chip-fd6818)) | done 2026-12-27; on ten channels every register is as Baofeng's own firmware for that board sets it, and what's different is on purpose |
| 6e ✓ | **Emergency:** its channels, an alarm, and leave to talk everywhere until the radio is turned off (Kara, 2026-12-27) | done 2026-12-27; light and alarm say SOS in the emulator, every frequency is tried with and without the leave, and it's gone after turning off |
| 7 ✓ | **First radio.** Copies, the factory firmware out of both and back on one, then Beowulf, each step when Kara said go. [How it went, and what's open](FIRST-RADIO.md) | the radio receives, and talks on a ham channel |
| 7a | **Apps from the memory chip,** called extras at first (Kara, 2026-12-27). First the picture of the band ✓, who was on the air ✓, my channels ✓, messages from radio to radio ✓, SSB and Morse to listen to ✓. Since 0.4.0 (Kara, 2026-12-27: "and more") the call sign ✓, finding a transmitter ✓, hiding one ✓, learning Morse ✓, practicing for the license ✓, a quiet channel ✓ and a channel as a QR code ✓ | built 2026-12-27; in the emulator it names every kind of channel, and says no to a part that's damaged. On both real radios since 2026-12-28, and all of it works there; a message and its receipt went from one to the other (Kara) |
| 7c ✓ | **Police and fire around** (Kara, 2027-01-01: more "things around us", now that the radio hears P25 and 800 MHz) | built 2027-01-01; in the emulator it looks through a station's channels, stays where somebody talks, and an emergency is as it was |
| 7b | **For somebody's first radio** (Kara, 2026-12-31). "First steps" ✓, "What do I say?" ✓, the spelling alphabet ✓, "Ham lingo" ✓, and more from [the ideas](IDEAS.md#for-somebodys-first-radio) | built 2026-12-31; in the emulator the weather ticks itself off two seconds after somebody is heard, a friend has to answer, and an emergency isn't disturbed by it. On one of Kara's radios since 0.7.0, and nobody has said yet what they're like there |
| 8 | **Computer companion and AIOC** | see below |

## Computer companion, later

The firmware has the door for it since step 5: over the cable a computer can press keys, copy the screen and read the radio chip's registers, while the
radio goes on working. `loader/beside.py` uses it to compare a radio with the emulator. With the programming cable that's enough for control, lists and messages. Voice needs the AIOC, because received sound never reaches the processor.
Open question there: someone reported a 5RM that didn't answer through an AIOC
([issue 142](https://github.com/skuep/AIOC/issues/142)). Nobody here has tried it yet.

## What could go wrong

| Risk | What we do |
|---|---|
| The first radios are another version | that's what happened, 2026-12-27: `5RHNRF`, V0.22, not the board that Kestrel is made for. The radio part fits both boards now |
| Two radios look the same to the programs | that's what happened, 2026-12-27: the first two have the same calibration, by which the loader, the page and the dumper told them apart. Now they also look at a list the factory firmware keeps, and the simulated radios are alike, too |
| Something works in the emulator and not in the radio | the radio part stays Kestrel's; `loader/beside.py` presses the same keys on both and compares every dot; step 7 goes one function at a time |
| It doesn't fit | rarely used screens are loaded from the memory chip, as Kestrel does with apps |
| Tone reading is slow or wrong on weak signals | matching is done side by side, where the signal is strong; a code can always be typed |
