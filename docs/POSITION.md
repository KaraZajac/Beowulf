# Where am I?

The radio finds out where it is without GPS, without a phone and without a network. It listens for half a minute how strong all FM stations and the seven weather channels come in, and compares that with what its lists say about them. Kara's idea
of 2027-01-01, "RPS, radio positioning system". **It's in no release yet.** One of Kara's radios has it for trying it out.

It's an [app](PLAN.md#the-screens) of its own, and it's behind the lime key wherever the radio asks for a ZIP code: at the very beginning, and when it notices that it's somewhere new. The answer is a ZIP code for one of the owner's
five places, and if nobody chooses another, for "On the way".

**How good is that?** Worked out for 4,000 made-up places all over the country, with hills, houses and noise in between:

| | half are within | nine of ten within | it says it's sure | and then it's wrong by more than 60 miles |
|---|---|---|---|---|
| in the open | 4 miles | 12 miles | in 93 percent | never |
| among hills | 6 | 19 | in 86 | once in 860 |
| in a house | 6 | 318 | in 76 | in 0.8 percent |
| beside a computer | 13 | 1,286 | in 44 | in 3 percent |

So it says "For best results, go outside", and when it isn't sure it says that and no place at all. Ten miles off is good enough for what the radio does with it: then 98 percent of the ten nearest repeaters are still in its list, and the nearest
weather station always is. **It must never tell rescuers where somebody is.**

**On a real radio,** in a house, beside a computer, it was 5.5, 7.5 and 5.7 miles off on 2027-01-02, three times in a row, sure each time, and it said "give or take" 12 to 15. All three times it heard the same within half a decibel. That's one place, and a hard one. Others are still to come. Microsoft Research got to about 5 miles around Seattle with seven FM stations in 2005
([Computing Location from Ambient FM Radio Signals](https://www.microsoft.com/en-us/research/?p=319532)).

## What it listens to

- **The weather channels first,** with the radio chip, in a twentieth of a second. They reach far out into the country, where few FM stations are. With them half as many places end up in the wrong part of it.
- **Then 203 steps of the FM dial,** every 100 kHz from 87.8 to 108.0 MHz, 150 ms each, with the other chip. Nothing of it is in the speaker. The strength climbs for half a second after that chip was tuned
  ([docs/HARDWARE.md](HARDWARE.md#the-fm-chip)), so it's asked once for each step, always at the same moment. American stations are on every second step. **What's in between tells a station from noise:** a station is
  some 5 dB stronger than 100 kHz beside it, and a computer isn't. On that real dial strength alone told a station from nothing in 89 percent of all pairs, and with this it's 94.
- Not the radio chip: it hears FM stations, too, but told them apart in 75 percent only (measured with "See the band" on the same desk).

## How it compares

- **What should be heard at a place?** The lists say where each transmitter stands and how far it reaches. From there it gets weaker by 33 dB for ten times the distance, and by a quarter more for each mile. Of all stations on a channel the
  strongest counts.
- **How well does that fit?** Each channel has a say, but none a big one. `position.bin` has a number for how unlikely each reading is where so much is expected. For FM there are 32 kinds of readings, by how strong it is over the noise
  and over what's beside it, and 14 steps of what's expected. So a station behind a hill, one that's off the air, or a loud computer doesn't decide anything. Nobody knows how well the radio hears just then, so it tries eleven possibilities, and the
  one that fits best counts.
- **Everywhere first.** Four places in every square of one degree that has FM stations, some 3,900 of them. Here only stations within 65 miles count that reach 12 miles, which is why [the list](LISTS.md) has the large ones first. What the weather says is
  only looked up where the FM stations fit already.
- **Then closer.** The best six, each at least 60 miles from the others, in steps of 17, 9, 4 and 2 miles to whatever fits better, now with every station. And all around the best one of them 72 places have a say, each as much as it fits: their
  middle is the answer, and how far they lie apart says how far off it may be.
- **Which town is that?** The lists have [1,900 towns](LISTS.md) for it, chosen so that people everywhere have one that they know.
- **Sure?** Only if nowhere else fits nearly as well, and if it fits at all. In another country it mostly isn't, and then it says so: the lists only know the United States.

All of that takes the radio 4 seconds, and 2.6 MB from the memory chip. It works in short pieces, so the keys always have an answer. Search and app take 6.4 KB together, with everything they remember (`firmware/core/src/position.rs`,
`firmware/core/src/ui/position.rs`).

## Learning and trying

`firmware/tools/position.py` makes up the places. The numbers at its top say how much hills, houses, noise and antennas change, and they fit the one real dial there was. `learn` writes `position.bin`, and `places` makes others to try it with:

```sh
python3 firmware/tools/position.py learn
python3 firmware/tools/position.py places 4000 places.bin 20000
cd firmware && cargo run --release -p beowulf-core --features picture --example position -- places.bin
```

**What made-up places can't show is a real antenna in a real hand.** For that there's a version that writes down what it has heard, 64 places at most (`./build.sh --features diary`, never in a release), and `firmware/tools/diary.py` reads it over the cable. With
real dials the numbers at the top can be set right, and then it learns again.

Later, perhaps: many FM stations send their own name along (RDS). With the strongest ones known, hardly any place would end up in the wrong part of the country. On that desk only one of nine names could be read.
