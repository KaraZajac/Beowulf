//! From Phase 2's signs to its slots: where a round of twelve begins, which slot belongs to which of the two calls and what kind it is, and with the system's pattern taken off, the pieces of voice and what
//! says whether they're encrypted. After TIA-102.BBAC; `emu/p25_two.py` makes the same by the book, and OP25 understands that.
//!
//! A slot has 180 symbols. The first 20 say which one it is, or they're always the same (in slots 2, 3, 6, 7, 10 and 11). Then come four symbols that say what kind it is, one of them here and there between the
//! rest, and the rest has the pattern over it. Only the first bit of each symbol is heard, its sign, so the kind has no protection left: the order in which a call's slots come has to help.

use crate::p25::frames::ones;
use crate::p25::vcw::mark;
use crate::p25::{of, to};

pub const SLOT: u16 = 180;
pub const ROUND: u16 = 12 * SLOT;
/// The signs that begin slots 2, 3, 6, 7, 10 and 11, the first on top. The others begin with one of these, which says the slot, a count and one more bit: what each of those seven bits changes.
const SYNC: u32 = 0x1_21DF;
const PLACE: u32 = 0x2_1684;
static PLACE_ROWS: [u32; 7] = [0x0_4689, 0x0_2BF3, 0x0_ADC4, 0x2_0AB5, 0x1_21DF, 0x2_0B8B, 0x0_3312];
/// The signs of a slot's kind are at 20, 57, 142 and 179 (`hear`). Four pieces of voice, or two and the rest of what says how it's encrypted.
pub const FOUR: u8 = 0b0000;
pub const TWO: u8 = 0b0100;
/// The pieces of voice are at 21, 58, 106 and 143, 36 signs each (`hear`), and what says how it's encrypted from 94 on: 12 signs in a slot with four pieces, 84 in one with two.
const SAYS: u16 = 94;
/// A call in the clear says this there with two pieces, the first on top. (With four it's 0x800 in the first such slot of a round and nothing in the others.)
#[cfg_attr(target_arch = "arm", link_section = ".extra13")]
static CLEAR_TWO: [u32; 3] = [0x4960_8CE1, 0x2C13_6DE1, 0x37E9_1000];
/// So many of the 84 may be wrong for the clear, and from so many on it's certainly not.
const DOUBT: u32 = 12;
const NEVER: u32 = 30;
/// Not where a round is: nobody heard yet, or only where a slot begins.
const NONE: u16 = u16::MAX;
/// Which call is followed: nobody yet.
pub const NOBODY: u8 = 0xFF;
/// A sign is marked in its piece if the symbol clock is no surer of it than this (`Sign::sure`). One in six of them is wrong, and next to none of the others.
pub const UNSURE: u8 = 5;
/// So many slots of the call's own in a row without a voice, and it's over.
const GONE: u8 = 3;

/// The system's pattern, two bits for each symbol of a round: its register at the beginning, from the system's three numbers.
pub const fn seed(wacn: u32, system: u16, nac: u16) -> u64 {
    const JUMPS: [u32; 6] = [0, 4, 9, 15, 20, 34];
    let v = (wacn as u64 & 0xF_FFFF) << 24 | (system as u64 & 0xFFF) << 12 | nac as u64 & 0xFFF;
    let (mut r, mut i) = (0u64, 0);
    while i < 44 {
        if v >> i & 1 != 0 {
            let mut k = 0;
            while k < JUMPS.len() {
                if i >= JUMPS[k] {
                    r ^= 1 << (i - JUMPS[k]);
                }
                k += 1;
            }
        }
        i += 1;
    }
    r
}

/// Where the register's bits come back in.
const TAPS: u64 = 1 << 40 | 1 << 35 | 1 << 29 | 1 << 24 | 1 << 10 | 1;

