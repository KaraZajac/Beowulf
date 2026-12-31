//! P25, the digital voice of many police and fire departments, and of some hams. Receiving only, and only what isn't encrypted.
//!
//! No radio of this kind has a wire that brings the sound to the processor. But its radio chip has a modem, and that can be made to run twice as fast as it should: then it says for every symbol
//! whether it's above or below the middle, the first of the symbol's two bits. `signs.rs` finds the symbols in what it says, `frames.rs` the frames, `guess.rs` completes the voice, and `voice.rs` speaks it.
//! That's how it works on a real radio since 2026-12-29, first with a computer behind it: docs/P25.md.
//!
//! The program is in the radio's program memory, but what it needs beside that lies in the memory chip and is fetched into the working memory when somebody begins to talk like this: `Kit`.
//! There it takes the place of whatever was fetched last, and as soon as something else is wanted, the digital voice ends.

pub mod check;
pub mod frames;
pub mod guess;
pub mod net;
pub mod signs;
#[cfg(feature = "two")]
pub mod two;
pub mod vcw;
#[cfg(test)]
mod tests;
pub mod voice;

use crate::extra::{self, Part};
use crate::memory::Memory;
pub use crate::ui::Digital as Open;
use frames::{Frames, Said};
use guess::{Guess, Look};
use net::WEIGHTS;
use signs::{Signs, MICRO};
use voice::{Voice, FRAME};

/// One of a row, without a look whether there are so many: that would take a twentieth of the room. The tests do look, and no number that comes over the air gets in here unchecked.
#[inline(always)]
fn of<T: Copy>(b: &[T], i: usize) -> T {
    debug_assert!(i < b.len());
    unsafe { *b.get_unchecked(i) }
}

/// The same for a change.
#[inline(always)]
fn to<T>(b: &mut [T], i: usize) -> &mut T {
    debug_assert!(i < b.len());
    unsafe { b.get_unchecked_mut(i) }
}

/// So many that there's at least one, and never many: one can divide by it without a look whether it's nothing. The tests do look here, too.
#[inline(always)]
fn some(n: usize) -> usize {
    debug_assert!(n > 0 && n < 1 << 16);
    unsafe { core::hint::assert_unchecked(n > 0 && n < 1 << 16) };
    n
}

/// How many bits each strength of a voice gets, for 9 to 56 harmonics, one row behind the other, two in a byte. Then the 64 steps of the loudness, in 1 / 2,048 of a power of two.
const TABLES: usize = 884;

/// What each of the 120 signs of a field says about who's called: five bytes each, the bits of the group's number that it turns, and then which of 24 checks. One more behind them turns nothing. It stays in the
/// memory chip, and `tools/p25_group.py` makes it.
pub static GROUP: &[u8; 605] = include_bytes!("group.bin");

/// Which group is called, or 0 if nobody can tell, and is it certain? One or two wrong signs show by which checks they break, and are put right. With two, it could still be another one now and then.
pub fn group<M: Memory>(m: &mut M, field: &[u32; 4]) -> (u16, bool) {
    let mut b = [0; GROUP.len()];
    if !extra::look_up(m, Part::Group, &mut b) {
        return (0, false);
    }
    group_in(&b, field)
}

/// The same with the table, `b`, as `extra::look_up` gives it. On the radio this is in the kit (`Kit`): nobody asks it while there's no digital voice.
#[inline(never)]
#[cfg_attr(target_arch = "arm", link_section = ".extra10")]
pub fn group_in(b: &[u8; GROUP.len()], field: &[u32; 4]) -> (u16, bool) {
    let (mut group, mut bad, mut i) = (0, 0, 0);
    while i < 120 {
        if of(field, i / 32) << (i % 32) >> 31 != 0 {
            let (g, c) = turns(b, i);
            group ^= g;
            bad ^= c;
        }
        i += 1;
    }
    // Which pair explains it? The 121st is none: together with it, the other one is the only one, and with itself, everything is right.
    while i > 0 {
        let (g, c) = turns(b, i);
        let mut k = i + 1;
        while k > 0 {
            k -= 1;
            let (h, d) = turns(b, k);
            if c ^ d == bad {
                return (group ^ g ^ h, i == 120);
            }
        }
        i -= 1;
    }
    (0, false)
}

/// The bits of the group's number that sign `i` turns, and which checks.
#[inline(always)]
fn turns(b: &[u8; GROUP.len()], i: usize) -> (u16, u32) {
    let at = |k: usize| of(b, 5 * i + k) as u32;
    ((at(0) << 8 | at(1)) as u16, at(2) << 16 | at(3) << 8 | at(4))
}

/// What's fetched from the memory chip, and all that's remembered while somebody talks.
#[repr(C, align(4))]
pub struct Kit {
    tables: [u8; TABLES],
    weights: [u8; WEIGHTS],
    pub digital: Digital,
}

