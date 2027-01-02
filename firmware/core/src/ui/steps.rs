//! First steps: fifteen small adventures for somebody whose first radio this is. Hear the weather, hear a pilot, talk to a friend, learn two letters of Morse. Each one says in two lines what it's about, the green key goes straight
//! there, and the radio ticks it off by itself once it has happened: somebody was heard, an answer came, enough questions were right.
//!
//! It lies in the memory chip (`extra.rs`), in one part with the first question of all, and so does what has been done, a bit for each. The program itself only knows which one the owner is at (`Ui::step`) and what it waits for (`Ui::goal`): then it opens this part again. The other apps
//! tick off what only they can know (`mark`).

use super::asks;
use super::draw::{at, bar, check, fill, line, pages, put, ticked, Tint, GREEN, GREEN_DARK, INK, LINE, MARK, PAPER, SOFT, TITLE};
use super::extras::{room, Rooms};
use super::keying::{LEARNED, SIGN};
use super::*;
use crate::extra_words::Say;
use crate::fonts::BODY;
use crate::keycaps::Cap;
use crate::paint::{Canvas, W};

/// Their places in the list, for good: that's where their bits are.
#[cfg(test)]
pub(super) const WEATHER: u8 = 0;
pub(super) const MUSIC: u8 = 1;
pub(super) const PILOT: u8 = 2;
pub(super) const HAM: u8 = 3;
pub(super) const CATCH: u8 = 4;
pub(super) const HELP: u8 = 5;
pub(super) const KEEP: u8 = 6;
pub(super) const MATCHED: u8 = 7;
pub(super) const TALK: u8 = 8;
pub(super) const NAME: u8 = 9;
pub(super) const TEXT: u8 = 10;
pub(super) const FOX: u8 = 11;
pub(super) const LETTERS: u8 = 12;
pub(super) const TEN: u8 = 13;
pub(super) const PASS: u8 = 14;
pub(super) const MANY: u8 = 15;
const ALL: u16 = (1 << MANY) - 1;

/// What `Ui::goal` says. In its lowest four bits is a group, and one, while the radio waits for somebody there. Otherwise a scan has to stop on somebody.
pub(super) const CATCHES: u8 = 0x10;
/// The owner has to talk. After that it waits for an answer in the group they talked in.
pub(super) const TALKS: u8 = 0x20;
pub(super) const ANSWER: u8 = 0x40;
/// Nothing that the program would notice. Whoever comes back here sees whether it's done.
const LATER: u8 = CATCHES | TALKS;
/// An app was opened from here, so back leads here and not to the list of the apps. And it was done before.
pub(super) const LEADS: u8 = 0x80;
const AGAIN: u8 = LEADS | CATCHES;
/// So many seconds are somebody. Pilots say no more, and a crackle is shorter.
pub(super) const ENOUGH: u32 = 2;

/// What has been done: a sign, and a bit for each, which is cleared then. So nothing has to be erased.
pub const DONE: u32 = 0x1A_A000;
const HEAD: [u8; 2] = [0x5E, 0xA1];

