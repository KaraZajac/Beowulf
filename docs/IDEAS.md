# Ideas for Beowulf

Collected with Kara on 2026-12-26. Nothing here is decided, except that Kara wants the data link. "Licence" means
sending, which needs a US ham licence. Listening needs none.

Kara would use it mostly in the car.

## The look (Kara, 2026-12-26)

- A simple interface. One channel at a time: most people Kara knows never use the second one.
- An icon for the kind of channel, such as a plane on the aircraft band.
- A codex of what's around you.
- Names instead of numbers. Kara's friends use CTCSS a lot and never remember which frequency goes with which code.

**A radio you can press:** first a mock-up, now the real screens, on [the page](../page/README.md), also on a private page for Kara:
https://claude.ai/artifact/N8XCjWNaK3GzGndxjnFwFK. The mock-up and the early drawings aren't in the repository.

How the keys worked in the mock-up: up and down change the channel, the lime key changes the kind (planes, trains, boats), green
opens nine apps placed like the number keys, 1 to 9 go straight to an app, red goes back, the orange key tells about the
channel, the blue key returns to the last one. Talk is locked on channels that are only for listening. The hints on the
screen use the colours and symbols of the radio's real keys.

Kara hasn't commented on it yet. Kestrel's core has 152 bytes left; dropping the second channel should free some.

## Who it's for (Kara, 2026-12-26)

"The best firmware for a Baofeng UV-5RM", for the average radio person: simple enough for a newbie, and right for an old hat who
just wants a radio to work. Type a ZIP code and the radio loads everything. **FRS and GMRS channels with their tones belong in
it, because a lot of buyers aren't ham people.** Built since.

My proposal, not decided:

