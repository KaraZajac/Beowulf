//! SSB and Morse: what the amateurs with the large antennas do, beside the repeaters. For listening only.
//!
//! Neither has a carrier that a receiver for FM could hold on to, so the chip mixes them down to sound directly, and the frequency has to be right to a hundred hertz: a voice that's off by more
//! sounds like a duck. Morse is a tone then, and it's written down, too: whoever sends it switches the wave on and off, and that can be seen in how strong it is (`morse.rs`).
//!
//! It lies in the memory chip (`extra.rs`). While it's open the receiver is its own: `probe` asks for it in every round, and `src/sideband.rs` in the firmware sets the chip up.

use super::draw::{at, bar, fill, put, put_in, sum, DIM, GREEN, INK, LINE, MARK, PAPER, SOFT, TITLE};
use super::extras::{room, Rooms};
use super::*;
use crate::extra_words::Say;
use crate::keycaps::Cap;
use crate::kept::{HIGHEST, LOWEST};
use crate::morse::{Morse, LINE as LETTERS, TEXT};
use crate::paint::{Canvas, W};

/// Places worth a visit: hertz, the band, and what's there. From the band plan of the American Radio Relay League, and the time station of the National Institute of Standards.
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
static PLACES: [(u32, [u8; 5], Say); 14] = [
    (144_200_000, *b"2 m\0\0", Say::OfVoices),
    (144_280_000, *b"2 m\0\0", Say::OfBeacons),
    (432_100_000, *b"70 cm", Say::OfVoices),
    (432_300_000, *b"70 cm", Say::OfBeacons),
    (50_125_000, *b"6 m\0\0", Say::OfVoices),
    (50_070_000, *b"6 m\0\0", Say::OfBeacons),
    (28_400_000, *b"10 m\0", Say::OfVoices),
    (28_250_000, *b"10 m\0", Say::OfBeacons),
    (28_030_000, *b"10 m\0", Say::OfMorse),
    (27_385_000, *b"CB\0\0\0", Say::OfVoices),
    (24_950_000, *b"12 m\0", Say::OfVoices),
    (21_300_000, *b"15 m\0", Say::OfVoices),
    (18_140_000, *b"17 m\0", Say::OfVoices),
    (20_000_000, *b"WWV\0\0", Say::OfTime),
];

/// What an arrow does, in hertz.
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
static STEPS: [u16; 4] = [10, 100, 1_000, 10_000];

#[derive(Clone)]
pub struct Sideband {
    /// Where it listens, in hertz. Only whole tens: the chip knows nothing finer.
    hz: u32,
    /// Which of the steps the arrows make, and which of the places this is, and one. 0: none of them.
    step: u8,
    place: u8,
    /// A frequency that's being typed, and how many digits it has.
    typed: u32,
    digits: u8,
    /// How strong it is, for the eyes: that falls slowly.
    dbm: i16,
    morse: Morse,
}

impl Sideband {
    pub const NEW: Sideband = Sideband { hz: 144_200_000, step: 1, place: 1, typed: 0, digits: 0, dbm: -128, morse: Morse::NEW };

    #[cfg(test)]
    pub fn at(&self) -> (u32, u8, &str) {
        (self.hz, self.place, core::str::from_utf8(&self.morse.text[..self.morse.n as usize]).unwrap())
    }

    #[cfg(test)]
    pub fn write(&mut self, text: [u8; TEXT]) {
        (self.morse.text, self.morse.n) = (text, TEXT as u8);
    }
}

