//! Practicing for the license. First one chooses the exam, Technician, General or Extra, and then its questions come (`exam.rs`), one after the other. The keys 1 to 4 answer, and the right answer is
//! shown either way. What one knew doesn't come up again, and what one didn't comes back after a few others. The lime key begins an exam as it really is: one question of each group, 35 or 50 of them.
//!
//! In English only, because the exam is. It lies in the memory chip (`extra.rs`), and so does what one knows already, for each exam by itself.

use super::draw::{at, bar, fill, line, put, put_in, sum, GREEN, INK, LINE, MARK, PAPER, RED, SOFT, TITLE};
use super::extras::{room, Rooms};
use super::*;
use crate::exam::{entry, exam, exams, unpack, Exam, LONGEST, MOST, PAIRS};
use crate::extra_words::Say;
use crate::keycaps::Cap;
use crate::memory::SECTOR;
use crate::paint::{Canvas, W};

/// What one knows, a sector for each exam: its questions' checksum, and then a bit for each of them, 1 for those that one doesn't know yet. Only ones become zeros, so nothing has to be erased until
/// everything is known.
pub const KNOWN: u32 = 0x1A_6000;
const BYTES: usize = 80;
/// Behind them which exam one has chosen, one byte behind the other. The last one counts.
pub const CHOICES: u32 = KNOWN + MOST as u32 * SECTOR;
const CHOOSES: u16 = 0x3E0B;
/// So many lines of text fit on the screen, so many letters into one, and an answer has less room, because its number stands in front of it.
const SHOWN: u8 = 8;
const WIDE: usize = 21;
const NARROW: usize = 19;
const LINES: usize = 52;
/// What was wrong is asked again so many questions later: after three others.
const AGAIN: u8 = 4;

#[derive(Clone)]
pub struct Quiz {
    /// How many exams there are, and the one that's chosen. While that has no questions, the list of them is on the screen.
    exams: u8,
    of: Exam,
    pairs: [u8; 256],
    /// What one knows of it, and where that's written down.
    at: u32,
    known: [u8; BYTES],
    knows: u16,
    /// The one that's asked: its text, which answer is right, and which was given, from 1 on.
    q: u16,
    text: [u8; LONGEST],
    right: u8,
    picked: u8,
    /// Its lines: where each begins, how long it is, and which answer it belongs to: 0 is the question. An answer's first line has 8 more.
    lines: [(u16, u8, u8); LINES],
    n: u8,
    top: u8,
    /// One that was wrong, and how many questions later it's asked again.
    wrong: u16,
    wait: u8,
    /// An exam: which question this is, from 1 on, or 0. And how many were right. After the last one: `OVER`, and `ALL` when everything is known.
    exam: u8,
    hits: u8,
    dice: u32,
}

/// The exam is over. Or it's about to begin. Or there's nothing to practice any more, because everything is known.
const OVER: u8 = 99;
const BEGINS: u8 = 100;
const ALL: u8 = 101;
const NONE: u16 = u16::MAX;

impl Quiz {
    pub const NEW: Quiz = Quiz {
        exams: 0,
        of: Exam::NONE,
        pairs: [0; 256],
        at: KNOWN,
        known: [0xFF; BYTES],
        knows: 0,
        q: NONE,
        text: [0; LONGEST],
        right: 0,
        picked: 0,
        lines: [(0, 0, 0); LINES],
        n: 0,
        top: 0,
        wrong: NONE,
        wait: 0,
        exam: 0,
        hits: 0,
        dice: 1,
    };

    #[cfg(test)]
    pub fn now(&self) -> (u16, u8, u8, u16, u8, u8) {
        (self.q, self.right, self.picked, self.knows, self.exam, self.hits)
    }

    #[cfg(test)]
    pub fn top(&self) -> u8 {
        self.top
    }

    #[cfg(test)]
    pub fn of(&self) -> Exam {
        self.of
    }

    /// What's on the screen, all lines of it.
    #[cfg(test)]
    pub fn all(&self) -> Vec<(u8, String)> {
        self.lines[..self.n as usize].iter().map(|&(from, n, what)| (what, String::from_utf8(self.text[from as usize..][..n as usize].to_vec()).unwrap())).collect()
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra7")]
    fn random(&mut self, n: u16) -> u16 {
        self.dice = self.dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.dice >> 16) % n.max(1) as u32) as u16
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra7")]
    fn knows(&self, q: u16) -> bool {
        self.known[q as usize / 8 % BYTES] >> (q % 8) & 1 == 0
    }

