//! A quiet channel: the radio listens to all of them for a minute, a moment each, over and over, and suggests the one with the least going on. For a family that's the 22 family channels; for a ham on
//! a ham channel the frequencies in the 2-meter band where radios talk to each other directly. It can't know who comes later.
//!
//! It lies in the memory chip (`extra.rs`), in one part with matching a radio and finding a transmitter.

use super::draw::{at, bar, fill, put, GREEN, LINE, MARK, PAPER, SOFT};
use super::extras::{room, Rooms};
use super::*;
use crate::extra_words::Say;
use crate::keycaps::Cap;
use crate::paint::{Canvas, W};
use crate::rules::Use;

const MANY: usize = 22;
/// For so long it listens, in milliseconds.
const LONG: u32 = 60_000;
const WIDE: i16 = 7;
const LEFT: i16 = 3;
const FLOOR: i16 = 108;
const TALL: i16 = 42;

#[derive(Clone)]
pub struct Quiet {
    /// How often somebody was on each of them, and how often it has listened.
    busy: [u16; MANY],
    rounds: u16,
    next: u8,
    /// Milliseconds so far.
    spent: u32,
    ham: bool,
    begun: bool,
}

impl Quiet {
    pub const NEW: Quiet = Quiet { busy: [0; MANY], rounds: 0, next: 0, spent: 0, ham: false, begun: false };

    /// The n-th of them, from 0 on, in hertz. Hams: the usual frequencies without a repeater, every 15 kHz from 146.415 and from 147.420 MHz on, without the one where everybody calls.
    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    fn hz(&self, n: usize) -> u32 {
        if !self.ham {
            family::hears(n as u8 + 1)
        } else if n < 11 {
            146_415_000 + (n + (n > 6) as usize) as u32 * 15_000
        } else {
            147_420_000 + (n - 11) as u32 * 15_000
        }
    }

    /// The best one so far. Among those that are equally quiet not the first one, where every radio begins, nor the ones in the middle, where only little power is allowed.
    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub fn best(&self) -> usize {
        let (mut best, mut least, mut n) = (0, u32::MAX, 0);
        while n < MANY {
            let plain = !self.ham && (n == 0 || n >= 7 && n < 14);
            let v = self.busy[n] as u32 * 2 + plain as u32;
            if v < least {
                (best, least) = (n, v);
            }
            n += 1;
        }
        best
    }

    #[cfg(test)]
    pub fn so_far(&self) -> (&[u16; MANY], u16, u32) {
        (&self.busy, self.rounds, self.spent)
    }
}

room!(quiet, Quiet, ".extra2.room");

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub(super) fn quiet_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        match go {
            Go::Side => self.home(m),
            Go::Back => self.wants = Some(Part::List),
            // Once more, from the beginning.
            Go::Lime => {
                let ham = self.rooms.quiet().ham;
                *self.rooms.quiet() = Quiet { ham, begun: true, ..Quiet::NEW };
            }
            Go::Ok => {
                let q = self.rooms.quiet();
                let (n, ham) = (q.best(), q.ham);
                let hz = q.hz(n);
                self.go(Screen::Channel);
                if ham {
                    self.to_frequency(hz, m);
                    self.kept.vfo.shift = Shift::None;
                    self.kept.vfo.tone = 0;
                } else {
                    self.tune(Place { group: Group::Family, n: n as u16 + 1 }, m);
                }
                self.look_again(m);
                self.meant();
            }
            _ => {}
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub(super) fn quiet_probe(&mut self) -> Option<Probe> {
        let ham = self.kept.owner.ham && rules::used_for(self.here.hears) == Use::Ham;
        let q = self.rooms.quiet();
        if !q.begun {
            (q.begun, q.ham) = (true, ham);
        }
        if q.spent >= LONG {
            // It has heard enough, and goes on hearing its channel.
            return None;
        }
        let hears = q.hz(q.next as usize % MANY);
        Some(Probe::Level(Tuning { hears, wide: false, am: false, tone: Tone::None, squelch: 1 }))
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub(super) fn quiet_answer(&mut self, a: Answer, ms: u32) {
        let q = self.rooms.quiet();
        let Answer::Level(dbm) = a else { return };
        q.spent += ms.min(1_000);
        q.busy[q.next as usize % MANY] += (dbm > SOMEBODY) as u16;
        q.next += 1;
        if q.next as usize >= MANY {
            (q.next, q.rounds) = (0, q.rounds + 1);
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub(super) fn draw_quiet<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        let q = self.rooms.quiet();
        let (best, left, ham, rounds) = (q.best(), LONG.saturating_sub(q.spent).div_ceil(1_000), q.ham, q.rounds.max(1) as i32);
        let hz = q.hz(best);
        if fresh {
            bar(c, Line::new().say(Say::QuietOne, m).text(), b"");
            fill(c, LEFT, FLOOR, MANY as i16 * WIDE, 1, LINE);
        }
        if self.shown.new(1, (left == 0) as u32) {
            // At the end one can have it done once more.
            self.more_keys(c, m, Cap::Menu, Say::KeyGo, if left == 0 { Cap::Band } else { Cap::Exit }, if left == 0 { Say::KeyAgain } else { Say::KeyBack });
        }
        if self.shown.new(2, hz) {
            let mut t = Line::new();
            if ham {
                t.frequency(hz);
            } else {
                t.word(Word::ChannelNo, self.lang, best as u32 + 1);
            }
            fill(c, 0, 18, W, 21, PAPER);
            put(c, t.text(), at(6, 35).name());
        }
        if self.shown.new(3, left) {
            let mut t = Line::new();
            if left > 0 {
                t.with(Line::new().say(Say::QuietSoFar, m).text(), left);
            } else {
                t.say(Say::QuietDone, m);
            }
            fill(c, 0, 42, W, 13, PAPER);
            put(c, t.text(), at(6, 52).ink(SOFT));
        }
        let mut n = 0;
        while n < MANY {
            let q = self.rooms.quiet();
            let high = if q.busy[n] == 0 { 0 } else { (q.busy[n] as i32 * TALL as i32 / rounds).clamp(2, TALL as i32) as i16 };
            let chosen = n == best;
            if self.shown.new(4 + n, high as u32 | (chosen as u32) << 8) {
                let x = LEFT + n as i16 * WIDE;
                fill(c, x, FLOOR - TALL - 1, WIDE, TALL + 1 - high, PAPER);
                fill(c, x, FLOOR - high, WIDE, high, PAPER);
                fill(c, x + 1, FLOOR - high, WIDE - 2, high, GREEN);
                fill(c, x, FLOOR, WIDE, 1, LINE);
                fill(c, x + 1, FLOOR + 1, WIDE - 2, 3, if chosen { MARK } else { PAPER });
            }
            n += 1;
        }
    }
}
