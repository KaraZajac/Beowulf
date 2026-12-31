//! A Phase 2 voice code word: from the signs the radio hears to the 49 bits of an AMBE+2 voice frame.
//!
//! Phase 2 sends each symbol as two bits, but the modem hears only the first, its sign ([signs.rs](signs)). A voice frame is 72 bits over 36 symbols, in four words: a Golay(24, 12) `c0`, a Golay(23, 12)
//! `c1` with a scrambler of `c0` laid over it, 11 raw bits `c2`, and 14 raw bits `c3`. The signs give 18 of `c0`'s 24, 11 of `c1`'s 23, 7 of `c2`'s 11, and none of `c3`.
//!
//! Eighteen bits are enough to get all twelve of `c0` back, and there are six to spare: a sign that's wrong shows, and which one it is, too, since each of them changes the six checks in its own way (`mend`). That's what
//! counts most, because the wrong ones are nearly always those that the symbol clock wasn't sure of. Without that, a piece in twenty was lost on a strong signal, and a piece in three on a weak one (at 16 dB).
//!
//! Eleven bits of `c1` leave one question open: two words fit equally well, and they differ in seven bits (`OPEN`). Nor can they say whether one of them is wrong. `two/half.rs` chooses. `c2` keeps its seven. What's
//! missing of `c2` and `c3` the voice's tables have to average over.
//!
//! The order of the bits, the scrambler and the nine numbers are those of OP25's `p25p2_vf.cc` (GPL-3.0). The matrices below were worked out from its codes and are checked in `tests`.

use super::{of, to};

/// For each of the 36 heard symbols, in the order they come, which word its sign belongs to (0 = `c0`, 1 = `c1`, 2 = `c2`) and which bit of that word. From OP25's interleaving, the odd halves dropped.
static WHERE: [u8; 36] = [
    0 << 5 | 23, 1 << 5 | 10, 0 << 5 | 22, 1 << 5 | 9, 0 << 5 | 21, 1 << 5 | 8, 0 << 5 | 20, 1 << 5 | 7, 0 << 5 | 19, 1 << 5 | 6, 0 << 5 | 18, 1 << 5 | 5,
    0 << 5 | 17, 1 << 5 | 4, 0 << 5 | 16, 1 << 5 | 3, 0 << 5 | 15, 1 << 5 | 2, 0 << 5 | 14, 1 << 5 | 1, 0 << 5 | 13, 1 << 5 | 0, 0 << 5 | 12, 2 << 5 | 10,
    0 << 5 | 11, 2 << 5 | 9, 0 << 5 | 10, 2 << 5 | 8, 0 << 5 | 9, 2 << 5 | 7, 0 << 5 | 8, 2 << 5 | 6, 0 << 5 | 7, 2 << 5 | 5, 0 << 5 | 6, 2 << 5 | 4,
];

/// `c0`'s twelve bits from its eighteen heard ones (bits 6 to 23): row `i` is which of them, lowest first, together make bit `11 - i`. Over the field of two: a parity.
const D0: [u32; 12] = [2745, 3859, 3526, 1763, 2366, 1183, 2048, 1024, 512, 256, 128, 64];
/// `c1`'s twelve bits from its eleven heard ones (bits 0 to 10), the same way. Of the two answers that fit, it's the one whose last bit is zero.
const D1: [u32; 12] = [591, 1896, 1972, 986, 493, 697, 1811, 1478, 1763, 318, 1183, 0];
/// Both in one table: `c1`'s from bit 18 on, above `c0`'s.
static ROWS: [u32; 12] = {
    let mut r = [0; 12];
    let mut i = 0;
    while i < 12 {
        r[i] = D0[i] | D1[i] << 18;
        i += 1;
    }
    r
};

/// The scrambler laid over `c1`: 23 bits from `c0`'s twelve, by the same rule a transmitter uses (OP25). Only the low eleven are wanted, where `c1` is heard.
#[inline(always)]
fn scrambler(u0: u16) -> u32 {
    let mut pr = 16 * u0 as u32;
    let mut m = 0u32;
    let mut n = 0;
    while n < 23 {
        pr = (173 * pr + 13849) % 65536;
        m = m << 1 | (pr >> 15 & 1);
        n += 1;
    }
    m
}

