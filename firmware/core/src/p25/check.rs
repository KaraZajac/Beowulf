//! Has a digital voice begun, or an ordinary one? The modem at full speed says when what's heard changes sides, and nothing else is needed. In P25 the changes lie around the borders between the symbols, and those come
//! 4,800 times a second, in Phase 2 6,000 times. A voice, noise or a carrier knows nothing of such a clock. So it takes 30 to 100 milliseconds, wherever in a call the radio has come in, and nobody has to wait for a
//! frame to begin. Only a weak call may take twice as long.
//!
//! For each of the two clocks the changes are counted in eight bins, by how far through a symbol they come, and as arrows on the face of that clock they're added up. If they have nothing to do with it, the square of the sum's
//! length is as large as there are arrows, in the mean, and nine times that hardly ever. On a computer, 2,700 pieces of voices, noise and carriers were taken for what they are but for two in a thousand; of Phase 2 and of what
//! simulcast sends, nearly every one was known after 30 ms, on real recordings, too, and of the other kind of Phase 1 nine in ten after 70. (2026-12-30. A lasting tone that goes round 1,000 or 1,200 times a second is taken for one,
//! too, and half a second later the radio knows better.)

use super::signs::{MICRO, SAMPLE, SYMBOL};
#[cfg(feature = "two")]
use super::signs::SYMBOL_TWO;
use super::{of, to, LOST};

/// How many clocks there are to compare with, and how long a symbol is by each.
#[cfg(feature = "two")]
const CLOCKS: [i32; 2] = [SYMBOL, SYMBOL_TWO];
#[cfg(not(feature = "two"))]
const CLOCKS: [i32; 1] = [SYMBOL];
/// From so many quarters on it fits, and at the end that's enough.
const FITS: u32 = 4 * 9;
const PERHAPS: u32 = 4 * 7;
/// In microseconds: so long it takes at least to say yes, and then nothing but the end is waited for.
const YES: u32 = 30_000;
const ENOUGH: u32 = 160_000;
/// When it doesn't: from so many microseconds on a quarter more is asked for in every `STEP`, up to `DOESNT`. A call begins with 25 milliseconds in which hardly anything changes, and a weak one fits badly at first.
///
/// Worked out on 2027-01-01 with every bit that a call can be heard from, and with 40,000 pieces of a clear voice on FM, strong and weak. Until 0.8.0 it said no after 60 ms to everything below eight quarters, and took the beginning of a
/// call for an ordinary voice 19 times in a hundred, and of a weak one 93 times. Now it's 6 and 25. An ordinary voice is known after 80 ms instead of 68 in the mean, and three in a thousand are taken for a digital one, where it were two.
/// (In the emulated radio, of 42 calls each: no clear one instead of 4, and 15 weak ones instead of 36.)
const HOPES: u32 = 50_000;
const STEP: u32 = 5_000;
const DOESNT: u32 = 8;
/// Something that both clocks go into without a rest, and longer than a byte: from there on the times are counted.
const START: u32 = 32_500;

pub struct Check {
    bins: [[u16; 8]; CLOCKS.len()],
    /// When the first byte came and the last one, that one's last bit, and whether what comes next follows from it.
    first: u32,
    last: u32,
    side: u8,
    follows: bool,
    begun: bool,
}

/// What it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Is {
    Ordinary,
    Digital,
    /// Phase 2.
    #[cfg(feature = "two")]
    Two,
}

impl Check {
    pub const NEW: Check = Check { bins: [[0; 8]; CLOCKS.len()], first: 0, last: 0, side: 0, follows: false, begun: false };

    /// A byte, its first bit on top, and when it was ready, in microseconds, or `LOST`. From the quick interrupt.
    #[inline(never)]
    pub fn put(&mut self, byte: u8, micros: u32) {
        if micros == LOST {
            self.follows = false;
            return;
        }
        if !self.begun {
            (self.first, self.begun) = (micros, true);
        }
        self.last = micros;
        // A bit is set where the side isn't the one before.
        let x = byte as u32 | (self.side as u32) << 8;
        let mut changes = (x ^ x >> 1) & if self.follows { 0xFF } else { 0x7F };
        (self.side, self.follows) = (byte & 1, true);
        // The last change is known exactly from when the byte was ready, those before it only within three looks (`signs.rs`).
        let mut at = (micros.wrapping_sub(self.first) & 0xFF_FFFF) * MICRO + START + SAMPLE as u32;
        let (mut was, mut slack) = (0, 0);
        while changes != 0 {
            let i = changes.trailing_zeros() + 1;
            at -= 4 * SAMPLE as u32 * (i - was) + slack;
            (was, slack) = (i, SAMPLE as u32 / 2);
            changes &= changes - 1;
            let mut c = 0;
            while c < CLOCKS.len() {
                let symbol = of(&CLOCKS, c) as u32;
                *to(to(&mut self.bins, c), (at % symbol * 8 / symbol) as usize & 7) += 1;
                c += 1;
            }
        }
    }

    /// How well the changes fit a clock, in quarters: 4 is what anything gets in the mean.
    #[inline(never)]
    fn fits(&self, clock: usize) -> u32 {
        let b = &self.bins[clock];
        let (mut n, mut d, mut i) = (1, [0i32; 4], 0);
        while i < 4 {
            let (p, q) = (of(b, i) as i32, of(b, i + 4) as i32);
            (n, d[i]) = (n + p + q, p - q);
            i += 1;
        }
        // An eighth of a circle: 11 is 16 over the root of two.
        let (x, y) = (16 * d[0] + 11 * (d[1] - d[3]), 16 * d[2] + 11 * (d[1] + d[3]));
        (x * x + y * y) as u32 / (64 * n as u32)
    }

