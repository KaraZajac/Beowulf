//! Phase 2's voice from what the radio hears of it: AMBE+2 at half rate, 49 bits for every 20 milliseconds. A piece's 36 signs give the first word whole, the second but for one question, and seven bits of the
//! third; for the rest, the tables have the mean of what it could be (`tables.bin`, made from mbelib's by `tools/p25_two_tables.py`). It's said with the radio's own voice (`voice.rs`).
//!
//! As mbelib's decoder does it (`mbe_decodeAmbe2450Parms`), but in whole numbers, with logarithms in 2048ths of a power of two. Where the low bits of the pitch aren't heard, it stays where it was, as far as
//! the heard ones let it.

use crate::p25::voice::{cosine, mul, power, Voice, MOST};
use crate::p25::{of, some, to};

use super::{net, tables};

const PITCH: usize = 0;
const BANDS: usize = 60;
const GAIN: usize = 76;
const P24: usize = 108;
const P58: usize = 876;
static HIGHER: [usize; 4] = [940, 1_004, 1_036, 1_040];
const BLOCKS: usize = 1_044;
const HALF_LOG: usize = 1_236;
/// From this pitch on, the piece isn't a voice: silence, a tone, or nothing heard.
pub const NO_VOICE: u16 = 120;
/// How much of the last piece's strengths stays in this one: 0.65.
const STAYS: i32 = 1_331;
/// One over twice the root of two, × 2^30.
const DIAGONAL: i32 = 379_625_062;
/// The radio's voice is two powers of two below mbelib's: as loud as Phase 1's then.
const LEVEL: i32 = -4_096;
/// What the net sees, how many units it has, and their weights (`tools/p25_two_net.py`).
pub const IN: usize = 33;
const UNITS: usize = 16;

#[inline(always)]
fn byte(i: usize) -> i32 {
    of(tables(), i) as i8 as i32
}

#[inline(always)]
fn word(i: usize) -> i32 {
    i16::from_le_bytes([of(tables(), i), of(tables(), i + 1)]) as i32
}

/// Two to the power of x / 2048, in 256ths, for x up to 6 × 2048.
#[inline(never)]
#[cfg_attr(target_arch = "arm", link_section = ".extra13")]
fn exp2(x: i32) -> i32 {
    let n = x + 2_047 >> 11;
    (power(x - (n << 11)) >> 22) << n
}

/// The eight sums that the first strengths stand for: what the coder's 3 + 4 numbers say, turned back (2048ths).
#[inline(never)]
#[cfg_attr(target_arch = "arm", link_section = ".extra13")]
fn eight(b: &[u16; 9]) -> [i32; 8] {
    let mut g = [0i32; 8];
    let mut i = 0;
    while i < 3 {
        *to(&mut g, 1 + i) = byte(P24 + 3 * (of(b, 3) as usize >> 1) + i) * 32;
        i += 1;
    }
    i = 0;
    while i < 4 {
        *to(&mut g, 4 + i) = byte(P58 + 4 * (of(b, 4) as usize >> 3) + i) * 32;
        i += 1;
    }
    let mut r = [0i32; 8];
    i = 0;
    while i < 8 {
        let (mut s, mut m) = (0, 1);
        while m < 8 {
            s += mul(of(&g, m) << 3, cosine(((m * (2 * i + 1)) as u32) << 27));
            m += 1;
        }
        *to(&mut r, i) = s;
        i += 1;
    }
    r
}

/// The strengths of `many` harmonics as the piece says them, without what comes from the one before, and without their mean (2048ths).
#[inline(never)]
#[cfg_attr(target_arch = "arm", link_section = ".extra13")]
fn shape(b: &[u16; 9], many: usize, t: &mut [i32; MOST]) {
    let r = eight(b);
    let (mut at, mut sum, mut i) = (0, 0, 0);
    while i < 4 {
        let long = of(tables(), BLOCKS + 4 * (many - 9) + i) as usize;
        let mut c = [0i32; 6];
        c[0] = of(&r, 2 * i) + of(&r, 2 * i + 1) >> 1;
        c[1] = mul(of(&r, 2 * i) - of(&r, 2 * i + 1) << 2, DIAGONAL);
        let row = match i {
            0 => of(b, 5) as usize >> 1,
            1 => of(b, 6) as usize >> 1,
            _ => 0,
        };
        let mut k = 0;
        while k < 4 {
            *to(&mut c, 2 + k) = byte(of(&HIGHER, i) + 4 * row + k) * 32;
            k += 1;
        }
        let turn = (1u32 << 30) / some(long) as u32;
        let mut j = 0;
        while j < long {
            let (mut s, mut k) = (c[0], 1);
            while k < long.min(6) {
                s += mul(of(&c, k) << 3, cosine(((k * (2 * j + 1)) as u32).wrapping_mul(turn)));
                k += 1;
            }
            *to(t, at) = s;
            sum += s;
            at += 1;
            j += 1;
        }
        i += 1;
    }
    let mean = sum / some(many) as i32;
    i = 0;
    while i < many {
        *to(t, i) -= mean;
        i += 1;
    }
}