    /// The next one: any that isn't known yet, or in an exam any of the group that's next.
    #[cfg_attr(target_arch = "arm", link_section = ".extra7")]
    fn next<M: Memory>(&mut self, m: &mut M) {
        let last = core::mem::replace(&mut self.q, NONE);
        if self.exam > 0 {
            self.exam = if self.exam == BEGINS { 1 } else { self.exam + 1 };
            if self.exam > self.of.groups {
                self.exam = OVER;
                return;
            }
        } else if self.wrong != NONE {
            self.wait = self.wait.saturating_sub(1);
            if self.wait == 0 {
                self.q = core::mem::replace(&mut self.wrong, NONE);
            }
        }
        if self.q == NONE {
            // Of all that could come each one has the same chance.
            let (mut i, mut seen) = (0, 0);
            while i < self.of.many {
                let could = if self.exam > 0 { entry(m, &self.of, i).1 + 1 == self.exam } else { !self.knows(i) && (i != last || self.knows + 1 >= self.of.many) && i != self.wrong };
                if could {
                    seen += 1;
                    if self.random(seen) == 0 {
                        self.q = i;
                    }
                }
                i += 1;
            }
        }
        if self.q == NONE && self.exam == 0 && self.wrong != NONE {
            // Only the wrong one is left.
            self.q = core::mem::replace(&mut self.wrong, NONE);
        }
        if self.q == NONE {
            self.exam = ALL;
            return;
        }
        let (from, _, right) = entry(m, &self.of, self.q);
        let long = unpack(m, from, &self.pairs, &mut self.text);
        (self.right, self.picked, self.top) = (right + 1, 0, 0);
        self.wrap(long);
    }

    /// Cuts the text into lines, between words or behind a hyphen. Its number comes first, and that's for the title.
    #[cfg_attr(target_arch = "arm", link_section = ".extra7")]
    fn wrap(&mut self, long: usize) {
        let (mut at, mut part, mut n) = (0, 0u8, 0);
        while at < long && self.text[at] != 0 {
            at += 1;
        }
        at += 1;
        while at < long && part < 5 && n < LINES {
            let mut end = at;
            while end < long && self.text[end] != 0 {
                end += 1;
            }
            let room = if part == 0 { WIDE } else { NARROW };
            let mut first = 8 * (part > 0) as u8;
            while at < end && n < LINES {
                let mut stop = end;
                if end - at > room {
                    stop = at + room;
                    while stop > at && self.text[stop] != b' ' && self.text[stop - 1] != b'-' {
                        stop -= 1;
                    }
                    if stop == at {
                        // One word that's longer than a line.
                        stop = at + room;
                    }
                }
                self.lines[n] = (at as u16, (stop - at) as u8, part | first);
                first = 0;
                n += 1;
                at = stop + (stop < end && self.text[stop] == b' ') as usize;
            }
            // A blank line behind the question.
            if part == 0 && n < LINES {
                self.lines[n] = (at as u16, 0, 0);
                n += 1;
            }
            at = end + 1;
            part += 1;
        }
        self.n = n as u8;
    }

