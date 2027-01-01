//! Police, fire, ambulances, towns and counties around a place, from the FCC's licenses, as `lists/safety.py` packs them into the memory chip, where the factory has its recorded voice. What the pack looks like stands
//! there.
//!
//! A station is whoever has the license, in one neighborhood, with all frequencies it has there. What's near is found together with everything else that's near (`Book::go_to`), and what a station is called and where it
//! sends is an errand (`extra::errand`): the program itself has no room for it.

#[cfg(target_arch = "arm")]
use crate::extra;
use crate::lists::{cosine, insert, root, units, way, Near, Spot, LETTERS};
use crate::memory::{checksum, Memory};

pub const AT: u32 = 0x0C_0000;
pub const END: u32 = 0x14_C000;
/// So many of the nearest ones, within 40 miles.
pub const REACH: i32 = units(40);
pub const MOST: usize = 48;
/// Damaged lists could have it search for minutes. The busiest place needs a third of that.
const PATIENCE: u32 = 6_000;

/// What the errand is asked, and what it answers.
pub struct Ask<'a> {
    /// Who's near. With a frequency in `hz`, the first of them that has it is looked for, and `i` and `sub` say which one it is then.
    pub near: &'a [Near],
    pub i: usize,
    /// Which of its frequencies, from 0, round and round. And how many there are.
    pub sub: u16,
    pub many: u16,
    pub hz: u32,
    pub name: [u8; 16],
    /// Police, fire, and so on: the number of the word, counted from `Say::AsPolice`, and one more, or 0.
    pub kind: u8,
}

/// The numbers in its header: how many squares and frequencies, and where the frequencies, the names' marks, the names and the squares begin, in bytes.
struct Head {
    squares: u32,
    many: u32,
    at: [u32; 4],
}

#[inline(always)]
fn head<M: Memory>(m: &mut M) -> Option<Head> {
    let mut b = [0; 64];
    m.read(AT, &mut b);
    let word = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    (&b[..5] == b"BEOP\x01" && checksum(&b[..62]) == u16::from_le_bytes([b[62], b[63]]) && word(20) <= END - AT).then(|| Head { squares: word(8) & 0xFFFF, many: word(8) >> 16, at: [28, 32, 36, 40].map(word) })
}

/// Reads it bit by bit, the highest of each byte first.
struct Bits {
    at: u32,
    have: u32,
    b: [u8; 32],
}

impl Bits {
    /// From this byte on, and then this bit.
    #[inline(always)]
    fn new(byte: u32, bit: u32) -> Bits {
        Bits { at: 8 * byte + bit, have: u32::MAX, b: [0; 32] }
    }

    #[inline(always)]
    fn get<M: Memory>(&mut self, m: &mut M, n: u32) -> u32 {
        let mut v = 0;
        for _ in 0..n {
            let byte = self.at >> 3;
            if self.have != byte >> 5 {
                self.have = byte >> 5;
                // Behind the end there's nothing but zeros: so every number ends there, and damaged lists do, too.
                self.b = [0; 32];
                if byte < END - AT {
                    m.read(AT + (byte & !31), &mut self.b);
                }
            }
            v = v << 1 | (self.b[byte as usize & 31] >> (7 - (self.at & 7)) & 1) as u32;
            self.at += 1;
        }
        v
    }

    /// As many ones as it's times 2 to the power of k, a zero, and then the rest in k bits.
    #[inline(always)]
    fn rice<M: Memory>(&mut self, m: &mut M, k: u32) -> u32 {
        let mut n = 0u32;
        // No number in there has more.
        while n < 4_096 && self.get(m, 1) != 0 {
            n += 1;
        }
        (n << k).wrapping_add(self.get(m, k))
    }
}

/// Fills `out` with the nearest ones, the nearest first, and says how many there are. What `at` counts is bits.
#[cfg_attr(target_arch = "arm", link_section = ".extra11")]
pub fn near<M: Memory>(m: &mut M, here: Spot, reach: i32, out: &mut [Near]) -> usize {
    let Some(h) = head(m) else { return 0 };
    let wide = reach * 32_768 / cosine(here.y + reach) + 1;
    let (mut found, mut patience) = (0, PATIENCE);
    for i in 0..h.squares {
        let mut e = [0; 7];
        m.read(AT + h.at[3] + 7 * i, &mut e);
        let number = u16::from_le_bytes([e[0], e[1]]) as i32;
        let corner = Spot { y: number >> 7 << 8, x: (number & 127) << 8 };
        // Is any of it in reach?
        if corner.y + 256 < here.y - reach || corner.y > here.y + reach || corner.x + 256 < here.x - wide || corner.x > here.x + wide {
            continue;
        }
        let mut b = Bits::new(h.at[3] + 7 * h.squares + u32::from_le_bytes([e[2], e[3], e[4], 0]), 0);
        for _ in 0..u16::from_le_bytes([e[5], e[6]]) {
            if patience == 0 {
                return found;
            }
            patience -= 1;
            let at = b.at;
            b.at += 18;
            let (y, x) = (b.get(m, 6) as i32, b.get(m, 6) as i32);
            // In 1/4096 degree, and it's in the middle of a field of 1/64.
            let dy = (corner.y - here.y << 4) + (y << 6) + 32;
            let dx = ((corner.x - here.x << 4) + (x << 6) + 32) * cosine(here.y) >> 15;
            let far = dy * dy + dx * dx;
            if far <= (reach << 4) * (reach << 4) {
                found = insert(out, found, Near { at, far: root(far as u32) as u16, way: way(dy, dx) });
            }
            let (many, k) = (b.rice(m, 2), b.get(m, 4));
            for _ in 0..=many {
                b.rice(m, k);
            }
        }
    }
    // Some have several neighborhoods in reach, such as a state. Only the nearest one counts, or half of the names would be the same.
    let (mut all, mut names) = (0, [0; MOST]);
    for i in 0..found.min(MOST) {
        let name = Bits::new(0, out[i].at).get(m, 18);
        if !names[..all].contains(&name) {
            (names[all], out[all]) = (name, out[i]);
            all += 1;
        }
    }
    all
}