/// Ticks one off, for good. Every part that does this has a copy of it.
#[inline(always)]
pub(super) fn mark<M: Memory>(m: &mut M, which: u16) {
    let mut b = [0; 4];
    m.read(DONE, &mut b);
    let anew = b[0] != HEAD[0] || b[1] != HEAD[1];
    if anew {
        m.erase(DONE);
        b = [HEAD[0], HEAD[1], 0xFF, 0xFF];
    }
    let (one, two) = (b[2] & !(which as u8), b[3] & !((which >> 8) as u8));
    if anew || one != b[2] || two != b[3] {
        (b[2], b[3]) = (one, two);
        m.write(DONE, &b);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    List,
    /// What it's about.
    One,
    /// It has just been done.
    Did,
}

#[derive(Clone)]
pub struct Steps {
    done: u16,
    view: View,
}

impl Steps {
    pub const NEW: Steps = Steps { done: 0, view: View::List };

    #[cfg(test)]
    pub fn now(&self) -> (u16, View) {
        (self.done, self.view)
    }

    /// How many are done.
    #[cfg_attr(target_arch = "arm", link_section = ".extra14")]
    fn many(&self) -> u32 {
        let (mut n, mut i) = (0, 0);
        while i < MANY {
            n += (self.done >> i & 1) as u32;
            i += 1;
        }
        n
    }

    /// The next one that isn't done yet, or the first of all.
    #[cfg_attr(target_arch = "arm", link_section = ".extra14")]
    fn next(&self, from: u8) -> u8 {
        let mut i = 0;
        while i < MANY {
            let n = (from + i) % MANY;
            if self.done >> n & 1 == 0 {
                return n;
            }
            i += 1;
        }
        0
    }
}

room!(steps, Steps, ".extra14.room");

/// Each one's name, and what it's about.
#[cfg_attr(target_arch = "arm", link_section = ".extra14")]
pub(super) static SAYS: [[Say; 3]; MANY as usize] = [
    [Say::StepWeather, Say::Weather1, Say::Weather2],
    [Say::StepMusic, Say::Music1, Say::Music2],
    [Say::StepPilot, Say::Pilot1, Say::Pilot2],
    [Say::StepHam, Say::Ham1, Say::Ham2],
    [Say::StepCatch, Say::Catch1, Say::Catch2],
    [Say::StepHelp, Say::Taps1, Say::Taps2],
    [Say::StepKeep, Say::Few1, Say::Few2],
    [Say::MatchTitle, Say::Any1, Say::Any2],
    [Say::StepTalk, Say::Talk1, Say::Talk2],
    [Say::StepName, Say::Name1, Say::Name2],
    [Say::StepText, Say::Text1, Say::Text2],
    [Say::StepFox, Say::Fox1, Say::Fox2],
    [Say::StepLetters, Say::Letters1, Say::Letters2],
    [Say::StepTen, Say::Ten1, Say::Ten2],
    [Say::StepPass, Say::Pass1, Say::Pass2],
];

/// Where somebody is heard, for those that are about that: the group. 0 is family radio.
#[cfg_attr(target_arch = "arm", link_section = ".extra14")]
static WHERE: [Group; 9] = [Group::Weather, Group::Music, Group::Aircraft, Group::Ham, Group::Ham, Group::Family, Group::Family, Group::Family, Group::Family];

/// And a small picture of each, 16 by 16 dots, the left one first. The last one is for when all of them are done.
#[cfg_attr(target_arch = "arm", link_section = ".extra14")]
static PICTURES: [[u16; 16]; MANY as usize + 1] = [
    [0x0300, 0x2310, 0x1020, 0x0780, 0x0FC0, 0xDFEC, 0x1C30, 0x1BD0, 0x07E0, 0x1FF8, 0x3FFC, 0x7FFE, 0x7FFE, 0x3FFC, 0x0000, 0x0000], // weather
    [0x03FF, 0x03FF, 0x03FF, 0x0303, 0x0303, 0x0303, 0x0303, 0x0303, 0x0303, 0x3F3F, 0x7F7F, 0xFF7F, 0xFF7E, 0x7E3C, 0x3C00, 0x0000], // music
    [0x0180, 0x03C0, 0x03C0, 0x03C0, 0x03C0, 0x0FF0, 0x3FFC, 0xFFFF, 0xFFFF, 0xC3C3, 0x03C0, 0x03C0, 0x07E0, 0x0FF0, 0x0E70, 0x0000], // pilot
    [0x4002, 0x9009, 0xA3C5, 0xA7E5, 0xA7E5, 0xA3C5, 0x9189, 0x4182, 0x0180, 0x03C0, 0x03C0, 0x0660, 0x07E0, 0x0C30, 0x1FF8, 0x1818], // ham
    [0x0FC0, 0x3870, 0x6018, 0x4488, 0xC48C, 0x94A4, 0x94A4, 0xC48C, 0x4488, 0x6018, 0x3878, 0x0FDC, 0x000E, 0x0007, 0x0003, 0x0000], // scan
    [0x0180, 0x4182, 0x2004, 0x17E8, 0x0FF0, 0x1FF8, 0x19F8, 0x13F8, 0x17F8, 0x1FF8, 0x1FF8, 0x1FF8, 0x0000, 0x7FFE, 0x7FFE, 0x0000], // help
    [0x0180, 0x0180, 0x03C0, 0x03C0, 0x07E0, 0xFFFF, 0xFFFF, 0x7FFE, 0x3FFC, 0x1FF8, 0x1FF8, 0x3FFC, 0x3E7C, 0x781E, 0x6006, 0x0000], // keep
    [0x4004, 0x4004, 0x4004, 0xF83E, 0x8822, 0x8922, 0xFB3E, 0xAFEA, 0xFB3E, 0xA92A, 0xF83E, 0xA82A, 0xF83E, 0x0000, 0x0000, 0x0000], // match
    [0x7FC0, 0xFFE0, 0xFFE0, 0xD5E0, 0xFFE0, 0xFFE0, 0x7FDE, 0x383F, 0x307F, 0x206B, 0x007F, 0x007F, 0x003E, 0x000E, 0x0006, 0x0002], // talk
    [0x0000, 0xFFFF, 0x8001, 0x8C01, 0x9E7D, 0x9E01, 0x8C7D, 0x8001, 0xBF79, 0xBF01, 0xBF7D, 0x8001, 0xFFFF, 0x0000, 0x0000, 0x0000], // name
    [0x0000, 0xFFFF, 0xC003, 0xA005, 0x9009, 0x8C31, 0x83C1, 0x85A1, 0x8811, 0x9009, 0xA005, 0xC003, 0xFFFF, 0x0000, 0x0000, 0x0000], // text
    [0x8001, 0xC003, 0xE007, 0xF00F, 0xBC3D, 0x9FF9, 0xFFFF, 0xFFFF, 0xE7E7, 0xE7E7, 0x7FFE, 0x3FFC, 0x1DB8, 0x0E70, 0x07E0, 0x03C0], // fox
    [0x0000, 0x0000, 0xFB7C, 0xFB7C, 0xFB7C, 0x0000, 0x0000, 0x0000, 0x0000, 0x3EF8, 0x3EF8, 0x3EF8, 0x0000, 0x0000, 0x0000, 0x0000], // morse
    [0x0FE0, 0x1FF0, 0x3838, 0x3018, 0x0018, 0x0038, 0x0070, 0x01E0, 0x03C0, 0x0300, 0x0300, 0x0000, 0x0000, 0x0300, 0x0300, 0x0000], // ten
    [0x0180, 0x07E0, 0x1FF8, 0x7FFE, 0xFFFF, 0x7FFE, 0x1FFA, 0x07E2, 0x118A, 0x1C3A, 0x1FFA, 0x1FFA, 0x0FF7, 0x0007, 0x0007, 0x0000], // exam
    [0x3FFC, 0xE007, 0xA005, 0xA005, 0xA005, 0x6006, 0x2004, 0x1008, 0x0FF0, 0x03C0, 0x0180, 0x0180, 0x07E0, 0x0FF0, 0x0FF0, 0x0000], // all
];

/// One of them, twice as large.
#[cfg_attr(target_arch = "arm", link_section = ".extra14")]
fn picture<C: Canvas>(c: &mut C, n: u8, y: i16, ink: Tint) {
    let rows = &PICTURES[n as usize % PICTURES.len()];
    c.open(W / 2 - 16, y, 32, 32);
    let mut i = 0;
    while i < 32 * 32 {
        let dot = rows[i / 64] >> (15 - i % 32 / 2) & 1 != 0;
        c.dot(if dot { ink } else { PAPER }.color());
        i += 1;
    }
    c.close();
}

/// The bar at the top, and in it how many are done.
#[cfg_attr(target_arch = "arm", link_section = ".extra14")]
fn so_many<C: Canvas, M: Memory>(c: &mut C, many: u32, m: &mut M) {
    let mut t = Line::new();
    t.number(many, 1).add(b"/").number(MANY as u32, 1);
    bar(c, Line::new().say(Say::Steps, m).text(), t.text());
    check(c, 141 - BODY.width(t.text()), 1, GREEN);
}

// --- two that belong to nobody else, and here's room for them: the first question, and whether the radio is still where it was ---

impl Ui {
    /// What's it for? The first question after the language.
    #[cfg_attr(target_arch = "arm", link_section = ".extra14")]
    fn uses_key(&mut self, go: Go) {
        let (row, u) = (self.row, &mut self.kept.uses);
        match go {
            Go::Up | Go::Down => self.row = (row + if go == Go::Up { 2 } else { 1 }) % 3,
            Go::Ok => {
                u.family ^= row == 0;
                u.ham ^= row == 1;
                u.listen ^= row == 2;
            }
            // What comes next the program decides: it may be a question that's in another part.
            Go::Lime if self.asking => self.done = Some(Screen::Uses),
            // Before it there's only the language.
            Go::Back if self.languages > 0 => self.wants = Some(Part::Tongues),
            _ => {}
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra14")]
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

    /// Is this still the area it was? If not, there's something to ask.
    #[cfg_attr(target_arch = "arm", link_section = ".extra14")]
    fn whereabouts(&mut self) {
        self.check = self.now.wrapping_add(CHECK);
        let Some(now) = sense::area(&self.levels[..READ as usize]) else { return };
        let k = &mut self.kept;
        let usual = &mut k.areas[k.place as usize % 5];
        if *usual == UNKNOWN || !sense::strange(*usual, now) {
            *usual = sense::learn(*usual, now);
            self.strange = 0;
            return;
        }
        self.strange = self.strange.saturating_add(1);
        if self.strange < STRANGE {
            self.check = self.now.wrapping_add(SOON);
        } else if self.strange == STRANGE {
            self.news = Some(Notice::Elsewhere);
            let mut i = 5;
            while i > 0 {
                i -= 1;
                if k.zips[i] != 0 && k.areas[i] != UNKNOWN && !sense::strange(k.areas[i], now) {
                    self.news = Some(Notice::BackAgain(i as u8));
                }
            }
        }
    }
}

impl Ui {
    /// What has happened in the meantime?
    #[cfg_attr(target_arch = "arm", link_section = ".extra14")]
    pub(super) fn steps_open<M: Memory>(&mut self, m: &mut M) {
        let (goal, step) = (core::mem::replace(&mut self.goal, 0), self.step);
        let mut b = [0; 4];
        m.read(DONE, &mut b);
        let was = if b[0] == HEAD[0] && b[1] == HEAD[1] { !(b[2] as u16 | (b[3] as u16) << 8) & ALL } else { 0 };
        let mut done = was;
        // Whoever was heard since the radio was turned on.
        let mut i = 0;
        while i < self.heard.list.len() {
            let (what, when) = self.heard.list[i];
            if when & LONG >= ENOUGH {
                let mut k = 0;
                while k <= HAM {
                    done |= ((what >> 12 == WHERE[k as usize] as u32) as u16) << k;
                    k += 1;
                }
            }
            i += 1;
        }
        // Whoever is there right now is why it has been opened.
        let (what, when) = self.heard.list[0];
        if self.now.wrapping_sub(when & !LONG) < 5_000 {
            done |= ((goal == CATCHES) as u16) << CATCH;
            done |= ((goal & ANSWER != 0 && what >> 12 == (goal as u32 & 15).wrapping_sub(1)) as u16) << TALK;
        }
        done |= ((self.book.mine() > 0) as u16) << KEEP;
        done |= (asks::known(m) as u16) << NAME;
        done |= ((self.texted_at != 0) as u16) << TEXT;
        // The third letter only comes once the first two are known.
        m.read(LEARNED, &mut b);
        done |= ((b[0] == SIGN && b[1] > 2 && b[1] < 64) as u16) << LETTERS;
        if done != was {
            mark(m, done);
        }
        let s = self.rooms.steps();
        *s = Steps { done, view: View::List };
        if goal != 0 && goal & AGAIN != AGAIN && done >> step & 1 != 0 {
            s.view = View::Did;
        } else if goal & LEADS != 0 {
            s.view = View::One;
        }
        self.row = if goal != 0 { step } else { s.next(0) };
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra14")]
    pub(super) fn steps_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        match self.part {
            Part::Uses => return self.uses_key(go),
            Part::Sense => return self.whereabouts(),
            _ => {}
        }
        let s = self.rooms.steps();
        let view = s.view;
        if go == Go::Side {
            return self.home(m);
        }
        if matches!(go, Go::Up | Go::Down) && view != View::Did {
            self.row = (self.row + if go == Go::Up { MANY - 1 } else { 1 }) % MANY;
            if view == View::One {
                self.repaint();
            }
            return;
        }
        if go == Go::Back && view == View::List {
            self.wants = Some(Part::List);
            return;
        }
        if go == Go::Ok && view == View::One {
            return self.step_into(m);
        }
        if go == Go::Ok || go == Go::Back {
            s.view = if go == Go::Back || s.done == ALL && view == View::Did { View::List } else { View::One };
            if go == Go::Ok && view == View::Did && s.done != ALL {
                self.row = s.next(self.row);
            }
            self.repaint();
        }
    }

    /// There it goes.
    #[cfg_attr(target_arch = "arm", link_section = ".extra14")]
    fn step_into<M: Memory>(&mut self, m: &mut M) {
        let i = self.row;
        let fresh = self.rooms.steps().done >> i & 1 == 0;
        self.step = i;
        if i > TALK || i == MATCHED {
            self.goal = if fresh { LEADS } else { AGAIN };
            let mut part = Part::Exam;
            if i == MATCHED {
                part = Part::Match;
            } else if i == NAME {
                (self.value, part) = (asks::CALL, Part::Asks);
            } else if i == TEXT {
                // Nobody writes without a name.
                (self.value, part) = (asks::WHO, if asks::known(m) { Part::Texts } else { Part::Asks });
            } else if i == FOX {
                part = Part::Finder;
            } else if i == LETTERS {
                part = Part::Learn;
            }
            self.wants = Some(part);
            return;
        }
        if i == HELP {
            return self.step_done(m);
        }
        let group = WHERE[i as usize % WHERE.len()];
        if i == KEEP {
            self.home(m);
        } else {
            self.enter(group, m);
        }
        if self.screen != Screen::Channel {
            // There's nothing there without a ZIP code, and that's what it asks for now.
            return;
        }
        if i == MUSIC && fresh {
            // It plays, and that was all of it.
            self.go(Screen::Extra);
            return self.step_done(m);
        }
        if i == PILOT || i == HAM {
            // Somebody is there sooner or later, on one of them.
            self.scan(true, m);
        }
        self.goal = if !fresh {
            0
        } else if i == CATCH {
            CATCHES
        } else if i == KEEP {
            LATER
        } else if i == TALK {
            TALKS
        } else {
            group as u8 + 1
        };
    }

    /// What needs nothing more than this key.
    #[cfg_attr(target_arch = "arm", link_section = ".extra14")]
    fn step_done<M: Memory>(&mut self, m: &mut M) {
        mark(m, 1 << self.row);
        let s = self.rooms.steps();
        (s.done, s.view) = (s.done | 1 << self.row, View::Did);
        self.repaint();
    }

    /// The radio goes on hearing its channel.
    #[cfg_attr(target_arch = "arm", link_section = ".extra14")]
    pub(super) fn steps_probe<M: Memory>(&mut self, _: &mut M) -> Option<Probe> {
        None
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra14")]
    pub(super) fn steps_answer(&mut self, _: Answer, _: u32) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra14")]
    pub(super) fn draw_steps<C: Canvas, M: Memory>(&mut self, c: &mut C, _: &Status, m: &mut M, fresh: bool) {
        if self.part == Part::Uses {
            return self.draw_uses(c, m, fresh);
        }
        let s = self.rooms.steps();
        let (done, view, many, row) = (s.done, s.view, s.many(), self.row);
        if view == View::List {
            if fresh {
                self.keys(c, Cap::Menu, Word::KeyOpen, Cap::Exit, Word::KeyBack);
            }
            if self.shown.new(TITLE, many + 1) {
                so_many(c, many, m);
            }
            let mut i = 0;
            while i < 5 {
                let n = row / 5 * 5 + i;
                let (y, chosen, on) = (16 + i as i16 * 19, n == row, done >> n & 1 != 0);
                if self.shown.new(1 + i as usize, (n as u32) << 2 | (on as u32) << 1 | chosen as u32) {
                    line(c, y, 18, chosen, 0, b"", b"");
                    let (paper, ink) = if chosen { (MARK, PAPER) } else { (PAPER, INK) };
                    let mut t = Line::new();
                    t.say(SAYS[n as usize % SAYS.len()][0], m);
                    t.fit(&BODY, 132);
                    put(c, t.text(), at(25, y + 14).ink(if on && !chosen { SOFT } else { ink }).on(paper));
                    fill(c, 8, y + 4, 11, 11, if on { if chosen { PAPER } else { GREEN_DARK } } else { ink });
                    if on {
                        check(c, 9, y + 3, GREEN);
                    } else {
                        fill(c, 9, y + 5, 9, 9, paper);
                    }
                }
                i += 1;
            }
            return;
        }
        if !fresh {
            return;
        }
        let on = done >> row & 1 != 0;
        let words = &SAYS[row as usize % SAYS.len()];
        let all = view == View::Did && done == ALL;
        if view == View::One {
            bar(c, Line::new().say(Say::Steps, m).text(), pages(row as u32, MANY as u32).text());
        } else {
            so_many(c, many, m);
        }
        picture(c, if all { MANY } else { row }, 19, if on { GREEN } else { MARK });
        let mut t = Line::new();
        if view == View::One {
            t.say(words[0], m);
            put(c, t.text(), at(W / 2, 70).head().mid());
            put(c, Line::new().say(words[1], m).text(), at(W / 2, 87).mid().ink(SOFT));
            put(c, Line::new().say(words[2], m).text(), at(W / 2, 101).mid().ink(SOFT));
            if row == HELP {
                self.more_keys(c, m, Cap::Menu, Say::KeyGotIt, Cap::Exit, Say::KeyBack);
            } else if row <= HAM {
                self.more_keys(c, m, Cap::Menu, Say::KeyListen, Cap::Exit, Say::KeyBack);
            } else if row > TALK || row == MATCHED {
                self.keys(c, Cap::Menu, Word::KeyOpen, Cap::Exit, Word::KeyBack);
            } else {
                self.keys(c, Cap::Menu, Word::KeyGo, Cap::Exit, Word::KeyBack);
            }
            return;
        }
        // How far it is, a piece for each.
        put(c, t.say(if all { Say::DidAll1 } else { Say::DidIt }, m).text(), at(W / 2, 70).head().mid());
        put(c, Line::new().say(if all { Say::DidAll2 } else { words[0] }, m).text(), at(W / 2, 87).mid().ink(SOFT));
        let mut i = 0;
        while i < MANY {
            fill(c, 13 + i as i16 * 9, 98, 7, 6, if (i as u32) < many { GREEN } else { LINE });
            i += 1;
        }
        if all {
            self.keys(c, Cap::Exit, Word::KeyBack, Cap::None, Word::Blank);
        } else {
            self.keys(c, Cap::Menu, Word::KeyNext, Cap::Exit, Word::KeyBack);
        }
    }
}
