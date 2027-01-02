//! "Where am I?": for half a minute the radio listens to the weather stations and all over the FM dial, and then works out from that where it is (`crate::position`). The green key gives that ZIP code to one of
//! the owner's five places. Whoever is asked for a ZIP code, at the very beginning or somewhere new, gets here with the lime key, and goes back there with the answer typed in.
//!
//! Nothing is in the speaker meanwhile. And it only says what it's sure of: if other places fit nearly as well, it says that, and that it's better outside.

use super::draw::{at, bar, fill, fitting, put, Put, GREEN, LINE, MARK, PAPER, SOFT};
use super::extras::{room, Rooms};
use super::*;
use crate::extra_words::Say;
use crate::keycaps::Cap;
use crate::paint::{Canvas, W};
use crate::position::{Found, Search, CHANNELS, LOWEST, STEPS, WEATHER};

/// What `Ui::value` says when the question for a ZIP code sends somebody here.
pub(super) const ASKED: u16 = u16::MAX;
/// A strength of 0 on the FM chip, in dBm.
const ZERO: i16 = -107;

/// What it says before it begins, and when it isn't sure.
#[cfg_attr(target_arch = "arm", link_section = ".extra19")]
static PAGES: [[Say; 5]; 2] = [[Say::Outside1, Say::Outside2, Say::Listens1, Say::Listens2, Say::Listens3], [Say::NotSure, Say::NoWord, Say::NotSure1, Say::NotSure2, Say::NotSure3]];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    /// Before it begins, it says what it's going to do.
    Tells,
    Weather,
    Dial,
    Thinks,
    Done,
}

#[derive(Clone)]
pub struct Position {
    pub(super) stage: Stage,
    /// The question for a ZIP code wants to know.
    asked: bool,
    /// The weather channel or the step of the dial it's at.
    step: u8,
    /// How strong each channel came in, 128 more for a station (`Search::bar`). And so many of them are on the screen.
    bars: [u8; CHANNELS],
    painted: u8,
    found: Option<Found>,
    search: Search,
}

impl Position {
    pub const NEW: Position = Position { stage: Stage::Tells, asked: false, step: 0, bars: [0; CHANNELS], painted: 0, found: None, search: Search::NEW };

    #[cfg(test)]
    pub fn answer(&self) -> Option<Found> {
        self.found
    }
}

