//! Phase 2's voice from what the radio hears of it: AMBE+2 at half rate, 49 bits for every 20 milliseconds. A piece's 36 signs give the first word whole, the second but for one question, and seven bits of the
//! third; for the rest, the tables have the mean of what it could be (`tables.bin`, made from mbelib's by `tools/p25_two_tables.py`). It's said with the radio's own voice (`voice.rs`).
//!
//! As mbelib's decoder does it (`mbe_decodeAmbe2450Parms`), but in whole numbers, with logarithms in 2048ths of a power of two. Where the low bits of the pitch aren't heard, it stays about where it was, as far as
//! the heard ones let it.

use crate::p25::voice::{cosine, mul, power, Voice, MOST};
use crate::p25::{of, some, to};

use super::{tables, NET};
use crate::p25::vcw::{turned, Heard, OPEN};

const PITCH: usize = 0;
const BANDS: usize = 60;
const GAIN: usize = 76;
const P24: usize = 108;
const P58: usize = 876;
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
/// How much better another sign than the heard one has to sound: the net's measure is the odds' logarithm, times 2^18.
const DOUBT: i32 = 7 << 16;

#[inline(always)]
fn byte(i: usize) -> i32 {
    of(tables(), i) as i8 as i32
}

#[inline(always)]
fn word(i: usize) -> i32 {
    i16::from_le_bytes([of(tables(), i), of(tables(), i + 1)]) as i32
}

/// The coder's first seven strengths, as its 3 + 4 numbers say them (64ths).
#[inline(never)]
#[cfg_attr(target_arch = "arm", link_section = ".extra13")]
fn seven(b: &[u16; 9], s: &mut [i32; 7]) {
    let (p24, p58) = (P24 + 3 * (of(b, 3) as usize >> 1), P58 + 4 * (of(b, 4) as usize >> 3));
    let mut i = 0;
    while i < 7 {
        *to(s, i) = byte(if i < 3 { p24 + i } else { p58 + i - 3 });
        i += 1;
    }
}

/// Two to the power of x / 2048, in 256ths, for x up to 6 × 2048.
#[inline(never)]
#[cfg_attr(target_arch = "arm", link_section = ".extra13")]
fn exp2(x: i32) -> i32 {
    let n = (x + 2_047 >> 11).max(0);
    power(x - (n << 11)) >> 22 - n
}

/// The eight sums that the first strengths `s` stand for, turned back (2048ths).
#[inline(never)]
#[cfg_attr(target_arch = "arm", link_section = ".extra13")]
fn eight(s: &[i32; 7]) -> [i32; 8] {
    let mut g = [0i32; 8];
    let mut i = 0;
    while i < 7 {
        *to(&mut g, 1 + i) = of(s, i) * 32;
        i += 1;
    }
    let mut r = [0i32; 8];
    i = 0;
    while i < 8 {
        *to(&mut r, i) = turns(&g, i, true);
        i += 1;
    }
    r
}

/// Over the eight: `x[k]` times the cosine of `(2i + 1)k`, k from 1 on, either for the `i`-th of eight sums from seven numbers (`back`), or the other way round, for the `i`-th of the seven from
/// eight sums. Each times 8 / 2^32, or 4 / 2^32 the other way round.
#[inline(never)]
#[cfg_attr(target_arch = "arm", link_section = ".extra13")]
fn turns(x: &[i32; 8], i: usize, back: bool) -> i32 {
    let (mut s, mut k) = (0, if back { 1 } else { 0 });
    while k < 8 {
        let (m, j) = if back { (k, i) } else { (i, k) };
        s += mul(of(x, k) << (2 + back as u32), cosine(((m * (2 * j + 1)) as u32) << 27));
        k += 1;
    }
    s
}

