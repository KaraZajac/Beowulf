//! Where is the radio? It works that out from how strong all FM stations and the seven weather channels come in, and what its lists say about them: where each one stands, and how far an FM station reaches.
//!
//! For some four thousand places all over the country it works out which stations should be heard there, and how well that fits what it hears. Then it looks closer at the best ones. No single station decides:
//! one may be behind a hill or off the air, and something beside the radio may be louder than all of them. `position.bin` says how likely each reading is where so much is expected. It's learned from made-up
//! places (`tools/position.py`, and docs/POSITION.md has all of it).
//!
//! It lies in the memory chip (`extra.rs`), in the part with its app (`ui/position.rs`). All in whole numbers, in short pieces of work, and with less than a kilobyte to remember.

use crate::lists::{text, Spot, AT, ROOM};
use crate::memory::Memory;

/// It listens every 100 kHz, from here on, in hertz. Stations are on every second one of them. What's between them counts, too: a station is stronger than what's right beside it, and noise isn't.
pub const LOWEST: u32 = 87_800_000;
pub const STEPS: usize = 203;
pub const CHANNELS: usize = STEPS / 2;
/// The weather channels.
pub const WEATHER: usize = 7;

/// So many places at once: the list has to be read only once for them.
const POINTS: usize = 4;
/// So many of the best ones are looked at closely, each one at least 60 miles from the others.
const KEEP: usize = 6;
const APART: i32 = 222;
/// How far away a station may be to count, in 1/256 degree, some quarter mile each: in the rough round, where only those count that reach 12 miles, in the close one, and a weather station. Those all reach 40 miles.
const ROUGH: i32 = 240;
const CLOSE: i32 = 333;
const FAR: i32 = 480;
const LARGE: u8 = 22;
const FORTY_MILES: i32 = 148;
/// So many squares of one degree in one piece of work.
const PIECE: usize = 2;
/// How well it has to fit, and how much better than anywhere else, in sixteenths of a natural logarithm.
const FITS: u16 = 45 * 16;
const BETTER: u16 = 5 * 16;
/// Nothing fits as badly.
const NOTHING: u16 = u16::MAX;

// What's in the tables: how unlikely a reading is, for FM by 14 steps of what's expected and 32 kinds of readings, for the weather by 8 and 6. And how much weaker a signal is, by the square of its distance.
const FM: usize = 14 * 32;
const WEAKER: usize = FM + 8 * 6;
const TABLES: usize = WEAKER + 64;
#[cfg_attr(target_arch = "arm", link_section = ".extra19")]
static TABLE: [u8; TABLES] = *include_bytes!("position.bin");
/// The strengths over the noise where one kind of reading ends and the next begins, in decibels.
#[cfg_attr(target_arch = "arm", link_section = ".extra19")]
static LEVELS: [u8; 7] = [0, 3, 6, 10, 15, 21, 30];

#[derive(Clone, Copy)]
struct Guess {
    at: Spot,
    /// How badly it fits.
    cost: u16,
}

/// Where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    pub at: Spot,
    /// The nearest ZIP code, its state, and a town that people there know.
    pub code: u32,
    pub state: [u8; 2],
    pub town: [u8; 16],
    /// Give or take so many miles.
    pub miles: u8,
    /// Nowhere else fits nearly as well.
    pub sure: bool,
}

#[derive(Clone)]
pub struct Search {
    /// While it listens: how strong each step of the dial is, in decibels above a microvolt. Once it's at work: which kind of reading each channel has, and behind that what's expected on each of them at four places (`level`).
    pub dial: [u8; CHANNELS * (1 + POINTS)],
    /// How strong each weather channel is, in dBm. Then its kind, too.
    pub weather: [i8; WEATHER],
    /// What the noise reads.
    floor: u8,
    /// How much of the work is done.
    done: u16,
    /// Where the lists begin: weather stations and FM stations. And how many squares have any of those.
    starts: [u32; 2],
    squares: u16,
    best: [Guess; KEEP],
    /// The best one's surroundings: how much they weigh, and where their middle is, seen from there.
    sums: [i32; 4],
}