    /// The lines from this one on, so far as there are that many.
    #[cfg_attr(target_arch = "arm", link_section = ".extra7")]
    fn scroll(&mut self, to: i16) {
        self.top = to.clamp(0, (self.n as i16 - SHOWN as i16).max(0)) as u8;
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra7")]
    fn answer<M: Memory>(&mut self, a: u8, m: &mut M) {
        self.picked = a;
        if a == self.right {
            self.hits += (self.exam > 0) as u8;
            if !self.knows(self.q) {
                let i = self.q as usize / 8 % BYTES;
                self.known[i] &= !(1 << (self.q % 8));
                self.knows += 1;
                m.write(self.at + 2 + i as u32, &[self.known[i]]);
            }
            // Two of the first steps.
            let ten = (self.knows >= 10) as u16;
            let passed = (self.exam > 0 && self.exam == self.of.groups && self.hits >= self.of.passes) as u16;
            if ten | passed != 0 {
                steps::mark(m, ten << steps::TEN | passed << steps::PASS);
            }
        } else if self.exam == 0 {
            (self.wrong, self.wait) = (self.q, AGAIN);
        }
        // Down to the right one, if it can't be seen from here.
        let (mut first, mut last, mut i) = (0, 0, 0);
        while i < self.n {
            let what = self.lines[i as usize % LINES].2;
            if what & 7 == self.right {
                if what & 8 != 0 {
                    first = i;
                }
                last = i;
            }
            i += 1;
        }
        if last >= self.top + SHOWN {
            self.scroll(last as i16 + 1 - SHOWN as i16);
        }
        if first < self.top {
            self.scroll(first as i16);
        }
    }

    /// Nothing is known any more: from the beginning.
    #[cfg_attr(target_arch = "arm", link_section = ".extra7")]
    fn forget<M: Memory>(&mut self, m: &mut M) {
        begin(m, self.at, self.of.sum, true);
        self.knows = known(m, self.at, &mut self.known);
        self.wrong = NONE;
    }

    /// This exam from now on, also the next time.
    #[cfg_attr(target_arch = "arm", link_section = ".extra7")]
    fn choose<M: Memory>(&mut self, n: u8, m: &mut M) {
        let (last, mut free) = chosen(m);
        if n != last {
            if free >= CHOICES + SECTOR {
                begin(m, CHOICES, CHOOSES, true);
                free = CHOICES + 2;
            }
            m.write(free, &[n]);
        }
        self.of = exam(m, n);
        m.read(self.of.at + PAIRS, &mut self.pairs);
        self.at = KNOWN + n as u32 * SECTOR;
        self.knows = known(m, self.at, &mut self.known);
        (self.q, self.wrong, self.exam) = (NONE, NONE, 0);
        self.next(m);
    }
}

/// A sector begins with two bytes that say what it's for. If it's something else it becomes a new one, and so it does if it should.
#[cfg_attr(target_arch = "arm", link_section = ".extra7")]
fn begin<M: Memory>(m: &mut M, at: u32, what: u16, anew: bool) {
    let mut b = [0; 2];
    m.read(at, &mut b);
    if anew || b[0] as u16 | (b[1] as u16) << 8 != what {
        m.erase(at);
        m.write(at, &[what as u8, (what >> 8) as u8]);
    }
}

/// What one knows of an exam, and how much that is.
#[cfg_attr(target_arch = "arm", link_section = ".extra7")]
fn known<M: Memory>(m: &mut M, at: u32, b: &mut [u8; BYTES]) -> u16 {
    m.read(at + 2, b);
    let (mut i, mut n) = (0, 0);
    while i < 8 * BYTES {
        n += (b[i / 8] >> (i % 8) & 1 == 0) as u16;
        i += 1;
    }
    n
}

/// The exam that was chosen last, 255 if there's none, and where the next choice goes.
#[cfg_attr(target_arch = "arm", link_section = ".extra7")]
fn chosen<M: Memory>(m: &mut M) -> (u8, u32) {
    let (mut last, mut at) = (0xFF, CHOICES + 2);
    while at < CHOICES + SECTOR {
        let mut b = [0];
        m.read(at, &mut b);
        if b[0] == 0xFF {
            break;
        }
        last = b[0];
        at += 1;
    }
    (last, at)
}

/// What stands in front of the first zero.
#[cfg_attr(target_arch = "arm", link_section = ".extra7")]
fn text(b: &[u8]) -> &[u8] {
    let mut n = 0;
    while n < b.len() && b[n] != 0 {
        n += 1;
    }
    &b[..n]
}

room!(quiz, Quiz, ".extra7.room");

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra7")]
    pub(super) fn quiz_open<M: Memory>(&mut self, m: &mut M) {
        let now = self.now;
        let many = exams(m);
        let k = self.rooms.quiz();
        (k.dice, k.exams) = (now | 1, many);
        if many == 0 {
            return;
        }
        let mut i = 0;
        while i < many {
            // Nobody has practiced here, or it was for other questions.
            let sum = exam(m, i).sum;
            begin(m, KNOWN + i as u32 * SECTOR, sum, false);
            i += 1;
        }
        begin(m, CHOICES, CHOOSES, false);
        // The mark is at the one that was chosen last.
        let last = chosen(m).0;
        self.row = if last < many { last } else { 0 };
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra7")]
    pub(super) fn quiz_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        let (now, row) = (self.now, self.row);
        let k = self.rooms.quiz();
        k.dice ^= now << 7;
        if k.of.many == 0 {
            // Which exam?
            let many = k.exams;
            match go {
                Go::Side => self.home(m),
                Go::Back => self.wants = Some(Part::List),
                _ if many == 0 => {}
                Go::Up => self.row = (row + many - 1) % many,
                Go::Down => self.row = (row + 1) % many,
                Go::Ok => {
                    k.choose(row, m);
                    self.repaint();
                }
                _ => {}
            }
            return;
        }
        let (top, over) = (k.top as i16, k.exam >= OVER);
        match go {
            Go::Side => self.home(m),
            // Out of an exam, back to practicing, if there's anything left to practice.
            Go::Back if k.exam > 0 && k.exam < ALL => {
                k.exam = 0;
                k.next(m);
            }
            // Back to the exams. The mark is still at this one.
            Go::Back => {
                k.of.many = 0;
                self.repaint();
            }
            Go::Lime => {
                (k.exam, k.hits) = (BEGINS, 0);
                k.next(m);
            }
            Go::Ok if k.exam >= OVER => {
                if k.exam == ALL {
                    k.forget(m);
                }
                k.exam = 0;
                k.next(m);
            }
            _ if k.exam >= OVER => {}
            Go::Up => k.scroll(top - 4),
            Go::Down => k.scroll(top + 4),
            Go::Digit(d) if k.picked == 0 && d > 0 && d < 5 => k.answer(d, m),
            Go::Ok if k.picked > 0 => k.next(m),
            _ => {}
        }
        // How an exam went, and that one knows everything, are screens of their own. What comes after them may be the very question that was there before, so it's painted as a whole.
        if (self.rooms.quiz().exam >= OVER) != over {
            self.repaint();
        }
    }

