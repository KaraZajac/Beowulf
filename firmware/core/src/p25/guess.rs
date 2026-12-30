//! A voice out of half its bits.
//!
//! The modem only tells the first of each symbol's two bits. A piece of voice has 144 of them for 88 that mean something, and the error correction that's in the others gives back most of what's
//! missing: 62 of the 88 for certain, and two symbols that nobody has heard decide about another seven. What's left over are the finest steps of the strengths, and which groups are tones.
//!
//! A small net has listened to people talk. It says how much a piece sounds like what comes after the last one. So the two unheard symbols are tried both ways, and so are those that were
//! close to the edge. Where it can't be sure, the strengths become the mean of both.

use super::frames::ones;
use super::net::*;
use super::voice::*;
use super::{of, some, to};

/// The signs that were heard, and behind them the two that weren't: one in the second word, one in the fourth.
pub const HEARD: usize = 72;
pub const SIGNS: usize = HEARD + 2;
/// Which data bits of its word each sign turns, twelve or eight for a word. The second word shares its twelve with the first, the fourth with the third.
static TURNS: [u16; 48] = [
    0xD01, 0x340, 0x5D1, 0x174, 0x05D, 0x516, 0x145, 0x051, 0x515, 0x444, 0x410, 0x405, 0xD01, 0x340, 0x8D0, 0x174, 0x05D, 0x817, 0x145, 0x051, 0x814, 0x945, 0x911, 0x904,
    0x202, 0x082, 0x040, 0x010, 0x006, 0x001, 0x002, 0, 0x211, 0x091, 0x031, 0x009, 0x003, 0x011, 0, 0x001, 0x211, 0x090, 0x031, 0x009, 0x002, 0x010, 0x001, 0,
];
/// Which of the last 40 bits are certain then. Those before them are, too, once the two unheard signs are chosen.
const KNOWN: u64 = 0x5A_AAAD_5555;
/// The groups 0, 2, 7 and 9 of the twelve.
const FOUR: u32 = 0xA14;
/// 256 is one more in a logarithm. So much of the net's opinion counts, so much is a third of a sample worth, and a sign that's this sure isn't worth a try.
const TRUST: i32 = 200;
const THIRD: i32 = 120;
const SURE: i32 = 1_500;
/// What it says when the second bits agree with how far the symbols reach, for each twelfth of a sample.
const REACH: i32 = 3;
/// So many signs are tried, the least sure ones: of the first word, and of the next three. And so often one of them is turned.
const FIRSTS: usize = 3;
const TRIES: usize = 10;
const ROUNDS: usize = 4;

/// What was heard of a piece.
#[derive(Clone)]
pub struct Piece {
    /// Which symbols are below, with the two that nobody heard at the end.
    pub neg: [bool; SIGNS],
    /// How sure that is, 0 to 15, and how far each symbol reaches beyond its own time: a strong one does.
    pub sure: [u8; HEARD],
    pub reach: [i8; HEARD],
}

impl Piece {
    pub const NEW: Piece = Piece { neg: [false; SIGNS], sure: [0; HEARD], reach: [0; HEARD] };
}

/// What a frame would say, if these were its signs.
#[cfg_attr(not(target_arch = "arm"), derive(Clone))]
pub struct Look {
    b: [u8; 11],
    pub height: usize,
    pub many: usize,
    /// How well the second bits of the first four words agree with how far the symbols reach, and what's mixed into three of those words.
    agrees: i32,
    mixed: [u32; 4],
    /// The strengths' numbers, twice as large as they're sent, so that a bit nobody knows can be a half. And for each bit of the second to fourth word, whose it is, and how much it counts.
    c: [u16; MOST],
    owns: [[u8; 2]; 36],
    /// What the net sees, and what comes together in each of its hidden units.
    pub x: [i16; IN],
    sums: [i32; HIDDEN],
}

#[derive(Clone)]
pub struct Guess {
    /// Of the last frame: how loud, twice as much as it's sent.
    loud: i32,
}

/// Where the bit that's in this place of the eight words is sent: which symbol, twice, and one more if it's the second bit of it.
#[inline(always)]
pub fn sent(p: usize) -> usize {
    let row = p % 24;
    6 * row + (p / 24 ^ (row & 1))
}

/// A bit that counts double, or once if nobody knows it.
#[inline(never)]
fn twice(b: &[u8; 11], at: usize) -> i32 {
    if at >= 48 && KNOWN >> (87 - at) & 1 == 0 { 1 } else { 2 * bits(b, at, 1) as i32 }
}

