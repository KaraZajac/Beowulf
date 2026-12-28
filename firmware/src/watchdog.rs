//! The chip's watchdog: a clock of its own that restarts the radio unless the program says every few seconds that it's still there.
//!
//! It's here for the transmitter. If the program ever got stuck while sending, the radio would go on sending until the battery is empty.
//! With the watchdog it restarts within some five seconds, and a starting radio switches its transmitter off first.

use at32f421_pac as pac;

/// 40 kHz, give or take a half, by 64: some 6.5 s for the full 4,096, never under 4.
const BY_64: u8 = 4;

pub fn start(wdt: &pac::Wdt) {
    wdt.cmd().write(|w| unsafe { w.bits(0xCCCC) });
    wdt.cmd().write(|w| unsafe { w.bits(0x5555) });
    wdt.div().write(|w| unsafe { w.bits(BY_64 as u32) });
    wdt.rld().write(|w| unsafe { w.bits(0xFFF) });
    feed(wdt);
}

/// Still here.
pub fn feed(wdt: &pac::Wdt) {
    wdt.cmd().write(|w| unsafe { w.bits(0xAAAA) });
}

/// The same from a place that takes long, and where nobody has the watchdog in hand.
pub fn still_here() {
    feed(unsafe { &pac::Wdt::steal() });
}