/// The register two bits further, a symbol, and the first of the two bits that came out. The second one is in bit 42 before: the taps don't reach bit 43.
#[inline(always)]
fn twice(r: u64) -> (u64, u32) {
    let (a, b) = ((r >> 43) as u32 & 1, (r >> 42) as u32 & 1);
    let mut n = r << 2 & (1 << 44) - 1;
    if a != 0 {
        n ^= TAPS << 1;
    }
    if b != 0 {
        n ^= TAPS;
    }
    (n, a)
}

/// What a slot has said, once it's over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Said {
    Nothing,
    /// The slot of the call that's followed, with `many` pieces of voice in `pieces`.
    Voice,
    /// The call says whether it's in the clear.
    Open(bool),
    /// The call is over, or nothing is heard any more.
    Over,
    /// Only between `sign` and `hear`: this slot is over.
    Slot(u8),
}

pub struct Slots {
    /// The pattern's register at the beginning of a round. Without it, the pieces aren't given out.
    pub seed: u64,
    /// The last signs, the newest lowest.
    last: u32,
    /// Where in the round the next sign is, or NONE. While only where slots begin is known: in which symbol of a slot this one is (`edge`).
    at: u16,
    edge: u16,
    down: bool,
    /// The pattern's register for the next sign.
    mask: u64,
    misses: u8,
    pub call: u8,
    quiet: u8,
    /// This slot so far: its kind, its pieces, and the 84 signs from 94 on. Once it's over, `many` of its pieces are the call's, until the next slot begins.
    kind: u8,
    pub pieces: [u64; 4],
    says: [u32; 3],
    pub many: u8,
    /// A slot has just begun as it should.
    begun: bool,
}

impl Slots {
    /// For the system with this register (`seed`).
    pub const fn of(seed: u64) -> Slots {
        Slots { seed, ..Slots::NEW }
    }

    pub const NEW: Slots = Slots { seed: 0, last: 0, at: NONE, edge: NONE, down: false, mask: 0, misses: 0, call: NOBODY, quiet: 0, kind: 0, pieces: [0; 4], says: [0; 3], many: 0, begun: false };

    /// Nothing is known any more but the system.
    #[inline(always)]
    fn restart(&mut self) {
        (self.last, self.at, self.edge, self.down, self.mask, self.misses, self.call, self.quiet) = (0, NONE, NONE, false, 0, 0, NOBODY, 0);
    }

    /// Where a round begins is known.
    #[inline(always)]
    pub fn found(&self) -> bool {
        self.at != NONE
    }

    /// Whether a slot has begun as it should since the last sign: once, and then it says no again.
    #[inline(always)]
    pub fn begun(&mut self) -> bool {
        core::mem::take(&mut self.begun)
    }

    /// The signs that begin this slot, with the count and the one bit that nobody needs.
    #[inline(never)]
    fn begins(&self, slot: u16, w: u32) -> u32 {
        if slot % 4 >= 2 {
            return ones(w ^ SYNC);
        }
        let mut base = PLACE;
        if slot & 1 != 0 {
            base ^= of(&PLACE_ROWS, 5);
        }
        if slot >= 4 {
            base ^= of(&PLACE_ROWS, 2 + slot as usize / 4);
        }
        let mut best = 20;
        let mut v = 0;
        while v < 8 {
            let mut x = base;
            let mut i = 0;
            while i < 3 {
                if v >> i & 1 != 0 {
                    x ^= of(&PLACE_ROWS, i);
                }
                i += 1;
            }
            best = best.min(ones(w ^ x));
            v += 1;
        }
        best
    }

    /// Where the pattern is at symbol `at` of a round, from its beginning (symbol 10).
    #[inline(never)]
    fn place(&mut self, at: u16) {
        self.at = at;
        let mut r = self.seed;
        let mut n = (at + ROUND - 10) % ROUND;
        while n > 0 {
            r = twice(r).0;
            n -= 1;
        }
        self.mask = r;
    }

    /// One more sign, and how sure it is. At the end of a slot of the call that's followed, its pieces are in `pieces`. On the radio this is in the part with the rest of Phase 2, and only `sign` in the program.
    #[inline(always)]
    pub fn hear(&mut self, below: bool, sure: u8) -> Said {
        match self.sign(below, sure) {
            Said::Slot(slot) => self.over(slot),
            said => said,
        }
    }

