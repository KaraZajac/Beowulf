//! A Phase 2 voice code word: from the signs the radio hears to the 49 bits of an AMBE+2 voice frame.
//!
//! Phase 2 sends each symbol as two bits, but the modem hears only the first, its sign ([signs.rs](signs)). A voice frame is 72 bits over 36 symbols, in four words: a Golay(24, 12) `c0`, a Golay(23, 12)
//! `c1` with a scrambler of `c0` laid over it, 11 raw bits `c2`, and 14 raw bits `c3`. The signs give 18 of `c0`'s 24, 11 of `c1`'s 23, 7 of `c2`'s 11, and none of `c3`.
//!
//! Eighteen bits are enough to get all twelve of `c0` back: six are missing, and Golay(24, 12) stands seven. Eleven bits of `c1` leave one question open: two words fit equally well, and they differ in seven bits
//! (`0xC75`). `c2` keeps its seven. What's missing of `c2` and `c3` the voice's tables have to average over. No errors can be mended once so much is gone, so it wants a strong signal.
//!
//! **The open question isn't answered here:** `decode` takes the word that ends with a zero, which is the wrong one half of the time, and `readings` gives both, for `two/half.rs` to choose. That costs a lot: 0.57 on the scale of understanding (STOI) instead of 0.69 if it's always
//! answered right, on a computer and with every sign right. Nothing uses this yet.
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
static D0: [u32; 12] = [2745, 3859, 3526, 1763, 2366, 1183, 2048, 1024, 512, 256, 128, 64];
/// `c1`'s twelve bits from its eleven heard ones (bits 0 to 10), the same way. Of the two answers that fit, it's the one whose last bit is zero.
static D1: [u16; 12] = [591, 1896, 1972, 986, 493, 697, 1811, 1478, 1763, 318, 1183, 0];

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

/// From the thirty-six signs (bit `k` is the `k`-th symbol's, 1 where it's below the middle) to the nine numbers of an AMBE+2 frame, `b[0]` to `b[8]`. The ones that weren't heard come out as zero, which is
/// what the averaged tables expect.
#[inline(never)]
pub fn decode(heard: u64) -> [u16; 9] {
    let (mut c0, mut c1, mut c2) = (0u32, 0u32, 0u32);
    let mut k = 0;
    while k < 36 {
        if heard >> k & 1 != 0 {
            let w = of(&WHERE, k);
            let (which, bit) = (w >> 5, w & 31);
            let one = 1u32 << bit;
            match which {
                0 => c0 |= one,
                1 => c1 |= one,
                _ => c2 |= one,
            }
        }
        k += 1;
    }
    let u0 = bits_from(&D0, c0 >> 6);
    let u1 = bits_from16(&D1, (c1 ^ scrambler(u0)) & 0x7FF);
    let u2 = c2 as u16;
    unpack(u0, u1, u2, 0)
}

/// The first word's six checks: a sign that's wrong in it shows. Over its eighteen heard bits, as `c0 >> 6` has them.
static CHECKS: [u32; 6] = [0x2_93E0, 0x3_DA10, 0x1_ED08, 0x0_F684, 0x0_7B42, 0x2_AE41];

/// Both answers to the open question, the nine numbers for each, and whether the first word is as it can be. With Phase 2's part (`two`).
#[inline(never)]
#[cfg_attr(all(target_arch = "arm", feature = "two"), link_section = ".extra13")]
pub fn readings(heard: u64) -> ([u16; 9], [u16; 9], bool) {
    let (mut c0, mut c1, mut c2) = (0u32, 0u32, 0u32);
    let mut k = 0;
    while k < 36 {
        if heard >> k & 1 != 0 {
            let w = of(&WHERE, k);
            let one = 1u32 << (w & 31);
            match w >> 5 {
                0 => c0 |= one,
                1 => c1 |= one,
                _ => c2 |= one,
            }
        }
        k += 1;
    }
    let mut whole = true;
    k = 0;
    while k < 6 {
        whole &= super::frames::ones(c0 >> 6 & of(&CHECKS, k)) & 1 == 0;
        k += 1;
    }
    let u0 = bits_from(&D0, c0 >> 6);
    let u1 = bits_from16(&D1, (c1 ^ scrambler(u0)) & 0x7FF);
    (unpack(u0, u1, c2 as u16, 0), unpack(u0, u1 ^ 0xC75, c2 as u16, 0), whole)
}

/// A twelve-bit value, each bit the parity of a row of the matrix over the heard bits.
#[inline(always)]
fn bits_from(rows: &[u32; 12], heard: u32) -> u16 {
    let mut u = 0u16;
    let mut i = 0;
    while i < 12 {
        u |= (((of(rows, i) & heard).count_ones() & 1) as u16) << (11 - i);
        i += 1;
    }
    u
}

#[inline(always)]
fn bits_from16(rows: &[u16; 12], heard: u32) -> u16 {
    let mut u = 0u16;
    let mut i = 0;
    while i < 12 {
        u |= (((of(rows, i) as u32 & heard).count_ones() & 1) as u16) << (11 - i);
        i += 1;
    }
    u
}

/// The nine numbers of the frame from the four words, as OP25's `unpack_b`.
#[inline(always)]
fn unpack(u0: u16, u1: u16, u2: u16, u3: u16) -> [u16; 9] {
    let (u0, u1, u2, u3) = (u0 as u32, u1 as u32, u2 as u32, u3 as u32);
    let b = [
        (u0 >> 5 & 0x78) + (u3 >> 9 & 0x7),
        (u0 >> 3 & 0x1e) + (u3 >> 13 & 0x1),
        (u0 << 1 & 0x1e) + (u3 >> 12 & 0x1),
        (u1 >> 3 & 0x1fe) + (u3 >> 8 & 0x1),
        (u1 << 3 & 0x78) + (u3 >> 5 & 0x7),
        (u2 >> 6 & 0x1e) + (u3 >> 4 & 0x1),
        (u2 >> 3 & 0x0e) + (u3 >> 3 & 0x1),
        (u2 & 0x0e) + (u3 >> 2 & 0x1),
        (u2 << 2 & 0x04) + (u3 & 0x3),
    ];
    let mut out = [0u16; 9];
    let mut i = 0;
    while i < 9 {
        *to(&mut out, i) = of(&b, i) as u16;
        i += 1;
    }
    out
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

    #[test]
    fn matches_the_math() {
        for (heard, want) in VECTORS {
            assert_eq!(decode(heard), want, "heard {heard:#011x}");
        }
    }

    // A frame of all zeros isn't all-zero signs: the scrambler lies over the second word. These are the signs of a real zero frame, and they have to give the zeros back.
    #[test]
    fn silence() {
        assert_eq!(decode(0x0002_8080a), [0; 9]);
    }
}
