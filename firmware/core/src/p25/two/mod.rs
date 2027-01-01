//! P25's Phase 2: two calls take turns on one frequency, thirty milliseconds each, at 6,000 symbols a second. It isn't finished: it only knows the numbers of one system, our own for tests (`TEST_SYSTEM`), and a real one
//! stays closed without its own. In every version since 0.6.0 (Kara, 2026-12-30), unless it's built without the feature `two`.
//!
//! The signs come from `signs.rs`, the same as for Phase 1, with the clock set to Phase 2's symbols: the real chip keeps its side through the short moments between two of them on the same side, and so the
//! runs of its bits say the same as for Phase 1 (docs/P25.md). `slots.rs` finds the slots and takes the system's pattern off, `half.rs` makes a voice of what's heard, and `Two` puts it all together beside the
//! program, as `Digital` does for Phase 1, with the same two interrupts (`src/digital.rs`).

pub mod half;
pub mod slots;

use crate::p25::signs::{Signs, MICRO};
use crate::p25::vcw::words;
use crate::p25::voice::{Voice, FRAME};
use crate::p25::{of, to, Open, LOST, MIDDLE};
use half::{Half, NO_VOICE};
use slots::{Said, Slots};

/// The system that the version for tests knows, the one that `emu/p25_two.py` sends: WACN, system and NAC. Without such numbers the pattern over the slots can't be taken off (docs/P25.md).
pub const TEST_SYSTEM: (u32, u16, u16) = (0xB_EE00, 0x1A4, 0x293);

/// What's fetched from the memory chip when a Phase 2 voice begins, into the place of whatever was fetched last: the way in for the slow interrupt, all that's remembered while somebody talks, and the voice's
/// tables (`half.rs`). Its program is behind it, in the same part: all but the slots and the words of a piece, which are in the program's own, and so is the net: the part is full.
#[repr(C, align(4))]
pub struct Kit {
    pub work: unsafe fn(&mut Two, *const u32),
    pub two: Two,
    tables: [u8; 1_332],
}

/// What the net of the voice has learned (`tools/p25_two_net.py`).
static NET: [u8; 608] = *include_bytes!("net.bin");

impl Kit {
    pub const NEW: Kit = Kit { work: Two::work, two: Two::NEW, tables: *include_bytes!("tables.bin") };

    /// Where it is on the radio, once it has been fetched.
    #[cfg(target_arch = "arm")]
    pub const HERE: *mut Kit = crate::extra::RUNS_AT as *mut Kit;
}

#[cfg(target_arch = "arm")]
#[inline(always)]
fn tables() -> &'static [u8; 1_332] {
    unsafe { &*core::ptr::addr_of!((*Kit::HERE).tables) }
}

#[cfg(not(target_arch = "arm"))]
static HERE: Kit = Kit::NEW;

#[cfg(not(target_arch = "arm"))]
fn tables() -> &'static [u8; 1_332] {
    &HERE.tables
}

/// 10 milliseconds of what the modem says: there's never much to do at once, only a piece of voice at a time, and that takes some two.
const RING: usize = 16;
/// 30 milliseconds for the speaker: a piece and 10 more. Pieces come in fours, and they wait in `queue`, not here.
pub const SOUND: usize = FRAME + 80;
/// So much silence at a time, when nothing is to be said.
const PAUSE: usize = 40;
/// Pieces wait here to be said: a slot brings four at once, and a round has its last voice 90 milliseconds before the next one's first. Then six are waiting at most.
const WAIT: usize = 8;
/// A piece whose first word is too damaged is the last good one once more, but only so many times. Then it's quiet.
const AGAIN: u8 = 3;

pub struct Two {
    /// What the quick interrupt has heard: each time a byte, and above it when that was, in microseconds. Only that interrupt writes in here and counts `came`.
    ring: [u32; RING],
    came: u8,
    went: u8,
    /// How far in the ring for the speaker, which it reads by itself, and how much was waiting for it at the last look.
    to: u16,
    pub had: u16,
    pub sound: [u16; SOUND],
    /// When the last byte came, and the same in the measure of `signs.rs`.
    last: u32,
    at: u32,
    signs: Signs,
    pub slots: Slots,
    /// The pieces that wait, what the last one that was whole said, and how many damaged ones have come since.
    queue: [u64; WAIT],
    first: u8,
    waiting: u8,
    damaged: u8,
    whole: [u16; 9],
    first_seven: [i32; 7],
    half: Half,
    voice: Voice,
    /// For the program: so many pieces have been said, and slots have begun as they should; may they be heard?
    pub pieces: u8,
    pub heads: u8,
    pub open: Open,
}