    /// The sign's place: the pattern, the kind, the pieces and what says whether it's encrypted. `Slot` when one is over.
    #[inline(never)]
    fn sign(&mut self, below: bool, sure: u8) -> Said {
        self.last = self.last << 1 | below as u32;
        let w = self.last & 0xF_FFFF;
        if self.at == NONE {
            return self.seek(w);
        }
        let at = self.at;
        let (slot, p) = (at / SLOT, at % SLOT);
        // The pattern goes on in every symbol, from symbol 10 of a round on.
        if at == 10 {
            self.mask = self.seed;
        }
        let (r, a) = twice(self.mask);
        self.mask = r;
        self.at = (at + 1) % ROUND;
        let sign = below ^ self.down;
        if p == 19 {
            // Is this slot's beginning as it should be?
            let wrong = self.begins(slot, if self.down { !w & 0xF_FFFF } else { w });
            self.misses = if wrong <= 4 { 0 } else { self.misses + 1 };
            self.begun = wrong <= 4;
            (self.kind, self.pieces, self.says, self.many) = (0, [0; 4], [0; 3], 0);
            if self.misses >= 3 {
                self.restart();
                return Said::Over;
            }
            return Said::Nothing;
        }
        if p < 20 {
            return Said::Nothing;
        }
        if matches!(p, 20 | 57 | 142 | 179) {
            self.kind = self.kind << 1 | sign as u8;
        } else {
            let x = sign as u32 ^ a;
            // The first sign of a piece is its lowest bit, and those that aren't certain are marked above the signs.
            let (j, k) = match p {
                21..=56 => (0, p - 21),
                58..=93 => (1, p - 58),
                106..=141 => (2, p - 106),
                143..=178 => (3, p - 143),
                _ => (0, 64),
            };
            if k < 36 {
                *to(&mut self.pieces, j) |= (x as u64) << k | if sure <= UNSURE { mark(k as u32) } else { 0 };
            }
            if p >= SAYS {
                let k = (p - SAYS - (p > 142) as u16) as usize;
                *to(&mut self.says, k / 32) |= x << (31 - k % 32);
            }
        }
        if p < SLOT - 1 {
            return Said::Nothing;
        }
        Said::Slot(slot as u8)
    }

    /// A slot is over: whose it was, what kind, and what it said.
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    fn over(&mut self, slot: u8) -> Said {
        // Slots 10 and 11 belong to the calls the other way round, and have no voice.
        let whose = if slot >= 10 { 11 - slot } else { slot & 1 };
        let voice = slot < 10 && (self.kind == FOUR || self.kind == TWO);
        if self.call == NOBODY && voice {
            self.call = whose;
        }
        if whose != self.call || slot >= 10 {
            return Said::Nothing;
        }
        if !voice {
            self.quiet += 1;
            if self.quiet >= GONE {
                (self.call, self.quiet) = (NOBODY, 0);
                return Said::Over;
            }
            return Said::Nothing;
        }
        self.quiet = 0;
        if self.seed == 0 {
            return Said::Nothing;
        }
        // The last of a round's voice slots has two pieces and says whether it's in the clear, the others four. That's known from where it is: its four signs alone could be wrong, and a slot with
        // four would say that it's encrypted then.
        if slot >= 8 {
            // All 84 say whether it's in the clear.
            let wrong = ones(of(&self.says, 0) ^ of(&CLEAR_TWO, 0)) + ones(of(&self.says, 1) ^ of(&CLEAR_TWO, 1)) + ones((of(&self.says, 2) ^ of(&CLEAR_TWO, 2)) & 0xFFFF_F000);
            self.many = 2;
            if wrong <= DOUBT || wrong >= NEVER {
                return Said::Open(wrong <= DOUBT);
            }
            return Said::Voice;
        }
        self.many = 4;
        Said::Voice
    }

