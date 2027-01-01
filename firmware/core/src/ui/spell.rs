//! The spelling alphabet: whatever is typed stands there in words, "Kilo, Alfa, Romeo, Alfa", and stays on the screen while one says it with the talk button held. It begins with the owner's own call sign or name. The green key asks
//! for one letter after the other: one says the word, and looks.
//! It's in the same part as "What do I say?" (`phrases.rs`), which spells, too.

use super::draw::{at, bar, fill, put, put_in, sum, BAR, GREEN, MARK, PAPER, SOFT};
use super::phrases::{spelled, Flow};
use super::texts::NAME;
use super::typist::{typist, AGAIN};
use super::*;
use crate::extra_words::Say;
use crate::font::font;
use crate::keycaps::Cap;
use crate::paint::{Canvas, H, W};

typist!(Speller, 8, true, ".extra15");

/// No letter: somebody types.
const TYPES: u8 = 99;

#[derive(Clone)]
pub struct Spell {
    typed: Speller,
    /// The first letter that's typed wipes the owner's name.
    old: bool,
    /// Which letter it asks for, and whether the answer is there.
    asks: u8,
    told: bool,
}

impl Spell {
    pub const NEW: Spell = Spell { typed: Speller::NEW, old: false, asks: TYPES, told: false };

    #[cfg(test)]
    pub fn asked(&self) -> Option<(u8, bool)> {
        (self.asks != TYPES).then_some((b'A' + self.asks, self.told))
    }
}

impl Ui {
    /// The owner's name is there already.
    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    pub(super) fn spell_open(&mut self) {
        let p = self.rooms.phrases();
        let w = &mut p.spell.typed;
        w.caps = true;
        while (w.n as usize) < NAME && p.name[w.n as usize] != 0 {
            w.b[w.n as usize] = p.name[w.n as usize];
            w.n += 1;
        }
        p.spell.old = w.n > 0;
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    pub(super) fn spell_key(&mut self, go: Go) {
        let now = self.now;
        let p = self.rooms.phrases();
        let s = &mut p.spell;
        if s.asks != TYPES {
            if go == Go::Back {
                s.asks = TYPES;
            } else if go == Go::Ok && !s.told {
                s.told = true;
            } else if go == Go::Ok || go == Go::Down {
                // Any other one, but never the same again.
                (s.asks, s.told) = ((s.asks + 1 + (now % 25) as u8) % 26, false);
            } else {
                return;
            }
            return self.repaint();
        }
        if go == Go::Back {
            self.wants = Some(Part::List);
            return;
        }
        if go == Go::Ok {
            (s.asks, s.told) = ((now % 26) as u8, false);
            return self.repaint();
        }
        if go == Go::Lime {
            s.typed.wipe();
        } else if go == Go::Hash {
            s.typed.hash();
        } else if let Go::Digit(d) = go {
            if s.old {
                s.typed.n = 0;
            }
            s.typed.digit(d, now);
        } else {
            return;
        }
        s.old = false;
        let mut i = 0;
        while i < NAME {
            p.name[i] = if i < s.typed.n as usize { s.typed.b[i] } else { 0 };
            i += 1;
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    pub(super) fn draw_spell<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        let now = self.now;
        if fresh {
            bar(c, Line::new().say(Say::Spelling, m).text(), b"");
        }
        let (asks, told) = (self.rooms.phrases().spell.asks, self.rooms.phrases().spell.told);
        if asks != TYPES {
            if fresh {
                let mut t = Line::new();
                t.ascii(b'A' + asks);
                put(c, t.text(), at(W / 2, 66).head().double().mid());
                let mut t = Line::new();
                if told {
                    spelled(b'A' + asks, &mut t);
                    put(c, t.text(), at(W / 2, 97).head().mid().ink(GREEN));
                    self.keys(c, Cap::Menu, Word::KeyNext, Cap::Exit, Word::KeyBack);
                } else {
                    put(c, t.say(Say::SpellHint, m).text(), at(W / 2, 97).mid().ink(SOFT));
                    self.more_keys(c, m, Cap::Menu, Say::KeyShow, Cap::Exit, Say::KeyBack);
                }
            }
            return;
        }
        if fresh {
            self.more_keys(c, m, Cap::Menu, Say::KeyPractice, Cap::Band, Say::KeyWipe);
            fill(c, 0, 14, W, 23, BAR);
        }
        let w = &self.rooms.phrases().spell.typed;
        let (open, n, caps) = (w.open(now), w.n, w.caps);
        let (t, less) = (w.text(n), w.text(n.saturating_sub(1)));
        if self.shown.new(1, sum(t.text()) ^ open as u32) {
            let f = font(1);
            let x = 6 + f.width(t.text());
            put_in(c, t.text(), at(6, 30).head().on(BAR), W);
            fill(c, 0, 33, W, 2, BAR);
            fill(c, x, 30 - f.ascent as i16, 2, f.rows as i16, if open { BAR } else { MARK });
            if open {
                // This letter can still change.
                let begins = 6 + f.width(less.text());
                fill(c, begins, 33, x - begins, 2, MARK);
            }
        }
        if self.shown.new(2, sum(t.text()) ^ caps as u32) {
            fill(c, 0, 37, W, H - 15 - 37, PAPER);
            if n == 0 {
                self.rooms.phrases().spell.typed.draw_keys(c, 57);
            } else {
                Flow::new(51, PAPER).spell(c, &self.rooms.phrases().name);
                self.draw_where(c);
            }
        }
    }
}