impl Two {
    pub const NEW: Two = Two {
        ring: [0; RING],
        came: 0,
        went: 0,
        to: 0,
        had: 0,
        sound: [MIDDLE; SOUND],
        last: 0,
        at: 0,
        signs: Signs::TWO,
        slots: Slots::of(slots::seed(TEST_SYSTEM.0, TEST_SYSTEM.1, TEST_SYSTEM.2)),
        queue: [0; WAIT],
        first: 0,
        waiting: 0,
        damaged: 0,
        whole: [0; 9],
        first_seven: [0; 7],
        half: Half::NEW,
        voice: Voice::NEW,
        pieces: 0,
        heads: 0,
        open: Open::Begins,
    };

    /// From the quick interrupt: a byte and when it was ready, in microseconds, or `LOST`. Whoever is too slow loses the oldest ones.
    #[inline(always)]
    pub fn put(&mut self, byte: u8, micros: u32) {
        let v = if micros == LOST { LOST } else { micros << 8 | byte as u32 };
        *to(&mut self.ring, self.came as usize % RING) = v;
        unsafe { core::ptr::write_volatile(&mut self.came, self.came.wrapping_add(1)) };
    }

    /// Everything that has come since the last time. `left` is where the speaker's timer counts how many of its samples it has still to go in its ring. From the slow interrupt, through `Kit::work`.
    ///
    /// # Safety
    /// `left` has to be the counter of a timer or something else that can be read at any time.
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    pub unsafe fn work(&mut self, left: *const u32) {
        loop {
            self.feed((SOUND - unsafe { left.read_volatile() } as usize) % SOUND);
            let waiting = unsafe { core::ptr::read_volatile(&self.came) }.wrapping_sub(self.went);
            if waiting == 0 {
                return;
            }
            let v = if waiting as usize >= RING {
                // There has been no time for so long that the oldest ones are gone, or will be in a moment.
                self.went = self.went.wrapping_add(waiting - RING as u8 / 2);
                LOST
            } else {
                unsafe { core::ptr::read_volatile(&self.ring[self.went as usize % RING]) }
            };
            self.went = self.went.wrapping_add(1);
            if v == LOST {
                self.signs.lost();
                continue;
            }
            // The microseconds go round every 16 seconds.
            let micros = v >> 8;
            self.at = self.at.wrapping_add((micros.wrapping_sub(self.last) & 0xFF_FFFF).wrapping_mul(MICRO));
            self.last = micros;
            self.signs.calm = self.slots.found();
            self.signs.hear(v as u8, self.at);
            while let Some(s) = self.signs.next() {
                let said = self.slots.hear(s.below, s.sure);
                self.heads = self.heads.wrapping_add(self.slots.begun() as u8);
                match said {
                    Said::Nothing | Said::Slot(_) => continue,
                    Said::Over => {
                        (self.open, self.waiting) = (Open::Begins, 0);
                        self.half.begin();
                        continue;
                    }
                    Said::Open(clear) => self.open = if clear { Open::Clear } else { Open::Secret },
                    Said::Voice => {}
                }
                self.keep();
            }
        }
    }

    /// The pieces of a slot wait to be said, if everybody may hear them. Nobody may, as long as that isn't known.
    #[inline(always)]
    fn keep(&mut self) {
        if self.open != Open::Clear {
            return;
        }
        let mut i = 0;
        while i < self.slots.many as usize && (self.waiting as usize) < WAIT {
            *to(&mut self.queue, (self.first + self.waiting) as usize & WAIT - 1) = of(&self.slots.pieces, i);
            self.waiting += 1;
            i += 1;
        }
    }

    /// The next piece for the speaker, as soon as there's room for it, or silence when there's nothing to say.
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    fn feed(&mut self, played: usize) {
        let ahead = self.ahead(played);
        if self.waiting > 0 && ahead <= SOUND - FRAME {
            let heard = words(of(&self.queue, self.first as usize));
            (self.first, self.waiting) = ((self.first + 1) & WAIT as u8 - 1, self.waiting - 1);
            self.damaged = self.damaged.saturating_add(1);
            if let Some(h) = heard {
                (self.whole, self.damaged) = (self.half.read(&h, &mut self.first_seven), 0);
            } else if self.damaged > AGAIN {
                self.whole[0] = NO_VOICE;
            }
            self.half.say(&self.whole, &self.first_seven, &mut self.voice);
            self.voice.speak();
            self.say(0, FRAME);
            self.pieces = self.pieces.wrapping_add(1);
        } else if self.waiting == 0 && ahead < PAUSE {
            // The last voice ends in it.
            self.say(FRAME, PAUSE);
            self.voice.over();
        }
    }

