//! Places: ZIP codes, what's near them, a journey from one to the other, and the first questions about them. One of the parts that lie in the memory chip (`crate::extra`), as the lists do that all of this
//! is about. `Screen::house` says which screens live here. The program also has it look around when the radio is turned on (`Ui::around`).

use super::draw::{at, bar, check, fill, line, put, put_in, ticked, BAR, DIM, GREEN, INK, LINE, MARK, ORANGE, PAPER, SOFT};
use super::*;
use crate::extra_words::Say;
use crate::fonts::BODY;
use crate::keycaps::Cap;
use crate::paint::{Canvas, W};

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    pub(super) fn area_open<M: Memory>(&mut self, _: &mut M) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    pub(super) fn area_probe<M: Memory>(&mut self, _: &mut M) -> Option<Probe> {
        None
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    pub(super) fn area_answer(&mut self, _: Answer, _: u32) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    pub(super) fn area_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        match go {
            Go::Around => return self.look_around(m),
            Go::Travel(slot) => return self.travel(slot, m),
            _ => {}
        }
        self.know(m);
        let row = self.row;
        let lines = match self.screen {
            Screen::Uses => 3,
            Screen::Places => 5,
            _ => 0,
        };
        match (self.screen, go) {
            // In lists the arrows move the mark.
            (_, Go::Up | Go::Down) if lines > 0 => self.row = (row + if go == Go::Up { lines - 1 } else { 1 }) % lines,
            (Screen::Uses, Go::Ok) => {
                let u = &mut self.kept.uses;
                u.family ^= row == 0;
                u.ham ^= row == 1;
                u.listen ^= row == 2;
            }
            // What comes next the program decides: it may be a question that's in another part.
            (Screen::Uses, Go::Lime) | (Screen::Found, Go::Ok) if self.asking => self.done = Some(self.screen),
            (Screen::Found, Go::Back) => self.ask_zip(self.slot),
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
                    let i = self.slot.min(4) as usize;
                    if core::mem::replace(&mut self.kept.zips[i], self.code) != self.code {
                        self.kept.areas[i] = UNKNOWN;
                    }
                    self.travel(self.slot, m);
                } else if self.asking && self.digits == 0 {
                    self.done = Some(Screen::Zip);
                }
            }
            (Screen::Places, Go::Ok) if self.kept.zips[row.min(4) as usize] != 0 => self.travel(row, m),
            // Typing over a place gives it another ZIP code.
            (Screen::Places, Go::Ok | Go::Digit(_)) => {
                self.ask_zip(row);
                if go != Go::Ok {
                    self.area_key(go, m);
                }
            }
            (Screen::Places, Go::Back) => self.back(),
            (_, Go::Back) | (Screen::Found, Go::Ok) => self.home(m),
            _ => {}
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    pub(super) fn draw_area<C: Canvas, M: Memory>(&mut self, c: &mut C, _: &Status, m: &mut M, fresh: bool) {
        match self.screen {
            Screen::Uses => self.draw_uses(c, m, fresh),
            Screen::Zip => {
                self.know(m);
                self.draw_zip(c, m, fresh);
            }
            Screen::Places => self.draw_places(c, fresh),
            _ if fresh => self.draw_found(c, m),
            _ => {}
        }
    }

    /// Whoever asks for a ZIP code may have put in the one that was there. Where that is, only this part knows.
    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    fn know<M: Memory>(&mut self, m: &mut M) {
        if self.screen == Screen::Zip && self.digits == 5 && self.zip.is_none() {
            self.zip = self.book.zip(m, self.code);
        }
    }

    /// What's near the place that's chosen.
    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    fn look_around<M: Memory>(&mut self, m: &mut M) {
        if let Some(z) = self.kept.zip().and_then(|code| self.book.zip(m, code)) {
            self.book.go_to(m, z.spot);
        }
    }

    /// The radio is at another place now: the numbers of its ham and listening channels mean other stations.
    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    fn travel<M: Memory>(&mut self, slot: u8, m: &mut M) {
        let usual = self.usual(m);
        self.unplace(false, m);
        self.kept.place = slot;
        self.slot = slot;
        // The owner has said where it is, or wants to look at another place from here. Either way: no questions, unless it fits first and then doesn't.
        (self.strange, self.check) = (STRANGE, self.now.wrapping_add(SOON));
        // What the scan left out was something else.
        self.left_in = Group::Vfo;
        self.guest = false;
        self.look_around(m);
        for g in Group::ALL.into_iter().filter(|g| g.is_local()) {
            self.kept.at[g as usize] = self.book.opens(g);
            if self.kept.last.group == g {
                self.kept.last = Place::FIRST;
            }
        }
        // The shift and the tone of a repeater there mean nothing here. But what one of the owner's channels is set to is theirs, wherever they are.
        if self.mends == 0 {
            self.dial(self.kept.vfo.hz, usual, m);
        } else {
            self.look_again(m);
        }
        self.go(Screen::Found);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    fn draw_uses<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        if fresh {
            bar(c, self.text(Word::SetUp), b"");
            put(c, Line::new().say(Say::WhatFor, m).text(), at(W / 2, 31).head().mid());
            self.keys(c, Cap::Menu, Word::KeyTick, Cap::Band, Word::KeyNext);
        }
        let u = self.kept.uses;
        for (i, (what, on)) in [(Say::UseFamily, u.family), (Say::UseHam, u.ham), (Say::UseListen, u.listen)].into_iter().enumerate() {
            let chosen = self.row == i as u8;
            if self.shown.new(i, on as u32 * 2 + chosen as u32) {
                ticked(c, 39 + i as i16 * 24, chosen, on, 0, Line::new().say(what, m).text());
            }
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
    fn draw_zip<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        if fresh {
            bar(c, self.text(if self.asking { Word::SetUp } else { PLACES[self.slot.min(4) as usize] }), b"");
            put(c, Line::new().say(Say::WhereAre, m).text(), at(W / 2, 31).head().mid());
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
            (5, None) => (Say::NoZip, ORANGE),
            (5, Some(z)) if z.code == self.code => (Say::FoundZip, GREEN),
            (5, Some(_)) => (Say::NearZip, GREEN),
            _ => (Say::TypeZip, SOFT),
        };
        let code = self.zip.map_or(0, |z| z.code);
        if self.shown.new(5, word as u32 ^ code << 8) {
            put_in(c, Line::new().say(word, m).text(), at(2, 88).mid().ink(ink), 158);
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

    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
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

    #[cfg_attr(target_arch = "arm", link_section = ".extra11")]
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