/// Asks it. On the radio it's fetched for that, into the lowest kilobyte of the stack, and whatever digital voice is being worked out ends: that needs the stack, too.
#[cfg(target_arch = "arm")]
#[inline(never)]
pub fn tell<M: Memory>(m: &mut M, a: &mut Ask) -> bool {
    if a.near.is_empty() {
        return false;
    }
    m.clear_out();
    if !extra::errand(m, extra::Part::Around) {
        return false;
    }
    let door: fn(&mut M, &mut Ask) -> bool = unsafe { core::mem::transmute(core::ptr::read_volatile(extra::ERRANDS_AT as *const usize)) };
    door(m, a)
}

#[cfg(not(target_arch = "arm"))]
pub fn tell<M: Memory>(m: &mut M, a: &mut Ask) -> bool {
    answer(m, a)
}

/// The errand itself. False: there's no such station.
#[inline(always)]
pub fn answer<M: Memory>(m: &mut M, a: &mut Ask) -> bool {
    let Some(h) = head(m) else { return false };
    let hz = |m: &mut M, i: u32| {
        let mut b = [0; 4];
        m.read(AT + h.at[0] + 3 * i.min(h.many), &mut b[..3]);
        u32::from_le_bytes(b).wrapping_mul(1_250)
    };
    // Which number the frequency has.
    let wanted = a.hz;
    let (mut i, mut end) = (0, if wanted > 0 { h.many } else { 0 });
    while i < end {
        let middle = (i + end) / 2;
        if hz(m, middle) < wanted {
            i = middle + 1;
        } else {
            end = middle;
        }
    }
    if wanted > 0 {
        if hz(m, i) != wanted {
            return false;
        }
        a.i = 0;
    }
    while let Some(n) = a.near.get(a.i) {
        let mut b = Bits::new(0, n.at);
        let (kind, name) = (b.get(m, 4), b.get(m, 14));
        b.at += 12;
        let (many, k) = (b.rice(m, 2) + 1, b.get(m, 4));
        let (mut f, last) = (0u32, if wanted > 0 { many } else { a.sub as u32 % many + 1 });
        for s in 0..last {
            f = f.wrapping_add(b.rice(m, k) + (s > 0) as u32);
            if wanted > 0 && f == i {
                a.sub = s as u16;
                break;
            }
        }
        if wanted > 0 && f != i {
            a.i += 1;
            continue;
        }
        (a.kind, a.many, a.hz) = (kind as u8, many as u16, hz(m, f));
        // Names lie one behind the other, and only every sixteenth one says where it begins.
        let mut mark = [0; 4];
        m.read(AT + h.at[1] + name / 16 * 3, &mut mark[..3]);
        let mut b = Bits::new(h.at[2], u32::from_le_bytes(mark));
        let (mut skip, mut n) = (name % 16, 0);
        a.name = [b' '; 16];
        // A name has 16 letters at most, so that many are enough for all sixteen.
        for _ in 0..17 * 16 {
            match b.get(m, 6) {
                0 if skip == 0 => break,
                0 => skip -= 1,
                c if skip == 0 && n < 16 => {
                    a.name[n] = LETTERS[c as usize - 1];
                    n += 1;
                }
                _ => {}
            }
        }
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::Chip;

    /// As `lists/safety.py` has them.
    const KINDS: [&str; 13] = ["Other", "Police", "Sheriff", "Fire", "Medical", "911", "School", "Roads", "Parks", "Utility", "State", "County", "Town"];

    fn ask(near: &[Near], i: usize, sub: u16, hz: u32) -> Ask<'_> {
        Ask { near, i, sub, many: 0, hz, name: [0; 16], kind: 0 }
    }

    /// What's near three places, against what Python reads from the same file: who, what, how far, in which direction, and every single frequency.
    #[test]
    fn as_python_reads_it() {
        let mut m = Chip::blank();
        m.load_lists();
        let lines: Vec<Vec<&str>> = include_str!("../tests/seattle-safety.csv").lines().map(|l| l.split(',').collect()).collect();
        let mut seen = 0;
        for place in lines.chunk_by(|a, b| a[..2] == b[..2]) {
            let of = |s: &str, from: f64| ((s.parse::<f64>().unwrap() - from) * 256.0).round() as i32;
            let mut near_by = [Near::NOTHING; MOST];
            let n = near(&mut m, Spot { y: of(place[0][0], 17.0), x: of(place[0][1], -181.0) }, REACH, &mut near_by);
            assert!(n.abs_diff(place.len()) <= 1, "{n}, and Python has {}", place.len());
            assert!(near_by[..n].windows(2).all(|w| w[0].far <= w[1].far));
            for i in 0..n {
                let mut a = ask(&near_by[..n], i, 0, 0);
                assert!(answer(&mut m, &mut a));
                let (name, mut hz) = (String::from_utf8(a.name.to_vec()).unwrap().trim_end().to_string(), vec![a.hz]);
                for sub in 1..a.many {
                    let mut b = ask(&near_by[..n], i, sub, 0);
                    assert!(answer(&mut m, &mut b) && b.many == a.many && b.name == a.name);
                    hz.push(b.hz);
                }
                // And once more from the first.
                let mut b = ask(&near_by[..n], i, a.many, 0);
                assert!(answer(&mut m, &mut b) && b.hz == hz[0]);
                let hz = hz.iter().map(|h| h.to_string()).collect::<Vec<_>>().join(" ");
                let miles = near_by[i].far as f64 / 4096.0 * 69.09;
                let line = place.iter().find(|l| l[4] == name && l[5] == KINDS[a.kind as usize] && l[6] == hz).unwrap_or_else(|| panic!("nobody knows {name}, {}: {hz}", KINDS[a.kind as usize]));
                assert!((line[2].parse::<f64>().unwrap() - miles).abs() < 0.5, "{name}: {miles:.1} miles, should be {}", line[2]);
                let turn = (near_by[i].way as i32 - line[3].parse::<i32>().unwrap()).rem_euclid(8);
                assert!(miles < 2.0 || [0, 1, 7].contains(&turn), "{name}: to the {}, should be {}", near_by[i].way, line[3]);
                seen += 1;
            }
        }
        assert!(seen > 90, "{seen}");
    }

    /// Who has this frequency? The nearest one that does.
    #[test]
    fn who_is_it() {
        let mut m = Chip::blank();
        m.load_lists();
        let mut b = [Near::NOTHING; MOST];
        let n = near(&mut m, Spot { y: 7836, x: 15_019 }, REACH, &mut b);
        let mut all = vec![];
        for i in 0..n {
            let mut a = ask(&b[..n], i, 0, 0);
            assert!(answer(&mut m, &mut a));
            for sub in 0..a.many {
                let mut a = ask(&b[..n], i, sub, 0);
                answer(&mut m, &mut a);
                all.push((a.hz, i, sub, a.name));
            }
        }
        for &(hz, ..) in &all {
            let first = all.iter().find(|x| x.0 == hz).unwrap();
            let mut a = ask(&b[..n], 7, 99, hz);
            assert!(answer(&mut m, &mut a));
            assert_eq!((a.hz, a.i, a.sub, a.name), *first);
        }
        for hz in [146_520_000, 1, 960_000_000, u32::MAX, 453_125_001] {
            assert!(!answer(&mut m, &mut ask(&b[..n], 0, 0, hz)), "{hz}");
        }
        assert!(!answer(&mut m, &mut ask(&b[..n], n, 0, 0)) && !answer(&mut m, &mut ask(&[], 0, 0, 0)));
    }

    /// Without the list there's nobody. And with a damaged one nothing worse happens than wrong names.
    #[test]
    fn damage_does_no_harm() {
        let mut b = [Near::NOTHING; MOST];
        let here = Spot { y: 7836, x: 15_019 };
        assert_eq!(near(&mut Chip::blank(), here, REACH, &mut b), 0);
        assert!(!answer(&mut Chip::blank(), &mut ask(&b, 0, 0, 0)));
        let mut dice = 1u32;
        for _ in 0..300 {
            let mut m = Chip::blank();
            m.load_lists();
            for _ in 0..40 {
                dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                m.bytes[AT as usize + 64 + (dice >> 8) as usize % 11_000] ^= 1 << (dice & 7);
            }
            let n = near(&mut m, here, REACH, &mut b);
            assert!(n <= MOST);
            for i in 0..n {
                answer(&mut m, &mut ask(&b[..n], i, i as u16 * 7, 0));
            }
            answer(&mut m, &mut ask(&b[..n], 0, 0, 453_125_000));
        }
    }
}