    /// So many samples are waiting for the speaker. It goes round by itself, so if there seem to be more than there can be, it has overtaken us, and plays what's old.
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    fn ahead(&mut self, played: usize) -> usize {
        let mut n = (self.to as usize + SOUND - played) % SOUND;
        if n > self.had as usize {
            (self.to, n) = (played as u16, 0);
        }
        self.had = n as u16;
        n
    }

    /// Samples from the voice's block for the speaker. Behind its end is silence.
    #[inline(never)]
    #[cfg_attr(target_arch = "arm", link_section = ".extra13")]
    fn say(&mut self, from: usize, n: usize) {
        let mut i = from;
        while i < from + n {
            *to(&mut self.sound, self.to as usize) = self.voice.pulse(i);
            self.to = (self.to + 1) % SOUND as u16;
            i += 1;
        }
        self.had += n as u16;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::TEST_SYSTEM;
    use crate::p25::signs::Signs;

    /// A call of 2.9 seconds as the modem gives it (`emu/p25_two.py`, with the chip's dead band), and which symbols were below the middle.
    pub const CALL: &[u8] = include_bytes!("../../../../emu/p25-two.bytes");

    /// The same, encrypted.
    pub const SECRET: &[u8] = include_bytes!("../../../../emu/p25-two-secret.bytes");

    pub fn call() -> (Vec<(u8, u32)>, Vec<bool>) {
        call_of(CALL)
    }

    pub fn call_of(file: &[u8]) -> (Vec<(u8, u32)>, Vec<bool>) {
        let (n, m) = (u32::from_le_bytes(file[4..8].try_into().unwrap()) as usize, u32::from_le_bytes(file[8..12].try_into().unwrap()) as usize);
        let b = file[12..12 + 6 * n].chunks_exact(6).map(|r| (r[0], u32::from_le_bytes(r[2..6].try_into().unwrap()))).collect();
        let t = &file[12 + 6 * n..];
        (b, (0..m).map(|i| t[i / 8] >> (7 - i % 8) & 1 != 0).collect())
    }

    /// The pieces of a call as the slots give them out, whether it said it's in the clear, each time, and how often it was over.
    pub fn slots_of(file: &[u8]) -> (Vec<u64>, Vec<bool>, usize) {
        use super::slots::{seed, Said, Slots};
        let (bytes, _) = call_of(file);
        let (mut s, mut slots) = (Signs::TWO, Slots::NEW);
        slots.seed = seed(TEST_SYSTEM.0, TEST_SYSTEM.1, TEST_SYSTEM.2);
        let (mut pieces, mut open, mut over) = (vec![], vec![], 0);
        for (i, &(b, at)) in bytes.iter().enumerate() {
            s.calm = i > 60;
            s.hear(b, at);
            while let Some(x) = s.next() {
                match slots.hear(x.below, x.sure) {
                    Said::Voice => pieces.extend(slots.pieces[..slots.many as usize].iter().copied()),
                    Said::Open(c) => {
                        pieces.extend(slots.pieces[..slots.many as usize].iter().copied());
                        open.push(c);
                    }
                    Said::Over => over += 1,
                    Said::Nothing | Said::Slot(_) => {}
                }
            }
        }
        (pieces, open, over)
    }

    /// The signs, against those that were sent: where they fit best, either way up, and how many are wrong there. The first 130 are while it finds the clock.
    pub fn wrong(got: &[bool], sent: &[bool]) -> f64 {
        let fit = |k: usize, up: bool, n: usize| (0..n).filter(|&i| (got[k + i] ^ up) != sent[i]).count();
        let (k, up) = (0..260).flat_map(|k| [(k, false), (k, true)]).min_by_key(|&(k, up)| fit(k, up, 1_500)).unwrap();
        let n = (got.len() - k).min(sent.len()) - 130;
        (fit(k, up, n) - fit(k, up, 130)) as f64 / (n - 130) as f64
    }

    #[test]
    fn signs_at_phase_twos_speed() {
        let (bytes, sent) = call();
        let mut s = Signs::TWO;
        let mut got = vec![];
        for (i, &(b, at)) in bytes.iter().enumerate() {
            // As the program does once it has recognized a voice: from then on the clock follows only slowly.
            s.calm = i > 60;
            s.hear(b, at);
            while let Some(x) = s.next() {
                got.push(x.below);
            }
        }
        assert!(got.len() > sent.len() - 60, "{} signs for {} symbols", got.len(), sent.len());
        let w = wrong(&got, &sent);
        assert!(w < 0.002, "{:.2} percent of the signs are wrong", 100.0 * w);
    }
}