/// Where the strengths of this many harmonics begin in the table.
#[inline(always)]
pub fn row(many: usize) -> usize {
    (many - 2) * (many - 1) / 2 - 28
}

/// The cosines of a row of logarithms: how strong the k-th one is in it, times 256 over how much that usually is.
#[inline(never)]
fn part(t: &[i16], k: usize, varies: u16) -> i16 {
    let long = some(t.len());
    let step = (1u32 << 31) / long as u32 * k as u32;
    let (mut angle, mut sum, mut j) = (step >> 1, 0, 0);
    while j < long {
        sum += mul((of(t, j) as i32) << 14, cosine(angle)) >> 4;
        angle = angle.wrapping_add(step);
        j += 1;
    }
    (sum / long as i32 * 32 / some(varies as usize) as i32).clamp(-2_047, 2_047) as i16
}

impl Look {
    pub const NEW: Look = Look { b: [0; 11], height: 0, many: 9, agrees: 0, mixed: [0; 4], c: [0; MOST], owns: [[0; 2]; 36], x: [0; IN], sums: [0; HIDDEN] };

    /// The eight words' data from the signs, one behind the other.
    #[inline(never)]
    fn data(&mut self, p: &Piece) {
        let (mut mix, mut place, mut at, mut n) = (0u32, 0, 0, 0);
        while n < 8 {
            let (long, means) = if n < 4 { (23, 12) } else if n < 7 { (15, 11) } else { (7, 7) };
            // The two that nobody has heard.
            let mut d = if n == 1 && of(&p.neg, HEARD) { of(&TURNS, 0) } else if n == 3 && of(&p.neg, HEARD + 1) { of(&TURNS, 13) } else { 0 };
            let (mut pos, mut all) = (0, 0u32);
            while pos < long {
                if n > 0 && n < 7 {
                    // Everything between is mixed with something that follows from the first word.
                    mix = (173 * mix + 13_849) & 0xFFFF;
                }
                let i = sent(place + pos);
                all = all << 1 | mix >> 15;
                if i & 1 == 0 && (all & 1 != 0) ^ of(&p.neg, i / 2) {
                    d ^= if n == 7 { 0x40 >> pos } else { of(&TURNS, pos / 2 + if n < 4 { n / 2 * 12 } else { 8 * n - 8 }) };
                }
                pos += 1;
            }
            if n < 4 {
                *to(&mut self.mixed, n) = all;
            }
            mix = if n == 0 { (d as u32) << 4 } else if n == 6 { 0 } else { mix };
            place += long;
            let mut k = means;
            while k > 0 {
                k -= 1;
                let b = to(&mut self.b, at >> 3);
                *b = *b << 1 | (d >> k & 1) as u8;
                at += 1;
            }
            n += 1;
        }
    }

    /// One of the first four words completes itself (Golay): how well does what's in the second bits then agree with how far those symbols reach?
    #[inline(never)]
    fn agree(&self, p: &Piece, n: usize) -> i32 {
        let d = (bits(&self.b, 12 * n, 12) as u32) << 11;
        let (mut rest, mut i) = (d, 23);
        while i > 11 {
            i -= 1;
            if rest >> i & 1 != 0 {
                rest ^= 0xC75 << (i - 11);
            }
        }
        // As in `sent`, but without a division for each.
        let (mut all, mut sum, mut row, mut column) = (((d | rest) ^ of(&self.mixed, n)) << 9, 0, 23 * n % 24, 23 * n / 24);
        i = 0;
        while i < 23 {
            let which = 6 * row + (column ^ (row & 1));
            if which & 1 != 0 {
                let r = of(&p.reach, which / 2) as i32;
                sum += if all >> 31 != 0 { r } else { -r };
            }
            all <<= 1;
            row += 1;
            if row == 24 {
                (row, column) = (0, column + 1);
            }
            i += 1;
        }
        sum
    }

    /// Where the net sees this strength's number: the five gains first, and then up to four of each block. A larger one: it doesn't.
    #[inline(never)]
    fn slot(&self, i: usize) -> usize {
        if i < 5 {
            return i;
        }
        let (mut i, mut block) = (i - 5, 0);
        loop {
            let long = (self.many + block) / 6 - 1;
            if i < long {
                return if i < FINE { 5 + FINE * block + i } else { IN };
            }
            i -= long;
            block += 1;
        }
    }

    /// This strength's number in the usual measure, times 256.
    #[inline(never)]
    fn size(&self, i: usize) -> i16 {
        let n = given(row(self.many), i);
        if n == 0 { 0 } else { (of(&STEPS, n - 1) as i32 * (of(&self.c, i) as i32 + 1 - (1 << n)) >> 8) as i16 }
    }

