//! From the bytes of the radio chip's modem to the signs of P25's symbols.
//!
//! The chip believes that its crystal is a slower one, so everything digital in it runs twice as fast. Its modem then looks at the received signal 50,781.25 times a second. At each change of side it
//! begins to count anew: the first bit comes three samples later, and then one after every four. Each bit is the side of seven samples added up, and shows what was heard some nine samples before.
//! (Measured on a real radio, 2026-12-29.) So a run of equal bits says how long the signal stayed on one side, but for up to three samples. When a byte is ready tells the rest.
//!
//! What comes out is the sign of each symbol, the first of its two bits. How far it is to the next change says how sure that is.

use super::{of, some, to};

/// All times are in 1/39 of a microsecond: then a sample is 768 of them, and one of P25's 4,800 symbols a second 8,125.
pub const MICRO: u32 = 39;
pub const SAMPLE: i32 = 768;
pub const SYMBOL: i32 = 8_125;
/// Phase 2 sends 6,000 symbols a second, so one is shorter. The modem looks just as often: only the clock changes. Nothing uses that yet, so it's only there with `--features two`.
#[cfg(feature = "two")]
pub const SYMBOL_TWO: i32 = 6_500;
/// A byte has eight bits, so at most eight runs end in it.
const RUNS: usize = 8;

/// What was heard of a symbol.
#[derive(Clone, Copy)]
pub struct Sign {
    pub below: bool,
    /// How far away the next change is, from 0 to 15 thirds of a sample. 0 is a guess.
    pub sure: u8,
    /// How far it reaches beyond its own time, in twelfths of a sample: a strong symbol does that beside a weak one of the other side.
    pub reach: i8,
}

#[derive(Clone)]
pub struct Signs {
    /// The run that symbols are read from right now: when it begins and ends, and its side.
    from: u32,
    until: u32,
    below: bool,
    /// The runs behind it up to the next change that's timed exactly: how many bits each one has, which one comes next, how many there are, and what each has left of the time.
    runs: [u8; RUNS],
    k: u8,
    many: u8,
    left: i32,
    /// That change: the mean of what each byte since then has said about it, and how many have. Then the run behind it, which still goes on: its side, and its bits so far.
    next: u32,
    said: u8,
    side: bool,
    long: u8,
    /// The middle of the next symbol, and how many changes have told where that is.
    middle: u32,
    sure: u8,
    /// Somebody is heard. Before that it follows every change quickly: most of them are noise, and then suddenly somebody begins.
    pub calm: bool,
    /// How much the two clocks are apart, in 1/32,768 of a time unit for each symbol, and what's left of that.
    drift: i32,
    rest: i32,
    /// How long a symbol is, in the measure of the times: `SYMBOL` for Phase 1, `SYMBOL_TWO` for Phase 2.
    #[cfg(feature = "two")]
    symbol: i32,
}

impl Signs {
    /// For Phase 2.
    #[cfg(feature = "two")]
    pub const TWO: Signs = Signs { symbol: SYMBOL_TWO, ..Signs::NEW };

