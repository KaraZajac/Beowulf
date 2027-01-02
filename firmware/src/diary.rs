//! For trying out "Where am I?" at real places, and in no release (`./build.sh --features diary`): the radio writes down what it has heard there, all steps of the FM dial and the weather channels. That shows how far off it was and why, and
//! `tools/position.py` can learn from it. It stays in the memory chip, where nothing else is, until a computer reads it over the cable (`tools/diary.py`).

use beowulf_core::copying::{Answer, Probe};
use beowulf_core::memory::Memory;
use beowulf_core::position::LOWEST;

use crate::drivers::norflash::NorFlash;

/// 64 pages of 256 bytes: a sign, the seven weather channels (dBm and 200), and the dial (decibels above a microvolt).
const AT: u32 = 0x15_9000;
const END: u32 = AT + 64 * 256;
const SIGN: [u8; 2] = [0xD1, 0xA2];
const DIAL: u32 = 2 + 7;

pub struct Diary {
    /// Where the page begins, or 0.
    page: u32,
}

impl Diary {
    pub const NEW: Diary = Diary { page: 0 };

    /// What the app has asked, and the answer.
    pub fn hears(&mut self, m: &mut NorFlash, asked: Probe, a: Answer) {
        let Answer::Level(dbm) = a else { return };
        let (byte, v) = match asked {
            Probe::Level(t) => (2 + (0..7).position(|c| beowulf_core::channels::weather(c) == t.hears).unwrap_or(0) as u32, dbm + 200),
            Probe::Dial(hz) => (DIAL + (hz - LOWEST) / 100_000, dbm + 107),
            _ => return,
        };
        if byte == 2 {
            self.begin(m);
        }
        if self.page != 0 {
            m.write(self.page + byte, &[v.clamp(0, 254) as u8]);
        }
    }

    /// A new page, the first one that's blank. What's there from before, and isn't ours, goes.
    fn begin(&mut self, m: &mut NorFlash) {
        self.page = AT;
        while self.page < END {
            let mut b = [0; 2];
            m.read(self.page, &mut b);
            if b == [0xFF; 2] {
                break;
            }
            if b != SIGN && self.page % 4_096 == 0 {
                m.erase(self.page);
                break;
            }
            self.page += 256;
        }
        if self.page >= END {
            self.page = 0;
            return;
        }
        m.write(self.page, &SIGN);
    }
}
