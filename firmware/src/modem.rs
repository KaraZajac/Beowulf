//! The radio chip's modem, for short texts. It's in the part of the program that writes and shows them (`core/src/ui/texts.rs`), so it's only there while that's open, and the main loop
//! calls it in every round then. Meanwhile the radio goes on listening to its channel: the modem hears along.
//!
//! What the chip is told is from UV-5RM-Kestrel (GPL-3.0), whose texts go between real radios with the FD6818B. The plain FD6818 calls itself 4819, like the chip in Quansheng's radios, and those copy
//! their channels from one to the other with the very same values. What each register means is in Fudan's list for the FD6818B.

use core::ptr::addr_of_mut;

use beowulf_core::ui::texts::{ENOUGH_WORDS, WORDS};
use beowulf_core::ui::{Status, Ui};
use cortex_m::peripheral::SYST;

use crate::drivers::fd6818b::{set, REG_STATE, STATE_TX_TONE};
use crate::drivers::norflash::NorFlash;
use crate::hal::{delay, uptime};
use crate::radio::Radio;

/// The flags that can call for attention: which ones may, and which one it was. Writing a zero to the second fetches them.
const CALLS: u8 = 0x3F;
const CALLED: u8 = 0x02;
const CONTROL: u8 = 0x59;
/// In the chip's status: something calls.
const CALLING: u16 = 1;
/// Words go in and out here. There's room for 128 on the way out, and for 8 on the way in.
const WORD: u8 = 0x5F;

const SENT: u16 = 1 << 15;
const RECEIVED: u16 = 1 << 13;
/// Four words are waiting.
const FOUR: u16 = 1 << 12;

/// 1,200 baud, one word after the other for 100 bytes, four bytes to know the beginning by, and everything as it was before.
#[link_section = ".extra4"]
static READY: [[u8; 3]; 10] = [
    // The beginning is the chip's own. Whoever looks for digital voices has changed it.
    set(0x5A, 0x85CF),
    set(0x5B, 0xAB45),
    set(0x70, 0x00E0),
    set(0x72, 0x3065),
    set(0x58, 0x00C1),
    set(0x5C, 0x5665),
    set(0x5D, (2 * WORDS as u16 - 1) << 8),
    set(0x5E, 0x3204),
    set(CALLS, 0),
    set(CONTROL, 0x0068),
];
/// It takes the chip so long to get there.
const SETTLE: u32 = 30;
/// Listen. The bits are mixed up with a fixed pattern (0x2000), or a long row of zeros would be lost.
#[link_section = ".extra4"]
static LISTEN: [[u8; 3]; 4] = [set(CALLED, 0), set(CALLS, RECEIVED | FOUR), set(CONTROL, 0x4068), set(CONTROL, 0x3068)];
/// Empty for what's to be sent, and with the longest run-up there is, 16 bytes. Then off it goes.
#[link_section = ".extra4"]
static LOAD: [[u8; 3]; 3] = [set(CALLS, SENT), set(CONTROL, 0x80F8), set(CONTROL, 0x00F8)];
const GO: u16 = 0x28F8;
/// The last bits are still under way when it says that it's done.
const LAST: u32 = 30;
/// It takes 0.8 s. If it hasn't said anything after so long, in tenths of a millisecond, it never will.
const AT_MOST: u32 = 12_000;
/// Four words come every 53 ms. When there's nothing for so long, that was all.
const OVER: u32 = 1_000;

/// Two tones for news.
#[link_section = ".extra4"]
static NEWS: [(u16, u8); 2] = [(1_319, 95), (1_568, 95)];

struct Modem {
    /// So many words have come in.
    n: usize,
    /// When the last words came, or when the sending began.
    at: u32,
    sends: bool,
    /// There's news, and the owner hasn't heard it yet.
    news: bool,
}

#[link_section = ".extra4.room"]
static mut MODEM: Modem = Modem { n: 0, at: 0, sends: false, news: false };

/// One round.
#[link_section = ".extra4"]
pub fn round(radio: &mut Radio, syst: &mut SYST, ui: &mut Ui, st: &Status, m: &mut NorFlash) {
    // This is the only place that knows it, and nothing interrupts it.
    let modem = unsafe { &mut *addr_of_mut!(MODEM) };
    let now = uptime::now32();
    if radio.is_sending() {
        if !modem.sends {
            // Without the microphone, as for touch tones. Kestrel leaves it on.
            radio.chip.write_reg(syst, REG_STATE, STATE_TX_TONE);
            radio.chip.tell(syst, &READY);
            delay::ms(syst, SETTLE);
            radio.chip.tell(syst, &LOAD);
            let frame = ui.text_frame();
            let mut i = 0;
            while i < WORDS {
                radio.chip.write_reg(syst, WORD, frame[i]);
                i += 1;
            }
            delay::ms(syst, 20);
            radio.chip.write_reg(syst, CONTROL, GO);
            // `listen` switches the modem off after it.
            (modem.sends, modem.at, radio.chip.modem) = (true, now, true);
        } else if radio.chip.status(syst) & CALLING != 0 || now.wrapping_sub(modem.at) >= AT_MOST {
            delay::ms(syst, LAST);
            // The permit goes with it, and in the next round the main loop ends the transmission (`Radio::stop_sending`).
            ui.text_sent(m);
        }
        return;
    }
    modem.sends = false;
    if !radio.chip.modem {
        radio.chip.tell(syst, &READY);
        delay::ms(syst, SETTLE);
        radio.chip.tell(syst, &LISTEN);
        (radio.chip.modem, modem.n) = (true, 0);
        return;
    }
    let mut calls = 0;
    while calls < 4 && radio.chip.status(syst) & CALLING != 0 {
        calls += 1;
        radio.chip.write_reg(syst, CALLED, 0);
        let why = radio.chip.read_reg(syst, CALLED);
        let mut many = if why & RECEIVED != 0 {
            WORDS - modem.n
        } else if why & FOUR != 0 && calls == 1 {
            // Only once in a round: if the fifth comes while the first of four is fetched, there are four again for a moment, and it calls for words that aren't there.
            4
        } else {
            0
        };
        if many > 0 && modem.n == 0 {
            // It's a text, and nobody needs to hear what that sounds like.
            radio.hush(syst);
        }
        while many > 0 {
            let w = radio.chip.read_reg(syst, WORD);
            if modem.n < WORDS {
                ui.text_frame()[modem.n] = w;
                modem.n += 1;
            }
            many -= 1;
        }
        modem.at = now;
    }
    if modem.n == WORDS || modem.n > 0 && now.wrapping_sub(modem.at) >= OVER {
        if modem.n >= ENOUGH_WORDS {
            modem.news |= ui.text_came(m);
        }
        // Ready for the next one, whatever this one was.
        (radio.chip.modem, modem.n) = (false, 0);
        return;
    }
    if modem.n > 0 {
        return;
    }
    ui.text_round(st.signal, st.flat, m);
    if modem.news && !st.audio && !st.signal {
        modem.news = false;
        // The modem goes off for that. Whoever has just sent something waits for the receipt now.
        radio.chip.idle(syst);
        radio.beep(syst, &NEWS);
    }
}