    /// The radio goes on hearing its channel.
    #[cfg_attr(target_arch = "arm", link_section = ".extra7")]
    pub(super) fn quiz_probe<M: Memory>(&mut self, _: &mut M) -> Option<Probe> {
        None
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra7")]
    pub(super) fn quiz_answer(&mut self, _: Answer, _: u32) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra7")]
    pub(super) fn draw_quiz<C: Canvas, M: Memory>(&mut self, c: &mut C, _: &Status, m: &mut M, _: bool) {
        let k = self.rooms.quiz();
        let (many, knows, exam, hits, picked, right, n, top, q) = (k.of.many, k.knows, k.exam, k.hits, k.picked, k.right, k.n, k.top, k.q);
        let (groups, passes, letter, exams) = (k.of.groups, k.of.passes, k.of.name[0], k.exams);
        if many == 0 && exams > 0 {
            return self.draw_exams(c, exams, m);
        }
        if many == 0 {
            // They aren't in the chip, or only half of them.
            if self.shown.new(TITLE, 1) {
                bar(c, Line::new().say(Say::Exam, m).text(), b"");
                put(c, self.lang.text(Word::NoLists), at(W / 2, 48).head().mid());
                put(c, self.lang.text(Word::NoLists1), at(W / 2, 70).mid().ink(SOFT));
                put(c, self.lang.text(Word::NoLists2), at(W / 2, 84).mid().ink(SOFT));
                self.keys(c, Cap::Exit, Word::KeyBack, Cap::None, Word::Blank);
            }
            return;
        }
        let (over, all) = (exam >= OVER, exam == ALL);
        // The title: the question's number, and how far one is.
        let mut right_side = Line::new();
        if over {
            // It's in the middle of the screen then.
        } else if exam == 0 {
            right_side.number(knows as u32, 1).add(b"/").number(many as u32, 1);
        } else {
            right_side.number(exam as u32, 1).add(b"/").number(groups as u32, 1);
        }
        if self.shown.new(TITLE, sum(right_side.text()) ^ (q as u32) << 8 ^ (over as u32) << 31) {
            let mut t = Line::new();
            t.say(Say::Exam, m);
            if !over {
                t = Line::new();
                t.ascii(letter);
                let k = self.rooms.quiz();
                let mut i = 0;
                while i < 8 && k.text[i] != 0 {
                    t.ascii(k.text[i]);
                    i += 1;
                }
            }
            bar(c, t.text(), right_side.text());
        }
        let more = n > SHOWN;
        if self.shown.new(1, if all { 5 } else if over { 4 } else if picked > 0 { 3 } else { 1 + more as u32 }) {
            if over {
                fill(c, 0, 14, W, 99, PAPER);
                let (one, of, what, good) = if all { (knows, many, Say::AllKnown, true) } else { (hits as u16, groups as u16, if hits >= passes { Say::Passed } else { Say::NotPassed }, hits >= passes) };
                let mut t = Line::new();
                t.number(one as u32, 1).add(b"/").number(of as u32, 1);
                put(c, t.text(), at(W / 2, 46).name().mid().ink(if good { GREEN } else { INK }));
                put(c, Line::new().say(what, m).text(), at(W / 2, 72).head().mid());
                if !all {
                    let mut t = Line::new();
                    t.with(Line::new().say(Say::Enough, m).text(), passes as u32);
                    put(c, t.text(), at(W / 2, 92).mid().ink(SOFT));
                }
            }
            if all {
                // From the beginning: then it forgets all of them.
                self.more_keys(c, m, Cap::Menu, Say::KeyAgain, Cap::Exit, Say::KeyBack);
            } else if over || picked > 0 {
                self.keys(c, Cap::Menu, Word::KeyNext, Cap::Exit, Word::KeyBack);
            } else if more {
                // The answers are further down.
                self.more_keys(c, m, Cap::UpDown, Say::KeyMore, Cap::Band, Say::KeyExam);
            } else {
                self.more_keys(c, m, Cap::Band, Say::KeyExam, Cap::Exit, Say::KeyBack);
            }
        }
        if over {
            return;
        }
        let mut i = 0;
        while i < SHOWN {
            let k = self.rooms.quiz();
            let line = top + i;
            let (from, long, what) = if line < n { k.lines[line as usize % LINES] } else { (0, 0, 0) };
            let answer = what & 7;
            // The right one is green afterwards, and a wrong one that was picked is red.
            let ink = if picked == 0 || answer == 0 { INK } else if answer == right { GREEN } else if answer == picked { RED } else { SOFT };
            if self.shown.new(2 + i as usize, (q as u32) << 12 | (line as u32) << 4 | (picked > 0) as u32 | ((answer == picked) as u32) << 1) {
                let k = self.rooms.quiz();
                let mut t = Line::new();
                let mut x = 0;
                while x < long {
                    t.ascii(k.text[(from as usize + x as usize) % LONGEST]);
                    x += 1;
                }
                let y = 25 + 12 * i as i16;
                fill(c, 0, y - 10, W - 4, 12, PAPER);
                if what & 8 != 0 {
                    let mut number = Line::new();
                    number.number(answer as u32, 1);
                    put(c, number.text(), at(6, y).ink(if picked == 0 { MARK } else { ink }));
                }
                put_in(c, t.text(), at(if answer > 0 { 20 } else { 6 }, y).ink(ink), W - 4);
            }
            i += 1;
        }
        // How much of it there is above and below.
        if self.shown.new(12, (n as u32) << 8 | top as u32) {
            fill(c, W - 3, 15, 3, 97, PAPER);
            if n > SHOWN {
                let (from, long) = (96 * top as i16 / n as i16, 96 * SHOWN as i16 / n as i16);
                fill(c, W - 3, 15, 2, 97, LINE);
                fill(c, W - 3, 15 + from, 2, long, SOFT);
            }
        }
    }

    /// Which exam? Behind each one stands how far one is, and below them what the marked one takes, and from when to when its questions are asked.
    #[cfg_attr(target_arch = "arm", link_section = ".extra7")]
    fn draw_exams<C: Canvas, M: Memory>(&mut self, c: &mut C, many: u8, m: &mut M) {
        if self.shown.new(TITLE, 1) {
            bar(c, Line::new().say(Say::Exam, m).text(), b"");
            self.keys(c, Cap::Menu, Word::KeyChoose, Cap::Exit, Word::KeyBack);
        }
        let mut i = 0;
        while i < many {
            if self.shown.new(1 + i as usize, (i == self.row) as u32) {
                let e = exam(m, i);
                let mut t = Line::new();
                t.number(known(m, KNOWN + i as u32 * SECTOR, &mut [0; BYTES]) as u32, 1).add(b"/").number(e.many as u32, 1);
                line(c, 16 + i as i16 * 19, 18, i == self.row, 0, text(&e.name), t.text());
            }
            i += 1;
        }
        if self.shown.new(12, self.row as u32) {
            let e = exam(m, self.row);
            let mut t = Line::new();
            t.with(Line::new().say(Say::Enough, m).text(), e.passes as u32);
            fill(c, 0, 80, W, 30, PAPER);
            put(c, t.text(), at(W / 2, 91).mid().ink(SOFT));
            put(c, text(&e.dates), at(W / 2, 105).mid().ink(SOFT));
        }
    }
}