impl Kit {
    pub const NEW: Kit = Kit { tables: *include_bytes!("tables.bin"), weights: *include_bytes!("net.bin"), digital: Digital::NEW };

    /// Where it is on the radio, once it has been fetched.
    #[cfg(target_arch = "arm")]
    pub const HERE: *mut Kit = crate::extra::RUNS_AT as *mut Kit;
}

#[cfg(target_arch = "arm")]
#[inline(always)]
fn tables() -> &'static [u8; TABLES] {
    unsafe { &*core::ptr::addr_of!((*Kit::HERE).tables) }
}

#[cfg(target_arch = "arm")]
#[inline(always)]
fn weights() -> &'static [u8; WEIGHTS] {
    unsafe { &*core::ptr::addr_of!((*Kit::HERE).weights) }
}

#[cfg(not(target_arch = "arm"))]
static HERE: Kit = Kit::NEW;

#[cfg(not(target_arch = "arm"))]
fn tables() -> &'static [u8; TABLES] {
    &HERE.tables
}

#[cfg(not(target_arch = "arm"))]
fn weights() -> &'static [u8; WEIGHTS] {
    &HERE.weights
}

/// 42 milliseconds of what the modem says.
const RING: usize = 64;
/// 45 of what's said.
pub const SOUND: usize = 360;
/// The middle of the pulses that make the sound, and as long as a pulse can get.
pub const MIDDLE: u16 = 2_500;
pub const PULSE: u16 = 2 * MIDDLE;
/// So much silence at a time, in samples, and so much before the first piece: the others can come 120 samples later than that one would let expect, and more if the processor has a lot to do. (From twenty calls in
/// the emulated radio.) With a piece behind it, that's nearly all that `SOUND` has room for, so those that come early have to wait.
const PAUSE: usize = 40;
const AHEAD: usize = 190;
const NOTHING: usize = 8;
/// Something isn't there that should be, or the modem has begun anew.
pub const LOST: u32 = u32::MAX;
/// The beginning of a frame is in so many bytes.
const BEGINNING: u8 = 10;

#[repr(C)]
#[cfg_attr(not(target_arch = "arm"), derive(Clone))]
pub struct Digital {
    /// What the quick interrupt has heard: each time a byte, and above it when that was, in microseconds. Only that interrupt writes in here and counts `came`.
    ring: [u32; RING],
    came: u8,
    went: u8,
    /// How far in the ring for the speaker, which it reads by itself, and how much was waiting for it at the last look, with what has come since.
    to: u16,
    pub had: u16,
    pub sound: [u16; SOUND],
    /// When the last byte came, and the same in the measure of `signs.rs`.
    last: u32,
    at: u32,
    signs: Signs,
    pub frames: Frames,
    guess: Guess,
    look: Look,
    voice: Voice,
    /// For the program: so many pieces of voice have come for certain, and may they be heard?
    pub pieces: u8,
    pub open: Open,
    /// The next piece is the first one that's heard. And one is ready, but there was no room for it yet.
    first: bool,
    waits: bool,
    /// The last field said that nobody may hear it.
    again: bool,
    /// So often it was said who's called, since this one began: `frames.field` has it for some 200 ms then.
    pub calls: u8,
    /// While somebody was heard: so often there was silence in between, the speaker was faster, and a piece came before the last one had found room. And how many pieces there were.
    #[cfg(feature = "lab")]
    pub lab: [u16; 4],
}

impl Digital {
    pub const NEW: Digital = Digital {
        ring: [0; RING],
        came: 0,
        went: 0,
        to: 0,
        had: 0,
        sound: [MIDDLE; SOUND],
        last: 0,
        at: 0,
        signs: Signs::NEW,
        frames: Frames::NEW,
        guess: Guess::NEW,
        look: Look::NEW,
        voice: Voice::NEW,
        pieces: 0,
        open: Open::Begins,
        first: true,
        waits: false,
        again: false,
        calls: 0,
        #[cfg(feature = "lab")]
        lab: [0; 4],
    };

    /// From the quick interrupt: a byte and when it was ready, in microseconds, or `LOST`. Whoever is too slow loses the oldest ones.
    #[inline(always)]
    pub fn put(&mut self, byte: u8, micros: u32) {
        let v = if micros == LOST { LOST } else { micros << 8 | byte as u32 };
        *to(&mut self.ring, self.came as usize % RING) = v;
        unsafe { core::ptr::write_volatile(&mut self.came, self.came.wrapping_add(1)) };
    }