/// The strengths of `many` harmonics as the piece says them, without what comes from the one before, and without their mean (2048ths).
#[inline(never)]
#[cfg_attr(target_arch = "arm", link_section = ".extra13")]
fn shape(b: &[u16; 9], s: &[i32; 7], many: usize, t: &mut [i32; MOST]) {
    let r = eight(s);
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
            // Where the higher coefficients of this block are.
            let higher = match i {
                0 => 940,
                1 => 1_004,
                2 => 1_036,
                _ => 1_040,
            };
            *to(&mut c, 2 + k) = byte(higher + 4 * row + k) * 32;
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

    /// Somebody else, as `NEW`, but field by field: a copy of `NEW` would take a table's room in the program.
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    pub fn begin(&mut self) {
        let mut i = 0;
        while i < MOST {
            *to(&mut self.prev, i) = 2_048;
            i += 1;
        }
        (self.many, self.gain, self.pitch, self.last) = (30, 0, -11_000, [0; 7]);
    }

    /// The pitch as far as the heard bits let it be, and from it: how many harmonics, `voice.rs`'s height, and how far apart the harmonics are in 32nds of the bands (256ths).
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    fn sizes(&self, b0: u16) -> (i32, usize, usize, i32) {
        let g = 4 * (b0 as usize >> 3);
        // The three bits below those aren't heard, so it's only known within two semitones. It stays where it was, as far as it may, and goes a quarter of the way to the middle. That's half a semitone off in the mean,
        // and moves like a voice. Without that quarter it would cling to the edges, a whole semitone off, and always in the middle it would jump.
        let (low, high) = (word(PITCH + g), word(PITCH + g + 2));
        let pitch = self.pitch.max(low).min(high);
        let pitch = pitch + ((low + high >> 1) - pitch >> 2);
        let many = ((exp2(-2_048 - pitch) + 128 >> 8) * 9_254 / 10_000).max(9).min(MOST as i32) as usize;
        let height = (exp2(2_048 - pitch) - 9_984 >> 8).max(0).min(207) as usize;
        (pitch, many, height, exp2(pitch + 4 * 2_048))
    }

    /// What the last piece makes likely for harmonic `l` of `many`, counted from 1 (2048ths): its strengths, stretched to so many. Below the first and above the last they're as strong as those.
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    fn likely(&self, l: usize, many: usize) -> i32 {
        let lp = self.many;
        let x = (l * lp << 12) / some(many);
        let (k, f) = (x >> 12, (x & 4_095) as i32);
        let (a, b) = (of(&self.prev, k.max(1).min(lp) - 1) as i32, of(&self.prev, (k + 1).max(1).min(lp) - 1) as i32);
        a + ((b - a) * f >> 12)
    }

    /// Their mean.
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    fn mean(&self, many: usize) -> i32 {
        let (mut sum, mut l) = (0, 1);
        while l <= many {
            sum += self.likely(l, many);
            l += 1;
        }
        sum / some(many) as i32
    }

    /// What the net sees of a piece, as it would be if these were its numbers: the coder's first seven strengths, the coarse shape of what the last piece makes likely, the last piece's seven, the
    /// gains, the pitch and which bands are tones. In 256ths.
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    pub fn features(&self, b: &[u16; 9], x: &mut [i16; IN]) {
        let (_, many, _, _) = self.sizes(of(b, 0));
        let mut s = [0; 7];
        seven(b, &mut s);
        let mut i = 0;
        while i < 7 {
            *to(x, i) = (of(&s, i) * 4) as i16;
            i += 1;
        }
        // Eight means across what the last piece makes likely, and of those the seven sums that the first strengths stand for.
        let mean = self.mean(many);
        let mut means = [0i32; 8];
        // The sum up to an eighth of the way, in eighths of a harmonic: the one before is what's left from there on.
        let mut before = 0;
        i = 0;
        while i < 8 {
            let a8 = (i + 1) * many;
            let (k, f) = (a8 >> 3, (a8 & 7) as i32);
            let (mut sum, mut l) = (0, 0);
            while l < k.min(many) {
                sum += self.likely(l + 1, many) - mean;
                l += 1;
            }
            if k < many {
                sum += (self.likely(k + 1, many) - mean) * f >> 3;
            }
            *to(&mut means, i) = (sum - before) * 8 / some(many) as i32;
            before = sum;
            i += 1;
        }
        let mut m = 1;
        while m < 8 {
            *to(x, 6 + m) = (turns(&means, m, false) / 64) as i16;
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
            let (w, at) = (&NET, UNITS * IN + 4 * h);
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

    /// What a piece says, as well as that can be told, and in `s` its first seven strengths. The second word has two answers that fit equally well, and any of its signs that weren't certain may be the wrong one. So all of
    /// that is tried, and the net says how much each sounds like speech behind the last piece. Nobody has to bet on one of them: the strengths are the mean of all, each as far as it's likely.
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    pub fn read(&self, h: &Heard, s: &mut [i32; 7]) -> [u16; 9] {
        let (mut best, mut most, mut all, mut j) = (h.numbers(h.u1), i32::MIN, 0, 11);
        loop {
            if j == 11 || h.unsure >> j & 1 != 0 {
                let mut u = h.u1 ^ if j == 11 { 0 } else { turned(j) };
                let mut k = 0;
                while k < 2 {
                    let b = h.numbers(u);
                    let score = self.likes(&b) - if j == 11 { 0 } else { DOUBT };
                    // What there was so far counts less if this is more likely, and this if it's less: to the power of e, in 256ths, from the net's 2^18ths.
                    let by = if most == i32::MIN { score } else { most };
                    let (old, new) = (weight(by - score.max(by)), weight(score - score.max(by)));
                    let mut t = [0; 7];
                    seven(&b, &mut t);
                    all = (all * old >> 8) + new;
                    let mut i = 0;
                    while i < 7 {
                        let x = to(s, i);
                        // The mean so far, moved toward this one.
                        *x = if most == i32::MIN { of(&t, i) * 16 } else { *x + (of(&t, i) * 16 - *x) * new / some(all as usize) as i32 };
                        i += 1;
                    }
                    if score > most {
                        (best, most) = (b, score);
                    }
                    u ^= OPEN;
                    k += 1;
                }
            }
            if j == 0 {
                break;
            }
            j -= 1;
        }
        let mut i = 0;
        while i < 7 {
            *to(s, i) = of(s, i) + 8 >> 4;
            i += 1;
        }
        best
    }

    /// A piece whose numbers are all certain, for studies and tests.
    pub fn learn(&mut self, b: &[u16; 9], v: &mut Voice) {
        let mut s = [0; 7];
        seven(b, &mut s);
        self.say(b, &s, v);
    }

    /// A piece of voice, with its first seven strengths in `s`: into `v` for the speaker, and remembered for the next one.
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    pub fn say(&mut self, b: &[u16; 9], s: &[i32; 7], v: &mut Voice) {
        if of(b, 0) >= NO_VOICE {
            // Silence, a tone, or nothing that's heard: quiet, and the gain fades.
            self.gain = self.gain * 4 / 5;
            v.last = [i16::MIN; MOST + 1];
            return;
        }
        let (pitch, many, height, apart) = self.sizes(of(b, 0));
        self.pitch = pitch;
        let mut t = [0i32; MOST];
        shape(b, s, many, &mut t);
        // What the last piece makes likely, one harmonic after the other: there's no room on the stack for all of them at once.
        let mean = self.mean(many);
        self.gain = word(GAIN + 2 * (of(b, 2) as usize >> 1)) + (self.gain >> 1);
        let less = word(HALF_LOG + 2 * (many - 9));
        let mut l = 0;
        while l < many {
            let x = of(&t, l) + ((self.likely(l + 1, many) - mean) * STAYS >> 11) + self.gain - less;
            *to(&mut v.last, l + 1) = (x + LEVEL).max(-32_768).min(32_767) as i16;
            *to(&mut t, l) = x.max(-32_768).min(32_767);
            l += 1;
        }
        // Only now: until here the last piece's were wanted.
        l = 0;
        while l < many {
            *to(&mut self.prev, l) = of(&t, l) as i16;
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
        while i < 7 {
            *to(&mut self.last, i) = of(s, i) as i16;
            i += 1;
        }
    }
}

/// How much something counts beside the likeliest, in 256ths, if the net likes it so much less: `x` is the logarithm of the odds times 2^18, and not above nothing.
#[inline(never)]
#[cfg_attr(target_arch = "arm", link_section = ".extra13")]
fn weight(x: i32) -> i32 {
    // From the natural logarithm to 2048ths of a power of two.
    exp2((x.max(-12 << 18) >> 7) * 185 / 128)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::p25::two::slots::tests::{heard, MOON};
    use crate::p25::two::tests::{slots_of, CALL};
    use crate::p25::vcw::words;
    use crate::p25::voice::FRAME;

    /// Two to the power of anything that's asked, also of less than nothing: how far apart the harmonics are is a small number, and for every voice below 250 hertz it was nonsense once.
    #[test]
    fn powers_of_two() {
        for x in (-14_000..12_288).step_by(7) {
            let want = 256.0 * 2f64.powf(x as f64 / 2_048.0);
            assert!((exp2(x) as f64 - want).abs() <= 1.0 + want / 5_000.0, "{x}: {} for {want}", exp2(x));
        }
    }

    /// In a call, the net answers the open question right most of the time, and what comes out is a voice: loud enough, and not too loud.
    #[test]
    fn voice_of_a_call() {
        let (pieces, _, _) = slots_of(CALL);
        let sent: Vec<[u16; 9]> = MOON.chunks_exact(7).take(126).map(heard).collect();
        let sent = &sent[sent.len() - pieces.len()..];
        let (mut half, mut v, mut right, mut loud) = (Half::NEW, Voice::NEW, 0, vec![]);
        for (&p, s) in pieces.iter().zip(sent) {
            let mut seven = [0; 7];
            let b = half.read(&words(p).unwrap(), &mut seven);
            right += (b[3] == s[3] && b[4] == s[4]) as usize;
            half.say(&b, &seven, &mut v);
            v.speak();
            loud.push((v.out[..FRAME].iter().map(|&x| (x as i64).pow(2)).sum::<i64>() / FRAME as i64) as f64);
        }
        assert!(right * 10 >= pieces.len() * 7, "{right} of {} answers right", pieces.len());
        let rms = (loud.iter().sum::<f64>() / loud.len() as f64).sqrt();
        assert!(rms > 1_000.0 && rms < 9_000.0, "{rms:.0}");
    }
}