/// The voice so far.
#[derive(Clone)]
pub struct Half {
    /// The logarithm of each harmonic's strength in the last piece (2048ths), and how many there were.
    prev: [i16; MOST],
    many: usize,
    /// The gain of the last piece, and its pitch (the logarithm of how many times a sample it goes round, 2048ths).
    gain: i32,
    pitch: i32,
    /// The last piece's first seven strengths, as the coder sent them (64ths): for the net.
    last: [i16; 7],
}

impl Half {
    pub const NEW: Half = Half { prev: [2_048; MOST], many: 30, gain: 0, pitch: -11_000, last: [0; 7] };

    /// The pitch as far as the heard bits let it be, and from it: how many harmonics, `voice.rs`'s height, and how far apart the harmonics are in 32nds of the bands (256ths).
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    fn sizes(&self, b0: u16) -> (i32, usize, usize, i32) {
        let g = 4 * (b0 as usize >> 3);
        let pitch = self.pitch.clamp(word(PITCH + g), word(PITCH + g + 2));
        let many = ((exp2(-2_048 - pitch) + 128 >> 8) * 9_254 / 10_000).clamp(9, MOST as i32) as usize;
        let height = (exp2(2_048 - pitch) - 9_984 >> 8).clamp(0, 207) as usize;
        (pitch, many, height, exp2(pitch + 4 * 2_048))
    }

    /// What the last piece makes likely for `many` harmonics, without its mean (2048ths).
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    fn around(&self, many: usize, e: &mut [i32; MOST]) {
        let (lp, mut sum, mut l) = (self.many, 0, 1);
        let at = |k: usize| of(&self.prev, k.clamp(1, lp) - 1) as i32;
        while l <= many {
            let x = (l * lp << 12) / some(many);
            let (k, f) = (x >> 12, (x & 4_095) as i32);
            let (a, b) = (at(k.min(lp)), at((k + 1).min(lp)));
            let v = a + ((b - a) * f >> 12);
            *to(e, l - 1) = v;
            sum += v;
            l += 1;
        }
        let mean = sum / some(many) as i32;
        l = 0;
        while l < many {
            *to(e, l) -= mean;
            l += 1;
        }
    }

    /// What the net sees of a piece, as it would be if these were its numbers: the coder's first seven strengths, the coarse shape of what the last piece makes likely, the last piece's seven, the
    /// gains, the pitch and which bands are tones. In 256ths.
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    pub fn features(&self, b: &[u16; 9], x: &mut [i16; IN]) {
        let (_, many, _, _) = self.sizes(of(b, 0));
        let mut i = 0;
        while i < 3 {
            *to(x, i) = (byte(P24 + 3 * (of(b, 3) as usize >> 1) + i) * 4) as i16;
            i += 1;
        }
        i = 0;
        while i < 4 {
            *to(x, 3 + i) = (byte(P58 + 4 * (of(b, 4) as usize >> 3) + i) * 4) as i16;
            i += 1;
        }
        // Eight means across the harmonics, and of those the seven sums that the first strengths stand for.
        let mut e = [0i32; MOST];
        self.around(many, &mut e);
        let mut means = [0i32; 8];
        let up_to = |a8: usize| -> i32 {
            let (k, f) = (a8 >> 3, (a8 & 7) as i32);
            let (mut s, mut l) = (0, 0);
            while l < k.min(many) {
                s += of(&e, l);
                l += 1;
            }
            if k < many { s + (of(&e, k) * f >> 3) } else { s }
        };
        i = 0;
        while i < 8 {
            *to(&mut means, i) = (up_to((i + 1) * many) - up_to(i * many)) * 8 / some(many) as i32;
            i += 1;
        }
        let mut m = 1;
        while m < 8 {
            let (mut s, mut i) = (0, 0);
            while i < 8 {
                s += mul(of(&means, i) << 2, cosine(((m * (2 * i + 1)) as u32) << 27));
                i += 1;
            }
            *to(x, 6 + m) = (s / 64) as i16;
            m += 1;
        }
        i = 0;
        while i < 7 {
            *to(x, 14 + i) = of(&self.last, i) * 4;
            i += 1;
        }
        let gain = word(GAIN + 2 * (of(b, 2) as usize >> 1));
        x[21] = ((gain + (self.gain >> 1)) / 32) as i16;
        x[22] = (self.gain / 32) as i16;
        x[23] = (of(b, 0) as i32 * 4 - 256) as i16;
        x[24] = (gain / 16) as i16;
        let bands = of(tables(), BANDS + (of(b, 1) as usize >> 1));
        i = 0;
        while i < 8 {
            *to(x, 25 + i) = if bands >> (7 - i) & 1 != 0 { 256 } else { -256 };
            i += 1;
        }
    }