    /// Where do slots begin? First where the same 20 signs come, either way up: that's slot 2, 3, 6, 7, 10 or 11. Then, at the beginning of the next ones, which slot it is.
    #[inline(never)]
    fn seek(&mut self, w: u32) -> Said {
        if self.edge == NONE {
            let wrong = ones(w ^ SYNC);
            if wrong <= 2 || wrong >= 18 {
                (self.edge, self.down) = (19, wrong >= 18);
            }
            return Said::Nothing;
        }
        self.edge += 1;
        if self.edge < SLOT + 19 {
            return Said::Nothing;
        }
        self.edge = 19;
        let w = if self.down { !w & 0xF_FFFF } else { w };
        if ones(w ^ SYNC) <= 2 {
            return Said::Nothing;
        }
        let mut slot = 0;
        while slot < 10 {
            if slot % 4 < 2 && self.begins(slot, w) <= 2 {
                self.place(slot * SLOT + 20);
                return Said::Nothing;
            }
            slot += 1;
        }
        // Neither: it was nothing.
        self.edge = NONE;
        Said::Nothing
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::p25::two::tests::{slots_of, CALL, SECRET};

    /// The voice of `emu/moon2.p25`: 49 bits for each 20 milliseconds, in 7 bytes.
    pub const MOON: &[u8] = include_bytes!("../../../../emu/moon2.p25");

    /// A coder's 49 bits as the nine numbers of a frame, and what of them the radio hears: the first word whole, the second up to its last bit, and seven of the third's eleven.
    pub fn heard(f: &[u8]) -> [u16; 9] {
        let bit = |i: usize| (f[i / 8] >> (7 - i % 8) & 1) as u16;
        static WHERE: [&[usize]; 9] = [&[0, 1, 2, 3, 37, 38, 39], &[4, 5, 6, 7, 35], &[8, 9, 10, 11, 36], &[12, 13, 14, 15, 16, 17, 18, 19, 40], &[20, 21, 22, 23, 41, 42, 43], &[24, 25, 26, 27, 44], &[28, 29, 30, 45], &[31, 32, 33, 46], &[34, 47, 48]];
        let b: Vec<u16> = WHERE.iter().map(|w| w.iter().fold(0, |v, &i| v << 1 | bit(i))).collect();
        [b[0] & 0x78, b[1] & 0x1E, b[2] & 0x1E, b[3] & 0x1FE, b[4] & 0x78, b[5] & 0x1E, b[6] & 0x0E, 0, 0]
    }

    #[test]
    fn pieces_of_a_call() {
        let (pieces, open, over) = slots_of(CALL);
        let sent: Vec<[u16; 9]> = MOON.chunks_exact(7).take(126).map(heard).collect();
        assert!(pieces.len() >= 112 && pieces.len() <= 126, "{} pieces", pieces.len());
        // The first word comes whole, and the other two, but the second's last bit, which the radio doesn't hear.
        let got: Vec<[u16; 9]> = pieces.iter().map(|&p| crate::p25::vcw::words(p).unwrap()).map(|h| h.numbers(h.u1)).collect();
        let k = sent.len() - got.len();
        let right = got.iter().zip(&sent[k..]).filter(|(g, s)| g[0] == s[0] && g[1] == s[1] && g[2] == s[2] && g[5] == s[5] && g[6] == s[6]).count();
        assert!(right >= got.len() - 2, "{right} of {} pieces right", got.len());
        assert!(open.iter().all(|&c| c) && open.len() >= 5, "{open:?}");
        assert_eq!(over, 1, "the call is over once");
    }

    /// An encrypted call says so in every round, and never that it's in the clear.
    #[test]
    fn encrypted_stays_closed() {
        let (pieces, open, _) = slots_of(SECRET);
        assert!(pieces.len() > 30, "{} pieces", pieces.len());
        assert!(!open.is_empty() && open.iter().all(|&c| !c), "{open:?}");
    }
}
