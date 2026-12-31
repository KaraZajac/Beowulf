//! Ham lingo: what hams say on the air, and what it means (`crate::lingo` has the words). A list in the order of the alphabet, and a page for each one: the term, what it means in the owner's
//! language, and how it's used.
//!
//! Whoever has just heard a word wants to find it. So the number keys jump to their letters, as on a telephone: 7 goes to P, once more to Q, and then to R and S.

use super::draw::{at, bar, fitting, line, pages, put, MARK, TITLE};
use super::extras::{room, Rooms};
use super::*;
use crate::extra_words::{fetch, Say, COUNT, LONG};
use crate::font::font;
use crate::keycaps::Cap;
use crate::lingo::{MANY, TERMS};
use crate::paint::Canvas;

#[cfg_attr(target_arch = "arm", link_section = ".extra16")]
static WORDS: [u8; TERMS.len()] = {
    let (mut to, mut i) = ([0; TERMS.len()], 0);
    while i < to.len() {
        to[i] = TERMS.as_bytes()[i];
        i += 1;
    }
    to
};
/// The letters on each key, from A on.
#[cfg_attr(target_arch = "arm", link_section = ".extra16")]
static KEYS: [u8; 26] = *b"22233344455566677778889999";
const LAST: u8 = MANY as u8 - 1;
/// Where the text begins, how wide it may be, and where its first line stands.
const LEFT: i16 = 8;
const ROOM: i16 = 148;
const TOP: i16 = 60;
const DOWN: i16 = 14;

#[derive(Clone)]
pub struct Lingo {
    /// A page is open, not the list.
    pub(super) open: bool,
}

impl Lingo {
    pub const NEW: Lingo = Lingo { open: false };
}

room!(lingo, Lingo, ".extra16.room");

/// The n-th term, or how it's used.
#[cfg_attr(target_arch = "arm", link_section = ".extra16")]
fn lingo_term(n: u8, used: bool) -> &'static [u8] {
    let (mut at, mut k) = (0, 0);
    while k < n && at < WORDS.len() {
        k += (WORDS[at] == b'\n') as u8;
        at += 1;
    }
    let mut to = at;
    while to < WORDS.len() && WORDS[to] != b'|' {
        to += 1;
    }
    if used {
        at = to + 1;
        while to < WORDS.len() && WORDS[to] != b'\n' {
            to += 1;
        }
    }
    WORDS.get(at..to).unwrap_or(b"")
}

/// Its first letter.
#[cfg_attr(target_arch = "arm", link_section = ".extra16")]
fn lingo_first(n: u8) -> u8 {
    let t = lingo_term(n, false);
    if t.is_empty() { 0 } else { t[0] }
}

/// The key that a letter is on. All that begin with a number are on 1.
#[cfg_attr(target_arch = "arm", link_section = ".extra16")]
fn lingo_on(letter: u8) -> u8 {
    let i = letter.wrapping_sub(b'A') as usize;
    if i < KEYS.len() { KEYS[i] - b'0' } else { 1 }
}

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra16")]
    pub(super) fn lingo_open<M: Memory>(&mut self, _: &mut M) {
        *self.rooms.lingo() = Lingo::NEW;
        self.row = 0;
    }

    /// On to the next letter of this key, round and round.
    #[cfg_attr(target_arch = "arm", link_section = ".extra16")]
    fn lingo_jump(&mut self, key: u8) {
        let (mut n, mut i) = (self.row, 0);
        let mut before = lingo_first(n);
        while i <= LAST {
            n = if n == LAST { 0 } else { n + 1 };
            let letter = lingo_first(n);
            if letter != before && lingo_on(letter) == key.max(1) {
                self.row = n;
                return;
            }
            before = letter;
            i += 1;
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra16")]
    pub(super) fn lingo_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        let open = self.rooms.lingo().open;
        if go == Go::Side {
            return self.home(m);
        }
        if let Go::Digit(d) = go {
            self.lingo_jump(d);
        } else if go == Go::Up {
            self.row = if self.row == 0 { LAST } else { self.row - 1 };
        } else if go == Go::Down || go == Go::Ok && open {
            self.row = if self.row >= LAST { 0 } else { self.row + 1 };
        } else if go == Go::Ok || go == Go::Back && open {
            self.rooms.lingo().open = !open;
            return self.repaint();
        } else if go == Go::Back {
            self.wants = Some(Part::List);
            return;
        }
        if open {
            self.repaint();
        }
    }

    /// The radio goes on hearing its channel.
    #[cfg_attr(target_arch = "arm", link_section = ".extra16")]
    pub(super) fn lingo_probe<M: Memory>(&mut self, _: &mut M) -> Option<Probe> {
        None
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra16")]
    pub(super) fn lingo_answer(&mut self, _: Answer, _: u32) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra16")]
    pub(super) fn draw_lingo<C: Canvas, M: Memory>(&mut self, c: &mut C, _: &Status, m: &mut M, fresh: bool) {
        let row = self.row;
        if !self.rooms.lingo().open {
            if fresh {
                self.keys(c, Cap::Menu, Word::KeyOpen, Cap::Exit, Word::KeyBack);
            }
            if self.shown.new(TITLE, 1 + row as u32 / 5) {
                bar(c, Line::new().say(Say::Lingo, m).text(), pages(row as u32 / 5, (MANY as u32).div_ceil(5)).text());
            }
            let mut i = 0;
            while i < 5 {
                let n = row / 5 * 5 + i;
                if self.shown.new(1 + i as usize, (n as u32) << 1 | (n == row) as u32) {
                    line(c, 16 + i as i16 * 19, 18, n == row, 0, lingo_term(n, false), b"");
                }
                i += 1;
            }
            return;
        }
        if !fresh {
            return;
        }
        bar(c, Line::new().say(Say::Lingo, m).text(), pages(row as u32, MANY as u32).text());
        let term = lingo_term(row, false);
        put(c, term, at(LEFT, 38).font(fitting(term, ROOM)));
        self.lingo_means(c, row, m);
        let mut t = Line::new();
        t.add(b"\"").add(lingo_term(row, true)).add(b"\"");
        put(c, t.text(), at(LEFT, 107).ink(MARK));
        self.keys(c, Cap::Menu, Word::KeyNext, Cap::Exit, Word::KeyBack);
    }

    /// What it means, on as many lines as it needs. Says how many.
    #[cfg_attr(target_arch = "arm", link_section = ".extra16")]
    pub(super) fn lingo_means<C: Canvas, M: Memory>(&mut self, c: &mut C, n: u8, m: &mut M) -> i16 {
        let mut b = [0; LONG];
        fetch(COUNT + n as usize, m, &mut b);
        let (mut t, mut i, mut lines) = (Line::new(), 0, 0);
        loop {
            let from = i;
            while i < LONG && b[i] != 0 && b[i] != b' ' && b[i] != b'/' {
                i += 1;
            }
            let word = &b[from..i];
            let ends = i >= LONG || b[i] == 0;
            if !t.text().is_empty() {
                if font(0).width(t.text()) + font(0).width(b" ") + font(0).width(word) > ROOM {
                    put(c, t.text(), at(LEFT, TOP + lines * DOWN));
                    lines += 1;
                    t = Line::new();
                } else {
                    t.add(b" ");
                }
            }
            t.add(word);
            if ends || b[i] == b'/' {
                put(c, t.text(), at(LEFT, TOP + lines * DOWN));
                lines += 1;
                t = Line::new();
            }
            if ends {
                return lines;
            }
            i += 1;
        }
    }
}
