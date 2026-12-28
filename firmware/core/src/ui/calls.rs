//! Who was on the air since the radio was turned on: every call it has heard, the newest first, with its channel, how long ago that was and for how long somebody talked. Nobody says who
//! they are on the air, so there are no names of people. The radio itself remembers the calls (`Heard`), this only shows them. It lies in the memory chip (`extra.rs`), with the list of the extras.

use super::draw::{at, bar, fill, pages, put, put_in, DIM, DIM_ON_MARK, GREEN, INK, MARK, PAPER, SOFT, TITLE};
use super::extras::{room, Rooms};
use super::*;
use crate::extra_words::Say;
use crate::fonts::BODY;
use crate::keycaps::Cap;
use crate::paint::{Canvas, W};
use crate::rules::{used_for, Use};

/// The call the mark is at, while it isn't at the top. Then it stays there when new ones come in.
#[derive(Clone)]
pub struct Calls((u32, u32));

impl Calls {
    pub const NEW: Calls = Calls((0, 0));
}

room!(calls, Calls, ".extra0.room");

/// The part of the first line that changes while somebody talks.
const LENGTH: usize = 5;

impl Ui {
    /// The call in this line, or zeros. The weather stations never stop, so they don't call anybody.
    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    pub(super) fn call(&self, mut row: u8) -> (u32, u32) {
        let mut i = 0;
        while i < self.heard.list.len() && self.heard.list[i].0 != 0 {
            let e = self.heard.list[i];
            if e.0 >> 12 != Group::Weather as u32 && used_for(e.0) != Use::Weather {
                if row == 0 {
                    return e;
                }
                row -= 1;
            }
            i += 1;
        }
        (0, 0)
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    fn calls(&self) -> u8 {
        let mut n = 0;
        while self.call(n).0 != 0 {
            n += 1;
        }
        n
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    pub(super) fn calls_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        let last = self.calls().max(1) - 1;
        match go {
            Go::Up => self.row = if self.row == 0 { last } else { self.row - 1 },
            Go::Down => self.row = if self.row >= last { 0 } else { self.row + 1 },
            Go::Ok => match self.call(self.row).0 {
                0 => {}
                what if what >> 16 == 0 => {
                    self.pick = Place::of(what as u16);
                    self.take(m);
                }
                hz => {
                    self.go(Screen::Channel);
                    self.to_frequency(hz, m);
                }
            },
            Go::Back => self.wants = Some(Part::List),
            Go::Side => self.home(m),
            _ => {}
        }
        self.rooms.calls().0 = self.call(self.row);
    }

    /// Something new comes in at the top. The mark goes down with its call, unless it's at the top itself: then whoever talks now is there.
    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    pub(super) fn calls_follow(&mut self) {
        let mine = self.rooms.calls().0;
        if self.row == 0 || self.call(self.row) == mine {
            return;
        }
        let mut n = self.calls();
        while n > 0 {
            n -= 1;
            let e = self.call(n);
            // If it's that call that goes on, it's at the top now.
            if e.0 == mine.0 {
                self.row = n;
            }
            if e == mine {
                break;
            }
        }
        self.rooms.calls().0 = self.call(self.row);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    pub(super) fn draw_calls<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        let (lang, many) = (self.kept.lang, self.calls());
        if fresh {
            self.keys(c, Cap::Menu, Word::KeyGo, Cap::Exit, Word::KeyBack);
        }
        let (page, of) = (self.row as u32 / 4, (many as u32 + 3) / 4);
        if self.shown.new(TITLE, page << 16 | of) {
            bar(c, Line::new().say(Say::WhoWas, lang, m).as_str(), pages(page, of).as_str());
        }
        if many == 0 {
            if fresh {
                put(c, Line::new().say(Say::Nobody, lang, m).as_str(), at(W / 2, 58).head().mid());
                put(c, Line::new().say(Say::SinceOn, lang, m).as_str(), at(W / 2, 76).mid().ink(SOFT));
            }
            return;
        }
        for i in 0..4 {
            let row = page as u8 * 4 + i;
            let (what, when) = self.call(row);
            let y = 15 + i as i16 * 24;
            let (chosen, talks) = (row == self.row, row == 0 && st.somebody());
            let (ago, long) = (self.now.wrapping_sub(when & !LONG) / 60_000, when & LONG);
            let (paper, ink, soft) = if chosen { (MARK, PAPER, DIM_ON_MARK) } else { (PAPER, INK, DIM) };
            let anew = self.shown.new(1 + i as usize, what.wrapping_mul(0x9E37_79B1) ^ ago << 2 ^ (talks as u32) << 1 ^ chosen as u32);
            if anew {
                fill(c, 0, y, W, 24, if what == 0 { PAPER } else { paper });
                let mut right = Line::new();
                match ago {
                    _ if what == 0 => continue,
                    0 => right.say(if talks { Say::Now } else { Say::JustNow }, lang, m),
                    1..=59 => right.say_with(Say::MinutesAgo, ago, lang, m),
                    _ => right.say_with(Say::HoursAgo, ago / 60, lang, m),
                };
                if talks {
                    fill(c, 0, y, 3, 24, GREEN);
                }
                let mut t = Line::new();
                let p = Place::of(what as u16);
                if what >> 16 != 0 {
                    t.frequency(what);
                } else if let Some(h) = self.book.at(m, p, &self.kept) {
                    self.name_of(&mut t, p, &h);
                    put(c, Line::new().frequency(h.hears).as_str(), at(6, y + 21).ink(soft).on(paper));
                }
                t.fit(&BODY, 146 - BODY.width(right.as_str()));
                put(c, t.as_str(), at(6, y + 10).ink(ink).on(paper));
                put(c, right.as_str(), at(156, y + 10).right().ink(if chosen { PAPER } else { SOFT }).on(paper));
            }
            // While somebody talks, only this little piece is painted every second.
            let part = LENGTH + i as usize;
            if what != 0 && (self.shown.new(part, long + 1) || anew) {
                let mut t = Line::new();
                if long < 60 {
                    t.say_with(Say::ForSeconds, long, lang, m);
                } else {
                    t.say_with(Say::ForMinutes, long / 60, lang, m);
                }
                put_in(c, t.as_str(), at(84, y + 21).right().ink(soft).on(paper), 156);
            }
        }
    }
}
