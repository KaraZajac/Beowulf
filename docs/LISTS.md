# The lists in the radio

`lists/build.py` packs ZIP codes, ham repeaters, airports, weather stations and FM stations of the whole United States into one file, `lists/us.pack`,
**593 KB**. It goes into the memory chip at `0x010000`, where the factory keeps a Chinese font. The radio reads it as it is, nothing is
unpacked. `firmware/core/src/lists.rs` reads it.

| List | Entries | From | Allowed |
|---|---|---|---|
| ZIP codes | 33,780 | Census Bureau, gazetteer 2024 | public domain |
| Ham repeaters | 10,266 | [HearHam](https://hearham.com) 8,155 | "free to use and free to use in your application" |
| | | [Indiana Ham Radio](https://indianahamradio.com/data) 119, put together from the clubs' own pages, each checked and dated | "Ours. Use it freely." |
| | | [our own list](../lists/README.md) 1,992, from 636 pages of clubs and networks | ours |
| Airports | 5,078 with 11,030 channels | FAA, every 28 days | public domain |
| Weather stations | 1,031 | National Weather Service | public domain |
| Emergency channels | 42 | CISA, National Interoperability Field Operations Guide 2.01 ([`lists/emergency.csv`](../lists/emergency.csv), with the page for each) | public domain |
| FM stations | 21,445: 11,190 stations, 1,998 small community ones, 8,257 relays | FCC, its license database of the day ([`lists/fcc.py`](../lists/fcc.py)) | public domain |

Where several lists have a repeater, ours wins over Indiana's, and that one over HearHam's. Of 111 repeaters that Indiana's list and HearHam could both have, 30 were in
both, all with the same tone; 81 were missing in HearHam.

**Left out of HearHam's list:** other countries, digital only, off the air, other bands, and 949 entries without a shift: nearly all of them are
internet nodes, not repeaters. A repeater with an unusual shift is in, but only to listen: a wrong shift would transmit where it shouldn't.
**Left out of the FAA's:** private strips, helipads, clearance and company channels.

**The emergency channels** are the same in the whole country: where hams call, what rescue teams use between each other, boats 16 and the Coast Guard, the channels fire, medical and police
teams from different places share when they work together, the federal ones, and MURS. The guide's own names are short codes, `VFIRE21` or `VTAC11`. Here they say who's there: "Fire 21", "All teams
11". Most of them are silent until something happens. Every one is heard with or without its tone, and whoever may talk there sends it.

**An FM station is near when it reaches the place.** How far each one does is worked out from its power and the height of its antenna, so that it fits the distances the FCC
itself uses for its classes within 4 percent, and 15 percent more for good measure. A place has 13 stations in the middle, 41 at most. A relay has the call sign of the station it
repeats, often an AM one: 97.7 `WTLA` instead of `W249BC`. **What kind of music a station plays isn't in the list.** The FCC doesn't say, and of what Wikidata and Radio Browser say
about 230 stations both know, half didn't agree. The stations send it themselves (RDS), and the radio's chip could read that. Later.

**Checked** for every one of the 100,000 numbers a ZIP code can be, and for the surroundings of 1,000 random ZIP codes, against a plain
calculation with the plain tables: the same stations, frequencies, distances and directions (`firmware/core/tests/lists.rs`).

## Format, version 3

It may take 640 KB. Behind it 32 KB are free, from `0x0B8000` on come the English words of the parts that are fetched, and from `0x0BD000` on the large letters.

Numbers have the low byte first. Positions are in 1/256 degree (0.27 miles), counted from 17° north and 181° west.

**Header, 64 bytes:** `BEOL`, the version (3), how many lists (5), how many emergency channels, a spare byte, a name (16 letters), the sources' date as `yyyymmdd` (4 bytes),
the length of the whole file (4), CRC-32 of everything after the header (4), where the five lists begin (4 bytes each), spare bytes, CRC-16
of the header (2). Offsets count from the start of the file.

**Emergency channels.** Right behind the header, 32 bytes each, in the form in which CHIRP and the factory keep a channel.

**ZIP codes.** First 1,000 entries of 10 bytes, one for each first three digits: the area's middle (2 + 2 bytes), how many ZIP codes come
before it (2), how coarse its positions are (1), the state (2 letters), a spare byte. Then one bit for each of the 100,000 numbers. Then two signed bytes
for each ZIP code that exists: how far north and east of the middle it is, times 2 to the power of the coarseness.

**The other four** begin with how many squares of one degree have anything in them (2 bytes), and 5 bytes for each: its number, `row * 128 + column` (2),
and where its records begin, counted from the start of this list (3). One more entry, `FFFF`, ends the table. The records are sorted by square. The
first two bytes of each say where in the square it is.

| Record | Bytes after the position |
|---|---|
| Repeater, 21 bytes | step of 2.5 kHz through 144 to 148, 222 to 225 and 420 to 450 MHz (14 bits) and the shift (2 bits: none, down, up, unusual); tone (1); call sign (4); town (12) |
| Airport, 18 + 2 for each channel | identifier (3), number of channels (1), name (12); each channel: steps of 25 kHz from 118 MHz (10 bits), what it's for (3 bits: tower, traffic, approach, weather, ground) |
| Weather station, 19 bytes | channel 1 to 7 (1), call sign (4), town (12) |
| FM station, 7 bytes | channel in steps of 200 kHz from 87.9 MHz (1), how far it reaches in 1/128 degree (1), the first four letters of its call sign (3) |

Names have 16 letters of 6 bits each: space, `A` to `Z`, `a` to `z`, `0` to `9`, `'`. Call signs are numbers to the base 37. A tone is its number among the
privacy codes, 1 to 121, then come the 12 tones and 22 digital codes that have none (`numbered` in `firmware/core/src/codes.rs`).