    /// Everything that has come since the last time. `played` says at which of its samples the speaker is. From the slow interrupt.
    #[inline(never)]
    pub fn work(&mut self, played: fn() -> usize) {
        loop {
            // The speaker first, before every symbol: a piece of voice takes 9 milliseconds, and when the modem has begun anew, two of them are ready at once. The first one has to be said before the second.
            let ahead = self.ahead(played());
            if self.waits {
                if ahead < SOUND - FRAME {
                    self.say(0, FRAME);
                    self.waits = false;
                }
            } else if ahead < PAUSE {
                // The last voice ends in it.
                #[cfg(feature = "lab")]
                {
                    self.lab[0] += (self.open == Open::Clear && !self.first) as u16;
                }
                self.say(FRAME, PAUSE);
                self.voice.over();
            }
            if let Some(s) = self.signs.next() {
                match self.frames.hear(s) {
                    Said::Nothing => {}
                    Said::Voice => self.piece(played),
                    Said::Call => self.calls = self.calls.wrapping_add(1).max(1),
                    // Nobody says by chance that it's in the clear. But noise, too, says that it isn't, so for that it has to be certain that it's a frame at all. And if somebody is heard, a second one has to say so.
                    Said::Open(clear) => {
                        if clear {
                            self.open = Open::Clear;
                        } else if self.frames.sure && (self.again || self.open != Open::Clear) {
                            self.open = Open::Secret;
                        }
                        self.again = !clear;
                    }
                    // Whoever comes next may be somebody else.
                    Said::Over => {
                        self.open = if matches!(self.frames.kind, 7 | 12) { Open::Data } else { Open::Begins };
                        self.calls = 0;
                        self.voice.begin();
                    }
                }
                continue;
            }
            let waiting = unsafe { core::ptr::read_volatile(&self.came) }.wrapping_sub(self.went);
            if waiting == 0 {
                return;
            }
            let v = if waiting as usize >= RING {
                // There has been no time for so long that the oldest ones are gone, or will be in a moment, and the newest are in their places. It goes on in the middle.
                self.went = self.went.wrapping_add(waiting - RING as u8 / 2);
                LOST
            } else {
                unsafe { core::ptr::read_volatile(&self.ring[self.went as usize % RING]) }
            };
            self.went = self.went.wrapping_add(1);
            if v == LOST {
                self.signs.lost();
                self.frames.hole = BEGINNING;
                continue;
            }
            self.frames.hole = self.frames.hole.saturating_sub(1);
            // The microseconds go round every 16 seconds.
            let micros = v >> 8;
            self.at = self.at.wrapping_add((micros.wrapping_sub(self.last) & 0xFF_FFFF).wrapping_mul(MICRO));
            self.last = micros;
            self.signs.calm = self.frames.there();
            self.signs.hear(v as u8, self.at);
        }
    }

    /// So many samples are waiting for the speaker. It goes round by itself, so if there seem to be more than there can be, it has overtaken us, and plays what's old.
    #[inline(never)]
    fn ahead(&mut self, played: usize) -> usize {
        let mut n = (self.to as usize + SOUND - played) % SOUND;
        if n > self.had as usize {
            (self.to, n) = (played as u16, 0);
            #[cfg(feature = "lab")]
            {
                self.lab[1] += (self.open == Open::Clear && !self.first) as u16;
            }
        }
        self.had = n as u16;
        n
    }

    /// A piece of voice.
    #[inline(always)]
    fn piece(&mut self, played: fn() -> usize) {
        self.pieces = self.pieces.wrapping_add(self.frames.sure as u8);
        // Nor does anybody hear what comes when a frame was due and nothing began: it's over, most likely, and this is noise.
        if self.open == Open::Secret || self.frames.doubts > 1 {
            return;
        }
        // If it isn't one, the last one has to do once more.
        self.guess.hear(&mut self.look, &mut self.frames.piece, &mut self.voice);
        if self.open != Open::Clear {
            self.first = true;
            return;
        }
        #[cfg(feature = "lab")]
        {
            self.lab[2] += self.waits as u16;
            self.lab[3] += 1;
        }
        self.voice.speak();
        let ahead = self.ahead(played());
        // If nothing is left it's because this one is late, and the next ones won't be.
        let least = if core::mem::take(&mut self.first) { AHEAD } else { PAUSE * (ahead < NOTHING) as usize };
        if ahead < least {
            self.say(FRAME + 49, least - ahead);
        }
        self.waits = true;
    }

    /// Samples from the voice's block for the speaker. Behind its end is silence.
    #[inline(never)]
    fn say(&mut self, from: usize, n: usize) {
        let mut i = from;
        while i < from + n {
            let v = if i < self.voice.out.len() { of(&self.voice.out, i) as i32 } else { 0 };
            *to(&mut self.sound, self.to as usize) = (MIDDLE as i32 + (v * 75 >> 10)) as u16;
            self.to = (self.to + 1) % SOUND as u16;
            i += 1;
        }
        self.had += n as u16;
    }
}

#[cfg(target_arch = "arm")]
const _: () = assert!(core::mem::size_of::<Kit>() <= crate::extra::ROOM);