    /// Everything, from the signs on. `v` has the frame before. False: it can't be a voice.
    #[inline(never)]
    fn new(&mut self, p: &Piece, v: &Voice, g: &Guess) -> bool {
        self.data(p);
        self.height = bits(&self.b, 0, 6) << 2;
        if self.height > 204 {
            return false;
        }
        self.many = ((self.height + 40) >> 2) * 60_647 >> 16;
        // The strengths' bits, the most important ones of all of them first.
        self.c = [0; MOST];
        let (from, bands) = (row(self.many), self.bands());
        let (mut at, mut least) = (9, 10);
        while least > 0 {
            least -= 1;
            let mut i = 0;
            while i < self.many - 1 {
                if given(from, i) > least {
                    *to(&mut self.c, i) += (twice(&self.b, at) << least) as u16;
                    if at >= 12 && at < 48 {
                        *to(&mut self.owns, at - 12) = [i as u8, least as u8];
                    }
                    at += 1;
                    if at == 48 {
                        // Here lies which ones are tones, and a bit of the loudness.
                        at = 50 + bands;
                    }
                }
                i += 1;
            }
        }
        self.features(v, g);
        let mut i = 0;
        while i < HIDDEN {
            *to(&mut self.sums, i) = weigh(&self.x, i);
            i += 1;
        }
        self.agrees = 0;
        while i > HIDDEN - 4 {
            i -= 1;
            self.agrees += self.agree(p, i + 4 - HIDDEN);
        }
        true
    }

    /// Turns one of the signs of the second to fourth word round, and works out only what's different then. Once more, and it's as before.
    #[inline(never)]
    fn turn(&mut self, p: &mut Piece, j: usize) {
        *to(&mut p.neg, j) ^= true;
        // In which word it is, and in which place of it.
        let (n, pos) = if j >= HEARD { (1 + 2 * (j - HEARD), 2 * (j - HEARD)) } else {
            let row = j / 3;
            let place = row + 24 * (2 * (j % 3) ^ (row & 1));
            (place / 23, place % 23)
        };
        self.agrees -= self.agree(p, n);
        let (which, mut k) = (of(&TURNS, pos / 2 + n / 2 * 12), 0);
        while k < 12 {
            if which >> (11 - k) & 1 != 0 {
                let at = 12 * n + k;
                let (b, bit) = (to(&mut self.b, at >> 3), 0x80 >> (at & 7));
                *b ^= bit;
                let more = *b & bit != 0;
                let [i, counts] = of(&self.owns, at - 12);
                let (i, c) = (i as usize, 2 << counts);
                let one = to(&mut self.c, i);
                *one = if more { *one + c } else { *one - c };
                let slot = self.slot(i);
                if slot < SIZES {
                    let now = self.size(i);
                    let by = now - of(&self.x, slot);
                    *to(&mut self.x, slot) = now;
                    push(&mut self.sums, slot, by);
                }
            }
            k += 1;
        }
        self.agrees += self.agree(p, n);
    }

    /// How well it fits.
    #[inline(always)]
    fn fits(&self) -> i32 {
        (score(&self.sums) * TRUST >> 8) + self.agrees * REACH
    }

    #[inline(never)]
    fn bands(&self) -> usize {
        ((self.many + 2) / 3).min(12)
    }

    /// How loud, twice as much as it's sent.
    #[inline(never)]
    fn loud(&self) -> i32 {
        let (mut sum, mut k) = (0, 0);
        while k < 6 {
            sum = 2 * sum + twice(&self.b, if k < 3 { 6 + k } else if k < 5 { 45 + self.bands() + k } else { 84 });
            k += 1;
        }
        sum
    }

