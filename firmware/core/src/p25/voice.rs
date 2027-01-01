//! The voice of P25: 88 bits for every 20 milliseconds, and out of them come 160 samples, 8,000 a second.
//!
//! What's in the bits (IMBE, TIA-102.BABA): how high the voice is, how strong each of its 9 to 56 harmonics is, and which of them are a tone and which are noise. The strengths come
//! as differences to the frame before, on a scale of powers of two.
//!
//! Written for a processor without a floating point unit and with 16 KB of memory. So it differs from others in how it works, not in what it does:
//! nothing is kept that can be worked out again, strengths stay logarithms until the last moment, and both kinds of sound come from the same small loop that makes one tone.
//! Between two frames it remembers 130 bytes, and the 49 samples in which the two overlap.

use super::guess::row;
use super::{MIDDLE, of, some, tables, to};

/// A frame is 160 samples long. Its tones fade in before that and out after it: 209.
pub const FRAME: usize = 160;
pub const FADE: usize = 49;
const BLOCK: usize = FRAME + FADE;
/// How loud a voice is in the mean if somebody speaks as usual, how loud it should be, of 32,768, and how much louder it may be made for that at most, in 256ths. As it was sent, a digital voice is as loud
/// as Baofeng's own recorded voices, which come out of the same pin. Beside an ordinary voice that was too quiet (a listener, 2026-12-30), and 6 dB more were still too few (Kara, 2027-01-01).
const USUAL: i32 = 3_800;
const WANTED: i32 = 24_000;
const MOST_LOUDER: i32 = 15 * 256;
/// But the pin has no more than that, and what's cut off sounds rough. So the highest peak in each piece of 20 milliseconds gets this high at most, and from `BENDS` on it bends, just enough to fit.
const PEAK: i32 = 35_800;
const BENDS: i32 = 28_500;
/// Below 300 Hz the tones get softer, by some 10 dB for each 100 Hz. An ordinary voice has nothing there either, a speaker of this size can't play it, and it would take up the room that the others need.
const LOW: u32 = ((300 << 32) / 8_000u64) as u32;
/// So many harmonics at most, and so many bytes say how many bits each of their strengths gets.
pub const MOST: usize = 56;
/// One, for the logarithms.
const ONE: i32 = 1 << 11;
/// How much weaker one of the tones is that make noise.
const NOISE: i32 = -800;
/// With this each harmonic has its peaks somewhere else. All of them at once would be far louder than the voice is, and nobody hears the difference.
const APART: u32 = 1 << 26;

/// How large a step is when there are 1 to 10 bits, and how much the strengths vary: the five gains, and the nine finer ones. Both together are 1 / 32,768 of a power of two.
pub static STEPS: [u16; 10] = [39_322, 27_853, 21_299, 13_107, 9_175, 4_915, 2_621, 1_311, 655, 328];
pub static VARIES: [u16; 14] = [20_316, 13_173, 11_010, 9_503, 8_651, 20_120, 15_794, 13_566, 12_452, 11_731, 11_338, 10_813, 11_141, 11_141];
/// The upper half of the product.
#[inline(always)]
pub fn mul(a: i32, b: i32) -> i32 {
    ((a as i64 * b as i64) >> 32) as i32
}

/// The cosine of an angle, the whole circle being 2^32. One is 2^30.
#[inline(never)]
pub fn cosine(angle: u32) -> i32 {
    let mut z = angle.wrapping_add(1 << 30) as i32;
    if z ^ (z << 1) < 0 {
        z = i32::MIN.wrapping_sub(z);
    }
    // A sine from here on, of -90 to 90 degrees. Three terms are right to one part in ten thousand.
    let z = z << 1;
    let zz = mul(z, z);
    let t = 690_661_760 - (mul(zz, 78_071_939) << 2);
    let t = 1_686_446_054 - (mul(zz, t) << 2);
    mul(z, t) << 1
}

/// Two to the power of `x` / 2,048, or one if that's more. One is 2^30.
#[inline(never)]
pub fn power(x: i32) -> i32 {
    let x = x.min(0);
    let f = (x & 2_047) << 19;
    let t = 241_526_113 + (mul(f, 84_915_800) << 2);
    let t = 747_302_434 + (mul(f, t) << 2);
    ((1 << 30) + (mul(f, t) << 2)) >> (-(x >> 11)).min(31)
}

/// `n` bits of the frame, from this one on.
#[inline(never)]
pub fn bits(b: &[u8; 11], mut from: usize, n: usize) -> usize {
    let (mut v, end) = (0, from + n);
    while from < end {
        v = v << 1 | (of(b, from >> 3) >> (7 - (from & 7)) & 1) as usize;
        from += 1;
    }
    v
}

/// How many bits this strength got, counted from that place in the table.
#[inline(never)]
pub fn given(from: usize, i: usize) -> usize {
    let k = from + i;
    (of(tables(), k >> 1) >> (4 * (!k & 1)) & 15) as usize
}

