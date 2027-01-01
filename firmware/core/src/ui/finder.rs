//! Finding a transmitter: a fox hunt, as hams call it, or a radio that lies somewhere with its talk button down. How strong the signal is, large, and as a picture of the last quarter of a minute: whoever
//! holds the radio to the chest and turns around once sees where it's weakest, and then the transmitter is behind them. And beeps, faster and higher the stronger it gets.
//!
//! Close by the receiver has more than it can measure. Then it listens a little beside the frequency, where its own filter holds most of that back, and finds out by itself how much that is: it
//! looks here, there, and here again. So the number goes on rising, all the way.
//!
//! In many places noise alone is as strong as somebody, on Kara's desk up to -94 dBm on 2 meters. On the frequency itself the chip tells the two apart, beside it it can't. So it goes back there once a
//! second, and remembers how strong the noise is.
//!
//! It lies in the memory chip (`extra.rs`), in one part with matching a radio, and has the receiver to itself: `src/radio.rs` does what `probe` asks for.

use super::draw::{at, bar, fill, put, put_in, DIM, GREEN, INK, LINE, MARK, PAPER, SOFT, TITLE};
use super::extras::{room, Rooms};
use super::*;
use crate::extra_words::Say;
use crate::keycaps::Cap;
use crate::paint::{Canvas, W};

/// The picture: so many bars, each two dots wide, a new one every fifth of a second, and so high at most.
const BARS: usize = 76;
/// Right beside it, for the first steps.
const FOUND: u8 = 85;
const EVERY: u32 = 200;
const TALL: i16 = 48;
const FLOOR: i16 = 106;
/// The number on the screen is so much more than dBm: then noise is around 5.
const ZERO: i16 = 125;
/// From here on it's too strong to be measured well, and below this it needn't listen beside the frequency any more, in dBm.
const MUCH: i16 = -60;
const LITTLE: i16 = -100;
/// Stronger than this, and the receiver may be at its end already: then what the filter seems to hold back is too little. Nobody has measured where that end is on this chip, so what's
/// learned is only learned right above `MUCH`, where whoever comes closer step by step gets first.
const FULL: i16 = -56;
/// What each of the two steps away from the frequency holds back, in decibels, until that has been measured.
const USUAL: [i16; 2] = [30, 26];
/// The picture begins with a number above this.
const SURELY: u8 = 25;
/// On the frequency itself this is somebody, whatever the chip thinks of it: noise doesn't get there.
const LOUD: i16 = -80;
/// And beside it so much has to be left above the noise.
const ABOVE: i16 = 4;
/// How long it takes for a look there and one back, in milliseconds. After one that showed nothing it waits for so many bars before it tries again. And after so many it looks at the frequency itself.
const LOOK: u32 = 50;
const AGAIN: u8 = 3;
const CHECK: u8 = 5;
/// The signal hasn't changed meanwhile, if it's the same within this. And so much has to be held back at least, or it isn't worth it.
const SAME: i16 = 4;
const WORTH: i16 = 8;
/// So far beside the frequency, in hertz.
#[cfg_attr(target_arch = "arm", link_section = ".extra2")]
static BESIDE: [u32; 3] = [0, 10_000, 25_000];

/// What `Probe::Trace` asks for: the frequency in steps of 50 Hz, whether what's heard goes to the speaker, and a beep, as high as this times 50 Hz and 400. Until 0.8.0 the steps were of 10 Hz, and above 671 MHz they ran into the bit for
/// the speaker.
pub const VOICE: u32 = 1 << 26;
pub const BEEP: u32 = 27;
/// And the answer: how strong it is in dBm, but less by so much if that's noise and nobody.
pub const UNCLEAN: i16 = 300;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    Listens,
    /// A look beside the frequency, further out if it's still too strong there, and one back. With what it was before, and then also with what it was there, and which of `BESIDE` that was.
    Beside(i16),
    Back(i16, i16, u8),
    /// A look at the frequency itself, from beside it: is somebody still there, and too strong?
    Checks,
}

#[derive(Clone)]
pub struct Finder {
    /// How strong it was, as the number on the screen: around and around. 0 is nobody.
    past: [u8; BARS],
    /// The bar that comes next, and which one was painted last.
    next: u8,
    painted: u8,
    /// The bottom of the picture stands for this.
    base: u8,
    /// For so many bars it was below that.
    low: u8,
    /// Somebody has been there.
    heard: bool,
    /// Beeps, or what's on the air.
    voice: bool,
    /// Since the last bar: the sum of the readings and how many, the same for those of them that were only noise, and for how long.
    sum: i32,
    many: u16,
    hiss: i32,
    noisy: u16,
    ms: u32,
    /// How strong the noise is here, in dBm.
    noise: i16,
    /// So many bars until it looks at the frequency itself again.
    checks: u8,
    /// Where it listens, which of `BESIDE`, how many decibels each step from one to the next holds back, and which of these were measured, a bit for each.
    range: u8,
    /// Where it was before it began to look around.
    from: u8,
    holds: [i16; 2],
    sure: u8,
    step: Step,
    /// So many bars until it tries the next one again.
    rests: u8,
    /// Milliseconds until the next beep.
    beep: u32,
}