/// What's expected is kept as so much more than it is: that's no station at all.
const SILENT: i32 = 60;

/// A degree of longitude is that much shorter here, 32,768 for 1.
#[cfg_attr(target_arch = "arm", link_section = ".extra19")]
fn cosine(y: i32) -> i32 {
    crate::lists::narrow(y)
}

/// How far apart two places are, squared.
#[cfg_attr(target_arch = "arm", link_section = ".extra19")]
fn apart(a: Spot, b: Spot) -> i32 {
    let (y, x) = (a.y - b.y, (a.x - b.x) * (cosine(a.y) >> 4) >> 11);
    y * y + x * x
}

/// How much weaker a signal is at a distance, given by its square, in half decibels: 33 dB for ten times as far, and a quarter more for each mile.
#[cfg_attr(target_arch = "arm", link_section = ".extra19")]
fn weaker(square: i32) -> i32 {
    // Four steps for each time it doubles, from 4 on.
    let n = (square as u32).max(4);
    let high = 31 - n.leading_zeros();
    TABLE[WEAKER + ((high - 2) * 4 + (n << 2 >> high & 3)) as usize % 64] as i32
}

#[cfg_attr(target_arch = "arm", link_section = ".extra19")]
fn word<M: Memory>(m: &mut M, at: u32) -> u32 {
    let mut b = [0; 4];
    m.read(AT + at, &mut b);
    u32::from_le_bytes(b)
}

impl Search {
    pub const NEW: Search = Search {
        dial: [0; CHANNELS * (1 + POINTS)],
        weather: [0; WEATHER],
        floor: 0,
        done: 0,
        starts: [0; 2],
        squares: 0,
        best: [Guess { at: Spot { y: 0, x: 0 }, cost: NOTHING }; KEEP],
        sums: [0; 4],
    };

    /// From now on it listens to the dial again.
    #[inline(always)]
    pub fn restart(&mut self) {
        self.done = 0;
    }

    /// A piece of the work, some ten milliseconds. True when all of it is done.
    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    pub fn work<M: Memory>(&mut self, m: &mut M) -> bool {
        if self.done == 0 {
            self.begin(m);
        }
        let n = self.done as usize;
        self.done += 1;
        // First one place after the other.
        let rough = (self.squares as usize).div_ceil(PIECE);
        if n < rough {
            for i in 0..PIECE {
                self.square(m, n * PIECE + i);
            }
            return false;
        }
        // Then a closer look at the best ones, in four steps each.
        let n = n - rough;
        if n < KEEP * 4 {
            self.closer(m, n / 4, n as u32 % 4);
            return false;
        }
        // And then all around the best one of them.
        let n = n - KEEP * 4;
        if n == 0 {
            for i in 1..KEEP {
                let g = self.best[i];
                if g.cost < self.best[0].cost {
                    self.best[i] = self.best[0];
                    self.best[0] = g;
                }
            }
        }
        if n < 9 {
            self.around(m, n as i32 - 4);
        }
        n >= 8
    }

    /// How far it is, of 100.
    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    pub fn percent(&self) -> u32 {
        self.done as u32 * 100 / (self.squares as u32 / PIECE as u32 + KEEP as u32 * 4 + 10)
    }

    /// How strong a channel came in, and 128 more if that's a station: strong, and stronger than what's beside it.
    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    pub fn bar(&self, channel: usize) -> u8 {
        let i = channel * 2 + 1;
        let here = self.dial[i] & 127;
        here | if here >= 30 && here > self.dial[i - 1] + 1 && here > self.dial[i + 1] + 1 { 128 } else { 0 }
    }