    pub const NEW: Signs = Signs { from: 0, until: 0, below: false, runs: [0; RUNS], k: 0, many: 0, left: 0, next: 0, said: 0, side: false, long: 0, middle: 0, sure: 0, calm: false, drift: 0, rest: 0, #[cfg(feature = "two")] symbol: SYMBOL };

    /// Which kind to listen for: Phase 1 (`SYMBOL`) or Phase 2 (`SYMBOL_TWO`). The clock is sought afresh, so only call it when nobody is heard.
    #[cfg(feature = "two")]
    #[inline(always)]
    pub fn rate(&mut self, symbol: i32) {
        self.symbol = symbol;
        (self.sure, self.drift, self.rest) = (0, 0, 0);
    }

    #[inline(always)]
    fn symbol(&self) -> i32 {
        #[cfg(feature = "two")]
        return self.symbol;
        #[cfg(not(feature = "two"))]
        SYMBOL
    }

    /// A byte is missing, or the modem has begun anew: what comes next doesn't follow from what was there. The clock goes on.
    #[inline(always)]
    pub fn lost(&mut self) {
        (self.long, self.said) = (0, 0);
    }

    /// A byte, its first bit on top, and when it was ready. After that, `next` has to be asked until there's nothing more.
    #[inline(never)]
    pub fn hear(&mut self, byte: u8, at: u32) {
        let (mut ended, mut n, mut i) = ([0u8; RUNS], 0, 8);
        while i > 0 {
            i -= 1;
            let below = byte >> i & 1 != 0;
            if self.long > 0 && below != self.side {
                *to(&mut ended, n) = self.long;
                n += 1;
                self.long = 0;
            }
            self.side = below;
            self.long = self.long.saturating_add(1);
        }
        // When the run that goes on has begun.
        let began = at.wrapping_sub(((4 * self.long as i32 - 1) * SAMPLE) as u32);
        if n > 0 || self.said == 0 {
            if self.said > 0 {
                // Now nothing more is said about the last exact change. Between it and the one before, each run has left up to three samples. Nobody knows which, so all of them have left the same.
                let (mut bits, mut j) = (0, 0);
                while j < n {
                    bits += of(&ended, j) as i32;
                    j += 1;
                }
                let next = began;
                let time = next.wrapping_sub(self.next) as i32 - 4 * SAMPLE * bits;
                self.left = time.clamp(0, 3 * SAMPLE * n as i32) / some(n) as i32;
                (self.from, self.until, self.runs, self.k, self.many) = (self.next, self.next, ended, 0, n as u8);
                // The runs take turns, and behind the last of them is the side that goes on.
                self.below = self.side ^ (n & 1 == 0);
                self.follow(self.next);
            } else {
                // Nobody knows what was before this.
                (self.from, self.until, self.k, self.many) = (began, began, 0, 0);
            }
            (self.next, self.said) = (began, 0);
        }
        if self.said < 4 {
            self.said += 1;
            self.next = self.next.wrapping_add((began.wrapping_sub(self.next) as i32 / some(self.said as usize) as i32) as u32);
        }
    }

    /// The next symbol, if there's enough to know it.
    #[inline(never)]
    pub fn next(&mut self) -> Option<Sign> {
        while self.middle.wrapping_sub(self.until) as i32 >= 0 {
            if self.k == self.many {
                return None;
            }
            self.from = self.until;
            self.below = !self.below;
            self.until = self.until.wrapping_add((4 * SAMPLE * of(&self.runs, self.k as usize) as i32 + self.left) as u32);
            self.k += 1;
        }
        let (a, b) = (self.middle.wrapping_sub(self.from) as i32, self.until.wrapping_sub(self.middle) as i32);
        let symbol = self.symbol();
        self.rest += self.drift;
        self.middle = self.middle.wrapping_add((symbol + (self.rest >> 15)) as u32);
        self.rest &= 0x7FFF;
        if a < 0 {
            // If it's only a little, the clock was put back, and it was in the run before this one. If it's more, something is missing, and nobody knows. It must not look as if the signal had stood still: that's
            // how a frame begins which says that nothing is encrypted. So it's the one as often as the other.
            let missing = a < -symbol && self.middle >> 7 & 1 != 0;
            return Some(Sign { below: self.below == missing, sure: 0, reach: 0 });
        }
        let reach = |d: i32| if d < symbol { d - symbol / 2 } else { 0 };
        Some(Sign { below: self.below, sure: (a.min(b) >> 8).min(15) as u8, reach: (reach(a) + reach(b) >> 6) as i8 })
    }

    /// The changes lie around the borders between the symbols. The first ones say more, the later ones only a little each.
    #[inline(always)]
    fn follow(&mut self, change: u32) {
        let symbol = self.symbol();
        let mut e = (change.wrapping_sub(self.middle) as i32 + symbol / 2) % symbol;
        if e < -symbol / 2 {
            e += symbol;
        }
        if e >= symbol / 2 {
            e -= symbol;
        }
        self.middle = self.middle.wrapping_add((e >> (1 + self.sure / 8)) as u32);
        if self.sure < if self.calm { 40 } else { 16 } {
            self.sure += 1;
        } else if self.calm {
            self.drift = (self.drift + e).clamp(-60_000, 60_000);
        } else {
            self.sure = 16;
        }
    }
}