/// Back from the frequencies of a row of strengths to the strengths.
#[inline(never)]
fn back(c: &[i32; 10], t: &mut [i16]) {
    let part = (1u32 << 30) / some(t.len()) as u32;
    let (mut turn, mut j) = (part, 0);
    while j < t.len() {
        let (mut angle, mut sum, mut k) = (0u32, c[0] << 5, 1);
        while k < t.len() {
            angle = angle.wrapping_add(turn);
            // Both together are 2^41: twice that, and 2^5 less.
            sum += mul(of(c, k) << 12, cosine(angle)) >> 4;
            k += 1;
        }
        *to(t, j) = (sum >> 5) as i16;
        turn = turn.wrapping_add(2 * part);
        j += 1;
    }
}

/// What's remembered from one frame to the next.
#[derive(Clone)]
pub struct Voice {
    chance: u32,
    /// Of the first harmonic: how far around it was in the middle of the last block, and how far it gets in a sample.
    angle: u32,
    turn: u32,
    /// How high it is, how many harmonics that makes, and which of the twelve groups of them are tones.
    pub height: usize,
    pub many: usize,
    pub toned: usize,
    /// The logarithm of each one's strength. Below the first one it's 0.
    pub last: [i16; MOST + 1],
    /// The samples: `FRAME` are ready after a frame.
    pub out: [i16; BLOCK],
    /// How loud this voice is in the mean, of 32,768, and how much louder it gets for that, in 256ths.
    level: i32,
    louder: i32,
}

impl Voice {
    pub const NEW: Voice = Voice { chance: 1, angle: 0, turn: 0, height: 88, many: 30, toned: 0, last: [0; MOST + 1], out: [0; BLOCK], level: USUAL, louder: WANTED * 256 / USUAL };

    /// Somebody else: nothing follows from what was before.
    #[inline(always)]
    pub fn begin(&mut self) {
        (self.height, self.many, self.last, self.level) = (88, 30, [0; MOST + 1], USUAL);
    }

    /// Nothing more comes, and what was left has been heard.
    #[inline(always)]
    pub fn over(&mut self) {
        let mut l = FRAME;
        while l < BLOCK {
            *to(&mut self.out, l) = 0;
            l += 1;
        }
    }

    /// Any angle.
    #[inline(always)]
    fn any(&mut self) -> u32 {
        self.chance = self.chance.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.chance
    }

    /// What the last frame makes likely for so many harmonics, without the mean of it.
    #[inline(never)]
    pub fn expects(&self, many: usize, t: &mut [i16; MOST]) {
        let many = some(many);
        let (mut l, mut all) = (0, 0);
        while l < many {
            let k = (l + 1) * self.many;
            let (k, rest) = (k / many, ((k % many) << 15) / many);
            let (a, b) = (of(&self.last, k.min(self.many)) as i32, of(&self.last, (k + 1).min(self.many)) as i32);
            let v = a + ((b - a) * rest as i32 >> 15);
            *to(t, l) = v as i16;
            all += v;
            l += 1;
        }
        while l > 0 {
            l -= 1;
            *to(t, l) -= (all / many as i32) as i16;
        }
    }

    /// A new frame: how high, how many harmonics, which groups are tones, how loud (twice), and the strengths' numbers (512 times).
    #[inline(never)]
    pub fn learn(&mut self, height: usize, many: usize, toned: usize, loud: i32, c: &[i32; MOST]) {
        let mut was = [0i16; MOST];
        self.expects(many, &mut was);
        let (from, mut part, mut six) = (row(many), [0i32; 10], [0i16; 6]);
        let at = |i: usize| i16::from_le_bytes([of(tables(), 756 + 2 * i), of(tables(), 757 + 2 * i)]) as i32;
        // Half a step up is the mean of two.
        part[0] = at(loud as usize >> 1) + at((loud as usize + 1 >> 1).min(63)) >> 1;
        // They're differences to the last ones, seventy percent of which stay.
        let stays = if many <= 15 { 13_107 } else if many <= 24 { 983 * many as i32 - 1_638 } else { 22_938 };
        // First the six means, and then the six blocks.
        let (mut next, mut done, mut i) = (0, 0, 0);
        while i < 7 {
            let long = if i == 0 { 6 } else { (many + i - 1) / 6 };
            let mut k = 1;
            while k < long {
                let n = given(from, next);
                *to(&mut part, k) = if n == 0 { 0 } else { (of(&STEPS, n - 1) as u32 * of(&VARIES, if i == 0 { k - 1 } else { k + 4 }) as u32 >> 16) as i32 * (of(c, next) + 256 - (256 << n)) >> 13 };
                next += 1;
                k += 1;
            }
            if i == 0 {
                back(&part, &mut six);
            } else {
                back(&part, unsafe { self.last.get_unchecked_mut(1 + done..1 + done + long) });
                done += long;
            }
            part[0] = of(&six, i.min(5)) as i32;
            i += 1;
        }
        i = 0;
        while i < many {
            let v = to(&mut self.last, i + 1);
            *v = (*v as i32 + (of(&was, i) as i32 * stays >> 15)).clamp(-32_768, 32_767) as i16;
            i += 1;
        }
        (self.height, self.many, self.toned) = (height, many, toned);
    }

