//! What's near a place: the ZIP codes, ham repeaters, airports and weather stations of a whole country, as `lists/build.py` packs them into
//! the memory chip. The format is described in docs/LISTS.md.
//!
//! The processor has no floating point, so positions are whole numbers, in 1/256 degree (about a quarter mile).

use crate::codes::{self, Tone};
use crate::memory::{checksum, Memory};
use crate::rules::usual_shift;

/// Where the pack lies: in place of the factory's Chinese font and the blank after it.
pub const AT: u32 = 0x01_0000;
pub const ROOM: u32 = 640 * 1024;

/// A place on the map, counted from 17 degrees north and 181 west.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Spot {
    pub y: i32,
    pub x: i32,
}

/// A ZIP code the list knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Zip {
    pub code: u32,
    pub state: [u8; 2],
    pub spot: Spot,
}

/// Something near a place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Near {
    /// Where its record is (`at`). Three bytes are enough for that, and the radio remembers 156 of these.
    low: u16,
    /// In 1/4096 degree of latitude, about 30 yards.
    pub far: u16,
    high: u8,
    /// North, northeast and so on clockwise, 0 to 7.
    pub way: u8,
}

impl Near {
    pub const NOTHING: Near = Near { low: 0, far: 0, high: 0, way: 0 };

    #[inline(always)]
    pub fn new(at: u32, far: u16, way: u8) -> Near {
        Near { low: at as u16, far, high: (at >> 16) as u8, way }
    }

    /// Its record, counted from the start of the pack: in bytes, and in bits for the stations of `around`.
    #[inline(always)]
    pub fn at(&self) -> u32 {
        self.low as u32 | (self.high as u32) << 16
    }

    /// Rounded; 0 is less than half a mile.
    pub fn miles(&self) -> u32 {
        // A degree is 69.09 miles.
        (self.far as u32 * 1_105 + 32_768) >> 16
    }
}

/// So many records are looked at in one search, twice what the busiest place needs. Damaged lists could have it search for minutes.
const PATIENCE: u32 = 4_000;