    /// What was heard becomes kinds of readings.
    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    fn begin<M: Memory>(&mut self, m: &mut M) {
        (self.floor, self.sums) = (0, [0; 4]);
        for g in &mut self.best {
            g.cost = NOTHING;
        }
        // A quarter of the dial is weaker than the noise, or what counts as that here.
        loop {
            let (mut under, mut i) = (0, 0);
            while i < STEPS {
                under += (self.dial[i] <= self.floor) as usize;
                i += 1;
            }
            if under > STEPS / 4 || self.floor > 100 {
                break;
            }
            self.floor += 1;
        }
        let mut c = 0;
        while c < CHANNELS {
            let (here, beside) = (self.dial[2 * c + 1], self.dial[2 * c].max(self.dial[2 * c + 2]));
            let mut kind = 0;
            let mut k = 0;
            while k < LEVELS.len() {
                kind += (here >= self.floor + LEVELS[k]) as u8;
                k += 1;
            }
            let hill = here as i32 - beside as i32;
            // The places of those that have been read already.
            self.dial[c] = kind * 4 + (hill >= -6) as u8 + (hill >= -1) as u8 + (hill >= 2) as u8;
            c += 1;
        }
        for w in &mut self.weather {
            let dbm = *w;
            *w = (dbm > -112) as i8 + (dbm >= -104) as i8 + (dbm >= -96) as i8 + (dbm >= -86) as i8 + (dbm >= -74) as i8;
        }
        self.starts = [word(m, 48), word(m, 52)];
        self.squares = word(m, self.starts[1]) as u16;
    }

    /// Four places in one square of one degree that has FM stations.
    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    fn square<M: Memory>(&mut self, m: &mut M, n: usize) {
        if n >= self.squares as usize {
            return;
        }
        let number = word(m, self.starts[1] + 2 + n as u32 * 5) as i32 & 0xFFFF;
        let mut at = [Spot { y: 0, x: 0 }; POINTS];
        for (i, p) in at.iter_mut().enumerate() {
            *p = Spot { y: (number >> 7 << 8) + 64 + (i as i32 >> 1) * 128, x: ((number & 127) << 8) + 64 + (i as i32 & 1) * 128 };
        }
        let worst = self.best[KEEP - 1].cost;
        let costs = self.costs(m, &at, true, worst);
        for i in 0..POINTS {
            self.keep(Guess { at: at[i], cost: costs[i] });
        }
    }

    /// One more, if it's among the best, and no better one is close to it. Worse ones that are close to it fall out.
    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    fn keep(&mut self, mut new: Guess) {
        let at = new.at;
        for g in &mut self.best {
            let close = apart(at, g.at) < APART * APART;
            if new.cost < g.cost {
                new = core::mem::replace(g, new);
            }
            if close {
                return;
            }
        }
    }

    /// From one of the best ones to what's better around it, in steps of 17 miles, then 9, 4 and 2.
    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    fn closer<M: Memory>(&mut self, m: &mut M, i: usize, finer: u32) {
        let step = 64 >> finer;
        if finer == 0 {
            // Now with all stations, also the small ones.
            let at = self.best[i].at;
            self.best[i].cost = self.costs(m, &[at; POINTS], false, NOTHING)[0];
        }
        for _ in 0..4 {
            let from = self.best[i].at;
            for half in 0..2 {
                let mut at = [from; POINTS];
                for (j, p) in at.iter_mut().enumerate() {
                    // All eight around it: of the nine places of a square all but the one in the middle.
                    let k = (half * 4 + j as i32 + 5) % 9;
                    p.y += (k / 3 - 1) * step;
                    p.x += (k % 3 - 1) * step * 5 / 4;
                }
                let costs = self.costs(m, &at, false, NOTHING);
                for j in 0..POINTS {
                    if costs[j] < self.best[i].cost {
                        self.best[i] = Guess { at: at[j], cost: costs[j] };
                    }
                }
            }
            if self.best[i].at == from {
                return;
            }
        }
    }