impl Finder {
    pub const NEW: Finder =
        Finder { past: [0; BARS], next: 0, painted: 0, base: 0, low: 0, heard: false, voice: false, sum: 0, many: 0, hiss: 0, noisy: 0, ms: 0, noise: -121, checks: 0, range: 0, from: 0, holds: USUAL, sure: 0, step: Step::Listens, rests: 0, beep: 0 };

    /// The latest number, and where it listens, apart from a look to the side.
    #[cfg(test)]
    pub fn now(&self) -> (u8, u8) {
        (self.last(), if self.step == Step::Listens { self.range } else { self.from })
    }

    /// The bars, the oldest first.
    #[cfg(test)]
    pub fn bars(&self) -> Vec<u8> {
        (0..BARS).map(|i| self.past[(self.next as usize + i) % BARS]).collect()
    }

    /// The latest one.
    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    fn last(&self) -> u8 {
        self.past[(self.next as usize + BARS - 1) % BARS]
    }

    /// A reading, after so many milliseconds.
    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    fn hear(&mut self, mut dbm: i16, ms: u32) {
        self.beep = self.beep.saturating_sub(ms);
        self.ms += ms;
        if dbm < -200 {
            dbm += UNCLEAN;
            self.hiss += dbm as i32;
            self.noisy += 1;
        }
        self.sum += dbm as i32;
        self.many += 1;
        if self.ms < if self.step == Step::Listens { EVERY } else { LOOK } {
            return;
        }
        let dbm = (self.sum / self.many as i32) as i16;
        let noise = 2 * self.noisy > self.many && dbm < LOUD;
        let hiss = (self.hiss / self.noisy.max(1) as i32) as i16;
        (self.sum, self.many, self.hiss, self.noisy, self.ms) = (0, 0, 0, 0, 0);
        let r = self.range as usize % 3;
        let little = LITTLE.max(self.noise + ABOVE);
        if self.step == Step::Listens {
            self.rests = self.rests.saturating_sub(1);
            self.checks = self.checks.saturating_sub(1);
        }
        match self.step {
            Step::Beside(before) if r < 2 && (dbm > FULL || before - dbm < WORTH) => self.range += 1,
            Step::Beside(before) => {
                self.step = Step::Back(before, dbm, self.range);
                self.range = self.from;
            }
            Step::Back(before, there, to) => {
                self.step = Step::Listens;
                let held = dbm - there;
                if (dbm - before).abs() > SAME || held < WORTH {
                    self.rests = AGAIN;
                    return;
                }
                let (sure, r) = (1 << r, r & 1);
                if to > self.from + 1 || there < self.noise + ABOVE {
                    // Both steps at once, or nothing but noise there. That says nothing about each of them.
                } else if dbm > FULL {
                    self.holds[r] = self.holds[r].max(held);
                } else {
                    self.holds[r] = if self.sure & sure == 0 { held } else { (self.holds[r] + held) / 2 };
                    self.sure |= sure;
                }
                // So far out there may be too little left of it. Then the place before that has to do.
                self.range = to - (there < little) as u8;
                self.checks = CHECK;
                if self.range == self.from {
                    self.rests = AGAIN;
                }
            }
            Step::Checks => {
                (self.step, self.checks) = (Step::Listens, CHECK);
                if dbm > MUCH && !noise {
                    self.range = self.from;
                }
            }
            // Too little of it left here: back towards the frequency itself. Or there's nobody any more.
            Step::Listens if dbm < little && r > 0 => {
                (self.range, self.rests) = if dbm < SOMEBODY.max(self.noise + ABOVE / 2) { (0, 0) } else { (self.range - 1, AGAIN) };
            }
            Step::Listens if noise && r == 0 => {
                // It gets used to less of it at once, and to more slowly: that could be somebody who's too weak.
                self.noise = if hiss < self.noise { hiss } else { (self.noise + hiss + 1) / 2 };
                self.keep(0);
            }
            Step::Listens => {
                let held = if r > 0 { self.holds[0] } else { 0 } + if r > 1 { self.holds[1] } else { 0 };
                self.keep(if dbm > SOMEBODY { (dbm + held + ZERO).clamp(1, 199) as u8 } else { 0 });
                if r > 0 && self.checks == 0 {
                    (self.from, self.range, self.step) = (self.range, 0, Step::Checks);
                } else if dbm > MUCH && r < 2 && self.rests == 0 {
                    self.from = self.range;
                    self.range += 1;
                    self.step = Step::Beside(dbm);
                }
            }
        }
    }

    /// A new bar. The picture moves up when it's higher than there's room, and down when everything has been below it for a while.
    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    fn keep(&mut self, v: u8) {
        self.past[self.next as usize % BARS] = v;
        self.next = (self.next + 1) % BARS as u8;
        self.heard |= v > SURELY;
        self.low = if v > 0 && v <= self.base { self.low + 1 } else { 0 };
        let tall = TALL as u8;
        if v > self.base + tall {
            self.base = v - tall + 12;
        } else if self.low > 5 {
            self.base = v.saturating_sub(12);
        } else {
            return;
        }
        self.low = 0;
        // All of it anew.
        self.painted = BARS as u8;
    }
}