/// The first word's six checks: a sign that's wrong in it shows. Over its eighteen heard bits, as `c0 >> 6` has them.
static CHECKS: [u32; 6] = [0x2_93E0, 0x3_DA10, 0x1_ED08, 0x0_F684, 0x0_7B42, 0x2_AE41];

/// The two answers to the open question differ in these bits of the second word.
pub const OPEN: u16 = 0xC75;

/// In a piece's 64 bits, its 36 signs are the lower ones. Above them stands which of them weren't certain: all eighteen of the first word, and ten of the second word's eleven. Where that is for symbol `k`, or 0.
#[inline(always)]
pub const fn mark(k: u32) -> u64 {
    match (k & 1, k / 2) {
        (0, i) => 1 << (53 - i),
        (_, i) if i < 10 => 1 << (63 - i),
        _ => 0,
    }
}

/// What a piece's signs say: the first word, mended if it had to be, the second as it was heard, and the third. `unsure` are the second one's signs that weren't certain, each at its place in that word.
pub struct Heard {
    u0: u16,
    pub u1: u16,
    u2: u16,
    pub unsure: u16,
}

impl Heard {
    /// The nine numbers of an AMBE+2 frame, `b[0]` to `b[8]`, if the second word is `u1`. What wasn't heard is zero, and that's what the averaged tables expect.
    #[inline(never)]
    pub fn numbers(&self, u1: u16) -> [u16; 9] {
        unpack(self.u0, u1, self.u2, 0)
    }
}

/// What the second word would be the other way round if its heard sign number `j` were (0 to 10).
#[inline(always)]
pub fn turned(j: u32) -> u16 {
    parities(&ROWS, 1 << (18 + j))
}

/// From a piece's signs (bit `k` is the `k`-th symbol's, 1 where it's below the middle) and marks to its words. None if the first one is too damaged: then nothing of the piece is worth anything.
#[inline(never)]
pub fn words(piece: u64) -> Option<Heard> {
    let (mut c, mut h, mut k) = ([0u32; 3], piece, 0);
    while k < 36 {
        if h & 1 != 0 {
            let w = of(&WHERE, k);
            *to(&mut c, (w >> 5) as usize) |= 1 << (w & 31);
        }
        h >>= 1;
        k += 1;
    }
    let u0 = parities(&ROWS, mend(c[0] >> 6, (piece >> 36) as u32 & 0x3_FFFF)?);
    let u1 = parities(&ROWS, ((c[1] ^ scrambler(u0)) & 0x7FF) << 18);
    Some(Heard { u0, u1, u2: c[2] as u16, unsure: (piece >> 54) as u16 * 2 })
}

/// The first word's heard bits, put right. If one of them alone can be what's wrong it is, unless two that weren't certain can be, too, and it was. Two only if there's no doubt which. If too many weren't certain, it's
/// noise, and nothing is mended: one word in three would become a good one.
#[inline(never)]
fn mend(h: u32, unsure: u32) -> Option<u32> {
    let wrong = parities(&CHECKS, h);
    if wrong == 0 {
        return Some(h);
    }
    if unsure.count_ones() > 9 {
        return None;
    }
    let (mut one, mut two, mut many, mut i) = (0, 0, 0, 0);
    while i < 18 {
        let a = parities(&CHECKS, 1 << i);
        if a == wrong {
            one = 1 << i;
        }
        let mut j = 0;
        while j < i {
            let pair = 1 << i | 1 << j;
            if unsure & pair == pair && a ^ parities(&CHECKS, 1 << j) == wrong {
                (two, many) = (pair, many + 1);
            }
            j += 1;
        }
        i += 1;
    }
    let by = if one != 0 && (one & unsure != 0 || many == 0) { one } else if many == 1 { two } else { 0 };
    (by != 0).then_some(h ^ by)
}

/// A bit for each row of a matrix, the first on top: the parity of the heard bits that the row picks. For the twelve bits of a word, and for the six checks.
#[inline(never)]
fn parities(rows: &[u32], heard: u32) -> u16 {
    let mut u = 0u16;
    let mut i = 0;
    while i < rows.len() {
        u = u << 1 | ((of(rows, i) & heard).count_ones() & 1) as u16;
        i += 1;
    }
    u
}