- **First start:** ZIP code; what it's for (family, ham, just listening); call sign if there is one. Parts not ticked stay hidden.
- **Four groups on the lime key:** Family (22 FRS/GMRS channels and the 8 GMRS repeater pairs), Ham, Listen, Mine.
- **Family** works like a store-bought radio: number key for the channel, code 1 to 121 instead of a tone. "Match a radio" takes the
  brand, channel and code. Motorola's 121 codes are 38 CTCSS tones and 83 DCS codes
  ([chart](https://www.repeater-builder.com/motorola/pdfs/talkabout-privacy-codes.pdf)); most brands agree on 1 to 38, not all.
- **Old hat:** the orange key is plain frequency entry, with mode, shift, tone, power, step and squelch on keys 1 to 6. ZIP code setup
  never overwrites anything entered by hand.
- **Everybody:** holding the red key always leads back to normal. Dual watch, voice prompts and beeps start off. The screen says in
  plain words why something doesn't work.
- **First version:** only this. Ghost, codex and the other apps come later as extras.

**The rule for family radio.** Only certified transmitters may be used on FRS, GMRS and MURS (47 CFR 95.335), and a radio that can also
work on the ham bands can't be certified for GMRS (95.1761(c)). So transmitting there with a UV-5RM isn't allowed, even with a GMRS
licence ($35 for ten years, no exam, covers the family). Listening is fine. **Decided (Kara, 2026-12-26):** all
FRS and GMRS channels and tones are built in and listening always works. Talking on them is off until the owner switches it on, after
one plain sentence about the rule.

**Decided (Kara, 2026-12-26): when you drive out of the area, the radio asks before it loads new channels.** Kara would use it mostly in the
car, and a ZIP code doesn't move along. First version: a few saved places (home, work, the beach). Later: place sense, which notices
from the FM stations that you've moved.

## What expensive radios do (looked up 2026-12-26)

| Feature | Who has it | On a UV-5RM |
|---|---|---|
| Nearest repeaters by GPS | Icom ID-52A PLUS | yes, by ZIP code or saved place |
| Live picture of the band | Icom, Yaesu FT5DR | yes, Kestrel's Spectrum |
| Activity of all stored channels at once ("Memory Scope") | Icom | yes, as "Busy view", to build |
| Channels sorted into groups by themselves | Yaesu | yes, the four groups |
| Hearing two channels at the same time | Icom, Yaesu | no, one receiver; it can only switch back and forth |
| GPS, APRS position and texts | Icom (D-PRS), Yaesu, Kenwood TH-D75A | no GPS; sending APRS perhaps, receiving unproven |
| Digital voice | Icom and Kenwood (D-STAR), Yaesu (C4FM) | no |
| Recording what was said | Icom, Yaesu | no, received sound never reaches the processor; a computer with an AIOC can |
| Bluetooth, phone app, waterproof case | Icom, Yaesu | no |
| Better filters and a cleaner signal | all three | no, that's the hardware |

Prices seen that day: Kenwood TH-D75A about $550 to $740, Icom ID-52A PLUS $650 to $750, Yaesu FT5DR $375 to $485. Desk radios for
shortwave: Icom IC-7610 $4,000, Elecraft K4D $6,240, FlexRadio 8600 $6,500. **Closest to Beowulf's idea:** the BTECH UV-PRO, $198, set
up from a phone app over Bluetooth, no cable, with GPS.

## Set up by ZIP code (Kara's idea, 2026-12-26)

Kara likes the mock-up but wants Beowulf **more grown-up**: radios are hard to get into because everything has to be
programmed by hand. Kara's idea: "radio sense", things near you to listen to or talk on, perhaps from a ZIP code. **Built the same day**, all of it in less than half a megabyte: [LISTS.md](LISTS.md).

**It fits in the radio.** The first estimate, on 2026-12-26 with `tools/us_size.py`, for the whole US:

| List | Entries | Packed | Source |
|---|---|---|---|
| Ham repeaters, analog, 2 m, 1.25 m and 70 cm | 10,075 | 185 KB | HearHam, "free to use in your application" |
| Aircraft: towers, approach, ground, airport weather, small fields | 15,534 | 251 KB | FAA, new every 28 days |
| Weather stations, with the counties for the alarm | 1,035 | 41 KB | National Weather Service |
| ZIP codes with their positions | about 33,000 | 133 KB | Census Bureau |
| **Together** | | **610 KB** | the memory chip has 2,048 KB |

Trains, boats, family radio and MURS each share one set of channels nationwide, so they need no big list. Which railroad uses
which channel differs by place.

**The catch is the repeater list.** HearHam's has many gaps. RepeaterBook's list is the good one, but storing or passing on its data needs their approval. CHIRP has a RepeaterBook
search built in. Ways around it: ask RepeaterBook, let people load their own RepeaterBook export, and radio sense.

**How others do it:** Uniden's SDS100 scanner takes a ZIP code on the scanner itself; Icom's ID-50A and ID-52A list the nearest
repeaters by GPS; RepeaterBook's free app does it on a phone; CHIRP does it on a computer (Radio > Query Source > RepeaterBook).

**What makes it grown-up:** one list of what's near, split into talk and listen, with distance and direction; repeaters by name
with shift and tone set; radio sense, which shows what is really on the air and adds what the list doesn't have; transmitting
only where the owner's licence allows it, with a reminder to give the call sign; a clean look with real readings, the ghost
optional.

## Sending and receiving

| Idea | Licence | Needs | State |
|---|---|---|---|
| **Data link (wanted):** messages and files from one radio to the other | yes | custom firmware | Kestrel and Radio-Mod send short texts; the rest is to build |
| **Home base:** one radio on the computer at home, text it from the other. It answers, or passes a message on as an email | yes | data link, programming cable | to build |
| **Pager:** the computer texts the radio you carry: storm warning, server down, doorbell | yes | home base | to build |
| **Switches:** lights or the garage by text, with a one-time code so nobody can fake it | yes | home base | to build |
| **Quick messages:** "On my way", "Need help" with one key and a receipt | yes | custom firmware | Radio-Mod has ten, Kestrel none |
| **Car mode:** big letters, a loud tone for a new message, one key to answer, no typing | yes | quick messages | to build |
| **Almost home:** the home base notices the car coming into range, hands over waiting messages, switches on a light | yes | home base | to build |
| **Robot voice:** reads new messages aloud in the car | yes | quick messages | to build; the factory firmware plays voice prompts through PA11, so the hardware can speak |
| **Find my car:** one radio stays in the car, the other shows warmer or colder and makes it beep | yes | data link | to build from Range check and Fox hunt |
| **Trade:** friends swap codex finds, over the air or by QR code | only over the air | codex | to build |
| **Buddy alert:** two radios check on each other and warn when one is out of range | yes | data link | Kestrel's Range check is close |
| **Sensors:** a small board on the radio's port sends temperature, a leak, an open door | yes | data link | to build |
| **Door alarm:** a magnet switch on the headset jack | yes | custom firmware | to build |
| **Serial cable without the cable:** what goes into one radio's port comes out of the other's; also for the Flipper | yes | data link | to build |
| **Relay, coverage map, two-player game, hide and seek** | yes | data link; the relay needs a third radio | Kestrel has the seeking half of the last one |
| **APRS:** position on a public map, 67-character messages to email (`EMAIL-2`) or phones (`SMS`, aprs.wiki; the phone has to opt in first), replies come back | yes | AIOC, Direwolf | exists, not tried on this radio |
| **Email by radio** (Winlink) | yes | AIOC | exists; needs a gateway nearby |
| **Radio voicemail:** the computer records the calls you miss | no | AIOC | to build |
| **Mocha or the Terran Archive by radio** | yes | AIOC for voice, data link for text | to build |

## Listening only

| Idea | Needs | State |
|---|---|---|
| **Simple home screen:** one channel, big name, icon by kind | custom firmware | drawn |
| **Codex:** a page for everything around you, grey until you've heard it (the signal Pokédex) | custom firmware | drawn; Kestrel's Activity log already listens and records |
| **Radio ghost:** a pet that feeds on new signals and levels up, like the Flipper's dolphin; asks for something new each day | codex | drawn |
| **Tone helper:** hears the tone in use, names its code number, sets it. Code 12 is 100.0 Hz on most family radios; some brands differ | custom firmware | drawn; Kestrel's tone search (`#` `8`) finds the tone |
| **They can't hear me:** checks battery, channel, shift and tone, and fixes what's wrong | custom firmware | drawn |
| **Share a channel:** a QR code with name, frequency, shift and tone, for any phone | custom firmware | drawn; the code in the drawing scans |
| **Copy a friend:** they press talk next to you, the radio takes the frequency and tone | custom firmware | **built**: Match a radio |
| **Missed calls:** who called while you were away, by name. Ordinary Baofengs can send an ID number | custom firmware | Kestrel shows the digits, no names or list |
| **Quiet channel:** listens to all family channels for a minute and suggests a free one | custom firmware | to build |
| **Lend mode:** locked to one channel with a huge name, so anyone can use the radio | custom firmware | to build |
| **Codex packs:** a codex for any place in the US, from the free FAA and weather service lists | computer | to build |
| **Busy view:** every channel of a group as a bar, so you see who's talking and jump there; from Icom's Memory Scope | custom firmware | **built** |
| **What's that?** a best guess at what an unknown signal is, from its frequency, width, rhythm and tones | custom firmware | to build; goes well with the Pokédex |
| **Ghost alarm:** notices someone moving in the room by the wobble in a steady station's signal | custom firmware | proven in research with FM stations, unproven here; signal strength reads in 0.5 dB steps |
| **Place sense:** where you are, to within several miles, from which FM stations are strongest | custom firmware | Microsoft Research, 2003 to 2005 (RightSPOT); needs a table of stations |
| **Meteor counter:** counts the moments a meteor trail reflects a far-away FM station | custom firmware, an empty FM frequency (hard near a large city) | known method; Quadrantids peak the night of 2027-01-03 |
| **Trucker mode:** watches CB channel 19 (27.185 MHz, AM) for road talk | custom firmware | Kestrel tunes 26.965 to 27.405; the small antenna won't hear far |
| **Key check:** shows whether a car key transmits and how strong, against last time | custom firmware | to build; 315 or 433.92 MHz |
| **Weather alarm** for one county | custom firmware | the chip lists the mode for the alert codes, unproven here |
| **Train detector:** freight trains' rear units on 457.9375 MHz, 1,200 baud | custom firmware | the chip lists a mode that looks right, unproven; packet format in github.com/ereuter/PyEOT |
| **Licence trainer:** all 409 Technician questions (public domain, valid to 2030-06-30) | custom firmware | to build; 107 KB of text, fits; 12 need a drawing |
| **Spirit box:** races through the FM stations | custom firmware | to build |
| **Long-distance alarm:** a station you normally can't hear | custom firmware | to build |
| **Radio to text:** the computer writes down what is said | AIOC | to build |
| **Plane picker:** click a plane, the radio tunes to its controller | computer control | to build |
| **Radio diary, weather balloons, space station pictures** | computer; AIOC for the last two | to build |

## Limits

- Speed: 1,200 baud, about 100 bytes a second after overhead. A text takes about a second, a page of text about
  20 seconds, a 10 KB picture nearly two minutes.
- Rules for sending (47 CFR 97.111 and 97.113, read 2026-12-26): telecommand, telemetry and information bulletins
  are allowed. Hiding the meaning of a message, business use and broadcasting to the public are not. A code that proves
  who sent a message is fine as long as the message itself stays readable. Call sign at least every 10 minutes (97.119).
- In the car: the metal body blocks signal, so an antenna on the roof matters. Some states' bans on holding a phone while driving
  exempt ham and CB radio, others don't, and the manual says not to hold the radio while driving.
- Received sound never reaches the processor, so anything with voice needs the AIOC and a computer.
