//! For tests on a real radio, never in a release (`--features lab`): what digital voices do on the way from the chip to the speaker is counted and recorded here. A computer reads it over the cable, and it may change
//! a little (`main.rs`). This version can't transmit, and it's silent until a computer asks for the sound: tests also run beside a sensitive receiver, and while somebody sleeps next door.

use crate::digital::{self, kit};
use crate::hal::uptime;
use beowulf_core::p25::{Digital, Open, LOST};
use core::ptr::addr_of_mut;

/// 0 to 2: so often the slow interrupt was at work, for how long in all and at most, in microseconds. 3, 4: so many beginnings were noticed, and followed.
/// 5: may the speaker be on? 6: which bits of the sixteen that begin a packet are the other way round, and what the recorder takes: with bit 18 only what slips in, and what's around it, with 21, too, what's around the
/// end of a packet. Those two are for the computer to change.
/// 7 to 9: so often nothing came for more than two milliseconds, for how long in all and at most.
/// 10: with bit 0 it's found out about everybody who begins whether it's a digital voice, on every channel and every time (`Radio::check`). 11: so many times it was. 12: how long the chip took for its double speed the last
/// time, in tenths of a millisecond. 13: when the first byte came after that, in microseconds. 14 to 19: what the last six said, the newest at 14 + (11 - 1) % 6: from bit 30 on 0 for an ordinary voice, 1 for a digital one, 2 for
/// Phase 2; from bit 20 on after how many milliseconds; from bit 10 on how well the changes fit 4,800 a second, in quarters, and from bit 0 on 6,000. 20: when the last word came.
/// 21: so many words the recorder has taken. 22: so many more it takes before it stops, 1 when it has, 0 if nothing has happened yet. 23: was somebody heard at the last look?
/// 24: so many packets were full. 25: so many old words slipped in. 26: so often something was missing. 27: so often it was told to begin anew.
/// 28: the computer's order for `sample`, a register of the radio chip and from bit 8 on so many of the processor's cycles between two looks. When it's done, bit 31 is set. 29: how long it took, in tenths of a millisecond.
/// 30 to 35: what the chip gets instead of the usual, a register from bit 16 on and its value: when a digital voice begins (`Fd6818::hurry`), or with bit 24 while it waits for one (`Fd6818::watch`). For finding out what's best.
/// They lie behind the recorder: beside what the program always remembers there's no room for them.
const LAB: *mut [u32; 36] = 0x2000_2920 as *mut _;

/// The recorder's place, below everything that the stack has ever needed: the last 200 words, the time in the upper half.
const TAPE: *mut [u32; 200] = 0x2000_2600 as *mut _;
static mut WAS: [u32; 2] = [0; 2];

#[inline(always)]
fn lab() -> &'static mut [u32; 36] {
    unsafe { &mut *LAB }
}

/// At the start, once: nobody else clears that place.
pub fn begin() {
    unsafe { LAB.write([0; 36]) };
}

/// What the radio chip says right after its reset, before anybody has told it anything: all of its registers, two in a word, in the recorder's place. A computer reads them right after the start.
pub fn fresh(mut ask: impl FnMut(u8) -> u16) {
    for i in 0..128 {
        unsafe { (TAPE as *mut u16).add(i).write_volatile(ask(i as u8)) };
    }
}

/// From the computer, and from the interrupts.
pub fn set(i: usize, v: u32) {
    lab()[i % 36] = v;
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
        for i in 0..400 {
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
    lab()[30..36].iter().filter(move |&&v| v != 0 && (v >> 24 != 0) == waiting).map(|&v| ((v >> 16) as u8 & 0x7F, v as u16))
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

/// Is everybody to be looked at?
pub fn all() -> bool {
    lab()[10] & 1 != 0
}

/// The chip has its double speed, and that took so long.
pub fn hurried(took: u32) {
    lab()[12] = took;
}

/// The check has said something: 0 for an ordinary voice, 1 for a digital one, 2 for Phase 2.
pub fn checked(is: u32) {
    let (lab, (first, took, one, two)) = (lab(), digital::checked());
    lab[14 + (lab[11] % 6) as usize] = is << 30 | (took / 1_000).min(1_023) << 20 | one.min(1_023) << 10 | two.min(1_023);
    lab[11] += 1;
    lab[13] = first;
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
    }
    lab[23] = heard;
}
