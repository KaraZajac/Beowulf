//! The four groups and what's in them.
//!
//! Family radio is worked out. Ham and Listen have a few channels that are the same everywhere, and what the lists know near the place the
//! owner is at. Mine are the channels the owner put into the radio with CHIRP or the factory firmware, read where those keep them.

use crate::codes::{self, Tone};
use crate::family;
use crate::kept::{Kept, Vfo};
use crate::lists::{units, Air, List, Lists, Near, Spot, Zip};
use crate::memory::Memory;
use crate::rules::{is_music, repeater_shift, shift_of, used_for, Power, Use, MURS};
use crate::within;
use crate::words::Word;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum Group {
    Family,
    Ham,
    Listen,
    Mine,
    /// Frequency mode: one channel, dialed by hand. Not in the list of groups; it has a key of its own.
    Vfo,
    /// FM stations that reach this place. The radio's other chip plays them.
    Music,
    /// What radio sense has found on the air since the radio was turned on.
    Caught,
}

impl Group {
    /// Those in the list of groups.
    pub const ALL: [Group; 6] = [Group::Family, Group::Ham, Group::Listen, Group::Mine, Group::Caught, Group::Music];

    pub fn word(self) -> Word {
        [Word::Family, Word::Ham, Word::Listen, Word::Mine, Word::Frequency, Word::Music, Word::Caught][self as usize]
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
    /// The call sign of a repeater, or spaces.
    pub call: [u8; 6],
    /// How far away it is and in which direction. Its record doesn't matter any more.
    pub near: Option<Near>,
    /// A scan stops here. CHIRP can leave channels out.
    pub scan: bool,
}

impl Channel {
    /// Only for listening, and nothing special about it.
    const PLAIN: Channel = Channel {
        name: Name::Number,
        hears: 0,
        talks: 0,
        wide: true,
        am: false,
        wants: Tone::None,
        sends: Tone::None,
        power: Power::Low,
        what: None,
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
        self.is_music() || matches!(self.what, Some(Word::Forecast | Word::AirWeather)) || matches!(self.name, Name::Word(Word::Weather, _))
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

/// The name, a number that belongs to it, and the frequency in steps of 5 kHz.
struct Fixed(Word, u8, u16);

const fn steps(hz: u32) -> u16 {
    assert!(hz % 5_000 == 0 && hz / 5_000 < 65_536);
    (hz / 5_000) as u16
}

/// The calling channels: where hams listen for anybody. National simplex calling frequencies of the ARRL band plans.
const HAM: [(Word, u32); 3] = [(Word::CallingTwo, 146_520_000), (Word::CallingSeventy, 446_000_000), (Word::CallingOne, 223_500_000)];

/// The first seven give way to the stations nearby when the radio knows where it is.
const WEATHER: usize = 7;
const LISTEN: [Fixed; 25] = [
    // Weather radio, in the usual order of the numbers.
    Fixed(Word::Weather, 1, steps(162_550_000)),
    Fixed(Word::Weather, 2, steps(162_400_000)),
    Fixed(Word::Weather, 3, steps(162_475_000)),
    Fixed(Word::Weather, 4, steps(162_425_000)),
    Fixed(Word::Weather, 5, steps(162_450_000)),
    Fixed(Word::Weather, 6, steps(162_500_000)),
    Fixed(Word::Weather, 7, steps(162_525_000)),
    Fixed(Word::AirEmergency, 0, steps(121_500_000)),
    Fixed(Word::AirToAir, 0, steps(122_750_000)),
    Fixed(Word::Helicopters, 0, steps(123_025_000)),
    Fixed(Word::SmallAirfields, 0, steps(122_800_000)),
    Fixed(Word::Boats, 16, steps(156_800_000)),
    Fixed(Word::Boats, 9, steps(156_450_000)),
    Fixed(Word::Boats, 13, steps(156_650_000)),
    Fixed(Word::CoastGuard, 0, steps(157_100_000)),
    Fixed(Word::Boats, 68, steps(156_425_000)),
    Fixed(Word::Boats, 69, steps(156_475_000)),
    Fixed(Word::Boats, 71, steps(156_575_000)),
    Fixed(Word::Boats, 72, steps(156_625_000)),
    Fixed(Word::SpaceStation, 0, steps(145_800_000)),
    Fixed(Word::Murs, 1, steps(MURS[0])),
    Fixed(Word::Murs, 2, steps(MURS[1])),
    Fixed(Word::Murs, 3, steps(MURS[2])),
    Fixed(Word::Murs, 4, steps(MURS[3])),
    Fixed(Word::Murs, 5, steps(MURS[4])),
];

/// The frequencies of the seven weather channels.
pub fn weather(i: u8) -> u32 {
    LISTEN[i as usize % WEATHER].2 as u32 * 5_000
}

/// The owner's channels, as the factory firmware keeps them: 32 bytes each from the start of the memory chip.
pub const MINE: u16 = 1_000;
const RECORD: u32 = 32;

/// Which of them are in use.
pub struct Mine {
    used: [u8; (MINE as usize).div_ceil(8)],
    pub count: u16,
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
    within(hz, 18_000_000, 620_000_000).then_some(hz)
}

impl Mine {
    pub const NONE: Mine = Mine { used: [0; (MINE as usize).div_ceil(8)], count: 0 };

    /// Looks through all of them once.
    pub fn look<M: Memory>(m: &mut M) -> Mine {
        let mut out = Mine::NONE;
        for i in 0..MINE as usize {
            let mut b = [0; 4];
            m.read(i as u32 * RECORD, &mut b);
            if frequency(&b).is_some() {
                out.used[i / 8] |= 1 << (i % 8);
                out.count += 1;
            }
        }
        out
    }

    fn has(&self, n: u16) -> bool {
        within(n, 1, MINE) && self.used[(n as usize - 1) / 8] >> ((n - 1) % 8) & 1 != 0
    }
}

fn mine<M: Memory>(m: &mut M, n: u16, c: &mut Channel) -> Option<()> {
    let mut b = [0; RECORD as usize];
    m.read((n as u32 - 1) * RECORD, &mut b);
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

/// A channel as CHIRP would write it.
fn record(c: &Channel, name: &[u8]) -> [u8; RECORD as usize] {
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
    b[12..16].copy_from_slice(&[0, 0, [1, 2, 0][c.power as usize], 4 | (!c.wide as u8) << 6]);
    for (to, &from) in b[20..].iter_mut().zip(name) {
        *to = from;
    }
    b
}

fn family_channel(c: &mut Channel, n: u8, kept: &Kept) {
    c.tune(family::hears(n), family::wide(n));
    let tone = codes::numbered(kept.codes[(n as usize - 1) % kept.codes.len()]);
    (c.talks, c.wants, c.sends, c.power) = (family::talks(n), tone, tone, kept.power[0]);
}

fn fixed(c: &mut Channel, f: &Fixed) {
    let &Fixed(word, number, steps) = f;
    let hears = steps as u32 * 5_000;
    // MURS 1 to 3 are narrow.
    c.tune(hears, !(151_000_000..152_000_000).contains(&hears));
    c.name = Name::Word(word, number);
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

/// Everything there is to tune to.
pub struct Book {
    mine: Mine,
    lists: Option<Lists>,
    /// What's near the place the owner is at: nothing until `go_to`.
    ham: [Near; HAMS],
    hams: u8,
    station: [Near; STATIONS],
    stations: u8,
    port: [Near; PORTS],
    ports: u8,
    /// Channels worth listening to: which airport, which of its channels.
    air: [(u8, u8); AIRS],
    airs: u8,
    /// FM stations, as on the dial.
    music: [Near; MUSICS],
    musics: u8,
    /// What radio sense has found: how many, and which one was the last.
    caught: [Vfo; FINDS],
    finds: u8,
    newest: u8,
}

impl Book {
    pub fn open<M: Memory>(m: &mut M) -> Book {
        Book {
            mine: Mine::NONE,
            lists: Lists::open(m),
            ham: [Near::NOTHING; HAMS],
            hams: 0,
            station: [Near::NOTHING; STATIONS],
            stations: 0,
            port: [Near::NOTHING; PORTS],
            ports: 0,
            air: [(0, 0); AIRS],
            airs: 0,
            music: [Near::NOTHING; MUSICS],
            musics: 0,
            caught: [Vfo::NEW; FINDS],
            finds: 0,
            newest: 0,
        }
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

    /// Has it been found already, or something right beside it?
    pub fn was_caught(&self, hz: u32) -> bool {
        self.caught[..self.finds as usize].iter().any(|f| f.hz.abs_diff(hz) <= 15_000)
    }

    /// What usually goes with a frequency: the repeater's own shift and tone if the lists know it, or else the band's usual shift.
    pub fn usual<M: Memory>(&self, m: &mut M, hz: u32) -> Vfo {
        let wide = match used_for(hz) {
            Use::Family => family::on(hz).is_some_and(family::wide),
            Use::Murs => hz > 152_000_000,
            Use::Trains | Use::Other => false,
            _ => true,
        };
        let mut v = Vfo { hz, shift: repeater_shift(hz), wide, ..Vfo::NEW };
        if let Some(r) = self.known(m, hz) {
            (v.shift, v.tone) = (shift_of(r.hears, r.talks), codes::place(r.tone));
        }
        v
    }

    pub fn has_lists(&self) -> bool {
        self.lists.is_some()
    }

    pub fn zip<M: Memory>(&self, m: &mut M, code: u32) -> Option<Zip> {
        self.lists?.zip(m, code)
    }

    /// Finds the owner's own channels.
    pub fn look_for_mine<M: Memory>(&mut self, m: &mut M) {
        self.mine = Mine::look(m);
    }

    pub fn mine(&self) -> u16 {
        self.mine.count
    }

    /// Loads what's near a place.
    pub fn go_to<M: Memory>(&mut self, m: &mut M, spot: Spot) {
        let Some(l) = self.lists else { return };
        self.hams = l.near(m, List::Repeaters, spot, units(HAM_REACH), &mut self.ham) as u8;
        self.stations = l.near(m, List::Weather, spot, units(WEATHER_REACH), &mut self.station) as u8;
        self.ports = l.near(m, List::Airports, spot, units(PORT_REACH), &mut self.port) as u8;
        self.musics = l.near(m, List::Music, spot, units(MUSIC_REACH), &mut self.music) as u8;
        // The airports' channels, the nearest airport first. Small fields share frequencies: the nearest one gets it.
        self.airs = 0;
        let mut taken = [0; AIRS];
        for p in 0..self.ports {
            let near = self.port[p as usize];
            for c in 0..l.airport(m, near.at).1 {
                let n = self.airs as usize;
                let (hz, what) = l.airport_channel(m, near.at, c);
                if n < AIRS && !taken[..n].contains(&hz) && (what != Air::Ground || near.miles() <= GROUND_REACH) {
                    taken[n] = hz;
                    self.air[n] = (p, c);
                    self.airs += 1;
                }
            }
        }
    }

    /// How many repeaters (0), airports (1) or weather stations (2) are near, and the nearest of them with its name.
    pub fn found<M: Memory>(&self, m: &mut M, what: usize) -> (u8, Near, [u8; 16]) {
        let (n, near) = [(self.hams, self.ham[0]), (self.ports, self.port[0]), (self.stations, self.station[0])][what % 3];
        let name = match (self.lists, what) {
            (Some(l), 0) if n > 0 => town_or_call(&l.repeater(m, near.at)),
            (Some(l), 1) if n > 0 => l.airport(m, near.at).0,
            (Some(l), _) if n > 0 => l.station(m, near.at).town,
            _ => [b' '; 16],
        };
        (n, near, name)
    }

    /// Where a group opens when the radio has come to a new place: at the nearest repeater, after the calling channels.
    pub fn opens(&self, g: Group) -> u16 {
        if g == Group::Ham && self.hams > 0 {
            HAM.len() as u16 + 1
        } else {
            1
        }
    }

    /// The weather channels are the first ones to listen to.
    pub fn weather(&self) -> u16 {
        if self.stations > 0 {
            self.stations as u16
        } else {
            WEATHER as u16
        }
    }

    /// How far the numbers of a group go.
    pub fn last(&self, g: Group, gmrs: bool) -> u16 {
        match g {
            Group::Family if gmrs => family::WITH_REPEATERS as u16,
            Group::Family => family::CHANNELS as u16,
            Group::Ham => HAM.len() as u16 + self.hams as u16,
            Group::Listen if self.stations > 0 => (LISTEN.len() - WEATHER) as u16 + self.stations as u16 + self.airs as u16,
            Group::Listen => LISTEN.len() as u16 + self.airs as u16,
            Group::Mine => MINE,
            Group::Vfo => 1,
            Group::Music => self.musics as u16,
            Group::Caught => self.finds as u16,
        }
    }

    /// Is there a channel with this number?
    pub fn exists(&self, p: Place, gmrs: bool) -> bool {
        if p.group == Group::Mine {
            self.mine.has(p.n)
        } else {
            within(p.n, 1, self.last(p.group, gmrs))
        }
    }

    /// How many channels a group has.
    pub fn count(&self, g: Group, gmrs: bool) -> u16 {
        if g == Group::Mine {
            self.mine.count
        } else {
            self.last(g, gmrs)
        }
    }

    /// The next channel up or down, round and round. A group without channels stays where it is.
    pub fn step(&self, p: Place, up: bool, gmrs: bool) -> Place {
        let end = self.last(p.group, gmrs).max(1);
        let mut n = p.n.clamp(1, end);
        for _ in 0..end {
            n = if up { n % end + 1 } else { (n + end - 2) % end + 1 };
            let next = Place { n, ..p };
            if self.exists(next, gmrs) {
                return next;
            }
        }
        p
    }

    /// The k-th channel of a group, counted from 0.
    pub fn nth(&self, g: Group, k: u16, gmrs: bool) -> Option<Place> {
        let n = if g == Group::Mine { (1..=MINE).filter(|&n| self.mine.has(n)).nth(k as usize)? } else { k + 1 };
        Some(Place { group: g, n }).filter(|&p| self.exists(p, gmrs))
    }

    /// And back.
    pub fn rank(&self, p: Place) -> u16 {
        if p.group == Group::Mine {
            (1..p.n).filter(|&n| self.mine.has(n)).count() as u16
        } else {
            p.n - 1
        }
    }

    /// The channel at a place. Family codes come from the owner's table, power for Family and Ham from the group's setting.
    pub fn at<M: Memory>(&self, m: &mut M, p: Place, kept: &Kept) -> Option<Channel> {
        let mut c = Channel::PLAIN;
        self.fill(m, p, kept, &mut c).map(|_| c)
    }

    /// Fills in what there is at a place. One channel is filled from the first to the last line: copies of it are what takes room.
    fn fill<M: Memory>(&self, m: &mut M, p: Place, kept: &Kept, c: &mut Channel) -> Option<()> {
        let mut i = p.n.checked_sub(1)? as usize;
        match p.group {
            Group::Family if i < kept.codes.len() => family_channel(c, p.n as u8, kept),
            Group::Ham => {
                c.power = kept.power[1];
                if let Some(&(word, hz)) = HAM.get(i) {
                    c.tune(hz, true);
                    (c.name, c.talks) = (Name::Word(word, 0), hz);
                } else {
                    let near = *self.ham[..self.hams as usize].get(i - HAM.len())?;
                    let r = self.lists?.repeater(m, near.at);
                    c.tune(r.hears, true);
                    c.name = Name::Own(town_or_call(&r));
                    (c.talks, c.sends, c.call, c.near) = (r.talks, r.tone, r.call, Some(near));
                }
            }
            // Weather nearby, then aircraft nearby, then what's the same everywhere.
            Group::Listen => {
                let known = if self.stations > 0 { self.stations as usize } else { WEATHER };
                if let Some(&near) = self.station[..self.stations as usize].get(i) {
                    let s = self.lists?.station(m, near.at);
                    c.tune(weather(s.channel - 1), true);
                    (c.name, c.what, c.near) = (Name::Own(s.town), Some(Word::Forecast), Some(near));
                    return Some(());
                }
                if i >= known {
                    i -= known;
                    if let Some(&(port, n)) = self.air[..self.airs as usize].get(i) {
                        let near = self.port[port as usize % PORTS];
                        let l = self.lists?;
                        let (hears, what) = l.airport_channel(m, near.at, n);
                        c.tune(hears, true);
                        c.name = Name::Own(l.airport(m, near.at).0);
                        c.what = Some([Word::Tower, Word::Traffic, Word::Approach, Word::AirWeather, Word::Ground][what as usize]);
                        c.near = Some(near);
                        return Some(());
                    }
                    i = i + WEATHER - self.airs as usize;
                }
                fixed(c, LISTEN.get(i)?);
            }
            Group::Mine if p.n <= MINE => return mine(m, p.n, c),
            Group::Music => {
                let near = self.music[..self.musics as usize].get(i)?;
                c.tune(on_the_dial(near), true);
                c.name = Name::Own(self.lists?.music(m, near.at));
            }
            Group::Vfo | Group::Caught => {
                let v = if p.group == Group::Vfo { &kept.vfo } else { self.caught[..self.finds as usize].get(i)? };
                let hz = v.hz;
                // What people use it for, or the station or repeater the lists know.
                let (word, n) = match used_for(hz) {
                    Use::Family | Use::GmrsRepeater => (Word::ChannelNo, family::on(hz)?),
                    Use::Aircraft => (Word::Aircraft, 0),
                    Use::Weather => (Word::Forecast, 0),
                    Use::Boats => (Word::SomeBoats, 0),
                    Use::Trains => (Word::Trains, 0),
                    Use::Ham => (Word::Ham, 0),
                    Use::Music => (Word::Music, 0),
                    Use::Murs | Use::Other => (Word::Unknown, 0),
                };
                c.name = Name::Word(word, n);
                if let Some(n) = self.music[..self.musics as usize].iter().position(|n| on_the_dial(n) == hz) {
                    self.fill(m, Place { group: Group::Music, n: n as u16 + 1 }, kept, c);
                } else if let Some(r) = self.known(m, hz) {
                    c.name = Name::Own(town_or_call(&r));
                }
                c.tune(hz, v.wide);
                (c.talks, c.sends, c.power) = (v.talks(), codes::sorted(v.tone), v.power);
            }
            _ => return None,
        }
        Some(())
    }

    /// The nearest repeater on this frequency.
    pub fn known<M: Memory>(&self, m: &mut M, hz: u32) -> Option<crate::lists::Repeater> {
        let l = self.lists?;
        self.ham[..self.hams as usize].iter().map(|n| l.repeater(m, n.at)).find(|r| r.hears == hz)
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

    #[test]
    fn the_fixed_lists_are_what_they_say() {
        let mut m = Chip::blank();
        let b = Book::open(&mut m);
        assert_eq!((b.last(Group::Ham, false), b.last(Group::Listen, false)), (3, 25));
        for g in [Group::Ham, Group::Listen] {
            for n in 1..=b.last(g, false) {
                let c = get(&b, &mut m, g, n).unwrap();
                let Name::Word(w, _) = c.name else { panic!() };
                let expected = match w {
                    Word::CallingTwo | Word::CallingSeventy | Word::CallingOne | Word::SpaceStation => Use::Ham,
                    Word::Weather => Use::Weather,
                    Word::AirEmergency | Word::AirToAir | Word::Helicopters | Word::SmallAirfields => Use::Aircraft,
                    Word::Boats | Word::CoastGuard => Use::Boats,
                    Word::Murs => Use::Murs,
                    _ => panic!("{w:?}"),
                };
                assert_eq!(used_for(c.hears), expected, "{w:?}");
                assert_eq!(c.am, expected == Use::Aircraft);
                assert_eq!(c.talks, if g == Group::Ham { c.hears } else { 0 });
            }
        }
        // Marine channels: 156.050 MHz is channel 1, 50 kHz apart, and 60 to 88 sit between them.
        for Fixed(w, n, steps) in LISTEN {
            if w == Word::Boats {
                let (n, hz) = (n as u32, steps as u32 * 5_000);
                assert_eq!(hz, if n < 60 { 156_000_000 + n * 50_000 } else { 156_025_000 + (n - 60) * 50_000 }, "boats {n}");
            }
        }
    }

    #[test]
    fn reads_what_chirp_wrote() {
        let mut m = Chip::blank();
        write_mine(&mut m.bytes, 3, "N0CALL North", 146_910_000, Some(146_310_000), (0, 770), 0, 0x04);
        write_mine(&mut m.bytes, 4, "", 155_700_000, None, (0, 0), 1, 0x40);
        write_mine(&mut m.bytes, 1_000, "Last", 446_006_250, Some(446_006_250), (1, 211 - 105), 2, 0x80);
        let mut b = Book::open(&mut m);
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
        let mut b = Book::open(&mut m);
        assert!(!b.has_lists());
        b.look_for_mine(&mut m);
        for n in 1..=MINE {
            let c = get(&b, &mut m, Group::Mine, n);
            assert_eq!(c.is_some(), b.mine.has(n));
            if let Some(c) = c {
                assert!((18_000_000..=620_000_000).contains(&c.hears));
                assert!(c.talks == 0 || (18_000_000..=620_000_000).contains(&c.talks));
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
            let mut b = Book::open(&mut m);
            for code in [98101, 98040, 98399] {
                if let Some(z) = b.zip(&mut m, code) {
                    b.go_to(&mut m, z.spot);
                    for g in [Group::Ham, Group::Listen, Group::Music] {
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

    #[test]
    fn seattle() {
        let mut m = Chip::blank();
        m.load_lists();
        let mut b = Book::open(&mut m);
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
        // Weather, then aircraft with every frequency once, then the rest.
        let all: Vec<Channel> = (1..=b.last(Group::Listen, false)).map(|n| get(&b, &mut m, Group::Listen, n).unwrap()).collect();
        assert!(all[..b.weather() as usize].iter().all(|c| used_for(c.hears) == Use::Weather && c.near.is_some()));
        let air: Vec<&Channel> = all.iter().filter(|c| c.am && c.near.is_some()).collect();
        assert!(air.len() > 20 && air.len() <= AIRS);
        assert!(air.iter().enumerate().all(|(i, c)| air[..i].iter().all(|d| d.hears != c.hears)));
        assert_eq!(all.last().unwrap().name, Name::Word(Word::Murs, 5));
        assert_eq!(all.len(), b.weather() as usize + air.len() + 18);
        assert!(all.iter().all(|c| c.talks == 0));
        let ((hams, _, _), (ports, near, name), (stations, _, _)) = (b.found(&mut m, 0), b.found(&mut m, 1), b.found(&mut m, 2));
        assert_eq!((hams, stations as u16, near.miles() < 10, ports > 5), (40, b.weather(), true, true), "{}", String::from_utf8_lossy(&name));
    }

    /// The FM stations that reach Seattle, as on the dial. A small one from across the water doesn't.
    #[test]
    fn music_in_seattle() {
        let mut m = Chip::blank();
        m.load_lists();
        let mut b = Book::open(&mut m);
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
        let mut b = Book::open(&mut m);
        let z = b.zip(&mut m, 98101).unwrap();
        b.go_to(&mut m, z.spot);
        let vfo = |hz| Kept { vfo: crate::kept::Vfo { hz, ..crate::kept::Vfo::NEW }, ..Kept::NEW };
        let p = Place { group: Group::Vfo, n: 1 };
        let c = b.at(&mut m, p, &vfo(146_960_000)).unwrap();
        assert_eq!((c.name, c.hears), (Name::Own(*b"Seattle         "), 146_960_000));
        let r = b.known(&mut m, 146_960_000).unwrap();
        assert_eq!((r.talks, r.tone), (146_360_000, Tone::Ctcss(1035)));
        // Somewhere no list knows: what people use it for.
        for (hz, name) in [(146_520_000, Word::Ham), (156_800_000, Word::SomeBoats), (160_230_000, Word::Trains), (155_700_000, Word::Unknown), (120_100_000, Word::Aircraft)] {
            assert_eq!(b.at(&mut m, p, &vfo(hz)).unwrap().name, Name::Word(name, 0));
        }
        assert_eq!(b.at(&mut m, p, &vfo(462_662_500)).unwrap().name, Name::Word(Word::ChannelNo, 5));
        assert!(b.at(&mut m, p, &vfo(120_100_000)).unwrap().am && b.exists(p, false) && b.last(Group::Vfo, false) == 1);
    }

    #[test]
    fn repeaters_only_with_the_license() {
        let mut m = Chip::blank();
        let b = Book::open(&mut m);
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
        let mut b = Book::open(&mut m);
        let find = |n: u32| Vfo { hz: 150_000_000 + n * 50_000, ..Vfo::NEW };
        let all = |b: &Book| b.caught[..b.finds as usize].iter().map(|f| (f.hz - 150_000_000) / 50_000).collect::<Vec<_>>();
        for n in 0..16 {
            assert_eq!((b.was_caught(find(n).hz + 10_000), b.catch(find(n)), b.was_caught(find(n).hz + 10_000)), (false, n as u16 + 1, true));
        }
        assert_eq!((b.catch(find(16)), b.catch(find(17))), (1, 2));
        assert_eq!(all(&b), [&[16, 17][..], &(2..16).collect::<Vec<_>>()].concat());
        b.drop_newest();
        assert_eq!((b.count(Group::Caught, false), b.was_caught(find(17).hz)), (15, false));
        assert_eq!((b.catch(find(18)), b.count(Group::Caught, false)), (16, 16));
        for _ in 0..16 {
            b.drop_newest();
            b.newest = 0;
        }
        assert_eq!(all(&b), []);
    }
}