/// Miles in 1/256 degree.
pub const fn units(miles: i32) -> i32 {
    miles * 65_536 / 17_687
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum List {
    Repeaters = 1,
    Airports,
    Weather,
    /// FM stations. Each one says how far it reaches, and only those that reach here are near. Instead of its distance `far` is its channel, so they
    /// come in the order of the dial.
    Music,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Repeater {
    pub hears: u32,
    /// 0 if its shift is an odd one the list doesn't know.
    pub talks: u32,
    pub tone: Tone,
    pub call: [u8; 6],
    pub town: [u8; 16],
}

/// What an airport's channel is for, in the order they're kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Air {
    Tower,
    /// Where there's no tower the pilots tell each other.
    Traffic,
    Approach,
    Weather,
    Ground,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Station {
    /// 1 to 7, the usual number of a weather channel.
    pub channel: u8,
    pub town: [u8; 16],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lists {
    /// ZIP codes, then the four lists of `List`.
    starts: [u32; 5],
    /// When the sources were read: year, month and day as one number.
    pub date: u32,
    /// How many channels for emergencies there are. They begin at `CALLS`.
    pub calls: u8,
}

/// The channels for emergencies, right after the header, in the same form as the owner's own.
pub const CALLS: u32 = AT + 64;

pub const LETTERS: &[u8; 64] = b" ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789'";
const CALL: &[u8; 37] = b" ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

/// The cosine of a row, 32,768 for 1: a degree of longitude is that much shorter than one of latitude. By Bhaskara's rule, 1,400 years old, which is
/// off by half a percent where it's worst.
#[cfg_attr(target_arch = "arm", link_section = ".extra11")]
pub fn cosine(y: i32) -> i32 {
    narrow(y)
}

/// The same for whoever is in another part of the program (`position.rs`): each has a copy.
#[inline(always)]
pub(crate) fn narrow(y: i32) -> i32 {
    // 180 degrees in the same units, squared.
    const TURN: u32 = (180 * 256) * (180 * 256);
    let y = y.clamp(0, 55 * 256) as u32 + 17 * 256;
    ((TURN - 4 * y * y) / ((TURN + y * y) >> 15)) as i32
}

#[cfg_attr(target_arch = "arm", link_section = ".extra11")]
pub fn root(n: u32) -> u32 {
    let (mut r, mut bit, mut n) = (0, 1 << 30, n);
    while bit > n {
        bit >>= 2;
    }
    while bit != 0 {
        if n >= r + bit {
            n -= r + bit;
            r = (r >> 1) + bit;
        } else {
            r >>= 1;
        }
        bit >>= 2;
    }
    r
}

#[cfg_attr(target_arch = "arm", link_section = ".extra11")]
pub fn way(dy: i32, dx: i32) -> u8 {
    let (a, b) = (dy.abs(), dx.abs());
    // The tangent of 22.5 degrees is 53/128.
    match (dy >= 0, dx >= 0) {
        (north, _) if b * 128 <= a * 53 => 4 * !north as u8,
        (_, east) if a * 128 <= b * 53 => 2 + 4 * !east as u8,
        (true, true) => 1,
        (false, true) => 3,
        (false, false) => 5,
        (true, false) => 7,
    }
}

pub(crate) fn text(b: &[u8]) -> [u8; 16] {
    core::array::from_fn(|i| {
        // Four letters in three bytes.
        let three = &b[i / 4 * 3..];
        let v = (three[0] as u32) << 16 | (three[1] as u32) << 8 | three[2] as u32;
        LETTERS[(v >> (18 - i % 4 * 6)) as usize & 63]
    })
}

impl Lists {
    /// The pack in the memory chip, if there's one this firmware can read.
    pub fn open<M: Memory>(m: &mut M) -> Option<Lists> {
        let mut b = [0; 64];
        m.read(AT, &mut b);
        let word = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        if &b[..5] != b"BEOL\x03" || checksum(&b[..62]) != u16::from_le_bytes([b[62], b[63]]) || word(28) > ROOM {
            return None;
        }
        Some(Lists { starts: [36, 40, 44, 48, 52].map(word), date: word(24), calls: b[6] })
    }

    #[inline(always)]
    fn read<M: Memory, const N: usize>(&self, m: &mut M, at: u32) -> [u8; N] {
        let mut b = [0; N];
        m.read(AT + at.min(ROOM - N as u32), &mut b);
        b
    }

    /// A ZIP code, or the nearest number the list has: codes of post office boxes and single buildings aren't places. None if there are no
    /// codes with these first three digits.
    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    pub fn zip<M: Memory>(&self, m: &mut M, code: u32) -> Option<Zip> {
        let (area, n, start) = (code / 100, code % 100, self.starts[0]);
        if area > 999 {
            return None;
        }
        // Ten bytes for each area: the middle, how many codes come before it, how rough its positions are, the state.
        let e: [u8; 10] = self.read(m, start + area * 10);
        let word = |i: usize| u16::from_le_bytes([e[i], e[i + 1]]) as i32;
        // Then one bit for each code there could be.
        let first = area * 100;
        let bits: [u8; 14] = self.read(m, start + 10_000 + first / 8);
        // The nearest one that's there, below it first.
        let mut d = 0;
        let n = loop {
            if known(&bits, first, n.wrapping_sub(d)) {
                break n.wrapping_sub(d);
            }
            if known(&bits, first, n + d) {
                break n + d;
            }
            d += 1;
            if d == 100 {
                return None;
            }
        };
        let (mut before, mut k) = (0, 0);
        while k < n {
            before += known(&bits, first, k) as u32;
            k += 1;
        }
        let p: [u8; 2] = self.read(m, start + 10_000 + 12_501 + (word(4) as u32 + before) * 2);
        let step = 1 << (e[6] & 7);
        Some(Zip { code: first + n, state: [e[7], e[8]], spot: Spot { y: on_the_map(word(0), p[0], step, 55), x: on_the_map(word(2), p[1], step, 127) } })
    }

    /// Five bytes for each square of one degree that has anything in it: its number, and where its records begin.
    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    fn square<M: Memory>(&self, m: &mut M, start: u32, i: u32) -> (i32, u32) {
        let b: [u8; 5] = self.read(m, start + 2 + i * 5);
        (u16::from_le_bytes([b[0], b[1]]) as i32, u32::from_le_bytes([b[2], b[3], b[4], 0]))
    }

    /// Fills `out` with what's nearest within `reach`, the nearest first, and says how many there are.
    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    pub fn near<M: Memory>(&self, m: &mut M, list: List, here: Spot, reach: i32, out: &mut [Near]) -> usize {
        let start = self.starts[list as usize];
        let squares = u16::from_le_bytes(self.read(m, start)) as u32;
        // Degrees of longitude are shortest where it's farthest north.
        let wide = reach * 32_768 / cosine(here.y + reach) + 1;
        let mut found = 0;
        let mut patience = PATIENCE;
        for row in (here.y - reach).max(0) >> 8..=(here.y + reach) >> 8 {
            let from = row << 7 | ((here.x - wide).max(0) >> 8).min(127);
            let to = row << 7 | ((here.x + wide) >> 8).min(127);
            // The first square of this row in reach, then the ones after it.
            let (mut i, mut end) = (0, squares);
            while i < end {
                let middle = (i + end) / 2;
                if self.square(m, start, middle).0 < from {
                    i = middle + 1;
                } else {
                    end = middle;
                }
            }
            while i < squares {
                let (number, mut at) = self.square(m, start, i);
                if number > to {
                    break;
                }
                i += 1;
                if number < from {
                    continue;
                }
                let last = self.square(m, start, i).1;
                let corner = Spot { y: row << 8, x: (number & 127) << 8 };
                while at < last {
                    if patience == 0 {
                        return found;
                    }
                    patience -= 1;
                    let b: [u8; 6] = self.read(m, start + at);
                    // From here on in 1/4096 degree.
                    let dy = corner.y + b[0] as i32 - here.y;
                    let dx = ((corner.x + b[1] as i32 - here.x) * cosine(here.y + dy / 2)) >> 11;
                    let dy = dy << 4;
                    let far = dy * dy + dx * dx;
                    let music = list == List::Music;
                    let most = if music { (b[3] as i32) << 5 } else { reach << 4 };
                    if far <= most * most {
                        let new = Near::new(start + at, if music { b[2] as u16 } else { root(far as u32) as u16 }, way(dy, dx));
                        found = insert(out, found, new);
                    }
                    at += match list {
                        List::Repeaters => 21,
                        List::Airports => 18 + b[5] as u32 * 2,
                        List::Weather => 19,
                        List::Music => 7,
                    };
                }
            }
        }
        found
    }

    pub fn repeater<M: Memory>(&self, m: &mut M, at: u32) -> Repeater {
        let b: [u8; 21] = self.read(m, at);
        let v = u16::from_le_bytes([b[2], b[3]]);
        // Steps of 2.5 kHz, counted through the three ham bands.
        let step = (v & 0x3FFF) as u32;
        let base = match step {
            0..=1_599 => 144_000_000,
            1_600..=2_799 => 222_000_000 - 1_600 * 2_500,
            _ => 420_000_000 - 2_800 * 2_500,
        };
        let hears = base + step * 2_500;
        let shift = usual_shift(hears);
        let mut call = u32::from_le_bytes([b[5], b[6], b[7], b[8]]);
        let mut letters = [b' '; 6];
        for c in letters.iter_mut().rev() {
            *c = CALL[(call % 37) as usize];
            call /= 37;
        }
        Repeater {
            hears,
            talks: match v >> 14 {
                0 => hears,
                1 => hears - shift,
                2 => hears + shift,
                _ => 0,
            },
            tone: codes::numbered(b[4]),
            call: letters,
            town: text(&b[9..]),
        }
    }

    /// An airport's name and how many channels it has.
    pub fn airport<M: Memory>(&self, m: &mut M, at: u32) -> ([u8; 16], u8) {
        let b: [u8; 18] = self.read(m, at);
        (text(&b[6..]), b[5])
    }

    /// One of its channels: hertz, and what it's for.
    pub fn airport_channel<M: Memory>(&self, m: &mut M, at: u32, i: u8) -> (u32, Air) {
        let v = u16::from_le_bytes(self.read(m, at + 18 + i as u32 * 2));
        let what = [Air::Tower, Air::Traffic, Air::Approach, Air::Weather, Air::Ground];
        (118_000_000 + (v & 0x3FF) as u32 * 25_000, what[(v >> 10) as usize % 5])
    }

    /// An FM station's call sign. A relay has the one of the station it repeats.
    pub fn music<M: Memory>(&self, m: &mut M, at: u32) -> [u8; 16] {
        let mut letters = [0; 12];
        letters[..3].copy_from_slice(&self.read::<M, 3>(m, at + 4));
        text(&letters)
    }

    pub fn station<M: Memory>(&self, m: &mut M, at: u32) -> Station {
        let b: [u8; 19] = self.read(m, at);
        Station { channel: b[2].clamp(1, 7), town: text(&b[7..]) }
    }
}

/// Is there a ZIP code with these last two digits?
#[cfg_attr(target_arch = "arm", link_section = ".extra11")]
fn known(bits: &[u8; 14], first: u32, k: u32) -> bool {
    k < 100 && bits[((first % 8 + k) / 8) as usize] >> ((first + k) % 8) & 1 != 0
}

/// Only damaged lists have places off the map.
#[cfg_attr(target_arch = "arm", link_section = ".extra11")]
fn on_the_map(middle: i32, by: u8, step: i32, most: i32) -> i32 {
    (middle + by as i8 as i32 * step).clamp(0, most * 256)
}

/// Puts one more into a list that's sorted by distance, if it's nearer than the last or there's room.
#[cfg_attr(target_arch = "arm", link_section = ".extra11")]
pub fn insert(out: &mut [Near], found: usize, new: Near) -> usize {
    let mut i = found.min(out.len());
    if i == out.len() && (i == 0 || out[i - 1].far <= new.far) {
        return i;
    }
    let count = (found + 1).min(out.len());
    i = i.min(out.len() - 1);
    while i > 0 && out[i - 1].far > new.far {
        out[i] = out[i - 1];
        i -= 1;
    }
    out[i] = new;
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roots_and_cosines() {
        for n in (0..70_000).chain((0..60_000u32).map(|k| k * 71_567)) {
            let r = root(n) as u64;
            assert!(r * r <= n as u64 && (r + 1) * (r + 1) > n as u64, "{n}: {r}");
        }
        for y in 0..55 * 256 {
            let real = ((17.0 + y as f64 / 256.0).to_radians().cos() * 32_768.0) as i32;
            assert!((cosine(y) - real).abs() < 60, "{y}: {} {real}", cosine(y));
        }
        assert_eq!((units(75), Near { far: 4_446, ..Near::NOTHING }.miles(), Near { far: 29, ..Near::NOTHING }.miles()), (277, 75, 0));
    }

    #[test]
    fn the_compass() {
        for d in 0..3_600 {
            let a = d as f64 / 10.0;
            let (dy, dx) = ((a.to_radians().cos() * 10_000.0) as i32, (a.to_radians().sin() * 10_000.0) as i32);
            let right = ((a + 22.5) / 45.0) as u8 % 8;
            let edge = ((a + 22.5) / 45.0).fract();
            assert!(way(dy, dx) == right || !(0.005..0.995).contains(&edge), "{a} degrees: {} instead of {right}", way(dy, dx));
        }
    }

    #[test]
    fn keeps_the_nearest() {
        let mut out = [Near::NOTHING; 5];
        let mut n = 0;
        for far in [9, 3, 7, 7, 1, 8, 2, 20, 4] {
            n = insert(&mut out, n, Near { far, ..Near::NOTHING });
        }
        assert_eq!((n, out.map(|o| o.far)), (5, [1, 2, 3, 4, 7]));
        assert_eq!(insert(&mut [], 0, Near::NOTHING), 0);
    }

    #[test]
    fn nothing_there() {
        let mut m = crate::memory::Chip::blank();
        assert_eq!(Lists::open(&mut m), None);
        m.bytes[AT as usize..AT as usize + 5].copy_from_slice(b"BEOL\x03");
        assert_eq!(Lists::open(&mut m), None, "a header without its checksum");
    }
}
