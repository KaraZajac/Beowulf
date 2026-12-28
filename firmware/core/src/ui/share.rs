//! Sharing a channel: a QR code with everything that somebody with another radio needs, for the camera of any phone. Plain text, so it takes no app and no internet, and in English, because the phone
//! may belong to anybody.
//!
//! It lies in the memory chip (`extra.rs`), in one part with SSB and Morse, which has room for it.

use super::draw::{fill, INK, PAPER};
use super::extras::{room, Rooms};
use super::*;
use crate::paint::{Canvas, H, W};
use crate::qr::{Qr, MOST, SIZE};

/// A dot of the code is so many dots of the screen. Around it there has to be some light.
const DOT: i16 = 3;

// Its words. As plain text in the functions they'd lie in the program, which is full.
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
static CHANNEL: [u8; 17] = *b"FRS/GMRS channel ";
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
static CODE: [u8; 7] = *b", code ";
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
static AM: [u8; 7] = *b" MHz AM";
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
static FM: [u8; 7] = *b" MHz FM";
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
static OFFSET: [u8; 7] = *b"Offset ";
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
static MHZ: [u8; 4] = *b" MHz";
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
static TONE: [u8; 5] = *b"Tone ";

#[derive(Clone)]
pub struct Share {
    qr: Qr,
    text: [u8; MOST],
    n: u8,
}

impl Share {
    pub const NEW: Share = Share { qr: Qr::NEW, text: [0; MOST], n: 0 };

    #[cfg(test)]
    pub fn says(&self) -> &str {
        core::str::from_utf8(&self.text[..self.n as usize]).unwrap()
    }

    /// Puts a line behind the others. Letters that not every phone would show as they are stay out.
    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    fn add(&mut self, line: &Line) {
        let b = line.text();
        let mut i = 0;
        while i <= b.len() {
            let c = if i < b.len() { b[i] } else { b'\n' };
            if (self.n as usize) < MOST && !b.is_empty() && c < 127 {
                self.text[self.n as usize] = c;
                self.n += 1;
            }
            i += 1;
        }
    }
}

room!(share, Share, ".extra5.room");

impl Ui {
    /// What it is, on which frequency, and what else has to be set.
    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    pub(super) fn share_open(&mut self) {
        let (h, place) = (self.here, self.on());
        let (mut one, mut two, mut three, mut four) = (Line::new(), Line::new(), Line::new(), Line::new());
        if place.group == Group::Family {
            let n = place.n as u32;
            if n > family::CHANNELS as u32 {
                one.add(&CHANNEL[4..]).number(n - 8, 1).add(b"R");
            } else {
                one.add(&CHANNEL).number(n, 1);
                let code = self.privacy_code();
                if code > 0 {
                    one.add(&CODE).number(code as u32, 1);
                }
            }
        } else if let Name::Own(name) = h.name {
            one.own(&name);
        }
        two.frequency(h.hears).add(if h.am { &AM } else { &FM });
        if h.talks != 0 && h.talks != h.hears {
            three.add(&OFFSET).shift(h.hears, h.talks).add(&MHZ);
        }
        // The tone it takes to talk here, or else the one it takes to be heard.
        let tone = if h.talks != 0 && h.sends != Tone::None { h.sends } else { h.wants };
        if tone != Tone::None {
            if let Tone::Ctcss(_) = tone {
                four.add(&TONE);
            }
            four.tone(tone);
        }
        let s = self.rooms.share();
        s.n = 0;
        s.add(&one);
        s.add(&two);
        s.add(&three);
        s.add(&four);
        // Without the last line's end.
        s.n = s.n.saturating_sub(1);
        s.qr.make(&s.text[..s.n as usize]);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    pub(super) fn share_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        match go {
            Go::Side => self.home(m),
            Go::Back | Go::Ok => self.wants = Some(Part::List),
            _ => {}
        }
    }

    /// Dark dots on light, as large as the screen allows.
    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    pub(super) fn draw_share<C: Canvas>(&mut self, c: &mut C, fresh: bool) {
        if !fresh {
            return;
        }
        // The whole screen is its own, the places of the bars above and below included. Those haven't gone dark.
        *c.wiped() = None;
        let (long, side) = (SIZE as i16 * DOT, (W - H) / 2);
        fill(c, 0, 0, side, H, PAPER);
        fill(c, side, 0, H, H, INK);
        fill(c, W - side, 0, side, H, PAPER);
        let (x, y) = ((W - long) / 2, (H - long) / 2);
        let q = &self.rooms.share().qr;
        let mut row = 0;
        while row < SIZE {
            // Dark dots beside each other are one stroke.
            let (mut from, mut column) = (0, 0);
            while column <= SIZE {
                if column == SIZE || !q.dark(row, column) {
                    if column > from {
                        fill(c, x + from as i16 * DOT, y + row as i16 * DOT, (column - from) as i16 * DOT, DOT, PAPER);
                    }
                    from = column + 1;
                }
                column += 1;
            }
            row += 1;
        }
    }
}