/// The nine numbers of the frame from the four words, as OP25's `unpack_b`.
#[inline(always)]
fn unpack(u0: u16, u1: u16, u2: u16, u3: u16) -> [u16; 9] {
    [
        (u0 >> 5 & 0x78) + (u3 >> 9 & 0x7),
        (u0 >> 3 & 0x1e) + (u3 >> 13 & 0x1),
        (u0 << 1 & 0x1e) + (u3 >> 12 & 0x1),
        (u1 >> 3 & 0x1fe) + (u3 >> 8 & 0x1),
        (u1 << 3 & 0x78) + (u3 >> 5 & 0x7),
        (u2 >> 6 & 0x1e) + (u3 >> 4 & 0x1),
        (u2 >> 3 & 0x0e) + (u3 >> 3 & 0x1),
        (u2 & 0x0e) + (u3 >> 2 & 0x1),
        (u2 << 2 & 0x04) + (u3 & 0x3),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    // (heard signs as 36 bits, the nine numbers that come out) from p2math/emit.py, which proves the matrices.
    static VECTORS: [(u64, [u16; 9]); 6] = [
        (0xb_ddbf_ea77, [120, 2, 28, 320, 0, 20, 14, 0, 0]),
        (0x6_36a2_84e9, [72, 8, 0, 2, 96, 26, 4, 0, 0]),
        (0x4_c350_150a, [0, 28, 6, 278, 64, 8, 8, 0, 0]),
        (0xe_ea13_e3bf, [112, 18, 20, 396, 0, 14, 14, 0, 0]),
        (0xf_a131_c23a, [16, 2, 20, 408, 0, 2, 14, 0, 0]),
        (0xb_370a_4247, [104, 2, 0, 276, 96, 10, 6, 0, 0]),
    ];

    fn numbers(piece: u64) -> [u16; 9] {
        let h = words(piece).unwrap();
        h.numbers(h.u1)
    }

    #[test]
    fn matches_the_math() {
        for (heard, want) in VECTORS {
            assert_eq!(numbers(heard), want, "heard {heard:#011x}");
        }
    }

    // A frame of all zeros isn't all-zero signs: the scrambler lies over the second word. These are the signs of a real zero frame, and they have to give the zeros back.
    #[test]
    fn silence() {
        assert_eq!(numbers(0x0002_8080a), [0; 9]);
    }

    /// The first word's signs are every second one. Any of them alone may be wrong, whether it's marked or not. Of two, both have to be marked, and others may be, too: most of them come out right, the rest is lost, and next to
    /// none is taken for something else.
    #[test]
    fn mended() {
        let (mut right, mut lost, mut wrong) = (0, 0, 0);
        for (heard, want) in VECTORS {
            for a in 0..18 {
                let one = heard ^ 1 << (2 * a);
                assert_eq!(numbers(one), want);
                assert_eq!(numbers(one | mark(2 * a)), want);
                for b in 0..a {
                    let marks = mark(2 * a) | mark(2 * b) | mark((2 * a + 14) % 36);
                    match words(one ^ 1 << (2 * b) | marks) {
                        Some(h) if h.numbers(h.u1) == want => right += 1,
                        Some(_) => wrong += 1,
                        None => lost += 1,
                    }
                }
            }
        }
        assert!(right > 850 && wrong < 30, "{right} right, {lost} lost, {wrong} wrong");
        // Noise: nothing's certain, and only what's whole by chance goes through, one in 64.
        let (mut r, mut through) = (1u64, 0);
        for _ in 0..20_000 {
            r = r.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            through += words(r >> 28 | 0x7FF << 40).is_some() as usize;
        }
        assert!(through < 450, "{through} of 20,000");
    }

    /// Every sign's mark has a place of its own, but for the second word's last sign.
    #[test]
    fn marks() {
        let all = (0..36).fold(0u64, |m, k| {
            assert!(m & mark(k) == 0 && (mark(k) != 0) == (k % 2 == 0 || k < 20), "{k}");
            m | mark(k)
        });
        assert_eq!(all, 0xFFFF_FFF0_0000_0000);
        for j in 1..11 {
            assert_eq!(words(VECTORS[0].0 | mark(2 * (10 - j) + 1)).unwrap().unsure, 1 << j);
        }
    }
}