    /// One row of the best one's surroundings, nine rows of eight places, some four miles apart. Everything that fits nearly as well has a say.
    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    fn around<M: Memory>(&mut self, m: &mut M, row: i32) {
        let Guess { at: top, cost: least } = self.best[0];
        let narrow = cosine(top.y) >> 7;
        for half in 0..2 {
            let mut at = [top; POINTS];
            for (j, p) in at.iter_mut().enumerate() {
                p.y += row * 18;
                p.x += (half * 8 + j as i32 * 2 - 7) * 12;
            }
            let costs = self.costs(m, &at, false, NOTHING);
            for j in 0..POINTS {
                // e to the power of minus that, 4,096 for 1.
                let less = costs[j].saturating_sub(least).min(200) as i32 * 23;
                let weight = 4_096 - ((less & 255) << 3) >> (less >> 8);
                let (y, x) = (at[j].y - top.y, at[j].x - top.x);
                let wide = x * narrow >> 8;
                self.sums[0] += weight;
                self.sums[1] += weight * y;
                self.sums[2] += weight * x;
                self.sums[3] += weight * (y * y + wide * wide >> 1);
            }
        }
    }

    /// How badly some places close together fit. `worst`: whatever is worse than that by the FM stations alone isn't worth more work.
    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    fn costs<M: Memory>(&mut self, m: &mut M, at: &[Spot; POINTS], rough: bool, worst: u16) -> [u16; POINTS] {
        let mut costs = [0; POINTS];
        self.expect(m, at, if rough { ROUGH } else { CLOSE }, rough, false);
        let mut best = NOTHING;
        for i in 0..POINTS {
            // How well the radio hears, nobody knows: it may be in a house, or in the open. So whatever fits best counts. What's expected is over the edge of a station's reach, in steps of 4 dB.
            costs[i] = self.fit(i, CHANNELS, 11, |s, level, a| (level + 26 - s.floor as i32 >> 2) + a);
            best = best.min(costs[i]);
        }
        if best < worst {
            self.expect(m, at, FAR, false, true);
            for i in 0..POINTS {
                costs[i] += self.fit(i, WEATHER, 5, |_, level, a| (level + 8 >> 3) + a);
            }
        }
        costs
    }

    /// The least that one place costs, for all offsets.
    #[inline(always)]
    fn fit(&self, i: usize, channels: usize, offsets: i32, step: impl Fn(&Search, i32, i32) -> i32) -> u16 {
        let weather = channels == WEATHER;
        let mut least = NOTHING;
        for a in 0..offsets {
            // Hearing the weather stations much better or worse than usual is unlikely by itself.
            let mut sum = if weather { ((a - 2) * (a - 2) * 6) as u16 } else { 0 };
            for c in 0..channels {
                let x = step(self, self.dial[(1 + i) * CHANNELS + c] as i32 - SILENT, a);
                sum += TABLE[if weather { FM + x.clamp(0, 7) as usize * 6 + self.weather[c] as usize % 6 } else { x.clamp(0, 13) as usize * 32 + self.dial[c] as usize % 32 }] as u16;
            }
            least = least.min(sum);
        }
        least
    }