    /// The next 160 samples, from what the last good frame said.
    #[inline(never)]
    pub fn speak(&mut self) {
        let many = self.many;
        let turn = (u32::MAX / (2 * self.height as u32 + 79)) << 2;
        // The block before ends in this one.
        let mut l = 0;
        while l < BLOCK {
            *to(&mut self.out, l) = if l < FADE { of(&self.out, l + FRAME) } else { 0 };
            l += 1;
        }
        self.angle = self.angle.wrapping_add(self.turn.wrapping_add(turn).wrapping_mul(FRAME as u32 / 2));
        self.turn = turn;
        // How many of the twelve groups are noise says how far the tones may go astray.
        let noisy = (self.toned ^ 0xFFF).count_ones() as i32;
        l = 0;
        while l < many {
            let n = l as u32 + 1;
            let loud = of(&self.last, l + 1) as i32 - (LOW.saturating_sub(turn.wrapping_mul(n)) >> 14) as i32;
            if self.toned << (l / 3).min(11) & 0x800 != 0 {
                let astray = if l >= many / 4 { (self.any() as i32 / 12 * noisy) as u32 } else { 0 };
                let middle = self.angle.wrapping_add(APART.wrapping_mul(n)).wrapping_mul(n).wrapping_add(astray);
                tone(&mut self.out, middle, turn.wrapping_mul(n), loud);
            } else {
                // Noise: every 256th of the circle between here and the next harmonic gets a tone of its own, and nobody knows where that begins.
                let below = turn.wrapping_mul(n) - (turn >> 1);
                let mut line = (below >> 24) + 1;
                while line << 24 <= below + turn && line < 128 {
                    let any = self.any();
                    tone(&mut self.out, any, line << 24, loud + NOISE);
                    line += 1;
                }
            }
            l += 1;
        }
        // It follows a louder voice at once and a softer one slowly, and it doesn't take a pause for a voice.
        let (mut sum, mut peak, mut i) = (0, 1, 0);
        while i < FRAME {
            let v = (of(&self.out, i) as i32).abs();
            sum += v;
            peak = peak.max(v);
            i += 1;
        }
        let mean = sum / FRAME as i32;
        let more = mean - self.level;
        if more > 0 {
            // A crack isn't a louder voice: after one, the voice would sink for half a second.
            self.level += more.min(self.level / 2 + 99) >> 2;
        } else if more > -(self.level - (self.level >> 3)) {
            self.level += more >> 5;
        }
        // Where the loudness was guessed wrong, one piece is far louder than the voice. That's held down by this, too.
        self.louder = (WANTED * 256 / self.level.max(1)).clamp(256, MOST_LOUDER).min(PEAK * 256 / peak);
    }

    /// One of the samples as the speaker wants it: how wide its pulse is. Behind the last one is silence.
    #[inline(never)]
    pub fn pulse(&self, i: usize) -> u16 {
        let v = if i < BLOCK { of(&self.out, i) as i32 * self.louder >> 8 } else { 0 };
        // The highest ones get less of it, so nothing is cut off.
        let over = (v.abs() - BENDS).max(0);
        let v = v.clamp(-BENDS, BENDS) + (over * 9 >> 4).min(32_767 - BENDS) * v.signum();
        (MIDDLE as i32 + (v * 75 >> 10)) as u16
    }
}

/// One tone more in the block: where it is in the middle of it, how far it gets in a sample, and the logarithm of how strong it is.
#[inline(never)]
fn tone(out: &mut [i16; BLOCK], middle: u32, turn: u32, loud: i32) {
    // Every sample follows from the two before.
    let first = middle.wrapping_sub(turn.wrapping_mul(BLOCK as u32 / 2));
    let (c, mut y, mut before) = (cosine(turn), cosine(first), cosine(first.wrapping_sub(turn)));
    // 2^15 is as strong as it gets.
    let step = power(loud - 15 * ONE) / 50;
    let (mut strong, mut n) = (0, 0);
    while n < BLOCK {
        if n <= FADE {
            strong += step;
        }
        if n >= FRAME {
            strong -= step;
        }
        *to(out, n) = of(out, n).saturating_add((mul(y, strong) >> 12) as i16);
        let next = (mul(c, y) << 3).wrapping_sub(before);
        (before, y) = (y, next);
        n += 1;
    }
}
