//! The small net that has listened to people talk. Its weights come from `tools/p25_net.py`, in 32nds, a byte each. They're fetched from the memory chip together with everything else that's only
//! needed while somebody talks like this.

use super::voice::power;
use super::{of, to, weights};

/// Five gains and four finer ones of each of the six blocks, 256 for one.
pub const FINE: usize = 4;
pub const SIZES: usize = 5 + 6 * FINE;
/// This frame's and the ones expected, nine numbers about the whole, and the tones of both.
pub const TONES: usize = 2 * SIZES + 9;
pub const IN: usize = TONES + 24;
/// So many hidden units. For each its weights, then for all of them where they begin and what they count, and then the same for the six groups whose tone nobody has heard.
pub const HIDDEN: usize = 24;
const BEGIN: usize = HIDDEN * IN;
const COUNT: usize = BEGIN + 4 * HIDDEN;
const GROUPS: usize = COUNT + HIDDEN;
pub const WEIGHTS: usize = GROUPS + 6 * IN + 24;

/// Everything there is to see, weighed, and where that begins.
#[inline(never)]
fn all(x: &[i16; IN], mut at: usize, begin: usize) -> i32 {
    let w = weights();
    let mut sum = i32::from_le_bytes([of(w, begin), of(w, begin + 1), of(w, begin + 2), of(w, begin + 3)]);
    let mut i = 0;
    #[cfg(target_arch = "arm")]
    unsafe {
        // Four at a time: that's most of what there is to calculate. The processor multiplies and adds two pairs at once. Not `ldrd`: that needs places that can be divided by four.
        let (mut p, mut q) = (w.as_ptr().add(at), x.as_ptr());
        while i < IN / 4 {
            core::arch::asm!(
                "ldr {w}, [{p}], #4", "ldr {a}, [{q}], #4", "ldr {b}, [{q}], #4", "sxtb16 {e}, {w}", "sxtb16 {w}, {w}, ror #8", "pkhbt {o}, {e}, {w}, lsl #16", "pkhtb {e}, {w}, {e}, asr #16", "smlad {s}, {o}, {a}, {s}", "smlad {s}, {e}, {b}, {s}",
                w = out(reg) _, a = out(reg) _, b = out(reg) _, e = out(reg) _, o = out(reg) _, p = inout(reg) p, q = inout(reg) q, s = inout(reg) sum, options(nostack, readonly)
            );
            i += 1;
        }
        i *= 4;
        at += i;
    }
    while i < IN {
        sum += of(w, at) as i8 as i32 * of(x, i) as i32;
        at += 1;
        i += 1;
    }
    sum
}

/// What comes together in the h-th hidden unit.
#[inline(always)]
pub fn weigh(x: &[i16; IN], h: usize) -> i32 {
    all(x, h * IN, BEGIN + 4 * h)
}

/// One of the things to see is different by so much.
#[inline(never)]
pub fn push(sums: &mut [i32; HIDDEN], slot: usize, by: i16) {
    let mut h = 0;
    while h < HIDDEN {
        *to(sums, h) += of(weights(), h * IN + slot) as i8 as i32 * by as i32;
        h += 1;
    }
}

/// How much a frame sounds like speech behind the last one: 256 is one more in a logarithm.
#[inline(never)]
pub fn score(sums: &[i32; HIDDEN]) -> i32 {
    let (mut sum, mut h) = (0, 0);
    while h < HIDDEN {
        sum += of(weights(), COUNT + h) as i8 as i32 * (of(sums, h).max(0) >> 5);
        h += 1;
    }
    sum >> 5
}

/// Is this group a tone? Above zero: rather yes. The groups that nobody has heard are 0, 2, 5, 7, 9 and 11, for all others there's nothing to say.
#[inline(never)]
pub fn tone_like(x: &[i16; IN], group: usize) -> i32 {
    if 0b1010_1010_0101 >> group & 1 == 0 { 0 } else { all(x, GROUPS + group / 2 * IN, GROUPS + 6 * IN + group / 2 * 4) }
}

/// How likely something is that's better by so much, in 256ths.
#[inline(never)]
pub fn likely(gain: i32) -> i32 {
    // e to that power, with one being 2^16.
    let e = power(-(gain.abs() * 2_955 >> 8)) >> 14;
    let small = (e << 8) / (65_536 + e);
    if gain < 0 { small } else { 256 - small }
}
