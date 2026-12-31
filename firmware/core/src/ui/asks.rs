//! Who the owner is, which the settings and the first questions ask, too, and what short texts (`texts.rs`) ask now and then: whether to erase them all, and whether they may go out on family
//! channels. That's asked so rarely that it isn't in the part with the texts, which is full, but with the small ones, the list of the extras among them. While it asks nothing comes in.

use super::draw::{at, bar, fill, put, put_in, sum, BAR, MARK, SOFT};
use super::extras::{room, Rooms};
use super::texts::{NAME, OWN, OWNER, PER_SECTOR, SIGN, SLOTS, TEXTS};
use super::typist::{typist, AGAIN};
use super::*;
use crate::extra_words::Say;
use crate::font::font;
use crate::keycaps::Cap;
use crate::memory::{checksum, SECTOR};
use crate::paint::{Canvas, W};

typist!(Caller, 8, true, ".extra0");
room!(caller, Caller, ".extra0.room");

/// What it asks: that's in `Ui::value`. The last one isn't a question, but what the texts begin with when they come back.
pub(super) const WHO: u16 = 0;
pub(super) const ERASE: u16 = 1;
pub(super) const FAMILY: u16 = 2;
pub(super) const REPEATER: u16 = 3;
pub(super) const WRITE: u16 = 4;
/// Who the owner is once more, but for the settings or the first questions.
pub(super) const CALL: u16 = 5;
/// And for the words to say (`phrases.rs`), the first time somebody wants them.
pub(super) const WORDS: u16 = 6;

/// The name on the screen is the one the radio knew already, and nobody has touched it: that stands where the typist has the time of the last letter.
const OLD: u32 = u32::MAX;

/// Somebody has told the radio their call sign, or their name. The program asks this, so it only looks at what it needs.
pub(super) fn known<M: Memory>(m: &mut M) -> bool {
    let mut b = [0; 3];
    m.read(OWNER, &mut b);
    b[0] == SIGN && b[2] != 0
}

/// Who the owner is, and whether texts on family channels are all right with them: a sign, that, the name, and a checksum. The first byte is 0 if nobody has been asked, the first letter if they
/// didn't say.
#[cfg_attr(target_arch = "arm", link_section = ".extra0")]
pub(super) fn owner<M: Memory>(m: &mut M) -> [u8; OWN] {
    let mut b = [0; OWN];
    m.read(OWNER, &mut b);
    if b[0] != SIGN || checksum(&b[..OWN - 2]) != b[OWN - 2] as u16 | (b[OWN - 1] as u16) << 8 {
        b = [0; OWN];
    }
    b
}

/// Puts what was typed into the record.
#[cfg_attr(target_arch = "arm", link_section = ".extra0")]
fn name(typed: &[u8; NAME], n: u8, b: &mut [u8; OWN]) {
    let mut i = 0;
    while i < NAME {
        b[2 + i] = if i < n as usize { typed[i] } else { 0 };
        i += 1;
    }
}