room!(finder, Finder, ".extra2.room");

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub(super) fn finder_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        match go {
            Go::Side => self.home(m),
            Go::Back => {
                // Whoever was that close has found it.
                let mut i = 0;
                while i < BARS {
                    if self.rooms.finder().past[i] >= FOUND {
                        steps::mark(m, 1 << steps::FOX);
                        break;
                    }
                    i += 1;
                }
                self.wants = Some(Part::List);
            }
            Go::Lime => {
                let f = self.rooms.finder();
                f.voice = !f.voice;
            }
            _ => {}
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub(super) fn finder_probe(&mut self) -> Option<Probe> {
        let hz = self.here.hears;
        let f = self.rooms.finder();
        let v = f.last() as u32;
        let mut what = hz + BESIDE[f.range as usize % 3];
        what /= 50;
        if f.voice && f.range == 0 && f.step == Step::Listens {
            what |= (v > 0) as u32 * VOICE;
        } else if v > 0 && f.beep == 0 && f.step == Step::Listens {
            // Once a second for somebody far away, eight times close by.
            f.beep = 1_000 - 7 * v.min(125);
            what |= (v / 5 + 1).min(31) << BEEP;
        }
        Some(Probe::Trace(what))
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub(super) fn finder_answer(&mut self, a: Answer, ms: u32) {
        if let Answer::Level(dbm) = a {
            self.rooms.finder().hear(dbm, ms.min(1_000));
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub(super) fn draw_finder<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        let hz = self.here.hears;
        let (last, voice, heard, base) = { let f = self.rooms.finder(); (f.last(), f.voice, f.heard, f.base) };
        if fresh {
            self.rooms.finder().painted = BARS as u8;
            bar(c, Line::new().say(Say::Finder, m).text(), b"");
        }
        if self.shown.new(TITLE, hz) {
            let mut t = Line::new();
            t.frequency(hz);
            fill(c, 84, 18, W - 84, 11, PAPER);
            put(c, t.text(), at(152, 28).right().ink(SOFT));
        }
        if self.shown.new(1, voice as u32) {
            self.more_keys(c, m, Cap::Band, if voice { Say::KeyBeeps } else { Say::KeyVoice }, Cap::Exit, Say::KeyBack);
        }
        if self.shown.new(2, last as u32) {
            let mut t = Line::new();
            if last > 0 {
                t.number(last as u32, 1);
            } else {
                t.add(b"-");
            }
            put_in(c, t.text(), at(8, 42).big().ink(if last > 0 { INK } else { SOFT }), 84);
        }
        // The strongest one of the picture.
        let (mut best, mut i) = (0, 0);
        while i < BARS {
            best = best.max(self.rooms.finder().past[i]);
            i += 1;
        }
        if self.shown.new(3, best as u32) {
            let mut t = Line::new();
            if best > 0 {
                t.say(Say::Best, m).add(b" ").number(best as u32, 1);
            }
            fill(c, 84, 32, W - 84, 12, PAPER);
            put(c, t.text(), at(152, 42).right().ink(MARK));
            // Its line runs across the whole picture.
            self.rooms.finder().painted = BARS as u8;
        }
        if self.shown.new(4, heard as u32) {
            fill(c, 0, 50, W, 63, PAPER);
            if heard {
                fill(c, 4, FLOOR, 2 * BARS as i16, 1, LINE);
            } else {
                put(c, Line::new().say(Say::Turn1, m).text(), at(W / 2, 68).mid().ink(SOFT));
                put(c, Line::new().say(Say::Turn2, m).text(), at(W / 2, 82).mid().ink(SOFT));
                put(c, Line::new().say(Say::Turn3, m).text(), at(W / 2, 96).mid().ink(SOFT));
            }
            self.rooms.finder().painted = BARS as u8;
        }
        if !heard {
            return;
        }
        // Like the beam of a radar the newest bar runs from left to right, with a gap in front of it.
        let f = self.rooms.finder();
        let (next, all) = (f.next as usize, f.painted as usize >= BARS);
        let mut i = if all { next } else { f.painted as usize };
        let mut left = if all { BARS } else { (next + BARS - i) % BARS };
        f.painted = f.next;
        while left > 0 {
            let v = f.past[i];
            let high = (v.saturating_sub(base) as i16).clamp((v > 0) as i16, TALL);
            let x = 4 + 2 * i as i16;
            fill(c, x, FLOOR - TALL - 1, 2, TALL + 1 - high, PAPER);
            fill(c, x, FLOOR - high, 2, high, GREEN);
            if best > base {
                fill(c, x, FLOOR - 1 - ((best - base) as i16).min(TALL), 2, 1, MARK);
            }
            i = (i + 1) % BARS;
            left -= 1;
        }
        fill(c, 4 + 2 * next as i16, FLOOR - TALL - 1, 2, TALL + 1, DIM);
    }
}