room!(sideband, Sideband, ".extra5.room");

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    pub(super) fn sideband_open<M: Memory>(&mut self, _: &mut M) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    pub(super) fn sideband_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        let s = self.rooms.sideband();
        let before = s.hz;
        match go {
            Go::Side => return self.home(m),
            Go::Back if s.digits == 0 => return self.wants = Some(Part::List),
            Go::Back => {}
            Go::Digit(d) => {
                (s.typed, s.digits) = (s.typed * 10 + d as u32, s.digits + 1);
                if s.digits < s.enough() {
                    return;
                }
                s.dial();
            }
            Go::Ok if s.digits > 0 => s.dial(),
            Go::Ok => {
                s.place = s.place % PLACES.len() as u8 + 1;
                s.hz = PLACES[s.place as usize - 1].0;
            }
            Go::Up | Go::Down => {
                let by = STEPS[s.step as usize & 3] as u32;
                // Along the whole steps, wherever it was.
                let hz = if go == Go::Up { (s.hz / by + 1) * by } else { (s.hz - 1) / by * by };
                s.hz = hz.clamp(LOWEST, HIGHEST);
            }
            Go::Lime => s.step = (s.step + 1) & 3,
            Go::Hash => s.morse = Morse::NEW,
            _ => {}
        }
        (s.typed, s.digits) = (0, 0);
        if s.hz != before && go != Go::Ok {
            s.place = 0;
        }
    }

    /// The receiver is this part's.
    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    pub(super) fn sideband_probe<M: Memory>(&mut self, _: &mut M) -> Option<Probe> {
        Some(Probe::Sideband(self.rooms.sideband().hz))
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    pub(super) fn sideband_answer(&mut self, a: Answer, ms: u32) {
        let s = self.rooms.sideband();
        if let Answer::Level(dbm) = a {
            s.morse.hear(dbm, ms.min(1_000) as u16);
            s.dbm = dbm.max(s.dbm - 1);
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    pub(super) fn draw_sideband<C: Canvas, M: Memory>(&mut self, c: &mut C, _: &Status, m: &mut M, fresh: bool) {
        // Everything that's painted can be heard as a click, and here the speaker is always on. So it's little, and seldom.
        let now = self.now;
        let s = self.rooms.sideband();
        let (hz, step, typed, digits, enough, dbm, n) = (s.hz, s.step, s.typed, s.digits, s.enough(), s.dbm, s.morse.n as usize);
        let place = if digits > 0 { 0 } else { s.place };
        if fresh {
            self.keys(c, Cap::Menu, Word::KeyNext, Cap::Band, Word::OptStep);
        }
        if self.shown.new(TITLE, step as u32) {
            let (by, mut right) = (STEPS[step as usize & 3] as u32, Line::new());
            if by < 1_000 {
                right.number(by, 1).add(b" Hz");
            } else {
                right.number(by / 1_000, 1).add(b" kHz");
            }
            bar(c, Line::new().say(Say::Sideband, m).text(), right.text());
        }
        if self.shown.new(1, if digits > 0 { typed << 3 | digits as u32 | 1 << 31 } else { hz }) {
            let (mut t, mut small) = (Line::new(), Line::new());
            if digits > 0 {
                // As it will be, with a line for each digit that's still missing.
                let mut i = 0;
                while i < enough {
                    if i + 3 == enough {
                        t.ascii(b'.');
                    }
                    if i < digits {
                        t.number(typed / ten_to(digits - 1 - i) % 10, 1);
                    } else {
                        t.ascii(b'_');
                    }
                    i += 1;
                }
            } else {
                t.number(hz / 1_000_000, 1).add(b".").number(hz / 1_000 % 1_000, 3);
                small.number(hz / 10 % 100, 2);
            }
            fill(c, 0, 18, W, 24, PAPER);
            let x = put(c, t.text(), at(8, 38).big().ink(if digits > 0 { MARK } else { INK }));
            put(c, small.text(), at(x + 4, 38).head().ink(SOFT));
        }
        if self.shown.new(2, place as u32) {
            let mut t = Line::new();
            if place > 0 {
                let (_, band, what) = &PLACES[(place as usize - 1) % PLACES.len()];
                t.extra(band).add(b"  ").say(*what, m);
            }
            put_in(c, t.text(), at(8, 54).ink(SOFT), W);
        }
        if self.shown.new(3, now >> 7) {
            self.draw_meter(c, 61, ((dbm + 122) / 3).clamp(0, 24) as u8, GREEN, LINE);
        }
        let mut i = 0;
        while i < 3 {
            let mut t = Line::new();
            let mut k = LETTERS * i;
            let text = &self.rooms.sideband().morse.text;
            while k < n && k < LETTERS * (i + 1) && k < TEXT {
                t.ascii(text[k]);
                k += 1;
            }
            if n == 0 && i == 1 {
                t.say(Say::MorseHere, m);
            }
            if self.shown.new(4 + i, sum(t.text())) {
                put_in(c, t.text(), at(6, 84 + 11 * i as i16).ink(if n == 0 { DIM } else { INK }), W);
            }
            i += 1;
        }
    }
}

impl Sideband {
    /// How many digits it takes, down to the kilohertz. Six, but shortwave and the 6-meter band have two for the megahertz, and nobody listens for SSB around 280 or 500 MHz.
    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    fn enough(&self) -> u8 {
        if self.digits < 2 {
            return 6;
        }
        let two = self.typed / ten_to(self.digits - 2);
        if two >= 18 && two <= 29 && two != 22 || two >= 50 && two <= 54 { 5 } else { 6 }
    }

    /// To what was typed. What's missing are zeros.
    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    fn dial(&mut self) {
        let hz = self.typed * ten_to(self.enough() - self.digits) * 1_000;
        if hz >= LOWEST && hz <= HIGHEST {
            (self.hz, self.place) = (hz, 0);
        }
    }
}

#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
fn ten_to(mut n: u8) -> u32 {
    let mut v = 1;
    while n > 0 {
        v *= 10;
        n -= 1;
    }
    v
}