    /// How strong the strongest station on each channel should be at these places, in decibels over the edge of its reach.
    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    fn expect<M: Memory>(&mut self, m: &mut M, at: &[Spot; POINTS], reach: i32, rough: bool, weather: bool) {
        let mut i = CHANNELS;
        while i < self.dial.len() {
            self.dial[i] = 0;
            i += 1;
        }
        let (start, size) = if weather { (self.starts[0], 19) } else { (self.starts[1], 7) };
        let (mut low, mut high, mut narrow) = (at[0], at[0], [0; POINTS]);
        let mut i = 0;
        while i < POINTS {
            let p = at[i];
            low = Spot { y: low.y.min(p.y), x: low.x.min(p.x) };
            high = Spot { y: high.y.max(p.y), x: high.x.max(p.x) };
            narrow[i] = cosine(p.y) >> 4;
            i += 1;
        }
        let wide = reach * 32_768 / cosine(high.y + reach) + 1;
        let squares = word(m, start) & 0xFFFF;
        for row in (low.y - reach).max(0) >> 8..=(high.y + reach) >> 8 {
            let from = (row << 7 | (low.x - wide).max(0) >> 8) as u32;
            let to = (row << 7 | ((high.x + wide) >> 8).min(127)) as u32;
            // The first square of this row in reach, then the ones after it.
            let (mut i, mut end) = (0, squares);
            while i < end {
                let middle = (i + end) / 2;
                if word(m, start + 2 + middle * 5) & 0xFFFF < from {
                    i = middle + 1;
                } else {
                    end = middle;
                }
            }
            while i < squares {
                // Its number, where its stations begin, and where the next one's do.
                let mut e = [0; 10];
                m.read(AT + start + 2 + i * 5, &mut e);
                let number = u32::from_le_bytes([e[0], e[1], 0, 0]);
                if number > to {
                    break;
                }
                i += 1;
                let corner = Spot { y: row << 8, x: (number as i32 & 127) << 8 };
                let (mut next, last) = (u32::from_le_bytes([e[2], e[3], e[4], 0]), u32::from_le_bytes([e[7], e[8], e[9], 0]));
                // Several at once. Of a weather station only the first ones of its bytes matter.
                'all: while next < last {
                    let mut b = [0; 8 * 7];
                    let b = &mut b[..if weather { 7 } else { 8 * 7 }];
                    m.read(AT + start + next, b);
                    for r in b.chunks_exact(7) {
                        if next >= last {
                            break;
                        }
                        next += size;
                        let (channel, its) = if weather { (r[2].wrapping_sub(1), FORTY_MILES) } else { (r[2], 2 * r[3] as i32) };
                        if rough && r[3] < LARGE {
                            // The ones after it reach no farther.
                            break 'all;
                        }
                        let own = weaker(its * its);
                        for j in 0..POINTS {
                            let (y, x) = (corner.y + r[0] as i32 - at[j].y, (corner.x + r[1] as i32 - at[j].x) * narrow[j] >> 11);
                            let square = y * y + x * x;
                            if square <= reach * reach && (channel as usize) < CHANNELS {
                                let level = ((own - weaker(square) >> 1) + SILENT).clamp(0, 2 * SILENT) as u8;
                                let l = &mut self.dial[(1 + j) * CHANNELS + channel as usize];
                                if level > *l {
                                    *l = level;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// The answer, when the work is done.
    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    pub fn found<M: Memory>(&self, m: &mut M) -> Found {
        let Guess { at: top, cost } = self.best[0];
        let all = self.sums[0].max(1);
        let (y, x) = (self.sums[1] / all, self.sums[2] / all);
        let at = Spot { y: top.y + y, x: top.x + x };
        let mut second = NOTHING;
        for g in &self.best[1..] {
            if apart(top, g.at) > APART * APART {
                second = second.min(g.cost);
            }
        }
        // How far everything that fits lies apart, and from that the miles: one and a half times that, and two.
        let wide = x * (cosine(top.y) >> 7) >> 8;
        let spread = (self.sums[3] / all) * 2 - y * y - wide * wide;
        let mut miles = 2;
        while (miles - 2) * (miles - 2) * 6 < spread && miles < 99 {
            miles += 1;
        }
        let (code, state) = zip(m, at);
        Found { at, code, state, town: town(m, at), miles: miles as u8, sure: cost <= FITS && second.saturating_sub(cost) >= BETTER }
    }
}

/// What a radio in the open would hear at a place, by what the lists say about it: every step of the dial, in decibels above a microvolt, and the weather channels, in dBm. For tests, and for the radio in the browser.
#[cfg(not(target_arch = "arm"))]
pub fn heard<M: Memory>(m: &mut M, at: Spot) -> ([u8; STEPS], [i8; WEATHER]) {
    let mut s = Search::NEW;
    s.starts = [word(m, 48), word(m, 52)];
    s.expect(m, &[at; POINTS], CLOSE, false, false);
    // A station on this channel, heard with so much less than on its own frequency. At the edge of its reach it has 36.
    let level = |s: &Search, channel: Option<usize>, less: i32| channel.filter(|&c| c < CHANNELS).map_or(0, |c| s.dial[CHANNELS + c] as i32).saturating_sub(SILENT) + 36 - less;
    let dial = core::array::from_fn(|i| {
        let (c, noise) = (i / 2, 28 + (i * 7 + i / 9) as i32 % 5);
        let here = if i % 2 == 1 { [level(&s, Some(c), 0), level(&s, c.checked_sub(1), 17), level(&s, Some(c + 1), 17)] } else { [level(&s, c.checked_sub(1), 5), level(&s, Some(c), 5), 0] };
        here.into_iter().fold(noise, i32::max).min(90) as u8
    });
    s.expect(m, &[at; POINTS], FAR, false, true);
    let weather = core::array::from_fn(|c| match s.dial[CHANNELS + c] as i32 - SILENT - 100 {
        dbm @ -111.. => dbm as i8,
        _ => -120,
    });
    (dial, weather)
}

/// What people there would say where that is: the nearest town, but a large one from farther away than a small one. Blank if the lists have no towns, as until 0.9.0.
#[cfg_attr(target_arch = "arm", link_section = ".extra19")]
fn town<M: Memory>(m: &mut M, at: Spot) -> [u8; 16] {
    let (start, mut name) = (word(m, 56), [0; 12]);
    if start < ROOM {
        let (mut least, mut best, mut e) = (i32::MAX, 0, start + 2);
        let end = e + (word(m, start) & 0xFFFF) * 17;
        while e < end {
            // Where it is, and from how far away it's named. Beyond four degrees none is near.
            let (place, reach) = (word(m, e), word(m, e + 4) as u8 as i32);
            let far = apart(at, Spot { y: place as u16 as i32, x: (place >> 16) as i32 }).min(1 << 20);
            let far = (far << 8) / (reach * reach).max(1);
            if far < least {
                (least, best) = (far, e);
            }
            e += 17;
        }
        m.read(AT + best + 5, &mut name);
    }
    text(&name)
}

/// The ZIP code nearest to a place, and its state. How the codes are packed: docs/LISTS.md.
#[cfg_attr(target_arch = "arm", link_section = ".extra19")]
fn zip<M: Memory>(m: &mut M, at: Spot) -> (u32, [u8; 2]) {
    let start = AT + word(m, 36);
    let (mut least, mut best) = (i32::MAX, (0, [b' '; 2]));
    for area in 0..1_000 {
        let mut e = [0; 10];
        m.read(start + area * 10, &mut e);
        let half = |i: usize| u16::from_le_bytes([e[i], e[i + 1]]);
        let (middle, step) = (Spot { y: half(0) as i32, x: half(2) as i32 }, 1 << (e[6] & 7));
        // None of its codes is farther from its middle than that.
        let most = 128 * step + 256;
        if (middle.y - at.y).abs() > most || (middle.x - at.x).abs() > most {
            continue;
        }
        let (first, mut k) = (area * 100, half(4) as u32);
        let mut bits = [0; 14];
        m.read(start + 10_000 + first / 8, &mut bits);
        for n in first % 8..first % 8 + 100 {
            if bits[n as usize / 8 % 14] >> (n % 8) & 1 != 0 {
                let mut p = [0; 2];
                m.read(start + 10_000 + 12_501 + k * 2, &mut p);
                k += 1;
                let d = apart(at, Spot { y: middle.y + p[0] as i8 as i32 * step, x: middle.x + p[1] as i8 as i32 * step });
                if d < least {
                    (least, best) = (d, (first / 8 * 8 + n, [e[7], e[8]]));
                }
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::Chip;

    fn lists() -> Chip {
        let mut m = Chip::blank();
        let pack = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../lists/us.pack")).unwrap();
        m.bytes[AT as usize..][..pack.len()].copy_from_slice(&pack);
        m
    }

    fn spot(lat: f64, lon: f64) -> Spot {
        Spot { y: ((lat - 17.0) * 256.0) as i32, x: ((lon + 181.0) * 256.0) as i32 }
    }

    fn miles(a: Spot, b: Spot) -> f64 {
        (apart(a, b) as f64).sqrt() * 69.09 / 256.0
    }

    fn find(m: &mut Chip, dial: [u8; STEPS], weather: [i8; WEATHER]) -> Found {
        let mut s = Search::NEW;
        // Whatever was there before doesn't matter.
        (s.floor, s.best[0].cost, s.sums) = (77, 1, [9; 4]);
        s.dial[..STEPS].copy_from_slice(&dial);
        s.weather = weather;
        s.restart();
        let (mut pieces, mut percent) = (0, 0);
        while !s.work(m) {
            pieces += 1;
            assert!(s.percent() >= percent && s.percent() <= 100, "{} after {percent}", s.percent());
            percent = s.percent();
        }
        assert!(pieces < 700 && percent > 90, "{pieces} {percent}");
        s.found(m)
    }

    /// With the stations as they should be heard: a city in each corner of the country, one in the middle, and some that are far from everything.
    #[test]
    fn finds_cities() {
        let m = &mut lists();
        for (lat, lon, state, town, near) in [
            (47.61, -122.33, "WA", "Seattle", 8.0),
            (25.77, -80.20, "FL", "Miami", 8.0),
            (42.36, -71.06, "MA", "Boston Cambridge", 8.0),
            (32.72, -117.16, "CA", "San Diego", 8.0),
            (39.10, -94.58, "MO", "Kansas City", 8.0),
            (39.74, -104.99, "CO", "Denver", 8.0),
            (46.87, -113.99, "MT", "Missoula", 20.0),
            (61.22, -149.90, "AK", "Anchorage", 20.0),
            (21.31, -157.86, "HI", "Honolulu", 20.0),
            (18.40, -66.06, "PR", "San Juan", 20.0),
        ] {
            let at = spot(lat, lon);
            let (dial, weather) = heard(m, at);
            let f = find(m, dial, weather);
            let name = String::from_utf8_lossy(&f.town).trim().to_string();
            assert!(f.sure && miles(at, f.at) < near, "{town}: {:.1} miles off, {name}, {f:?}", miles(at, f.at));
            assert!(f.state == state.as_bytes() && town.contains(&name), "{town}: {name}, {f:?}");
            assert!(f.miles <= 20, "{town}: give or take {}", f.miles);
        }
    }

    /// Nothing but noise, silence, and stations that nobody has in this country: then it isn't sure of anything.
    #[test]
    fn nowhere() {
        let m = &mut lists();
        let mut seed = 7u32;
        let mut random = |n: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) % n
        };
        let silent = [-120; WEATHER];
        assert!(!find(m, [30; STEPS], silent).sure);
        for _ in 0..4 {
            assert!(!find(m, core::array::from_fn(|_| 28 + random(6) as u8), silent).sure, "noise");
        }
        let mut wrong = 0;
        for _ in 0..24 {
            let dial = core::array::from_fn(|_| if random(5) == 0 { 40 + random(30) as u8 } else { 28 + random(6) as u8 });
            wrong += find(m, dial, silent).sure as u32;
        }
        assert!(wrong <= 2, "{wrong} of 24 times sure of a place that isn't there");
    }

    /// (How far off it is with hills, houses and noise in between, `tools/position.py` and `examples/position.rs` find out.)
    #[test]
    fn a_name_for_every_zip_code() {
        let m = &mut lists();
        for (lat, lon, code, state, town) in [(47.61, -122.33, 98_104, "WA", "Seattle"), (40.75, -73.99, 10_018, "NY", "New York"), (41.88, -87.63, 60_604, "IL", "Chicago"), (42.10, -72.59, 1_105, "MA", "Springfield")] {
            let (found, its) = zip(m, spot(lat, lon));
            assert!(found.abs_diff(code) < 40 && its == state.as_bytes(), "{found} {its:?} instead of {code} {state}");
            assert_eq!(String::from_utf8_lossy(&super::town(m, spot(lat, lon))).trim(), town);
        }
    }
}
