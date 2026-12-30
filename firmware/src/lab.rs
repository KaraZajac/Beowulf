//! For tests on a real radio, never in a release (`--features lab`): what digital voices do on the way from the chip to the speaker is counted and recorded here. A computer reads it over the cable, and it may change
//! a little (`main.rs`). This version can't transmit, and it's silent until a computer asks for the sound: tests also run beside a sensitive receiver, and while somebody sleeps next door.

use crate::digital::{self, kit};
use crate::hal::uptime;
use beowulf_core::p25::{Digital, Open, LOST};
use core::ptr::addr_of_mut;

/// 0 to 2: so often the slow interrupt was at work, for how long in all and at most, in microseconds. 3, 4: so many beginnings were noticed, and followed.
/// 5: may the speaker be on? 6: which bits of the sixteen that begin a packet are the other way round, and what the recorder takes: with bit 18 only what slips in, and what's around it, with 21, too, what's around the
/// end of a packet. Those two are for the computer to change.
/// 7 to 9: so often nothing came for more than two milliseconds, for how long in all and at most. 10 to 19: how often for up to four milliseconds, eight, twelve and so on. 20: when the last word came.
/// 21: so many words the recorder has taken. 22: so many more it takes before it stops, 1 when it has, 0 if nothing has happened yet. 23: was somebody heard at the last look?
/// 24: so many packets were full. 25: so many old words slipped in. 26: so often something was missing. 27: so often it was told to begin anew.
/// 28: the computer's order for `sample`, a register of the radio chip and from bit 8 on so many of the processor's cycles between two looks. When it's done, bit 31 is set. 29: how long it took, in tenths of a millisecond.
/// 30 to 35: what the chip gets instead of the usual, a register from bit 16 on and its value: when a digital voice begins (`Fd6818::hurry`), or with bit 24 while it waits for one (`Fd6818::watch`). For finding out what's best.
#[no_mangle]
pub static mut LAB: [u32; 36] = [0; 36];

/// The recorder's place, below everything that the stack has ever needed: the last 200 words, the time in the upper half, and how things stood when it stopped.
const TAPE: *mut [u32; 236] = 0x2000_2600 as *mut _;
static mut WAS: [u32; 2] = [0; 2];

#[inline(always)]
fn lab() -> &'static mut [u32; 36] {
    unsafe { &mut *addr_of_mut!(LAB) }
}

/// Does one of the chip's registers follow the signal? It's read as fast as it goes, over and over, while nothing else happens, and the numbers go to the recorder's place, two in a word. At the speed that the chip has just
/// now: during a digital voice at the double one.
pub fn sample() {
    let order = lab()[28];
    if order == 0 || order >> 31 != 0 {
        return;
    }
    digital::aside(true);
    let began = uptime::now32();
    cortex_m::interrupt::free(|_| {
        for i in 0..472 {
            let v = digital::ask(order & 0x7F, 16);
            unsafe { ((TAPE as *mut u16).add(i)).write_volatile(v) };
            cortex_m::asm::delay((order >> 8 & 0xFFFF) + 1);
        }
    });
    lab()[29] = uptime::now32().wrapping_sub(began);
    lab()[28] = order | 1 << 31;
    digital::aside(false);
}

/// The registers that are to be different, while it waits for a digital voice or during one.
pub fn instead(waiting: bool) -> impl Iterator<Item = (u8, u16)> {
    lab()[30..].iter().filter(move |&&v| v != 0 && (v >> 24 != 0) == waiting).map(|&v| ((v >> 16) as u8 & 0x7F, v as u16))
}

/// May the speaker be on?
pub fn loud() -> bool {
    lab()[5] != 0
}

pub fn noticed() {
    lab()[3] += 1;
}

pub fn followed() {
    lab()[4] += 1;
}

/// What the modem takes for a beginning, each time that it's told to look for one.
pub fn mark() -> u32 {
    lab()[27] += 1;
    lab()[6] & 0xFFFF ^ 0x0001
}

fn tape(v: u32) {
    let lab = lab();
    if lab[22] != 1 {
        unsafe { (*TAPE)[(lab[21] % 200) as usize] = v };
        lab[21] += 1;
        if lab[22] > 1 {
            lab[22] -= 1;
        }
    }
}

/// A word of the modem's. Does it follow from the one before, and is it taken?
pub fn word(now: u32, w: u16, follows: bool, taken: bool) {
    let lab = lab();
    let gap = now.wrapping_sub(lab[20]);
    if gap > 2_000 && lab[20] != 0 {
        lab[7] += 1;
        lab[8] += gap;
        lab[9] = lab[9].max(gap);
        lab[10 + (gap as usize / 4_000).min(9)] += 1;
    }
    lab[20] = now;
    lab[25] += !taken as u32;
    lab[26] += (taken && !follows) as u32;
    let (e, was) = (now << 16 | w as u32, unsafe { &mut *addr_of_mut!(WAS) });
    if lab[6] >> 18 & 1 == 0 {
        tape(e);
    } else if !taken && lab[6] >> 21 & 1 == 0 {
        tape(was[0]);
        tape(e);
        was[1] = 2;
    } else if was[1] > 0 {
        tape(e);
        was[1] -= 1;
    }
    was[0] = e;
}

/// The end of a packet, and what the chip says about it.
pub fn full(now: u32, why: u16) {
    let (lab, was) = (lab(), unsafe { &mut *addr_of_mut!(WAS) });
    lab[24] += 1;
    if lab[6] >> 21 & 1 != 0 {
        tape(was[0]);
        tape(LOST);
        tape(now << 16 | why as u32);
        was[1] = 4;
    }
}

/// The slow interrupt was at work for so long. If a voice that was heard a moment ago is silent now, the recorder stops soon.
pub fn worked(took: u32) {
    let (lab, d) = (lab(), kit());
    lab[0] += 1;
    lab[1] += took & 0xFFFF;
    lab[2] = lab[2].max(took & 0xFFFF);
    // What's behind this is Phase 1's kit.
    #[cfg(feature = "two")]
    if digital::two() {
        return;
    }
    let heard = (d.open == Open::Clear && d.frames.doubts < 2) as u32;
    if lab[22] == 0 && lab[23] == 1 && heard == 0 {
        lab[22] = 70;
        for i in 0..36 {
            unsafe { (*TAPE)[200 + i] = ((d as *const Digital as usize + 984 + 4 * i) as *const u32).read_volatile() };
        }
    }
    lab[23] = heard;
}