    /// How much a piece sounds like speech behind the last one, if these were its numbers.
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    fn likes(&self, b: &[u16; 9]) -> i32 {
        let mut x = [0i16; IN];
        self.features(b, &mut x);
        let (mut score, mut h) = (0, 0);
        while h < UNITS {
            let (w, at) = (net(), UNITS * IN + 4 * h);
            let mut sum = i32::from_le_bytes([of(w, at), of(w, at + 1), of(w, at + 2), of(w, at + 3)]);
            let mut i = 0;
            while i < IN {
                sum += of(w, h * IN + i) as i8 as i32 * of(&x, i) as i32;
                i += 1;
            }
            score += of(w, UNITS * IN + 4 * UNITS + h) as i8 as i32 * sum.max(0);
            h += 1;
        }
        score
    }

    /// Which of the two answers to the open question it is: true for the first.
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    pub fn first(&self, a: &[u16; 9], b: &[u16; 9]) -> bool {
        self.likes(a) >= self.likes(b)
    }

    /// A piece of voice: into `v` for the speaker, and remembered for the next one.
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    pub fn learn(&mut self, b: &[u16; 9], v: &mut Voice) {
        if of(b, 0) >= NO_VOICE {
            // Silence, a tone, or nothing that's heard: quiet, and the gain fades.
            self.gain = self.gain * 4 / 5;
            v.last = [i16::MIN; MOST + 1];
            return;
        }
        let (pitch, many, height, apart) = self.sizes(of(b, 0));
        self.pitch = pitch;
        let mut t = [0i32; MOST];
        shape(b, many, &mut t);
        let mut e = [0i32; MOST];
        self.around(many, &mut e);
        self.gain = word(GAIN + 2 * (of(b, 2) as usize >> 1)) + (self.gain >> 1);
        let less = word(HALF_LOG + 2 * (many - 9));
        let mut l = 0;
        while l < many {
            let x = of(&t, l) + (of(&e, l) * STAYS >> 11) + self.gain - less;
            *to(&mut self.prev, l) = x.clamp(-32_768, 32_767) as i16;
            *to(&mut v.last, l + 1) = (x + LEVEL).clamp(-32_768, 32_767) as i16;
            l += 1;
        }
        self.many = many;
        // Which groups of three harmonics are tones: the band that the middle one is in.
        let bands = of(tables(), BANDS + (of(b, 1) as usize >> 1)) as usize;
        let (mut toned, mut k) = (0, 0);
        while k < 12 {
            let band = (((3 * k + 2).min(many) as i32 * apart) >> 8).min(7) as usize;
            toned |= (bands >> (7 - band) & 1) << (11 - k);
            k += 1;
        }
        (v.height, v.many, v.toned) = (height, many, toned);
        let mut i = 0;
        while i < 3 {
            *to(&mut self.last, i) = byte(P24 + 3 * (of(b, 3) as usize >> 1) + i) as i16;
            i += 1;
        }
        i = 0;
        while i < 4 {
            *to(&mut self.last, 3 + i) = byte(P58 + 4 * (of(b, 4) as usize >> 3) + i) as i16;
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::p25::two::slots::tests::{heard, MOON};
    use crate::p25::two::tests::{slots_of, CALL};
    use crate::p25::vcw::readings;
    use crate::p25::voice::FRAME;

    /// In a call, the net answers the open question right most of the time, and what comes out is a voice: loud enough, and not too loud.
    #[test]
    fn voice_of_a_call() {
        let (pieces, _, _) = slots_of(CALL);
        let sent: Vec<[u16; 9]> = MOON.chunks_exact(7).take(126).map(heard).collect();
        let sent = &sent[sent.len() - pieces.len()..];
        let (mut half, mut v, mut right, mut loud) = (Half::NEW, Voice::NEW, 0, vec![]);
        for (&p, s) in pieces.iter().zip(sent) {
            let (h, o, whole) = readings(p);
            assert!(whole);
            let b = if half.first(&h, &o) { h } else { o };
            right += (b[3] == s[3] && b[4] == s[4]) as usize;
            half.learn(&b, &mut v);
            v.speak();
            loud.push((v.out[..FRAME].iter().map(|&x| (x as i64).pow(2)).sum::<i64>() / FRAME as i64) as f64);
        }
        assert!(right * 10 >= pieces.len() * 7, "{right} of {} answers right", pieces.len());
        let rms = (loud.iter().sum::<f64>() / loud.len() as f64).sqrt();
        assert!(rms > 1_000.0 && rms < 9_000.0, "{rms:.0}");
    }
}
