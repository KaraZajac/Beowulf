//! The memory chip: ours to write from 1.3 MB on, and what the factory measured on this very radio, to read.
//!
//! The addresses and the meaning of the factory's bytes are from UV-5RM-Kestrel (GPL-3.0).

use beowulf_core::cable::may_erase;
use beowulf_core::font::{small, LARGE_AT, LARGE_END};
use beowulf_core::memory::{is_mark, Memory, CHANNELS_END, END, OURS, SECTOR};
use beowulf_core::rules::Power;

use crate::drivers::fd6818b::{Fd6818, SquelchCal};
use crate::drivers::norflash::NorFlash;

/// All writes in the whole program go through here or through `Open` below. None of these can change the factory's part: settings, calibration, font and
/// voice prompts. Of the channels, a blank place may get a new one, one that's there its mark for the watch list, and `ui/edit.rs` erases their sectors to change them, when it has a copy.
impl Memory for NorFlash<'_> {
    fn clear_out(&mut self) {
        crate::digital::halt();
    }

    fn read(&mut self, at: u32, to: &mut [u8]) {
        self.read_bytes(at, to);
    }

    fn write(&mut self, at: u32, data: &[u8]) {
        let ours = at >= OURS && at < END && data.len() as u32 <= END - at;
        let channel = data.len() == 32 && at % 32 == 0 && at < CHANNELS_END && {
            let mut b = [0; 32];
            self.read_bytes(at, &mut b);
            b == [0xFF; 32]
        };
        if ours || is_mark(at, data.len()) || channel {
            self.write_bytes(at, data);
        }
    }

    fn erase(&mut self, at: u32) {
        if (at >= OURS && at < END || at < CHANNELS_END) && at % SECTOR == 0 {
            self.erase_sector(at);
        }
    }
}

/// The same chip for a computer at the cable: it may write the owner's channels, the lists, the languages, the large letters and the license questions, and nothing else.
pub struct Open<'a, 'b>(pub &'a mut NorFlash<'b>);

impl Memory for Open<'_, '_> {
    fn read(&mut self, at: u32, to: &mut [u8]) {
        self.0.read_bytes(at, to);
    }

    fn write(&mut self, at: u32, data: &[u8]) {
        if may_erase(at) && may_erase(at + data.len() as u32 - 1) {
            self.0.write_bytes(at, data);
        }
    }

    fn erase(&mut self, at: u32) {
        if may_erase(at) && at % SECTOR == 0 {
            if at >= LARGE_AT && at < LARGE_END {
                small();
            }
            self.0.erase_sector(at);
        }
    }
}

/// How much the transmitter's output stage may draw: one byte for each part of a band and each power level.
const DRIVE_HIGH: u32 = 0xF000;
const DRIVE_MID: u32 = 0xF040;
const DRIVE_LOW: u32 = 0xF080;
/// Squelch thresholds to open and to close, for each squelch step, and what to take off them for each part of a band.
const SQUELCH_IN: u32 = 0xF0C0;
const SQUELCH_OUT: u32 = 0xF0D0;
const SQUELCH_400: u32 = 0xF0E0;
const SQUELCH_136: u32 = 0xF0F0;
const SQUELCH_200: u32 = 0xF100;
const SQUELCH_350: u32 = 0xF110;
const BATTERY: u32 = 0xF200;
/// Tone levels, volumes, crystal; from its sixth byte on the noise squelch.
const AUDIO: u32 = 0xF210;

fn byte(m: &mut NorFlash, at: u32) -> u8 {
    let mut b = [0];
    m.read_bytes(at, &mut b);
    b[0]
}

/// None: the factory never measured this, or the table is lost. A blank byte would mean full power, so it must not be used.
pub fn drive(m: &mut NorFlash, hz: u32, power: Power) -> Option<u8> {
    let mhz = hz / 1_000_000;
    let part = match mhz {
        130..=177 => 0x10 + (mhz - 130) / 3,
        200..=279 => 0x20 + (mhz - 200) / 5,
        400..=559 => (mhz - 400) / 10,
        _ => return None,
    };
    let table = match power {
        Power::Low => DRIVE_LOW,
        Power::Mid => DRIVE_MID,
        Power::High | Power::Full => DRIVE_HIGH,
    };
    Some(byte(m, table + part)).filter(|&b| b != 0 && b != 0xFF)
}

/// Gives the radio chip what the factory measured. A blank chip leaves the driver's own values, which are for listening only.
pub fn calibrate(m: &mut NorFlash, chip: &mut Fd6818) {
    if byte(m, DRIVE_HIGH) == 0xFF {
        return;
    }
    let mut a = [0; 11];
    m.read_bytes(AUDIO, &mut a);
    chip.set_audio_calibration(a[0], a[1], a[2], a[3], a[4]);
    chip.set_xtal_adjust(a[6]);
    let mut cal = SquelchCal::DEFAULT;
    m.read_bytes(SQUELCH_IN, &mut cal.th_in);
    m.read_bytes(SQUELCH_OUT, &mut cal.th_out);
    m.read_bytes(SQUELCH_400, &mut cal.off_u400);
    m.read_bytes(SQUELCH_350, &mut cal.off_u350);
    m.read_bytes(SQUELCH_136, &mut cal.off_v136);
    m.read_bytes(SQUELCH_200, &mut cal.off_v200);
    cal.set_noise([a[5], a[6], a[7], a[8], a[9]]);
    chip.set_squelch_cal(cal);
}

/// The battery's six steps, from empty to full. Usual ones if the radio has none of its own.
pub fn battery(m: &mut NorFlash) -> [u8; 6] {
    let mut b = [0; 6];
    m.read_bytes(BATTERY, &mut b);
    if b[0] == 0 || b[0] == 0xFF {
        b = [128, 132, 138, 148, 160, 185];
    }
    b
}