    /// What the net gets to see: this frame, what the one before makes likely, loudness, height and tones.
    #[inline(never)]
    fn features(&mut self, v: &Voice, g: &Guess) {
        let (many, bands) = (self.many, self.bands());
        self.x = [0; IN];
        let mut i = 0;
        while i < many - 1 {
            let slot = self.slot(i);
            if slot < SIZES {
                *to(&mut self.x, slot) = self.size(i);
            }
            i += 1;
        }
        let mut t = [0i16; MOST];
        v.expects(many, &mut t);
        let (mut six, mut done) = ([0i16; 6], 0);
        i = 0;
        while i < 6 {
            let long = (many + i) / 6;
            let block = unsafe { t.get_unchecked(done..done + long) };
            let (mut sum, mut k) = (0, 0);
            while k < long {
                sum += of(block, k) as i32;
                k += 1;
            }
            *to(&mut six, i) = (sum / some(long) as i32) as i16;
            k = 1;
            while k < long && k <= FINE {
                *to(&mut self.x, SIZES + 4 + FINE * i + k) = part(block, k, of(&VARIES, k + 4));
                k += 1;
            }
            done += long;
            i += 1;
        }
        i = 0;
        while i < 5 {
            *to(&mut self.x, SIZES + i) = part(&six, i + 1, of(&VARIES, i));
            i += 1;
        }
        let (loud, high) = (self.loud(), 8 * (2 * self.height as i32 + 3 - 2 * v.height as i32));
        let l = many as i32 * 256 / 24 - 256;
        let own = [loud * 8 - 512, g.loud * 8 - 512, (loud - g.loud) * 16, l, l * l >> 8, high.clamp(-1_024, 1_024), high.abs().min(1_024), (256 - high.abs()).max(0), (v.height as i32 - 100) * 5];
        i = 0;
        while i < 9 {
            *to(&mut self.x, 2 * SIZES + i) = of(&own, i) as i16;
            i += 1;
        }
        let was = ((v.many + 2) / 3).min(12);
        i = 0;
        while i < bands {
            *to(&mut self.x, TONES + i) = 256 * (twice(&self.b, 48 + i) as i16 - 1);
            *to(&mut self.x, TONES + 12 + i) = if v.toned << (i * was / some(bands)).min(was - 1) & 0x800 != 0 { 256 } else { -256 };
            i += 1;
        }
    }
}

#[cfg(test)]
impl Look {
    pub fn turns(&mut self, p: &mut Piece, j: usize) {
        self.turn(p, j);
    }

    pub fn same(&self, o: &Look) -> bool {
        (self.b, self.height, self.many, self.agrees, self.c, self.x, self.sums) == (o.b, o.height, o.many, o.agrees, o.c, o.x, o.sums)
    }
}

/// In which of the words a sign is.
#[cfg(test)]
pub fn word_of(j: usize) -> usize {
    (0..92).find(|&p| sent(p) == 2 * j).map_or(9, |p| p / 23)
}

impl Guess {
    pub const NEW: Guess = Guess { loud: 60 };

    /// How well a frame fits with these signs, for the first word: everything behind it is different then. The best of the four ways the two unheard signs could be. It can't be a voice: not a bit.
    #[inline(never)]
    fn anew(&self, l: &mut Look, p: &mut Piece, v: &Voice) -> i32 {
        if !l.new(p, v, self) {
            return -20_000;
        }
        let (mut best, mut k) = (i32::MIN, 0);
        while k < 4 {
            // One after the other in turns: after four times they're as before.
            l.turn(p, HEARD + (k & 1));
            best = best.max(l.fits());
            k += 1;
        }
        best
    }

    /// A piece of voice. What it says goes into `v`. False: it isn't one.
    #[inline(never)]
    pub fn hear(&mut self, l: &mut Look, p: &mut Piece, v: &mut Voice) -> bool {
        (p.neg[HEARD], p.neg[HEARD + 1]) = (false, false);
        let (mut tries, mut gains) = ([(0u8, 0i32); TRIES], [0i32; TRIES]);
        // The first word decides about everything behind it, so its signs come first, and then those of the next three.
        self.search(l, p, v, true, &mut tries, &mut gains);
        if !l.new(p, v, self) {
            return false;
        }
        let n = self.search(l, p, v, false, &mut tries, &mut gains);
        debug_assert!(n <= TRIES);
        self.settle(l, p, v, unsafe { tries.get_unchecked(..n) }, &gains);
        true
    }