#[cfg_attr(target_arch = "arm", link_section = ".extra0")]
fn keep_owner<M: Memory>(mut b: [u8; OWN], m: &mut M) {
    b[0] = SIGN;
    let sum = checksum(&b[..OWN - 2]);
    (b[OWN - 2], b[OWN - 1]) = (sum as u8, (sum >> 8) as u8);
    m.erase(OWNER);
    m.write(OWNER, &b);
}

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    pub(super) fn asks_open<M: Memory>(&mut self, m: &mut M) {
        let b = owner(m);
        let w = self.rooms.caller();
        // A call sign is in capitals.
        w.caps = true;
        while (w.n as usize) < NAME && b[2 + w.n as usize] != 0 {
            w.b[w.n as usize] = b[2 + w.n as usize];
            w.n += 1;
        }
        w.at = OLD;
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    pub(super) fn asks_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        let now = self.now;
        let mut b = owner(m);
        let known = b[2] != 0;
        let w = self.rooms.caller();
        if w.at == OLD {
            // Whoever begins to type means another name. To change this one there's the lime key.
            w.at = 0;
            if matches!(go, Go::Digit(_)) {
                w.n = 0;
            }
        }
        match (self.value, go) {
            (CALL, Go::Side) if self.asking => return,
            (_, Go::Side) => return self.home(m),
            (WHO | CALL | WORDS, Go::Digit(d)) => return w.digit(d, now),
            (WHO | CALL | WORDS, Go::Hash) => return w.hash(),
            (WHO | CALL | WORDS, Go::Lime) => return w.wipe(),
            (CALL, Go::Back) if self.asking => {
                // To the question before.
                self.row = 1;
                return self.go(Screen::Licenses);
            }
            // None is an answer, too: then nobody asks again.
            (CALL | WORDS, Go::Ok | Go::Back) => {
                if go == Go::Ok {
                    name(&w.b, w.n, &mut b);
                }
                if go == Go::Ok || b[0] == 0 {
                    keep_owner(b, m);
                }
                if self.goal & steps::LEADS != 0 {
                    self.wants = Some(Part::List);
                    return;
                }
                if self.value == WORDS {
                    self.wants = Some(Part::Phrases);
                    return;
                }
                return if self.asking { self.ask_after(Screen::Extra, m) } else { self.back() };
            }
            (_, Go::Back) => {}
            (WHO, Go::Ok) if w.n > 0 => {
                name(&w.b, w.n, &mut b);
                keep_owner(b, m);
                self.wants = Some(Part::Texts);
                return;
            }
            (FAMILY, Go::Ok) => {
                b[1] = 1;
                keep_owner(b, m);
                // What they wanted to do in the first place.
                self.value = WRITE;
                self.wants = Some(Part::Texts);
                return;
            }
            (ERASE, Go::Ok) => {
                let mut i = 0;
                while i < (SLOTS / PER_SECTOR) as u32 {
                    m.erase(TEXTS + i * SECTOR);
                    i += 1;
                }
            }
            _ => return,
        }
        self.wants = Some(if known { Part::Texts } else { Part::List });
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    pub(super) fn draw_asks<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        let now = self.now;
        let what = self.value;
        if fresh {
            if what == CALL {
                bar(c, self.lang.text(Word::SetCall), b"");
            } else {
                bar(c, Line::new().say(if what == WORDS { Say::What } else { Say::Messages }, m).text(), b"");
            }
            // A heading, and up to three lines under it.
            let (green, head, lines, many) = match what {
                WHO | CALL | WORDS => (Word::Blank, Say::CallOrName, [Say::CallOrName; 3], 0),
                ERASE => (Word::KeyDelete, Say::EraseAll, [Say::ForGood; 3], 1),
                FAMILY => (Word::KeySwitchOn, Say::Fixed1, [Say::Fixed2, Say::Fixed3, Say::Fixed4], 3),
                _ => (Word::Blank, Say::Direct1, [Say::Direct2, Say::Direct3, Say::Direct3], 2),
            };
            if matches!(what, WHO | CALL | WORDS) {
                self.more_keys(c, m, Cap::Menu, Say::KeySave, Cap::Band, Say::KeyWipe);
                put(c, Line::new().say(head, m).text(), at(6, 27).ink(SOFT));
                fill(c, 0, 33, W, 25, BAR);
            } else {
                self.keys(c, if green == Word::Blank { Cap::None } else { Cap::Menu }, green, Cap::Exit, Word::KeyBack);
                put(c, Line::new().say(head, m).text(), at(W / 2, 42).head().mid());
                let mut i = 0;
                while i < many {
                    put(c, Line::new().say(lines[i], m).text(), at(W / 2, 64 + 14 * i as i16).mid().ink(SOFT));
                    i += 1;
                }
            }
        }
        if !matches!(what, WHO | CALL | WORDS) {
            return;
        }
        let w = self.rooms.caller();
        let (open, caps) = (w.open(now), w.caps);
        let (t, less) = (w.text(w.n), w.text(w.n.saturating_sub(1)));
        if self.shown.new(1, sum(t.text()) ^ open as u32) {
            let f = font(1);
            let x = 6 + f.width(t.text());
            put_in(c, t.text(), at(6, 51).head().on(BAR), W);
            fill(c, 0, 54, W, 2, BAR);
            fill(c, x, 51 - f.ascent as i16, 2, f.rows as i16, if open { BAR } else { MARK });
            if open {
                // This letter can still change.
                let begins = 6 + f.width(less.text());
                fill(c, begins, 54, x - begins, 2, MARK);
            }
        }
        if self.shown.new(2, caps as u32) {
            self.rooms.caller().draw_keys(c, 68);
        }
    }
}
