//! The chip that plays FM stations, an RDA5807. It's a receiver of its own: the radio chip goes on listening beside it.
//!
//! Both share the data wire. The radio chip ignores all of this, because its select wire stays high. How the chip is spoken to, and the
//! numbers, come from UV-5RM-Kestrel (GPL-3.0); Baofeng's published source for a sister of this radio has the same ones.

use at32f421_pac as pac;
use cortex_m::peripheral::SYST;

use crate::board;
use crate::digital;
use crate::hal::delay;

/// Between two changes of the wires, in microseconds.
const BIT: u32 = 10;
const WRITE: u16 = 0x20;
const READ: u16 = 0x21;
/// Playing, with the bass lifted; and silent and off.
const ON: u16 = 0xD265;
const OFF: u16 = 0x9264;
/// To a new station, in steps of 100 kHz from 76 MHz.
const TUNE: u16 = 0x0018;
const LOWEST: u16 = 760;
/// Sounds as American stations want it, the volume at its highest: the knob is for that.
const SOUND: [u16; 2] = [0x0400, 0x888F];
/// So strong is a station, in decibels above a microvolt, whatever the chip thinks: it says "that's a station" only about the cleanest ones, a third of them on a real radio.
/// Without an antenna it reads up to 32.
const PLAYS: u8 = 33;

pub struct Rda5807<'a> {
    pub gpioa: &'a pac::Gpioa,
    pub gpioc: &'a pac::Gpioc,
}

impl Rda5807<'_> {
    #[inline(never)]
    fn data(&self, syst: &mut SYST, high: bool) {
        board::set_shared_sda(self.gpioa, high);
        delay::us(syst, BIT);
    }

    #[inline(never)]
    fn clock(&self, syst: &mut SYST, high: bool) {
        board::set_rda5807_scl(self.gpioc, high);
        delay::us(syst, BIT);
    }

    /// Nine bits, the highest first: a byte and the answer to it. Where `theirs` has a one, the chip has the wire.
    fn nine(&self, syst: &mut SYST, ours: u16, theirs: u16) -> u8 {
        let mut got = 0;
        for i in (0..9).rev() {
            if theirs >> i & 1 != 0 {
                board::set_shared_sda_input(self.gpioa);
            } else {
                board::set_shared_sda_output(self.gpioa);
            }
            self.data(syst, ours >> i & 1 != 0);
            self.clock(syst, true);
            got = got << 1 | board::read_shared_sda(self.gpioa) as u16;
            self.clock(syst, false);
        }
        (got >> 1) as u8
    }

    /// Digital voices use the wire, too. They step aside until `stop`.
    fn start(&self, syst: &mut SYST, address: u16) {
        digital::aside(true);
        self.data(syst, true);
        self.clock(syst, true);
        self.data(syst, false);
        self.clock(syst, false);
        self.nine(syst, address << 1, 1);
    }

    /// Leaves both wires high, as the radio chip wants them.
    fn stop(&self, syst: &mut SYST) {
        board::set_shared_sda_output(self.gpioa);
        self.data(syst, false);
        self.clock(syst, true);
        self.data(syst, true);
        digital::aside(false);
    }

    fn write(&self, syst: &mut SYST, words: &[u16]) {
        self.start(syst, WRITE);
        for w in words {
            for w in [w >> 7, w << 1] {
                self.nine(syst, w & 0x1FE, 1);
            }
        }
        self.stop(syst);
    }

    /// Plays a station, in hertz. 0 turns the chip off.
    pub fn tune(&self, syst: &mut SYST, hz: u32) {
        if hz == 0 {
            self.write(syst, &[OFF]);
        } else {
            self.write(syst, &[ON, ((hz / 100_000) as u16 - LOWEST) << 6 | TUNE, SOUND[0], SOUND[1]]);
        }
    }

    /// Is there a station, and how strong is it, in dBm?
    pub fn station(&self, syst: &mut SYST) -> (bool, i16) {
        let b = self.says::<4>(syst);
        // It has finished tuning, and it says that's a station, or it's strong enough.
        (b[0] & 0x40 != 0 && (b[2] & 1 != 0 || b[2] >> 1 >= PLAYS), (b[2] >> 1) as i16 - 107)
    }

    /// For tests: gets these words, beginning with register 2, and says so many milliseconds later what it has in the registers 0x0A to 0x0F.
    #[cfg(feature = "lab")]
    pub fn tell(&self, syst: &mut SYST, words: &[u16], ms: u8) -> [u8; 12] {
        if !words.is_empty() {
            self.write(syst, words);
        }
        delay::ms(syst, ms as u32);
        self.says(syst)
    }

    /// Its registers from 0x0A on, two bytes each.
    fn says<const N: usize>(&self, syst: &mut SYST) -> [u8; N] {
        self.start(syst, READ);
        let mut b = [0; N];
        for (i, b) in b.iter_mut().enumerate() {
            // It goes on until a byte isn't answered.
            *b = self.nine(syst, (i == N - 1) as u16, 0x1FE);
        }
        self.stop(syst);
        b
    }
}