    /// Turns the signs that are close to the edge, one after the other, as long as it gets better. Which ones were tried, and what it would gain to turn each of them now.
    #[inline(never)]
    fn search(&self, l: &mut Look, p: &mut Piece, v: &Voice, first: bool, tries: &mut [(u8, i32); TRIES], gains: &mut [i32; TRIES]) -> usize {
        // The two that nobody heard are always worth a try, once the first word is known.
        *to(tries, 0) = (HEARD as u8, 0);
        *to(tries, 1) = (HEARD as u8 + 1, 0);
        let (mut at, end, least, most) = if first { (0, 23, 0, FIRSTS) } else { (23, 92, 2, TRIES) };
        let mut n = least;
        while at < end {
            let i = sent(at);
            at += 1;
            let cost = of(&p.sure, (i / 2).min(HEARD - 1)) as i32 * THIRD;
            if i & 1 != 0 || cost > SURE {
                continue;
            }
            // Into its place, and if there are too many, the surest one falls out.
            let mut k = n;
            while k > least && of(tries, k - 1).1 > cost {
                if k < most {
                    *to(tries, k) = of(tries, k - 1);
                }
                k -= 1;
            }
            if k < most {
                *to(tries, k) = (i as u8 / 2, cost);
                n = (n + 1).min(most);
            }
        }
        if n == 0 {
            return n;
        }
        let mut now = if first { self.anew(l, p, v) } else { l.fits() };
        let mut round = 0;
        loop {
            let (mut best, mut which, mut k) = (0, TRIES, 0);
            while k < n {
                let (j, cost) = of(tries, k);
                let j = j as usize;
                let gain = if first {
                    *to(&mut p.neg, j) ^= true;
                    let f = self.anew(l, p, v);
                    *to(&mut p.neg, j) ^= true;
                    f
                } else {
                    l.turn(p, j);
                    let f = l.fits();
                    l.turn(p, j);
                    f
                } - cost - now;
                *to(gains, k) = gain;
                if gain > best {
                    (best, which) = (gain, k);
                }
                k += 1;
            }
            // Everything anew takes long, so there it's twice at most.
            round += 1 + first as usize;
            if which == TRIES || round == ROUNDS {
                return n;
            }
            let t = to(tries, which);
            if first {
                *to(&mut p.neg, t.0 as usize) ^= true;
            } else {
                l.turn(p, t.0 as usize);
            }
            now += best;
            // Turning it back would gain that again.
            t.1 = -t.1;
        }
    }

    /// The signs are chosen, `l` has seen them, and so much would each of these gain if it were turned.
    #[inline(never)]
    fn settle(&mut self, l: &mut Look, p: &mut Piece, v: &mut Voice, tries: &[(u8, i32)], gains: &[i32; TRIES]) {
        let toned = self.tones(l);
        // The height's last bit: whatever is nearer to the last one.
        let mut height = l.height + 2 * bits(&l.b, 85, 1);
        height += (height < v.height) as usize;
        let (many, loud) = (l.many, l.loud());
        let mut c = [0i32; MOST];
        let mut i = 0;
        while i < many - 1 {
            *to(&mut c, i) = (of(&l.c, i) as i32) << 8;
            i += 1;
        }
        // What each of them would change, as much as it's likely.
        let mut k = 0;
        while k < tries.len() {
            let gain = of(gains, k);
            if gain > -SURE {
                let (j, by) = (of(tries, k).0 as usize, likely(gain));
                // Once less without it, and once more with it.
                let mut half = 0;
                while half < 2 {
                    i = 0;
                    while i < many - 1 {
                        *to(&mut c, i) += of(&l.c, i) as i32 * if half == 0 { -by } else { by };
                        i += 1;
                    }
                    l.turn(p, j);
                    half += 1;
                }
            }
            k += 1;
        }
        v.learn(height, many, toned, loud, &c);
        self.loud = loud;
    }

    /// For the tests and the training: these signs are right.
    #[cfg(not(target_arch = "arm"))]
    pub fn told(&mut self, l: &mut Look, p: &mut Piece, v: &mut Voice) {
        if l.new(p, v, self) {
            self.settle(l, p, v, &[], &[0; TRIES]);
        }
    }

    /// For the tests and the training: what the net would see.
    #[cfg(not(target_arch = "arm"))]
    pub fn sees(&self, l: &mut Look, p: &Piece, v: &Voice) -> bool {
        l.new(p, v, self)
    }

    /// Which of the twelve groups are tones. Nobody has heard groups 0, 2, 5, 7 and 9, but one thing is known: whether an even number of these is one, but for the fifth. If that doesn't fit, the least sure one
    /// gives way. The last group's bit is the first of the next word.
    #[inline(never)]
    fn tones(&self, l: &Look) -> usize {
        let was = bits(&l.b, 48, 12) as u32;
        let (mut w, mut least, mut weak, mut k) = (was, i32::MAX, 0, 12);
        while k > 0 {
            k -= 1;
            let (g, bit) = (tone_like(&l.x, k), 0x800 >> k);
            if g != 0 {
                w = if g > 0 { w | bit } else { w & !bit };
                if FOUR & bit != 0 && g.abs() < least {
                    (least, weak) = (g.abs(), bit);
                }
            }
        }
        if ones((w ^ was) & FOUR) & 1 != 0 {
            w ^= weak;
        }
        w as usize & 0xFFF << (12 - l.bands())
    }
}
