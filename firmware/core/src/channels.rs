//! The four groups and what's in them.
//!
//! Family radio is worked out. Ham and Listen have a few channels that are the same everywhere, and what the lists know near the place the
//! owner is at. Mine are the channels the owner put into the radio with CHIRP or the factory firmware, read where those keep them.

use crate::around;
use crate::codes::{self, Tone};
use crate::family;
use crate::kept::{tunes, Kept, Vfo};
use crate::lists::{units, Air, List, Lists, Near, Spot, Zip, CALLS};
use crate::memory::{Memory, MARKED};
use crate::rules::{is_music, repeater_shift, shift_of, used_for, Power, Shift, Use};
use crate::within;
use crate::words::Word;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum Group {
    Family,
    /// From here to `Music` they depend on where the radio is.
    Ham,
    Weather,
    Aircraft,
    /// FM stations that reach this place. The radio's other chip plays them.
    Music,
    Boats,
    Trains,
    /// Who helps, and whom to call: the same everywhere, but in the memory chip.
    Emergency,
    Mine,
    /// Frequency mode: one channel, dialed by hand. Not in the list of groups; it has a key of its own.
    Vfo,
    /// What radio sense has found on the air since the radio was turned on. The last one in the list of groups, because it's gone when the radio is turned off.
    Caught,
    /// The watch list. Its channels are really in `Mine` (`Book::real`), so the radio is never on one of these: they're only for the small list behind the blue key, and for its scan.
    Watch,
}

impl Group {
    /// Those in the list of groups.
    pub const ALL: [Group; 10] =
        [Group::Family, Group::Ham, Group::Weather, Group::Aircraft, Group::Music, Group::Boats, Group::Trains, Group::Emergency, Group::Mine, Group::Caught];

    pub fn word(self) -> Word {
        [Word::Family, Word::Ham, Word::Forecast, Word::Aircraft, Word::Music, Word::SomeBoats, Word::Trains, Word::Safety, Word::Mine, Word::Frequency, Word::Caught, Word::OptBoth]
            [self as usize]
    }

    /// Its channels are other ones at every place.
    pub fn is_local(self) -> bool {
        within(self as u8, Group::Ham as u8, Group::Music as u8) || self == Group::Emergency
    }
}

/// A channel's place: its group, and its number there from 1.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Place {
    pub n: u16,
    pub group: Group,
}

impl Place {
    pub const FIRST: Place = Place { group: Group::Family, n: 1 };

    /// One number for both, never 0.
    pub fn key(self) -> u16 {
        (self.group as u16) << 12 | self.n
    }

