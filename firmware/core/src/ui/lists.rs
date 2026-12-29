//! The groups, the channels of a group, who's on the air, and the first questions with their places: one of the parts that lie in the memory chip (`crate::extra`). `Screen::house` says which
//! screens live here. The program fetches it as soon as one of them is shown or gets a key.

use super::draw::{at, bar, check, fill, line, pages, put, put_in, ticked, BAR, DIM, DIM_ON_MARK, GREEN, GREEN_DARK, INK, LINE, MARK, MARK_DARK, ORANGE, PAPER, SOFT, TITLE};
use super::*;
use crate::fonts::BODY;
use crate::keycaps::Cap;
use crate::paint::{Canvas, W};

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    pub(super) fn lists_open<M: Memory>(&mut self, _: &mut M) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    pub(super) fn lists_probe<M: Memory>(&mut self, _: &mut M) -> Option<Probe> {
        None
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    pub(super) fn lists_answer(&mut self, _: Answer, _: u32) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    pub(super) fn lists_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        let row = self.row;
        let lines = match self.screen {
            Screen::Groups => self.groups().1 as u8,
            Screen::Uses => 3,
            Screen::Places => 5,
            _ => 0,
        };
        match (self.screen, go) {
            // In lists the arrows move the mark.
            (_, Go::Up | Go::Down) if lines > 0 => self.row = (row + if go == Go::Up { lines - 1 } else { 1 }) % lines,
            (Screen::Groups, Go::Lime) => self.row = (row + 1) % lines,
            (Screen::Groups, Go::Ok) => self.enter(self.groups().0[row as usize % 10], m),
            // Each one has its own number, also one that isn't in the list. 0 is the tenth.
            (Screen::Groups, Go::Digit(d)) => self.enter(Group::ALL[(d as usize + 9) % 10], m),

            (Screen::Uses, Go::Ok) => {
                let u = &mut self.kept.uses;
                u.family ^= row == 0;
                u.ham ^= row == 1;
                u.listen ^= row == 2;
            }
            // What comes next the program decides: it may be a question that's in another part.
            (Screen::Uses, Go::Lime) | (Screen::Found, Go::Ok) if self.asking => self.done = Some(self.screen),
            (Screen::Found, Go::Back) => self.ask_zip(self.slot, m),
            // Back to the question before this one. The first has only the language before it.
            (Screen::Zip, Go::Back) if self.asking && self.digits == 0 => {
                self.row = 0;
                self.go(Screen::Uses);
            }
            (Screen::Uses, Go::Back) => {
                if self.languages > 0 {
                    self.wants = Some(Part::Tongues);
                }
            }

            (Screen::Zip, Go::Digit(d)) => {
                // A sixth digit begins a new code.
                if self.digits == 5 {
                    (self.code, self.digits) = (0, 0);
                }
                self.code = self.code * 10 + d as u32;
                self.digits += 1;
                self.zip = if self.digits == 5 { self.book.zip(m, self.code) } else { None };
            }
            (Screen::Zip, Go::Back) if self.digits > 0 => {
                self.code /= 10;
                self.digits -= 1;
                self.zip = None;
            }
            (Screen::Zip, Go::Back) => {
                self.row = self.slot;
                self.go(Screen::Places);
            }
            (Screen::Zip, Go::Ok) => {
                if self.zip.is_some() {
                    let i = self.slot as usize % 5;
                    if core::mem::replace(&mut self.kept.zips[i], self.code) != self.code {
                        self.kept.areas[i] = UNKNOWN;
                    }
                    self.travel(self.slot, m);
                } else if self.asking && self.digits == 0 {
                    self.done = Some(Screen::Zip);
                }
            }
            (Screen::Places, Go::Ok) if self.kept.zips[row as usize % 5] != 0 => self.travel(row, m),
            // Typing over a place gives it another ZIP code.
            (Screen::Places, Go::Ok | Go::Digit(_)) => {
                self.ask_zip(row, m);
                if go != Go::Ok {
                    self.lists_key(go, m);
                }
            }

            (Screen::List, Go::Up | Go::Down | Go::Hash) => self.look_at(go, m),
            (Screen::List, Go::Ok) => self.take(m),
            (Screen::Busy, Go::Up | Go::Down) => {
                self.follow = false;
                // The arrows go along the bars as they go along the channels.
                let n = self.bars();
                self.rank = (self.rank + if go == Go::Up { 1 } else { n - 1 }) % n;
            }
            (Screen::Busy, Go::Ok) => {
                if let Some(c) = self.bar(self.rank, m) {
                    self.pick = self.behind(self.rank).unwrap_or(Place::FIRST);
                    if self.kept.group == Group::Vfo {
                        self.go(Screen::Channel);
                        self.dial(c.hears, self.usual(m), m);
                    } else {
                        self.take(m);
                    }
                }
            }
            (Screen::Places, Go::Back) => self.back(),
            (_, Go::Back) | (Screen::Found, Go::Ok) | (Screen::Busy, Go::Side) => self.home(m),
            _ => {}
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    pub(super) fn draw_lists<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        match self.screen {
            Screen::Groups => self.draw_groups(c, fresh),
            Screen::List => self.draw_list(c, st, m, fresh),
            Screen::Busy => self.draw_busy(c, m, fresh),
            Screen::Uses => self.draw_uses(c, fresh),
            Screen::Zip => self.draw_zip(c, fresh),
            Screen::Places => self.draw_places(c, fresh),
            _ if fresh => self.draw_found(c, m),
            _ => {}
        }
    }

    /// Another line of the list, or another page, and into the speaker with it.
    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    fn look_at<M: Memory>(&mut self, go: Go, m: &mut M) {
        let count = self.book.count(self.pick.group, self.kept.owner.gmrs).max(1);
        self.rank = match go {
            Go::Up => (self.rank + count - 1) % count,
            Go::Down => (self.rank + 1) % count,
            // From the last page to the top.
            _ if self.rank / 4 == (count - 1) / 4 => 0,
            _ => (self.rank / 4 + 1) * 4,
        };
        if let Some(p) = self.book.nth(self.pick.group, self.rank, self.kept.owner.gmrs) {
            self.pick = p;
            self.look_again(m);
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    fn draw_groups<C: Canvas>(&mut self, c: &mut C, fresh: bool) {
        if fresh {
            self.keys(c, Cap::Menu, Word::KeyOpen, Cap::UpDown, Word::KeyChoose);
        }
        let (groups, count) = self.groups();
        let page = self.row as usize / 5;
        if self.shown.new(TITLE, page as u32) {
            bar(c, self.text(Word::Groups), pages(page as u32, count.div_ceil(5) as u32).text());
        }
        for i in 0..5 {
            let (k, y) = (page * 5 + i, 16 + i as i16 * 19);
            let chosen = self.row as usize == k;
            if !self.shown.new(1 + i, (k * 2 + chosen as usize) as u32) {
                continue;
            }
            let Some(&g) = groups[..count].get(k) else {
                fill(c, 0, y, W, 18, PAPER);
                continue;
            };
            let mut n = Line::new();
            match self.book.count(g, self.kept.owner.gmrs) {
                0 => n.add(self.text(Word::Nothing)),
                k => n.number(k as u32, 1),
            };
            line(c, y, 18, chosen, 1, self.text(g.word()), n.text());
        }
    }

    /// Four channels at a time, two lines each: name and distance, frequency and what it's for.
    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    fn draw_list<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        if fresh {
            self.keys(c, Cap::Menu, Word::KeyGo, Cap::Exit, Word::KeyBack);
        }
        let (group, gmrs) = (self.pick.group, self.kept.owner.gmrs);
        // Which page of how many, in place of the battery.
        let (page, of) = (self.rank / 4, self.book.count(group, gmrs).div_ceil(4));
        if self.shown.new(TITLE, (page as u32) << 16 | of as u32) {
            bar(c, self.text(group.word()), pages(page as u32, of as u32).text());
        }
        for i in 0..4 {
            let y = 15 + i * 24;
            let rank = page + page * 3 + i;
            let part = 1 + i as usize;
            let Some(p) = self.book.nth(group, rank, gmrs) else {
                if self.shown.new(part, 0) {
                    fill(c, 0, y as i16, W, 24, PAPER);
                }
                continue;
            };
            let chosen = rank == self.rank;
            // A green mark: somebody was heard there in the last hour, or right now.
            let ago = self.heard.ago(self.logged(p), self.now);
            let mark = if chosen && st.audio { 2 } else { ago.is_some_and(|a| a < 60) as u32 };
            if !self.shown.new(part, (p.key() as u32) << 3 | mark << 1 | chosen as u32) {
                continue;
            }
            let Some(h) = self.book.at(m, p, &self.kept) else { continue };
            let (paper, ink, soft) = if chosen { (MARK, PAPER, DIM_ON_MARK) } else { (PAPER, INK, DIM) };
            let y = y as i16;
            fill(c, 0, y, W, 24, paper);
            if mark > 0 {
                fill(c, 0, y, 3, 24, if mark == 2 { GREEN } else { GREEN_DARK });
            }
            let mut right = Line::new();
            match h.near {
                Some(n) => {
                    right.distance(&n, self.lang);
                }
                None if group == Group::Family => {
                    let code = self.kept.codes[p.n as usize - 1];
                    if code > 0 {
                        self.code_text(&mut right, code);
                    }
                }
                None => {}
            }
            let mut t = Line::new();
            self.name_of(&mut t, p, &h);
            // The name gives way to the distance.
            t.fit(&BODY, 146 - BODY.width(right.text()));
            put(c, t.text(), at(6, y + 10).ink(ink).on(paper));
            put(c, right.text(), at(156, y + 10).right().ink(if chosen { PAPER } else { SOFT }).on(paper));
            let mut t = Line::new();
            t.frequency(h.hears).add(b" ");
            self.detail(&mut t, &h);
            put(c, t.text(), at(6, y + 21).ink(soft).on(paper));
        }
    }

    /// A bar for each channel, all of them refreshed several times a second, and a word about the marked one.
    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    fn draw_busy<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        const FLOOR: i16 = 76;
        const TALL: i16 = 57;
        if fresh {
            bar(c, self.text(self.kept.group.word()), b"");
            fill(c, 4, FLOOR, 152, 1, LINE);
            self.keys(c, Cap::Menu, Word::KeyGo, Cap::Exit, Word::KeyBack);
        }
        let n = self.bars() as i16;
        let wide = (152 / n).min(9);
        let left = (W - n * wide) / 2;
        for i in 0..n {
            let dbm = self.levels[i as usize];
            // From -122 to -50 dBm.
            let high = ((dbm + 122) * TALL / 72).clamp(1, TALL);
            let marked = self.rank == i as u16;
            let somebody = dbm > SOMEBODY;
            if self.shown.new(3 + i as usize, high as u32 | (marked as u32) << 8 | (somebody as u32) << 9) {
                let x = left + i * wide;
                let ink = match (marked, somebody) {
                    (true, true) => MARK,
                    (true, false) => MARK_DARK,
                    (_, true) => GREEN,
                    _ => LINE,
                };
                fill(c, x, FLOOR - TALL, wide - 1, TALL - high, PAPER);
                fill(c, x, FLOOR - high, wide - 1, high, ink);
                fill(c, x, FLOOR + 2, wide - 1, 2, if marked { MARK } else { PAPER });
            }
        }
        let somebody = self.levels[self.rank as usize % self.levels.len()] > SOMEBODY;
        if self.shown.new(1, self.rank as u32 | (somebody as u32) << 16) {
            if let Some(h) = self.bar(self.rank, m) {
                // The name has a line for itself. In frequency mode that's the frequency.
                let (mut t, mut hz) = (Line::new(), Line::new());
                hz.frequency(h.hears);
                match self.behind(self.rank).filter(|_| self.kept.group != Group::Vfo) {
                    Some(p) => self.name_of(&mut t, p, &h),
                    None => core::mem::swap(&mut t, &mut hz),
                }
                self.draw_who(c, &mut t, hz.text(), somebody);
            }
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    fn draw_uses<C: Canvas>(&mut self, c: &mut C, fresh: bool) {
        if fresh {
            bar(c, self.text(Word::SetUp), b"");
            self.say(c, Word::WhatFor, at(W / 2, 31).head().mid());
            self.keys(c, Cap::Menu, Word::KeyTick, Cap::Band, Word::KeyNext);
        }
        let u = self.kept.uses;
        for (i, (what, on)) in [(Word::UseFamily, u.family), (Word::UseHam, u.ham), (Word::UseListen, u.listen)].into_iter().enumerate() {
            let chosen = self.row == i as u8;
            if self.shown.new(i, on as u32 * 2 + chosen as u32) {
                ticked(c, 39 + i as i16 * 24, chosen, on, 0, self.text(what));
            }
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    fn draw_zip<C: Canvas>(&mut self, c: &mut C, fresh: bool) {
        if fresh {
            bar(c, self.text(if self.asking { Word::SetUp } else { PLACES[self.slot as usize % 5] }), b"");
            self.say(c, Word::WhereAre, at(W / 2, 31).head().mid());
        }
        // The digits from the left, as they were typed.
        let mut rest = self.code;
        for i in (0..5u8).rev() {
            let d = if i < self.digits { rest % 10 } else { 10 };
            if i < self.digits {
                rest /= 10;
            }
            let next = i == self.digits;
            if self.shown.new(i as usize, d * 2 + next as u32) {
                let x = 13 + i as i16 * 27;
                fill(c, x, 40, 25, 32, if next { MARK } else { LINE });
                fill(c, x + 1, 41, 23, 30, BAR);
                let mut t = Line::new();
                if d < 10 {
                    t.number(d, 1);
                }
                put(c, t.text(), at(x + 13, 66).big().mid().on(BAR));
            }
        }
        // What the lists say: the code itself, or the nearest one they know, or nothing.
        let (word, ink) = match (self.digits, self.zip) {
            (5, None) => (Word::NoZip, ORANGE),
            (5, Some(z)) if z.code == self.code => (Word::FoundZip, GREEN),
            (5, Some(_)) => (Word::NearZip, GREEN),
            _ => (Word::TypeZip, SOFT),
        };
        let code = self.zip.map_or(0, |z| z.code);
        if self.shown.new(5, word as u32 ^ code << 8) {
            put_in(c, self.text(word), at(2, 88).mid().ink(ink), 158);
            let mut t = Line::new();
            if let Some(z) = self.zip {
                t.number(z.code, 5).add(b" ").own(&z.state);
            }
            put_in(c, t.text(), at(2, 105).head().mid(), 158);
        }
        // Green goes on, skips the question, or has nothing to do yet. Red deletes, then leads back.
        let green = match self.digits {
            0 if self.asking => Some(Word::KeySkip),
            _ => self.zip.map(|_| Word::KeyNext),
        };
        let red = if self.digits > 0 { Word::KeyDelete } else { Word::KeyBack };
        if self.shown.new(6, green.map_or(0, |w| w as u32) << 8 | red as u32) {
            match green {
                Some(w) => self.keys(c, Cap::Menu, w, Cap::Exit, red),
                None => self.keys(c, Cap::Exit, red, Cap::None, Word::Blank),
            }
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    fn draw_found<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M) {
        let mut t = Line::new();
        t.add(self.text(Word::NearBy)).add(b" ").number(self.kept.zip().unwrap_or(0), 5);
        let state = self.kept.zip().and_then(|code| self.book.zip(m, code)).map_or([b' '; 2], |z| z.state);
        let mut right = Line::new();
        right.own(&state);
        bar(c, t.text(), right.text());
        for i in 0..3 {
            let (n, near, name) = self.book.found(m, i);
            let what = [Word::Repeaters, Word::Airports, Word::Stations][i];
            let y = 28 + i as i16 * 32;
            let mut t = Line::new();
            t.number(n as u32, 1);
            put(c, t.text(), at(26, y).head().right().ink(if n > 0 { MARK } else { DIM }));
            self.say(c, what, at(33, y - 1));
            // The nearest one: does that look like the right place?
            if n > 0 {
                let (mut t, mut far) = (Line::new(), Line::new());
                t.own(&name);
                far.distance(&near, self.lang);
                t.fit(&BODY, 122 - BODY.width(far.text()));
                put(c, t.text(), at(33, y + 12).ink(DIM));
                put(c, far.text(), at(158, y + 12).right().ink(SOFT));
            }
            if i < 2 {
                fill(c, 33, y + 17, 122, 1, LINE);
            }
        }
        let last = !self.kept.uses.family && !self.kept.uses.ham;
        let green = if self.asking && !last { Word::KeyNext } else { Word::KeyStart };
        self.keys(c, Cap::Menu, green, Cap::Exit, Word::KeyNewZip);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    fn draw_places<C: Canvas>(&mut self, c: &mut C, fresh: bool) {
        if fresh {
            bar(c, self.text(Word::Places), b"");
            self.keys(c, Cap::Menu, Word::KeyGo, Cap::Exit, Word::KeyBack);
        }
        for (i, w) in PLACES.into_iter().enumerate() {
            let chosen = self.row == i as u8;
            let code = self.kept.zips[i];
            let here = code != 0 && self.kept.place == i as u8;
            if self.shown.new(i, code << 2 | (here as u32) << 1 | chosen as u32) {
                let mut t = Line::new();
                match code {
                    0 => t.add(b"-----"),
                    n => t.number(n, 5),
                };
                let y = 16 + i as i16 * 19;
                line(c, y, 18, chosen, 0, b"", t.text());
                let (paper, ink) = if chosen { (MARK, PAPER) } else { (PAPER, INK) };
                self.say(c, w, at(24, y + 14).ink(ink).on(paper));
                if here {
                    check(c, 9, y + 4, if chosen { PAPER } else { GREEN });
                }
            }
        }
    }
}