    /// For the version for tests: when the first byte came, how long it's been since, and how well both clocks fit.
    #[cfg(feature = "lab")]
    pub fn numbers(&self) -> (u32, u32, u32, u32) {
        (self.first, self.last.wrapping_sub(self.first) & 0xFF_FFFF, self.fits(0), self.fits(CLOCKS.len() - 1))
    }

    /// What it is, as soon as that's known. `over`: nothing more is waited for.
    pub fn says(&self, over: bool) -> Option<Is> {
        let took = self.last.wrapping_sub(self.first) & 0xFF_FFFF;
        #[allow(unused_mut)]
        let (mut best, mut is) = (self.fits(0), Is::Digital);
        #[cfg(feature = "two")]
        {
            let two = self.fits(1);
            if two > best {
                (best, is) = (two, Is::Two);
            }
        }
        if took >= YES && best >= FITS || took >= ENOUGH && best >= PERHAPS {
            return Some(is);
        }
        let least = (took.saturating_sub(HOPES) / STEP).min(DOESNT);
        (over || best < least).then_some(if best >= PERHAPS { is } else { Is::Ordinary })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::p25::tests::{bytes, bytes_from, CLEAR, SIMULCAST, WEAK};

    /// What it says about these bytes from the `k`-th on, and after how many of them.
    fn asked(bytes: &[(u8, u32)], k: usize) -> Option<(Is, usize)> {
        let mut c = Check::NEW;
        bytes[k..].iter().enumerate().find_map(|(n, &(b, at))| {
            c.put(b, at);
            // The radio looks every ten milliseconds.
            (n % 15 == 14).then(|| c.says(n > 15 * 22)).flatten().map(|is| (is, n + 1))
        })
    }

    /// Wherever in a call it begins, simulcast's kind of Phase 1 is known within 40 ms, and the other within 160 nearly always.
    #[test]
    fn phase_one() {
        for (file, most, sure) in [(SIMULCAST, 75, 100), (CLEAR, 255, 85)] {
            let heard = bytes(file);
            let all: Vec<_> = (100..heard.len() - 400).step_by(97).map(|k| asked(&heard, k).unwrap()).collect();
            let right: Vec<_> = all.iter().filter(|a| a.0 == Is::Digital).collect();
            assert!(all.len() >= 30 && right.len() * 100 >= all.len() * sure, "{} of {}", right.len(), all.len());
            assert!(right.iter().all(|a| a.1 <= most), "{right:?}");
        }
    }

    /// The modem begins with any bit, and each one makes other bytes. The radio comes in 15 to 35 ms after a call began, if it was on the channel already: those are the bits from 190 to 440.
    #[test]
    fn from_every_bit() {
        for (file, bits, sure) in [(CLEAR, 190..440, 92), (CLEAR, 440..9_000, 99), (WEAK, 190..440, 66), (WEAK, 440..6_000, 88)] {
            let all: Vec<_> = bits.clone().step_by(3).map(|k| asked(&bytes_from(file, k), 0).unwrap().0 == Is::Digital).collect();
            let right = all.iter().filter(|&&is| is).count();
            assert!(right * 100 >= all.len() * sure, "{bits:?}: {right} of {}", all.len());
        }
    }

    #[test]
    #[cfg(feature = "two")]
    fn phase_two() {
        let (bytes, _) = crate::p25::two::tests::call();
        for k in (60..bytes.len() - 200).step_by(41) {
            assert!(matches!(asked(&bytes.iter().map(|&(b, at)| (b, at / MICRO)).collect::<Vec<_>>(), k), Some((Is::Two, n)) if n <= 60), "{k}");
        }
    }

    /// Changes that come whenever they like, as in a voice or in noise: it's an ordinary one, and mostly that's known after 60 ms. It's hardly ever taken for a digital one.
    #[test]
    fn ordinary() {
        let (mut r, mut wrong, mut late) = (7u32, 0, 0);
        let mut chance = || {
            r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            r >> 16
        };
        for _ in 0..500 {
            let (mut bytes, mut at) = (vec![], 0);
            while at < 200_000 {
                // Runs of three to thirty looks.
                let (mut b, mut n, mut looks) = (0u8, 0, 0);
                let mut side = chance() & 1;
                while n < 8 {
                    let run = 3 + chance() % 28;
                    for _ in 0..(run + 1) / 4 {
                        if n < 8 {
                            b = b << 1 | side as u8;
                            n += 1;
                        }
                    }
                    looks += run;
                    side ^= 1;
                }
                at += looks * SAMPLE as u32 / MICRO;
                bytes.push((b, at));
            }
            match asked(&bytes, 0) {
                Some((Is::Ordinary, n)) => late += (n > 120) as usize,
                other => wrong += other.is_some() as usize,
            }
        }
        assert!(wrong <= 5 && late < 150, "{wrong} wrong, {late} late");
    }

    /// Nothing comes, or always the same: then it says no when it's asked to.
    #[test]
    fn nothing() {
        let mut c = Check::NEW;
        assert_eq!((c.says(false), c.says(true)), (None, Some(Is::Ordinary)));
        for n in 0..400 {
            c.put(0xFF, n * 630);
        }
        assert_eq!(c.says(false), Some(Is::Ordinary));
        c.put(0, LOST);
        c.put(0x55, 700_000);
        assert_eq!(c.says(false), Some(Is::Ordinary));
    }
}