room!(position, Position, ".extra19.room");

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    pub(super) fn position_open<M: Memory>(&mut self, _: &mut M) {
        self.rooms.position().asked = self.value == ASKED;
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    pub(super) fn position_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        let p = self.rooms.position();
        let (asked, stage, found) = (p.asked, p.stage, p.found.filter(|f| f.sure));
        match (go, stage, found) {
            (Go::Ok, Stage::Done, Some(f)) => {
                let z = Zip { code: f.code, state: f.state, spot: f.at };
                if asked {
                    // As if it had been typed. Whoever knows better can still change it.
                    self.ask_zip(self.slot);
                    self.digits = 5;
                } else {
                    // The one for journeys, so that nobody loses their home to a key pressed too fast.
                    self.go(Screen::Places);
                    (self.row, self.came) = (4, Screen::Channel);
                }
                (self.code, self.zip) = (z.code, Some(z));
            }
            (Go::Ok, ..) if !self.book.has_lists() => self.tell(Notice::NoLists),
            (Go::Ok, Stage::Tells | Stage::Done, _) => {
                (p.stage, p.step) = (Stage::Weather, 0);
                p.search.restart();
                self.repaint();
            }
            // Stop.
            (Go::Back, Stage::Weather | Stage::Dial | Stage::Thinks, _) => {
                p.stage = Stage::Tells;
                self.repaint();
            }
            (Go::Back, ..) if asked => self.ask_zip(self.slot),
            (Go::Back, ..) => self.wants = Some(Part::List),
            (Go::Side, ..) => self.home(m),
            _ => {}
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    pub(super) fn position_probe<M: Memory>(&mut self, m: &mut M) -> Option<Probe> {
        let p = self.rooms.position();
        match p.stage {
            Stage::Weather => Some(Probe::Level(Tuning { hears: channels::weather(p.step), wide: true, am: false, tone: Tone::None, squelch: 1 })),
            Stage::Dial => Some(Probe::Dial(LOWEST + p.step as u32 * 100_000)),
            Stage::Thinks => {
                // The radio is back on its channel.
                if p.search.work(m) {
                    (p.found, p.stage) = (Some(p.search.found(m)), Stage::Done);
                    self.repaint();
                }
                None
            }
            _ => None,
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    pub(super) fn position_answer(&mut self, a: Answer, _: u32) {
        let p = self.rooms.position();
        let Answer::Level(dbm) = a else { return };
        let step = p.step as usize;
        if p.stage == Stage::Weather {
            p.search.weather[step % WEATHER] = dbm.clamp(-128, 0) as i8;
            p.step += 1;
            if step + 1 == WEATHER {
                (p.stage, p.step) = (Stage::Dial, 0);
            }
            return;
        }
        if p.stage == Stage::Dial {
            p.search.dial[step % STEPS] = (dbm - ZERO).clamp(0, 127) as u8;
            p.step += 1;
            if step >= 2 && step % 2 == 0 {
                // Now it's known what's on both sides of the one before.
                p.bars[step / 2 - 1] = p.search.bar(step / 2 - 1);
            }
            if step + 1 == STEPS {
                p.stage = Stage::Thinks;
            }
        }
    }

    /// A line of text, with a number if it has room for one.
    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    #[inline(never)]
    fn position_line<C: Canvas, M: Memory>(c: &mut C, m: &mut M, w: Say, n: u32, p: Put) {
        let mut t = Line::new();
        t.with(Line::new().say(w, m).text(), n);
        put(c, t.text(), p);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    pub(super) fn position_draw<C: Canvas, M: Memory>(&mut self, c: &mut C, _: &Status, m: &mut M, fresh: bool) {
        let p = self.rooms.position();
        let (stage, found) = (p.stage, p.found);
        let sure = found.filter(|f| f.sure && stage == Stage::Done);
        if fresh {
            p.painted = 0;
            bar(c, Line::new().say(Say::Position, m).text(), b"");
            let (green, what) = match stage {
                Stage::Tells => (Cap::Menu, Say::KeyListen),
                Stage::Done => (Cap::Menu, if sure.is_some() { Say::KeyUse } else { Say::KeyAgain }),
                _ => (Cap::None, Say::NoWord),
            };
            self.more_keys(c, m, green, what, Cap::Exit, if green == Cap::None { Say::KeyStop } else { Say::KeyBack });
        }
        if !matches!(stage, Stage::Tells | Stage::Done) {
            return self.draw_dial_so_far(c, m, stage);
        }
        if !fresh {
            return;
        }
        let soft = at(W / 2, 30).mid().ink(SOFT);
        let Some(f) = sure else {
            // Two large lines and three small ones.
            for (i, &w) in PAGES[(stage == Stage::Done) as usize].iter().enumerate() {
                let y = i as i16;
                Ui::position_line(c, m, w, 0, if i < 2 { at(W / 2, 37 + 17 * y).head().mid() } else { soft.y(49 + 13 * y) });
            }
            return;
        };
        Ui::position_line(c, m, Say::ProbablyNear, 0, soft);
        let mut t = Line::new();
        t.own(&f.town);
        put(c, t.text(), at(W / 2, 51).font(fitting(t.text(), 152)).mid().ink(MARK));
        let mut t = Line::new();
        t.number(f.code, 5).add(b" ").own(&f.state);
        put(c, t.text(), at(W / 2, 70).head().mid());
        Ui::position_line(c, m, Say::GiveOrTake, f.miles as u32, soft.y(87));
        // The square on the hams' map of the world: a letter for every 20 degrees and 10 degrees, a digit for every 2 and 1.
        let (east, north) = (((f.at.x >> 8) - 1) as u32, ((f.at.y >> 8) + 107) as u32);
        let mut t = Line::new();
        t.say(Say::GridSquare, m).add(&[b' ', b'A' + (east / 20) as u8, b'A' + (north / 10) as u8]).number(east % 20 / 2 * 10 + north % 10, 2);
        put(c, t.text(), soft.y(103));
    }

    /// While it listens: the dial so far, a bar for each channel, and the stations among them in green. While it thinks, a line under it says how far that is.
    #[cfg_attr(target_arch = "arm", link_section = ".extra19")]
    fn draw_dial_so_far<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, stage: Stage) {
        const FLOOR: i16 = 84;
        const TALL: i16 = 44;
        let p = self.rooms.position();
        let (heard, done) = match stage {
            Stage::Dial => (p.step.saturating_sub(1) / 2, 0),
            Stage::Thinks => (CHANNELS as u8, p.search.percent()),
            _ => (0, 0),
        };
        let (mut stations, mut k) = (0, 0);
        while k < heard {
            let b = p.bars[k as usize % CHANNELS];
            stations += (b >> 7) as u32;
            if k >= p.painted {
                let high = ((b & 127) as i16 - 20).clamp(1, TALL);
                fill(c, 4 + k as i16 * 3 / 2, FLOOR - high, 1 + (k & 1) as i16, high, if b >> 7 != 0 { GREEN } else { LINE });
            }
            k += 1;
        }
        p.painted = heard;
        if self.shown.new(2, done) {
            fill(c, 4, FLOOR + 1, 152, 2, LINE);
            fill(c, 4, FLOOR + 1, (done * 3 / 2) as i16, 2, MARK);
        }
        if self.shown.new(3, stations) {
            fill(c, 0, 92, W, 14, PAPER);
            Ui::position_line(c, m, Say::HowMany, stations, at(W / 2, 103).mid().ink(SOFT));
        }
        if self.shown.new(4, (stage == Stage::Thinks) as u32) {
            fill(c, 0, 18, W, 16, PAPER);
            Ui::position_line(c, m, if stage == Stage::Thinks { Say::Thinking } else { Say::Listening }, 0, at(W / 2, 31).head().mid());
        }
    }
}