    /// The place with this number. Not for frequency mode and for what radio sense found: those places are only for now.
    #[inline(always)]
    pub fn of(key: u16) -> Place {
        Place { group: Group::ALL[(key >> 12) as usize % Group::ALL.len()], n: key & 0xFFF }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Name {
    /// The number says it all: family radio, and channels without a name.
    Number,
    /// One of the radio's own words, with a number in it.
    Word(Word, u8),
    /// What the owner wrote, or a town or an airport of the lists.
    Own([u8; 16]),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Channel {
    pub name: Name,
    pub hears: u32,
    /// 0 where there's only listening.
    pub talks: u32,
    pub wide: bool,
    pub am: bool,
    /// Only voices with this tone are heard.
    pub wants: Tone,
    /// The tone sent along when talking.
    pub sends: Tone,
    pub power: Power,
    /// What it's for, where the name doesn't say it: tower, weather.
    pub what: Option<Word>,
    /// Police, fire, and so on, for the stations of `around`: the number of the word, counted from `Say::AsPolice`, and one more. 0: it's none of those.
    pub kind: u8,
    /// How many frequencies such a station has. The scan looks through all of them.
    pub many: u16,
    /// The call sign of a repeater, or spaces.
    pub call: [u8; 6],
    /// How far away it is and in which direction. Its record doesn't matter any more.
    pub near: Option<Near>,
    /// A scan stops here. CHIRP can leave channels out.
    pub scan: bool,
}

impl Channel {
    /// Only for listening, and nothing special about it.
    pub(crate) const PLAIN: Channel = Channel {
        name: Name::Number,
        hears: 0,
        talks: 0,
        wide: true,
        am: false,
        wants: Tone::None,
        sends: Tone::None,
        power: Power::Low,
        what: None,
        kind: 0,
        many: 0,
        call: [b' '; 6],
        near: None,
        scan: true,
    };

    /// Only for listening, and nothing else is known about it.
    pub fn plain(hears: u32, wide: bool) -> Channel {
        let mut c = Channel::PLAIN;
        c.tune(hears, wide);
        c
    }

    #[inline(never)]
    fn tune(&mut self, hears: u32, wide: bool) {
        (self.hears, self.wide, self.am) = (hears, wide, is_am(hears));
    }

    /// An FM station, which the radio's other chip plays.
    pub fn is_music(&self) -> bool {
        is_music(self.hears)
    }

    /// Somebody talks or plays here day and night, so a scan would never get past it.
    pub fn never_quiet(&self) -> bool {
        matches!(used_for(self.hears), Use::Music | Use::Weather) || self.what == Some(Word::AirWeather)
    }

    /// Channel 1 of family radio, which always exists.
    pub fn first(kept: &Kept) -> Channel {
        let mut c = Channel::PLAIN;
        family_channel(&mut c, 1, kept);
        c
    }
}

/// So many finds of radio sense are remembered, the oldest gives way.
const FINDS: usize = 16;

/// Aircraft talk in AM, everybody else here in FM.
pub fn is_am(hz: u32) -> bool {
    (108_000_000..137_000_000).contains(&hz)
}

const fn steps(hz: u32) -> u16 {
    assert!(hz % 5_000 == 0 && hz / 5_000 < 65_536);
    (hz / 5_000) as u16
}

/// The calling channels: where hams listen for anybody. National simplex calling frequencies of the ARRL band plans.
const HAM: [(Word, u32); 3] = [(Word::CallingTwo, 146_520_000), (Word::CallingSeventy, 446_000_000), (Word::CallingOne, 223_500_000)];

/// The weather channels, in the usual order of their numbers, in steps of 5 kHz. They give way to the stations nearby when the radio knows where it is.
const WEATHER: [u16; 7] =
    [steps(162_550_000), steps(162_400_000), steps(162_475_000), steps(162_425_000), steps(162_450_000), steps(162_500_000), steps(162_525_000)];

/// What flies, after the airports nearby.
const FLIES: [(Word, u16); 5] = [
    (Word::AirEmergency, steps(121_500_000)),
    (Word::AirToAir, steps(122_750_000)),
    (Word::Helicopters, steps(123_025_000)),
    (Word::SmallAirfields, steps(122_800_000)),
    (Word::SpaceStation, steps(145_800_000)),
];

/// The frequencies of the seven weather channels.
pub fn weather(i: u8) -> u32 {
    WEATHER[i as usize % WEATHER.len()] as u32 * 5_000
}

/// Boats: the numbers on every marine radio, 1 to 28 and 60 to 88. Where ships and shore have a frequency each, it's the ships' (47 CFR 80.371, 80.373).
/// 16 is for calling and for emergencies.
const SEA: u16 = 88;
pub const CALLING: u16 = 16;
/// The Coast Guard talks to boats on 22, and 70 is for computers, so a scan leaves that out.
const COAST_GUARD: u16 = 22;
const SEA_DATA: u16 = 70;

fn sea(n: u16) -> u32 {
    156_000_000 + if n < 60 { n as u32 * 50_000 } else { n as u32 * 50_000 - 2_975_000 }
}

/// Trains: the railroads' own numbers (AAR), 7 to 97, narrow, 15 kHz apart.
pub const ROAD: (u16, u16) = (7, 97);

fn road(n: u16) -> u32 {
    160_110_000 + n as u32 * 15_000
}

/// The owner's channels, as the factory firmware keeps them: 32 bytes each from the start of the memory chip.
pub const MINE: u16 = 1_000;
const RECORD: u32 = 32;
/// The watch list has room for so many of them. Each one takes a tenth of a second when it's its turn.
pub const MARKS: u8 = 8;

/// Is that somebody on the watch list? See `MARKED`.
#[inline(always)]
pub(crate) fn marked(b: [u8; 4]) -> bool {
    u32::from_le_bytes(b).count_ones() & 1 != 0
}

/// Which of them are in use.
pub struct Mine {
    /// How many are on the watch list, and their numbers, the lowest first.
    marks: u8,
    watched: [u16; MARKS as usize],
    pub count: u16,
    used: [u8; (MINE as usize).div_ceil(8)],
}

/// Four bytes of two decimal digits each, the lowest first, in units of 10 Hz. None: blank, or not a frequency this radio tunes to.
fn frequency(b: &[u8]) -> Option<u32> {
    let mut hz = 0u32;
    for &x in b[..4].iter().rev() {
        if x > 0x99 || x & 15 > 9 {
            return None;
        }
        hz = hz * 100 + (x >> 4) as u32 * 10 + (x & 15) as u32;
    }
    // Up to 99,999,999 of them: 1 GHz, which still fits.
    let hz = hz * 10;
    tunes(hz).then_some(hz)
}

impl Mine {
    pub const NONE: Mine = Mine { marks: 0, watched: [0; MARKS as usize], count: 0, used: [0; (MINE as usize).div_ceil(8)] };

    /// Looks through all of them once.
    pub fn look<M: Memory>(m: &mut M) -> Mine {
        let mut out = Mine::NONE;
        for i in 0..MINE as usize {
            let mut b = [0; 4];
            m.read(i as u32 * RECORD, &mut b);
            if frequency(&b).is_some() {
                out.used[i / 8] |= 1 << (i % 8);
                out.count += 1;
                m.read(i as u32 * RECORD + MARKED, &mut b);
                if let Some(to) = out.watched.get_mut(out.marks as usize).filter(|_| marked(b)) {
                    *to = i as u16 + 1;
                    out.marks += 1;
                }
            }
        }
        out
    }

    fn has(&self, n: u16) -> bool {
        within(n, 1, MINE) && self.used[(n as usize - 1) / 8] >> ((n - 1) % 8) & 1 != 0
    }
}

/// A channel as CHIRP writes them: one of the owner's, or one for emergencies.
fn stored<M: Memory>(m: &mut M, at: u32, c: &mut Channel) -> Option<()> {
    let mut b = [0; RECORD as usize];
    m.read(at, &mut b);
    let hears = frequency(&b)?;
    let word = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let mut name = [b' '; 16];
    let mut letters = false;
    for (to, &from) in name.iter_mut().zip(&b[20..]) {
        if from == 0 || from == 0xFF {
            break;
        }
        // Factory names can be Chinese, which our letters can't show.
        *to = if within(from, b' ', b'~') { from } else { b'?' };
        letters |= from > b' ';
    }
    c.tune(hears, b[15] & 0x40 == 0);
    if letters {
        c.name = Name::Own(name);
    }
    // Bit 7 is Kestrel's "never talk here". A blank or odd frequency means the same.
    if b[15] & 0x80 == 0 {
        c.talks = frequency(&b[4..]).unwrap_or(0);
    }
    c.wants = codes::factory(word(8));
    c.sends = codes::factory(word(10));
    c.power = match b[14] {
        1 => Power::Low,
        2 => Power::Mid,
        _ => Power::High,
    };
    c.scan = b[15] & 4 != 0;
    Some(())
}

/// A channel as CHIRP would write it. Only parts from the memory chip need that, and each one has it to itself.
#[inline(always)]
pub(crate) fn record(c: &Channel, name: &[u8]) -> [u8; RECORD as usize] {
    let mut b = [0xFF; RECORD as usize];
    let mut bcd = |at: usize, hz: u32| {
        let mut v = hz / 10;
        for x in &mut b[at..at + 4] {
            *x = ((v / 10 % 10) << 4 | v % 10) as u8;
            v /= 100;
        }
    };
    bcd(0, c.hears);
    if c.talks != 0 {
        bcd(4, c.talks);
    }
    b[8..10].copy_from_slice(&codes::to_factory(c.wants).to_le_bytes());
    b[10..12].copy_from_slice(&codes::to_factory(c.sends).to_le_bytes());
    b[12..16].copy_from_slice(&[0, 0, [1, 2, 0, 0][c.power as usize], 4 | (!c.wide as u8) << 6]);
    for (to, &from) in b[20..].iter_mut().zip(name) {
        *to = from;
    }
    b
}

fn family_channel(c: &mut Channel, n: u8, kept: &Kept) {
    c.tune(family::hears(n), family::wide(n));
    let tone = codes::numbered(kept.codes[(n as usize - 1) % kept.codes.len()]);
    let power = if kept.loud & loud(n as u16) != 0 { Power::Full } else { kept.power[0] };
    (c.talks, c.wants, c.sends, c.power) = (family::talks(n), tone, tone, power);
}

/// The bit of a family channel in `Kept::loud`. Through a repeater it's the same as without it.
pub fn loud(n: u16) -> u32 {
    1 << ((if n > family::CHANNELS as u16 { n - 8 } else { n }) - 1) % 32
}

/// How far to look for each kind, in miles, and how much of it to keep.
const HAM_REACH: i32 = 75;
const PORT_REACH: i32 = 50;
const WEATHER_REACH: i32 = 100;
/// On the ground aircraft and tower use little power: only worth listening to from next door.
const GROUND_REACH: u32 = 4;
/// No FM station reaches farther. Each one says for itself how far it does.
const MUSIC_REACH: i32 = 68;
const MUSICS: usize = 48;
/// The lowest FM channel, and the distance to the next.
const DIAL: (u32, u32) = (87_900_000, 200_000);
const HAMS: usize = 40;
const PORTS: usize = 16;
const STATIONS: usize = 4;
const AIRS: usize = 30;

/// Everything there is to tune to. The small ones stand first, where the processor reaches them with short instructions (as in `ui::Ui`).
#[repr(C)]
pub struct Book {
    /// How many there are of each of the lists below, and which one was the last that radio sense has found.
    hams: u8,
    stations: u8,
    ports: u8,
    airs: u8,
    musics: u8,
    arounds: u8,
    finds: u8,
    newest: u8,
    /// Which frequency of such a station it's on, round and round.
    pub sub: u16,
    lists: Option<Lists>,
    /// What's near the place the owner is at: nothing until `go_to`.
    station: [Near; STATIONS],
    port: [Near; PORTS],
    ham: [Near; HAMS],
    mine: Mine,
    /// Channels worth listening to: which airport, which of its channels.
    air: [(u8, u8); AIRS],
    /// FM stations, as on the dial.
    music: [Near; MUSICS],
    /// Police, fire, towns: the nearest ones first.
    around: [Near; around::MOST],
    /// What radio sense has found.
    caught: [Vfo; FINDS],
}

impl Book {
    /// Without the lists: `open` looks for them. Not a constant: that would lie in the program, a kilobyte of zeros.
    #[inline(always)]
    pub fn new() -> Book {
        // Empty lists are all zeros, and for everything in them that's something valid: numbers, `false`, and the first word of `Shift` and `Power`. Written down one by one, the compiler would build each of them on the stack
        // and copy it from there: a quarter of a kilobyte of the program, and more than one of the stack, at the start, where it's deepest.
        let (ham, station, port, air) = unsafe { core::mem::zeroed() };
        let (music, around, caught) = unsafe { core::mem::zeroed() };
        Book {
            mine: Mine::NONE,
            lists: None,
            ham,
            hams: 0,
            station,
            stations: 0,
            port,
            ports: 0,
            air,
            airs: 0,
            music,
            musics: 0,
            around,
            arounds: 0,
            sub: 0,
            caught,
            finds: 0,
            newest: 0,
        }
    }

    pub fn open<M: Memory>(&mut self, m: &mut M) {
        self.lists = Lists::open(m);
    }

    /// Somebody new on the air. The number it has from now on.
    pub fn catch(&mut self, f: Vfo) -> u16 {
        let i = if (self.finds as usize) < FINDS { self.finds } else { (self.newest + 1) % FINDS as u8 };
        (self.caught[i as usize % FINDS], self.newest) = (f, i);
        self.finds = self.finds.max(i + 1);
        i as u16 + 1
    }

    /// It was only noise after all: the last one goes.
    pub fn drop_newest(&mut self) {
        self.caught[self.newest as usize % FINDS] = self.caught[self.finds as usize - 1];
        self.finds -= 1;
    }

    /// The frequency of one of them.
    pub fn caught_at(&self, n: u16) -> u32 {
        self.caught.get((n as usize).wrapping_sub(1)).map_or(0, |f| f.hz)
    }

    /// What radio sense has found so far.
    pub fn finds(&self) -> &[Vfo] {
        &self.caught[..self.finds as usize % (FINDS + 1)]
    }

    /// What usually goes with a frequency: the repeater's own shift and tone if the lists know it, or else the band's usual shift. `heard`: a tone that was just heard there. It says which one of several
    /// repeaters it is, and what to send where the lists know none. With a `step` of 0 the lists know a repeater that sends or listens there: whoever calls this has a step of their own.
    pub fn usual<M: Memory>(&self, m: &mut M, hz: u32, heard: Tone) -> Vfo {
        let wide = match used_for(hz) {
            Use::Family => family::on(hz).is_some_and(family::wide),
            Use::Trains | Use::Other => false,
            _ => true,
        };
        let mut v = Vfo { hz, shift: repeater_shift(hz), wide, ..Vfo::NEW };
        if let Some(r) = self.known(m, hz, heard) {
            // Where it listens itself there's none. With the usual one it would be talked over. If its shift is an odd one that the list doesn't know, none is better than a wrong one.
            v.shift = if r.hears == hz { shift_of(hz, r.talks) } else { Shift::None };
            if r.hears == hz {
                v.tone = codes::place(r.tone);
            }
            v.step = 0;
        }
        if v.tone == 0 {
            // Only now: many a repeater sends another tone than the one it wants, and then the list's is right.
            v.tone = codes::place(heard);
        }
        v
    }

    pub fn has_lists(&self) -> bool {
        self.lists.is_some()
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    pub fn zip<M: Memory>(&self, m: &mut M, code: u32) -> Option<Zip> {
        self.lists?.zip(m, code)
    }

    /// Finds the owner's own channels.
    pub fn look_for_mine<M: Memory>(&mut self, m: &mut M) {
        self.mine = Mine::look(m);
    }

    /// How many channels are on the watch list.
    pub fn marks(&self) -> u8 {
        self.mine.marks
    }

    /// The number of one of them, counted from 0. Behind the last one it's 0.
    pub fn mark(&self, i: u8) -> u16 {
        self.mine.watched.get(i as usize).copied().unwrap_or(0)
    }

    /// Where a channel of the watch list really is. All others are where they are.
    pub fn real(&self, p: Place) -> Place {
        if p.group == Group::Watch {
            Place { group: Group::Mine, n: self.mark((p.n as u8).wrapping_sub(1)) }
        } else {
            p
        }
    }

    /// Puts one of the owner's channels on the watch list, or takes it off. False: that has been done too often, and now it has to be written anew.
    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    pub fn turn_mark<M: Memory>(&mut self, m: &mut M, n: u16) -> bool {
        let at = (n as u32 - 1) * RECORD + MARKED;
        let mut b = [0; 4];
        m.read(at, &mut b);
        let v = u32::from_le_bytes(b);
        if v != 0 {
            m.write(at, &(v & (v - 1)).to_le_bytes());
            self.look_for_mine(m);
        }
        v != 0
    }

    pub fn mine(&self) -> u16 {
        self.mine.count
    }

    /// Loads what's near a place.
    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    pub fn go_to<M: Memory>(&mut self, m: &mut M, spot: Spot) {
        let Some(l) = self.lists else { return };
        self.hams = l.near(m, List::Repeaters, spot, units(HAM_REACH), &mut self.ham) as u8;
        let all = l.near(m, List::Weather, spot, units(WEATHER_REACH), &mut self.station);
        // Two of them may be on the same channel. Only the nearer one is heard there, so only that one is listed.
        self.stations = 0;
        let mut taken = 0u8;
        for i in 0..all.min(STATIONS) {
            let near = self.station[i];
            let channel = 1 << (l.station(m, near.at()).channel & 7);
            if taken & channel == 0 {
                taken |= channel;
                self.station[self.stations as usize] = near;
                self.stations += 1;
            }
        }
        self.ports = l.near(m, List::Airports, spot, units(PORT_REACH), &mut self.port) as u8;
        self.musics = l.near(m, List::Music, spot, units(MUSIC_REACH), &mut self.music) as u8;
        self.arounds = around::near(m, spot, around::REACH, &mut self.around) as u8;
        // The airports' channels, the nearest airport first. Small fields share frequencies: the nearest one gets it.
        self.airs = 0;
        let mut taken = [0; AIRS];
        for p in 0..self.ports {
            let near = self.port[p as usize];
            for c in 0..l.airport(m, near.at()).1 {
                let n = self.airs as usize;
                let (hz, what) = l.airport_channel(m, near.at(), c);
                if n < AIRS && !taken[..n].contains(&hz) && (what != Air::Ground || near.miles() <= GROUND_REACH) {
                    taken[n] = hz;
                    self.air[n] = (p, c);
                    self.airs += 1;
                }
            }
        }
    }

    /// How many repeaters (0), airports (1) or weather stations (2) are near, and the nearest of them with its name.
    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    pub fn found<M: Memory>(&self, m: &mut M, what: usize) -> (u8, Near, [u8; 16]) {
        let (n, near) = [(self.hams, self.ham[0]), (self.ports, self.port[0]), (self.stations, self.station[0])][what % 3];
        let name = match (self.lists, what) {
            (Some(l), 0) if n > 0 => town_or_call(&l.repeater(m, near.at())),
            (Some(l), 1) if n > 0 => l.airport(m, near.at()).0,
            (Some(l), _) if n > 0 => l.station(m, near.at()).town,
            _ => [b' '; 16],
        };
        (n, near, name)
    }

    /// Where a group opens the first time, and when the radio has come to a new place: at the nearest repeater, after the calling channels.
    pub fn opens(&self, g: Group) -> u16 {
        if g == Group::Ham && self.hams > 0 {
            HAM.len() as u16 + 1
        } else {
            1
        }
    }

    /// The first of the channels that all rescuers share: hams listen there for calls for help. Before it in the group comes whoever is around here.
    pub fn shared(&self) -> u16 {
        self.arounds as u16 + 1
    }

    /// The weather channels are the first ones to listen to.
    pub fn weather(&self) -> u16 {
        if self.stations > 0 {
            self.stations as u16
        } else {
            WEATHER.len() as u16
        }
    }

    /// How far the numbers of a group go.
    pub fn last(&self, g: Group, gmrs: bool) -> u16 {
        match g {
            Group::Family if gmrs => family::WITH_REPEATERS as u16,
            Group::Family => family::CHANNELS as u16,
            Group::Ham => HAM.len() as u16 + self.hams as u16,
            Group::Weather => self.weather(),
            Group::Aircraft => self.airs as u16 + FLIES.len() as u16,
            Group::Music => self.musics as u16,
            Group::Boats => SEA,
            Group::Trains => ROAD.1,
            // Whoever is around here, and behind them the channels that all of them share.
            Group::Emergency => self.arounds as u16 + self.lists.map_or(0, |l| l.calls as u16),
            Group::Mine => MINE,
            Group::Caught => self.finds as u16,
            Group::Watch => self.marks() as u16,
            Group::Vfo => 1,
        }
    }

    /// Is there a channel with this number?
    pub fn exists(&self, p: Place, gmrs: bool) -> bool {
        match p.group {
            Group::Mine => self.mine.has(p.n),
            // There are no such numbers.
            Group::Boats if within(p.n, 29, 59) => false,
            Group::Trains if p.n < ROAD.0 => false,
            g => within(p.n, 1, self.last(g, gmrs)),
        }
    }

    /// How many channels a group has.
    pub fn count(&self, g: Group, gmrs: bool) -> u16 {
        if g == Group::Mine {
            self.mine.count
        } else {
            self.below(Place { group: g, n: self.last(g, gmrs) + 1 }, gmrs)
        }
    }

    /// How many there are with a smaller number.
    fn below(&self, p: Place, gmrs: bool) -> u16 {
        (1..p.n).filter(|&n| self.exists(Place { n, ..p }, gmrs)).count() as u16
    }

    /// The next channel up or down, round and round. A group without channels stays where it is.
    pub fn step(&self, p: Place, up: bool, gmrs: bool) -> Place {
        let end = self.last(p.group, gmrs);
        let mut next = p;
        for _ in 0..end {
            let n = if up { next.n + 1 } else { next.n.wrapping_sub(1) };
            // Beyond one end it goes on at the other one.
            next.n = if within(n, 1, end) { n } else if up { 1 } else { end };
            if self.exists(next, gmrs) {
                return next;
            }
        }
        p
    }

    /// The k-th channel of a group, counted from 0.
    #[inline(always)]
    pub fn nth(&self, g: Group, mut k: u16, gmrs: bool) -> Option<Place> {
        let (mut p, last) = (Place { group: g, n: 0 }, self.last(g, gmrs));
        while p.n < last {
            p.n += 1;
            if self.exists(p, gmrs) {
                if k == 0 {
                    return Some(p);
                }
                k -= 1;
            }
        }
        None
    }

    /// And back.
    pub fn rank(&self, p: Place) -> u16 {
        self.below(p, true)
    }

    /// The channel at a place. Family codes come from the owner's table, power for Family and Ham from the group's setting.
    pub fn at<M: Memory>(&self, m: &mut M, p: Place, kept: &Kept) -> Option<Channel> {
        let mut c = Channel::PLAIN;
        self.fill(m, self.real(p), kept, &mut c)?;
        if kept.owner.anywhere && c.talks == 0 {
            c.talks = c.hears;
        }
        Some(c)
    }

    /// Fills in what there is at a place. One channel is filled from the first to the last line: copies of it are what takes room.
    fn fill<M: Memory>(&self, m: &mut M, p: Place, kept: &Kept, c: &mut Channel) -> Option<()> {
        // The owner's channels are counted only after the start, and one of them may be on at once.
        if p.group != Group::Mine && !self.exists(p, true) {
            return None;
        }
        let n = p.n;
        let i = n.checked_sub(1)? as usize;
        match p.group {
            Group::Family if i < kept.codes.len() => family_channel(c, p.n as u8, kept),
            Group::Ham => {
                c.power = kept.power[1];
                if let Some(&(word, hz)) = HAM.get(i) {
                    c.tune(hz, true);
                    (c.name, c.talks) = (Name::Word(word, 0), hz);
                } else {
                    let near = *self.ham[..self.hams as usize].get(i - HAM.len())?;
                    let r = self.lists?.repeater(m, near.at());
                    c.tune(r.hears, true);
                    c.name = Name::Own(town_or_call(&r));
                    (c.talks, c.sends, c.call, c.near) = (r.talks, r.tone, r.call, Some(near));
                }
            }
            Group::Weather if self.stations > 0 => {
                let near = self.station[i % STATIONS];
                let s = self.lists?.station(m, near.at());
                c.tune(weather(s.channel - 1), true);
                (c.name, c.what, c.near) = (Name::Own(s.town), Some(Word::Forecast), Some(near));
            }
            Group::Aircraft if i < self.airs as usize => {
                let (port, n) = self.air[i % AIRS];
                let near = self.port[port as usize % PORTS];
                let l = self.lists?;
                let (hears, what) = l.airport_channel(m, near.at(), n);
                c.tune(hears, true);
                c.name = Name::Own(l.airport(m, near.at()).0);
                c.what = Some([Word::Tower, Word::Traffic, Word::Approach, Word::AirWeather, Word::Ground][what as usize]);
                c.near = Some(near);
            }
            // What's the same everywhere.
            Group::Weather | Group::Aircraft | Group::Boats | Group::Trains => {
                let (hz, wide, word) = match p.group {
                    Group::Weather => (weather(i as u8), true, Word::Weather),
                    Group::Aircraft => {
                        let (word, steps) = FLIES[(i - self.airs as usize) % FLIES.len()];
                        (steps as u32 * 5_000, true, word)
                    }
                    Group::Boats => (sea(n), true, if n == COAST_GUARD { Word::CoastGuard } else { Word::Boats }),
                    _ => (road(n), false, Word::Train),
                };
                c.tune(hz, wide);
                c.name = Name::Word(word, n as u8);
                c.scan = (p.group, n) != (Group::Boats, SEA_DATA);
            }
            Group::Mine if p.n <= MINE => return stored(m, i as u32 * RECORD, c),
            Group::Emergency if i < self.arounds as usize => {
                if !around::tell(m, self.around.get(i..)?, self.sub as u32, c) {
                    return None;
                }
            }
            Group::Emergency => return stored(m, CALLS + (i - self.arounds as usize) as u32 * RECORD, c),
            Group::Music => {
                let near = self.music[..self.musics as usize].get(i)?;
                c.tune(on_the_dial(near), true);
                c.name = Name::Own(self.lists?.music(m, near.at()));
            }
            Group::Vfo | Group::Caught => {
                let v = if p.group == Group::Vfo { &kept.vfo } else { self.caught[..self.finds as usize].get(i)? };
                let hz = v.hz;
                // What people use it for, or the station or repeater the lists know.
                let (word, n) = match used_for(hz) {
                    // Where the repeaters listen: the channel that goes through them has the number of the one they send on.
                    Use::Family | Use::GmrsRepeater => (Word::ChannelNo, match family::on(hz)? {
                        n if n > family::CHANNELS => n - 8,
                        n => n,
                    }),
                    Use::Aircraft => (Word::Aircraft, 0),
                    Use::Weather => (Word::Forecast, 0),
                    Use::Boats => (Word::SomeBoats, 0),
                    Use::Trains => (Word::Trains, 0),
                    Use::Ham => (Word::Ham, 0),
                    Use::Music => (Word::Music, 0),
                    Use::Other => (Word::Unknown, 0),
                };
                c.name = Name::Word(word, n);
                if let Some(n) = self.music[..self.musics as usize].iter().position(|n| on_the_dial(n) == hz) {
                    self.fill(m, Place { group: Group::Music, n: n as u16 + 1 }, kept, c);
                    c.tune(hz, v.wide);
                    return Some(());
                }
                c.tune(hz, v.wide);
                (c.talks, c.sends, c.power) = (v.talks(), codes::sorted(v.tone), v.power);
                if let Some(r) = self.known(m, hz, c.sends).filter(|r| r.hears == hz) {
                    c.name = Name::Own(town_or_call(&r));
                } else if word == Word::Unknown {
                    around::tell(m, self.around.get(..self.arounds as usize)?, hz, c);
                }
            }
            _ => return None,
        }
        Some(())
    }

    /// The nearest repeater that sends on this frequency, or listens there. Two of them may share it: then the one with this tone, if there's one.
    pub fn known<M: Memory>(&self, m: &mut M, hz: u32, tone: Tone) -> Option<crate::lists::Repeater> {
        let l = self.lists?;
        let mut nearest = None;
        for n in &self.ham[..self.hams as usize] {
            let r = l.repeater(m, n.at());
            if r.hears == hz && (tone == Tone::None || r.tone == tone) {
                return Some(r);
            }
            if r.hears == hz || r.talks == hz {
                nearest = nearest.or(Some(r));
            }
        }
        nearest
    }

    /// Puts a channel among the owner's own, into a place that was never used. Its number, or None if there's no room.
    pub fn keep<M: Memory>(&mut self, m: &mut M, c: &Channel, name: &[u8]) -> Option<u16> {
        let new = record(c, name);
        for n in (1..=MINE).filter(|&n| !self.mine.has(n)) {
            let at = (n as u32 - 1) * RECORD;
            let mut b = [0; RECORD as usize];
            m.read(at, &mut b);
            if b.iter().all(|&x| x == 0xFF) {
                m.write(at, &new);
                m.read(at, &mut b);
                if b == new {
                    self.mine.used[(n as usize - 1) / 8] |= 1 << ((n - 1) % 8);
                    self.mine.count += 1;
                    return Some(n);
                }
            }
        }
        None
    }

    /// When the lists were made, as year, month and day in one number.
    pub fn date(&self) -> Option<u32> {
        self.lists.map(|l| l.date)
    }
}

/// The frequency of an FM station.
fn on_the_dial(n: &Near) -> u32 {
    DIAL.0 + n.far as u32 * DIAL.1
}

fn town_or_call(r: &crate::lists::Repeater) -> [u8; 16] {
    if r.town[0] != b' ' {
        return r.town;
    }
    let mut name = [b' '; 16];
    name[..6].copy_from_slice(&r.call);
    name
}

/// Puts a channel where CHIRP would, for tests and pictures.
#[cfg(any(test, feature = "picture"))]
pub fn write_mine(chip: &mut [u8], n: u16, name: &str, hears: u32, talks: Option<u32>, tones: (u16, u16), power: u8, flags: u8) {
    let bcd = |hz: u32| -> [u8; 4] {
        let mut v = hz / 10;
        core::array::from_fn(|_| {
            let two = (v % 100) as u8;
            v /= 100;
            two / 10 << 4 | two % 10
        })
    };
    let r = &mut chip[(n as usize - 1) * 32..][..32];
    r.fill(0xFF);
    r[..4].copy_from_slice(&bcd(hears));
    r[4..8].copy_from_slice(&talks.map_or([0xFF; 4], bcd));
    r[8..10].copy_from_slice(&tones.0.to_le_bytes());
    r[10..12].copy_from_slice(&tones.1.to_le_bytes());
    r[12..16].copy_from_slice(&[0, 0, power, flags]);
    r[20..20 + name.len()].copy_from_slice(name.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lists::AT;
    use crate::memory::Chip;
    use crate::rules::{used_for, Use};

    fn get(b: &Book, m: &mut Chip, group: Group, n: u16) -> Option<Channel> {
        b.at(m, Place { group, n }, &Kept::NEW)
    }

    fn opened<M: Memory>(m: &mut M) -> Book {
        let mut b = Book::new();
        b.open(m);
        b
    }

    #[test]
    fn the_fixed_lists_are_what_they_say() {
        let mut m = Chip::blank();
        let b = opened(&mut m);
        for (g, count, usual) in [
            (Group::Ham, 3, Use::Ham),
            (Group::Weather, 7, Use::Weather),
            (Group::Aircraft, 5, Use::Aircraft),
            (Group::Boats, 57, Use::Boats),
            (Group::Trains, 91, Use::Trains),
        ] {
            assert_eq!(b.count(g, false), count);
            for k in 0..count {
                let p = b.nth(g, k, false).unwrap();
                assert_eq!(b.rank(p), k);
                let c = b.at(&mut m, p, &Kept::NEW).unwrap();
                let Name::Word(w, n) = c.name else { panic!() };
                let expected = if w == Word::SpaceStation { Use::Ham } else { usual };
                assert_eq!(used_for(c.hears), expected, "{w:?}");
                assert_eq!(c.am, expected == Use::Aircraft);
                assert_eq!(c.talks, if g == Group::Ham { c.hears } else { 0 });
                assert!(matches!(g, Group::Ham | Group::Aircraft) || n as u16 == p.n, "the number it's called by");
            }
            assert_eq!((b.nth(g, count, false), get(&b, &mut m, g, 0), get(&b, &mut m, g, b.last(g, false) + 1)), (None, None, None));
        }
    }

    /// Boats and trains are worked out. Here's what others have written down: the FCC (47 CFR 80.371 and 80.373), and the railroads' own list.
    #[test]
    fn boats_and_trains_have_their_usual_numbers() {
        let mut m = Chip::blank();
        let b = opened(&mut m);
        let mut hz = |g, n| get(&b, &mut m, g, n).map(|c| c.hears / 1_000);
        for (n, khz) in [(6, 156_300), (9, 156_450), (13, 156_650), (16, 156_800), (22, 157_100), (28, 157_400), (67, 156_375), (68, 156_425), (72, 156_625), (77, 156_875), (88, 157_425)] {
            assert_eq!(hz(Group::Boats, n), Some(khz), "boats {n}");
        }
        for (n, khz) in [(7, 160_215), (20, 160_410), (21, 160_425), (40, 160_710), (60, 161_010), (80, 161_310), (97, 161_565)] {
            assert_eq!(hz(Group::Trains, n), Some(khz), "trains {n}");
        }
        for (g, n) in [(Group::Boats, 29), (Group::Boats, 59), (Group::Boats, 89), (Group::Trains, 6), (Group::Trains, 98)] {
            assert_eq!(hz(g, n), None);
        }
        // Up and down over the gap, and round and round.
        let step = |g, n, up| b.step(Place { group: g, n }, up, false).n;
        assert_eq!((step(Group::Boats, 28, true), step(Group::Boats, 60, false), step(Group::Boats, 88, true), step(Group::Boats, 1, false)), (60, 28, 1, 88));
        assert_eq!((step(Group::Trains, 97, true), step(Group::Trains, 7, false)), (7, 97));
        // The Coast Guard has a name, and what isn't a voice is no stop for a scan.
        assert_eq!(get(&b, &mut m, Group::Boats, 22).unwrap().name, Name::Word(Word::CoastGuard, 22));
        assert!(!get(&b, &mut m, Group::Boats, 70).unwrap().scan && get(&b, &mut m, Group::Boats, 16).unwrap().scan);
        assert!(!get(&b, &mut m, Group::Trains, 7).unwrap().wide && get(&b, &mut m, Group::Boats, 16).unwrap().wide);
    }

    #[test]
    fn reads_what_chirp_wrote() {
        let mut m = Chip::blank();
        write_mine(&mut m.bytes, 3, "N0CALL North", 146_910_000, Some(146_310_000), (0, 770), 0, 0x04);
        write_mine(&mut m.bytes, 4, "", 155_700_000, None, (0, 0), 1, 0x40);
        write_mine(&mut m.bytes, 1_000, "Last", 446_006_250, Some(446_006_250), (1, 211 - 105), 2, 0x80);
        let mut b = opened(&mut m);
        assert_eq!(b.step(Place { group: Group::Mine, n: 7 }, true, false).n, 7, "nothing there");
        b.look_for_mine(&mut m);
        assert_eq!(b.mine(), 3);
        let c = get(&b, &mut m, Group::Mine, 3).unwrap();
        assert_eq!((c.hears, c.talks, c.wide, c.am, c.power), (146_910_000, 146_310_000, true, false, Power::High));
        assert_eq!((c.name, c.wants, c.sends), (Name::Own(*b"N0CALL North    "), Tone::None, Tone::Ctcss(770)));
        let c = get(&b, &mut m, Group::Mine, 4).unwrap();
        assert_eq!((c.name, c.talks, c.wide, c.power), (Name::Number, 0, false, Power::Low));
        let c = get(&b, &mut m, Group::Mine, 1_000).unwrap();
        assert_eq!((c.talks, c.wants, c.sends, c.power), (0, Tone::Dcs(0o023), Tone::DcsInverted(0o023), Power::Mid), "locked by Kestrel");
        assert!([0, 1, 1_001].iter().all(|&n| get(&b, &mut m, Group::Mine, n).is_none()));
        // Round and round, over the gaps.
        let mut p = Place { group: Group::Mine, n: 1 };
        for n in [3, 4, 1_000, 3] {
            p = b.step(p, true, false);
            assert_eq!(p.n, n);
        }
        assert_eq!(b.step(p, false, false).n, 1_000);
        for (k, n) in [3, 4, 1_000].into_iter().enumerate() {
            let p = Place { group: Group::Mine, n };
            assert_eq!((b.nth(Group::Mine, k as u16, false), b.rank(p)), (Some(p), k as u16));
        }
        assert_eq!(b.nth(Group::Mine, 3, false), None);
        // One more, into the first place that was never used. Channel 1 isn't blank: something broke off there once.
        m.bytes[5] = 0;
        let c = Channel { hears: 224_880_000, talks: 223_280_000, sends: Tone::Dcs(0o754), wide: false, power: Power::Mid, ..Channel::PLAIN };
        let others = m.bytes[32 * 2..].to_vec();
        assert_eq!((b.keep(&mut m, &c, b"Harbor"), b.mine()), (Some(2), 4));
        assert_eq!(get(&b, &mut m, Group::Mine, 2).unwrap(), Channel { name: Name::Own(*b"Harbor          "), ..c });
        assert!(m.bytes[32 * 2..] == others && m.bytes[..32] != [0xFF; 32]);
        // The same as CHIRP's own, byte for byte.
        let mut chirp = vec![0xFF; 64];
        write_mine(&mut chirp, 2, "Harbor", 224_880_000, Some(223_280_000), (0, 105), 2, 0x44);
        assert_eq!(m.bytes[32..64], chirp[32..64]);
    }

    /// Whatever is in the chip, reading it as channels gives channels this radio can tune to, or none. And noise isn't a list.
    #[test]
    fn noise_does_no_harm() {
        let mut m = Chip::blank();
        let mut x = 7u32;
        for b in m.bytes[..200_000].iter_mut() {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *b = (x >> 24) as u8;
        }
        let mut b = opened(&mut m);
        assert!(!b.has_lists());
        b.look_for_mine(&mut m);
        for n in 1..=MINE {
            let c = get(&b, &mut m, Group::Mine, n);
            assert_eq!(c.is_some(), b.mine.has(n));
            if let Some(c) = c {
                assert!(tunes(c.hears));
                assert!(c.talks == 0 || tunes(c.talks));
            }
        }
    }

    /// The header is right, but the lists behind it are noise: a file that broke off while loading. It must end, and stay in bounds.
    #[test]
    fn a_broken_pack_does_no_harm() {
        let whole = include_bytes!("../tests/seattle.pack");
        let mut x = 3u32;
        for round in 0..200 {
            let mut m = Chip::blank();
            m.bytes[AT as usize..][..whole.len()].copy_from_slice(whole);
            for _ in 0..1 + round * 40 {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                m.bytes[AT as usize + 64 + (x >> 8) as usize % (whole.len() - 64)] = x as u8;
            }
            let mut b = opened(&mut m);
            for code in [98101, 98040, 98399] {
                if let Some(z) = b.zip(&mut m, code) {
                    b.go_to(&mut m, z.spot);
                    for g in [Group::Ham, Group::Weather, Group::Aircraft, Group::Music] {
                        for n in 1..=b.last(g, false) {
                            get(&b, &mut m, g, n).unwrap();
                        }
                    }
                    for i in 0..3 {
                        b.found(&mut m, i);
                    }
                }
            }
        }
    }

    /// The channels for emergencies are the ones in lists/emergency.csv, and they have the plain names from there.
    #[test]
    fn who_helps() {
        let mut m = Chip::blank();
        assert_eq!(opened(&mut m).last(Group::Emergency, false), 0, "no lists, no channels");
        m.load_lists();
        let b = opened(&mut m);
        let table = include_str!("../../../lists/emergency.csv");
        for (i, line) in table.lines().skip(1).enumerate() {
            let mut f = line.split(',');
            let (name, mhz, tone, wide) = (f.next().unwrap(), f.next().unwrap(), f.next().unwrap(), f.next().unwrap() == "wide");
            let c = get(&b, &mut m, Group::Emergency, i as u16 + 1).unwrap();
            let Name::Own(n) = c.name else { panic!() };
            assert_eq!(std::str::from_utf8(&n).unwrap().trim(), name);
            assert_eq!(format!("{}.{:04}", c.hears / 1_000_000, c.hears % 1_000_000 / 100), mhz, "{name}");
            let sends = tone.replace('.', "").parse().map_or(Tone::None, Tone::Ctcss);
            // At 800 MHz the radio only listens.
            let talks = if c.hears > 800_000_000 { 0 } else { c.hears };
            assert_eq!((c.talks, c.wants, c.sends, c.wide, c.scan), (talks, Tone::None, sends, wide, true), "{name}");
            assert_eq!(c.am, name.starts_with("Air"));
        }
        assert_eq!(b.count(Group::Emergency, false) as usize, table.lines().count() - 1);
    }

    #[test]
    fn seattle() {
        let mut m = Chip::blank();
        m.load_lists();
        let mut b = opened(&mut m);
        let z = b.zip(&mut m, 98101).unwrap();
        assert_eq!((z.code, &z.state), (98101, b"WA"));
        b.go_to(&mut m, z.spot);
        let mut seen = Vec::new();
        for n in 1..=b.last(Group::Ham, false) {
            let c = get(&b, &mut m, Group::Ham, n).unwrap();
            assert_eq!(used_for(c.hears), Use::Ham);
            assert!(c.talks == 0 || used_for(c.talks) == Use::Ham, "{c:?}");
            seen.push(c.near.map_or(0, |x| x.far));
        }
        assert!(seen.len() == 43 && seen.is_sorted() && b.opens(Group::Ham) == 4, "{seen:?}");
        // The weather stations nearby, and aircraft with every frequency once, then what's the same everywhere.
        let mut all = |g| (1..=b.last(g, false)).map(|n| get(&b, &mut m, g, n).unwrap()).collect::<Vec<Channel>>();
        let (weather, flies) = (all(Group::Weather), all(Group::Aircraft));
        assert!(weather.len() == b.weather() as usize && weather.iter().all(|c| used_for(c.hears) == Use::Weather && c.near.is_some()));
        let air: Vec<&Channel> = flies.iter().filter(|c| c.am && c.near.is_some()).collect();
        assert!(air.len() > 20 && air.len() <= AIRS && flies.len() == air.len() + 5);
        assert!(air.iter().enumerate().all(|(i, c)| air[..i].iter().all(|d| d.hears != c.hears)));
        assert!(matches!(flies.last().unwrap().name, Name::Word(Word::SpaceStation, _)));
        assert!(weather.iter().chain(&flies).all(|c| c.talks == 0));
        let ((hams, _, _), (ports, near, name), (stations, _, _)) = (b.found(&mut m, 0), b.found(&mut m, 1), b.found(&mut m, 2));
        assert_eq!((hams, stations as u16, near.miles() < 10, ports > 5), (40, b.weather(), true, true), "{}", String::from_utf8_lossy(&name));
    }

    /// The FM stations that reach Seattle, as on the dial. A small one from across the water doesn't.
    #[test]
    fn music_in_seattle() {
        let mut m = Chip::blank();
        m.load_lists();
        let mut b = opened(&mut m);
        assert_eq!((b.last(Group::Music, false), get(&b, &mut m, Group::Music, 1)), (0, None));
        let z = b.zip(&mut m, 98101).unwrap();
        b.go_to(&mut m, z.spot);
        let all: Vec<Channel> = (1..=b.last(Group::Music, false)).map(|n| get(&b, &mut m, Group::Music, n).unwrap()).collect();
        assert!((25..MUSICS).contains(&all.len()), "{}", all.len());
        assert!(all.iter().all(|c| c.is_music() && c.never_quiet() && c.talks == 0 && !c.am && used_for(c.hears) == Use::Music && c.hears % 200_000 == 100_000));
        assert!(all.is_sorted_by_key(|c| c.hears));
        for (hz, name) in [(90_300_000, b"KEXP            "), (94_900_000, b"KUOW            "), (106_100_000, b"KBKS            ")] {
            assert!(all.iter().any(|c| (c.hears, c.name) == (hz, Name::Own(*name))), "{}", String::from_utf8_lossy(name));
        }
        // Dialed by hand it's the same station. Between two of them it's just music.
        let p = Place { group: Group::Vfo, n: 1 };
        for (hz, name) in [(90_300_000, Name::Own(*b"KEXP            ")), (90_400_000, Name::Word(Word::Music, 0))] {
            let kept = Kept { vfo: Vfo { hz, ..Vfo::NEW }, ..Kept::NEW };
            let c = b.at(&mut m, p, &kept).unwrap();
            assert_eq!((c.name, c.hears), (name, hz));
        }
    }

    /// Type 146.960 in Seattle, and the radio knows whose repeater that is.
    #[test]
    fn frequency_mode_knows_the_repeaters() {
        let mut m = Chip::blank();
        m.load_lists();
        let mut b = opened(&mut m);
        let z = b.zip(&mut m, 98101).unwrap();
        b.go_to(&mut m, z.spot);
        let vfo = |hz| Kept { vfo: crate::kept::Vfo { hz, ..crate::kept::Vfo::NEW }, ..Kept::NEW };
        let p = Place { group: Group::Vfo, n: 1 };
        let c = b.at(&mut m, p, &vfo(146_960_000)).unwrap();
        assert_eq!((c.name, c.hears), (Name::Own(*b"Seattle         "), 146_960_000));
        let r = b.known(&mut m, 146_960_000, Tone::None).unwrap();
        assert_eq!((r.talks, r.tone), (146_360_000, Tone::Ctcss(1035)));
        // Somewhere no list knows: what people use it for.
        for (hz, name) in [(146_520_000, Word::Ham), (156_800_000, Word::SomeBoats), (160_230_000, Word::Trains), (155_700_000, Word::Unknown), (120_100_000, Word::Aircraft)] {
            assert_eq!(b.at(&mut m, p, &vfo(hz)).unwrap().name, Name::Word(name, 0));
        }
        // The repeaters' channels have the number of the one they send on, and so has the frequency they listen on.
        for (hz, n) in [(462_662_500, 5), (467_562_500, 8), (462_550_000, 15), (467_550_000, 15), (467_725_000, 22)] {
            assert_eq!(b.at(&mut m, p, &vfo(hz)).unwrap().name, Name::Word(Word::ChannelNo, n), "{hz}");
        }
        assert!(b.at(&mut m, p, &vfo(120_100_000)).unwrap().am && b.exists(p, false) && b.last(Group::Vfo, false) == 1);
    }

    /// Where a repeater listens there's no shift, nor a tone that would wake it up, unless one was heard there. And where two of them send, the tone says which one it is.
    #[test]
    fn both_ends_of_every_repeater() {
        let mut m = Chip::blank();
        m.load_lists();
        let mut b = opened(&mut m);
        let (mut inputs, mut shared, mut unknown) = (0, 0, 0);
        for code in [98101, 98040, 98399, 99201, 97201, 98801] {
            let Some(z) = b.zip(&mut m, code) else { continue };
            b.go_to(&mut m, z.spot);
            let all: Vec<crate::lists::Repeater> = (0..b.hams as usize).map(|i| b.lists.unwrap().repeater(&mut m, b.ham[i].at())).collect();
            for r in &all {
                let v = b.usual(&mut m, r.hears, r.tone);
                let same: Vec<_> = all.iter().filter(|o| o.hears == r.hears && (r.tone == Tone::None || o.tone == r.tone)).collect();
                // An odd distance that the list doesn't know is none, and never a wrong one.
                assert!(same.iter().any(|o| (v.talks(), codes::sorted(v.tone), v.wide, v.step) == (if o.talks == 0 { o.hears } else { o.talks }, o.tone, true, 0)), "{r:?}: {v:?}");
                unknown += (r.talks == 0) as u32;
                // On the screen it has that one's name.
                let at = |m: &mut Chip, v: Vfo| b.at(m, Place { group: Group::Vfo, n: 1 }, &Kept { vfo: v, ..Kept::NEW }).unwrap();
                let c = at(&mut m, v);
                assert!(same.iter().any(|o| c.name == Name::Own(town_or_call(o))), "{r:?}: {c:?}");
                shared += all.iter().any(|o| o.hears == r.hears && o.tone != r.tone) as u32;
                // It was heard with a tone that isn't in the lists: many a repeater sends another one than it wants. The list's is the one to talk with, if it knows one.
                let (odd, nearest) = (Tone::Dcs(0o754), all.iter().find(|o| o.hears == r.hears).unwrap());
                assert_eq!(codes::sorted(b.usual(&mut m, r.hears, odd).tone), if nearest.tone == Tone::None { odd } else { nearest.tone });
                if r.talks != 0 && r.talks != r.hears && !all.iter().any(|o| o.hears == r.talks) {
                    let v = b.usual(&mut m, r.talks, Tone::None);
                    assert_eq!((v.talks(), v.wide, v.tone, v.step), (r.talks, true, 0, 0), "{r:?}: {v:?}");
                    let v = b.usual(&mut m, r.talks, r.tone);
                    assert_eq!((v.talks(), codes::sorted(v.tone)), (r.talks, r.tone), "{r:?}: {v:?}");
                    assert!(matches!(at(&mut m, v).name, Name::Word(..)), "nobody is heard there who has a name");
                    inputs += 1;
                }
            }
        }
        assert!(inputs > 60 && shared > 0, "{inputs} inputs, {shared} shared, {unknown} unknown");
        // One whose shift is an odd one that the list doesn't know, on a frequency with a usual one: it has its name and its tone, and no guess.
        let z = b.zip(&mut m, 98101).unwrap();
        b.go_to(&mut m, z.spot);
        let hz = 146_960_000;
        let at = b.ham[..b.hams as usize].iter().find(|n| b.lists.unwrap().repeater(&mut m, n.at()).hears == hz).unwrap().at();
        m.bytes[(crate::lists::AT + at) as usize + 3] |= 0xC0;
        assert_eq!((b.known(&mut m, hz, Tone::None).unwrap().talks, repeater_shift(hz)), (0, Shift::Down));
        let v = b.usual(&mut m, hz, Tone::None);
        assert_eq!((v.shift, codes::sorted(v.tone), v.step), (Shift::None, Tone::Ctcss(1035), 0));
    }

    #[test]
    fn repeaters_only_with_the_license() {
        let mut m = Chip::blank();
        let b = opened(&mut m);
        let p = Place { group: Group::Family, n: 22 };
        assert_eq!((b.step(p, true, false).n, b.step(p, true, true).n), (1, 23));
        let c = get(&b, &mut m, Group::Family, 23).unwrap();
        assert_eq!((c.hears, c.talks), (462_550_000, 467_550_000));
        for g in Group::ALL {
            assert!(b.last(g, true) < 4096 && Place { group: g, n: b.last(g, true) }.key() >> 12 == g as u16);
        }
    }

    /// Sixteen finds, then the oldest gives way. The last one can be taken back.
    #[test]
    fn finds() {
        let mut m = Chip::blank();
        let mut b = opened(&mut m);
        let find = |n: u32| Vfo { hz: 150_000_000 + n * 50_000, ..Vfo::NEW };
        let has = |b: &Book, n: u32| b.finds().iter().any(|f| f.hz == find(n).hz);
        let all = |b: &Book| b.caught[..b.finds as usize].iter().map(|f| (f.hz - 150_000_000) / 50_000).collect::<Vec<_>>();
        for n in 0..16 {
            assert_eq!((has(&b, n), b.catch(find(n)), has(&b, n)), (false, n as u16 + 1, true));
        }
        assert_eq!((b.catch(find(16)), b.catch(find(17))), (1, 2));
        assert_eq!(all(&b), [&[16, 17][..], &(2..16).collect::<Vec<_>>()].concat());
        b.drop_newest();
        assert_eq!((b.count(Group::Caught, false), has(&b, 17)), (15, false));
        assert_eq!((b.catch(find(18)), b.count(Group::Caught, false)), (16, 16));
        for _ in 0..16 {
            b.drop_newest();
            b.newest = 0;
        }
        assert_eq!(all(&b), []);
    }
}
