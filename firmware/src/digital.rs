//! Digital voices (P25) from the radio chip's modem: what the hardware has to do for `core/src/p25/`. docs/P25.md says how it was found out that this works.
//!
//! Two interrupts do it, and the main loop goes on beside them, with the screen, the keys and everything else. The quick one asks the chip for the modem's next byte, just when that is due: when it was
//! ready says as much as what's in it. The slow one, whenever nothing quicker is to be done, makes symbols, frames and sound of the bytes. The sound goes round a ring in the memory, from where a timer's
//! pulses fetch it by themselves, on the pin that Baofeng's firmware speaks with.
//!
//! When somebody has just begun, the quick one works alone for a moment, and what it hears only goes to the check that says whether it's a digital voice at all (`p25/check.rs`).
//!
//! While this is on, nobody else may talk to the chip: they would talk at the same time. So whoever does ends it first (`halt`, in `Fd6818::read_reg` and `write_reg`), and the next thing the chip hears
//! about is always its normal speed (`Fd6818::idle`). Above all that's so before it transmits.

use core::ptr::{addr_of_mut, read_volatile, write_volatile};

use at32f421_pac as pac;
use beowulf_core::beeps::{Player, LONG, STEP};
use beowulf_core::p25::check::{Check, Is};
use beowulf_core::p25::{Digital, Kit, LOST, MIDDLE, PULSE, SOUND};
#[cfg(feature = "two")]
use beowulf_core::p25::two;
#[cfg(feature = "lab")]
use crate::lab;
use cortex_m::peripheral::NVIC;
use cortex_m_rt::exception;

use crate::hal::delay;

/// The chip's pins: its clock and its data on port A, what tells it that it's meant on port C.
const A: usize = 0x4800_0000;
const C: usize = 0x4800_0800;
const CLOCK: u32 = 1 << 2;
const DATA: u32 = 1 << 3;
const LATCH: u32 = 1 << 13;

/// In microseconds: a byte comes at most every so many, then the chip is asked again and again after so many. If there's nothing for so long, the modem begins anew, and if it was just in the middle of
/// something, already after so many: it's stuck then. It only calls when the first byte is waiting, so if two ever do, nobody hears of it. And there's one look right behind each byte: once in 400 times the chip
/// hands out an old word then (docs/HARDWARE.md). If that stayed there, the next one would wait behind it, and when a byte was ready says as much as what's in it.
const LEAST: u32 = 580;
const FIRST: u32 = 60;
const AGAIN: u32 = 16;
const NOTHING: u32 = 30_000;
const STUCK: u32 = 3_000;

/// The modem's flags.
const BEGUN: u16 = 1 << 1;
const WORD: u16 = 1 << 12;
const FULL: u16 = 1 << 13;

/// Both interrupts are at work.
static mut RUNS: bool = false;
/// Only the quick one is, for the check.
static mut CHECKS: bool = false;
static mut CHECK: Check = Check::NEW;
/// The quick one's clock, when the last byte came, that byte, and whether one has come that doesn't follow from it.
static mut CLOCK_: u32 = 0;
static mut LAST: u32 = 0;
static mut BEFORE: u16 = NONE;
static mut ODD: bool = false;
/// How strong the signal is, as the chip has it. It's asked by the quick one, now and then.
static mut STRENGTH: u16 = 0;
const NONE: u16 = 256;

#[inline(always)]
fn set(at: usize, v: u32) {
    unsafe { write_volatile(at as *mut u32, v) }
}

#[inline(always)]
fn get(at: usize) -> u32 {
    unsafe { read_volatile(at as *const u32) }
}

#[inline(always)]
pub fn runs() -> bool {
    unsafe { read_volatile(&raw const RUNS) }
}

#[inline(always)]
pub fn checks() -> bool {
    unsafe { read_volatile(&raw const CHECKS) }
}

/// What the check says, as soon as it knows, or at once if it's `over`. The quick interrupt may be counting meanwhile: a change more or less makes no difference.
#[inline(always)]
pub fn says(over: bool) -> Option<Is> {
    unsafe { (*addr_of_mut!(CHECK)).says(over) }
}

#[cfg(feature = "lab")]
pub fn checked() -> (u32, u32, u32, u32) {
    unsafe { (*addr_of_mut!(CHECK)).numbers() }
}

#[inline(always)]
pub fn strength() -> u16 {
    unsafe { read_volatile(&raw const STRENGTH) }
}

#[inline(always)]
pub fn kit() -> &'static mut Digital {
    unsafe { &mut (*Kit::HERE).digital }
}

/// It's Phase 2 (`p25::two`), and its part is there instead of Phase 1's kit. Set before `start`.
#[cfg(feature = "two")]
static mut TWO: bool = false;

#[cfg(feature = "two")]
#[inline(always)]
pub fn two() -> bool {
    unsafe { read_volatile(&raw const TWO) }
}

#[cfg(feature = "two")]
#[inline(always)]
pub fn phase_two() -> &'static mut two::Two {
    unsafe { &mut (*two::Kit::HERE).two }
}

/// A byte for whichever it is.
#[inline(always)]
fn hand(byte: u8, at: u32) {
    if checks() {
        return unsafe { (*addr_of_mut!(CHECK)).put(byte, at) };
    }
    #[cfg(feature = "two")]
    if two() {
        return phase_two().put(byte, at);
    }
    kit().put(byte, at);
}

// --- the wires to the chip ---

/// Slowly, that's a microsecond for each half of a bit, as Kestrel has it, and every radio is used to that. The two interrupts have no time for it.
#[inline(always)]
fn pause(slow: bool) {
    if slow {
        delay::us(unsafe { &mut cortex_m::Peripherals::steal().SYST }, 1);
    }
}

/// Four of the processor's cycles, 33 billionths of a second.
#[inline(always)]
fn moment() {
    unsafe { core::arch::asm!("nop", "nop", "nop", "nop", options(nomem, nostack, preserves_flags)) }
}

/// Bits for the chip, the first one first. It takes them when the clock goes up, and at most 8 million of them in a second.
#[inline(never)]
fn out(bits: u32, n: u32, slow: bool) {
    set(C + 0x28, LATCH);
    pause(slow);
    let (mut bits, mut n) = (bits << (32 - n), n);
    while n > 0 {
        // Down, and at the same time the next bit. That has to be on its wire before the clock goes up.
        set(A + 0x18, CLOCK << 16 | DATA << 16 >> (16 * (bits >> 31)));
        moment();
        bits <<= 1;
        n -= 1;
        pause(slow);
        set(A + 0x18, CLOCK);
        pause(slow);
    }
}

/// Writes a register.
#[inline(never)]
pub fn put(reg: u32, v: u32, slow: bool) {
    out(reg << 16 | v, 24, slow);
    set(C + 0x18, LATCH);
    pause(slow);
    set(A + 0x28, CLOCK);
}

/// Reads one. `sure` says how many of its last bits have to be right: 16 for all of them, or 1 if only a flag is wanted. More than that means slowly.
///
/// The chip pulls the wire down only weakly, and only while the clock is low. A one that has to become a zero needs its time there, or it's read as another one. Found on a real radio on 2026-12-29: after a tenth of
/// a microsecond the strength A8 was read as FC, and after some three tenths still every sixth word was wrong. So each bit that counts gets seven.
#[inline(never)]
pub fn ask(reg: u32, sure: u32) -> u16 {
    let slow = sure > 16;
    out(reg | 0x80, 8, slow);
    set(A + 0x28, CLOCK);
    // The line turns round, and the chip wants a microsecond for that.
    let mode = get(A) & !(3 << 6);
    set(A, mode);
    cortex_m::asm::delay(90);
    let (mut v, mut n) = (0, 16);
    while n > 0 {
        pause(slow);
        if n <= sure {
            cortex_m::asm::delay(24);
        }
        n -= 1;
        set(A + 0x18, CLOCK);
        moment();
        moment();
        v = v << 1 | get(A + 0x10) >> 3 & 1;
        pause(slow);
        set(A + 0x28, CLOCK);
    }
    set(A, mode | 1 << 6);
    set(C + 0x18, LATCH);
    set(A + 0x28, DATA | CLOCK);
    v as u16
}

/// The modem forgets what it had and looks for a beginning, and that's the first bit that isn't zero.
#[inline(never)]
fn arm() {
    #[cfg(feature = "lab")]
    put(0x5A, lab::mark(), false);
    put(0x59, 0x4000, false);
    put(0x02, 0, false);
    put(0x59, 0x1000, false);
    unsafe { BEFORE = NONE };
}

// --- the two interrupts ---

/// The quick one: its name says where it stands in the processor's table.
#[no_mangle]
extern "C" fn TMR17() {
    let t = unsafe { &*pac::Tmr17::ptr() };
    t.ists().write(|w| unsafe { w.bits(0) });
    // Nothing else touches these.
    let (clock, last, before, odd) = unsafe { (&mut *addr_of_mut!(CLOCK_), &mut *addr_of_mut!(LAST), &mut *addr_of_mut!(BEFORE), &mut *addr_of_mut!(ODD)) };
    let waits = ask(0x0C, 1) & 1 != 0;
    let now = clock.wrapping_add((t.cval().read().bits() as u16).wrapping_sub(*clock as u16) as u32);
    *clock = now;
    let ago = now.wrapping_sub(*last);
    let mut gap = if ago < LEAST / 2 { LEAST - FIRST } else { AGAIN };
    if waits {
        put(0x02, 0, false);
        let why = ask(0x02, 16);
        #[cfg(feature = "lab")]
        if why & FULL != 0 {
            lab::full(now, why);
        }
        // Every 1.4 seconds a packet is full. Then it looks for the next beginning by itself, and what comes doesn't follow from what was there.
        if why & (BEGUN | FULL) != 0 {
            *before = NONE;
        }
        if why & WORD != 0 {
            // Each byte comes twice, first as the upper half of a word and then as the lower one of the next. So it shows when one is missing, or when a word has slipped in.
            let w = ask(0x5F, 16);
            let follows = *before == w & 0xFF;
            #[cfg(feature = "lab")]
            lab::word(now, w, follows, follows || *odd || *before == NONE);
            if follows || *odd || *before == NONE {
                if !follows {
                    hand(0, LOST);
                }
                hand((w >> 8) as u8, now & 0xFF_FFFF);
                (*before, *odd, *last, gap) = (w >> 8, false, now, FIRST);
                if w >> 8 == 0x00 || w >> 8 == 0xFF {
                    // Every so many bytes. Right after one there's time enough.
                    unsafe { write_volatile(&raw mut STRENGTH, ask(0x67, 16)) };
                }
                cortex_m::peripheral::SCB::set_pendsv();
            } else {
                *odd = true;
            }
        }
    } else {
        // While nothing comes, the speaker's ring still wants to be looked after, every two milliseconds.
        if ago % 2_048 >= 2_048 - AGAIN {
            cortex_m::peripheral::SCB::set_pendsv();
        }
        if ago > if *before == NONE { NOTHING } else { STUCK } {
            arm();
            *last = now;
        }
    }
    t.c1dt().write(|w| unsafe { w.bits((now.wrapping_add(gap)) as u16 as u32) });
    // If that's over already, because all this took so long, it would only come after the clock has gone round.
    if (t.cval().read().bits() as u16).wrapping_sub(now as u16) as u32 >= gap {
        t.swevt().write(|w| unsafe { w.bits(2) });
    }
}

#[exception]
fn PendSV() {
    #[cfg(feature = "lab")]
    let began = get(0x4001_4824);
    if runs() && !checks() {
        #[cfg(feature = "two")]
        if two() {
            unsafe { ((*two::Kit::HERE).work)(phase_two(), (*pac::Dma1::ptr()).c5dtcnt().as_ptr()) };
            #[cfg(feature = "lab")]
            lab::worked(get(0x4001_4824) - began);
            return;
        }
        kit().work(played);
    }
    #[cfg(feature = "lab")]
    lab::worked(get(0x4001_4824) - began);
}

/// How far the speaker is in its ring.
fn played() -> usize {
    (SOUND - unsafe { (*pac::Dma1::ptr()).c5dtcnt().read().bits() } as usize) % SOUND
}

// --- on and off ---

/// Registers, counted in fours from 0x40000000, and what goes into them. Timer 1 much as Baofeng's firmware has it when it speaks: 24,000 pulses a second, half as many as there, out of its fourth channel,
/// and every third time the next value is fetched from the ring, round and round, two bytes at a time. Timer 17 counts microseconds, and calls when it gets to the number in its first channel.
static STARTS: [[u16; 2]; 18] = [
    [0x4B00, 0],
    [0x4B0B, PULSE - 1],
    [0x4B0A, 0],
    [0x4B0C, 2],
    [0x4B0D, MIDDLE],
    [0x4B10, MIDDLE],
    [0x4B06, 0x0060],
    [0x4B07, 0x7000],
    [0x4B08, 0x3001],
    [0x4B05, 1],
    [0x4B03, 0x0100],
    [0x4B11, 0x8000],
    [0x4B00, 1],
    [0x8016, 0x25B1],
    [0x520A, 119],
    [0x520B, 0xFFFF],
    // Both numbers count from now on, and it calls for the first time right away.
    [0x5205, 3],
    [0x5203, 2],
];
/// Where timer 17 begins in there: the check needs no other.
const QUICK: usize = 13;

/// Both interrupts and the speaker's ring on. The chip has been set for it, and the kit is there. `strong` is how strong the signal was a moment ago. With Phase 2 it's Phase 2's part.
#[inline(never)]
pub fn start(strong: u16, #[cfg(feature = "two")] phase_2: bool) {
    // From where to where.
    set(0x4002_0060, 0x4001_2C40);
    #[cfg(feature = "two")]
    unsafe {
        TWO = phase_2;
    }
    #[cfg(feature = "two")]
    let sound = if phase_2 { phase_two().sound.as_ptr() } else { kit().sound.as_ptr() };
    #[cfg(not(feature = "two"))]
    let sound = kit().sound.as_ptr();
    set(0x4002_0064, sound as u32);
    // The slow interrupt waits for everything else.
    set(0xE000_ED20, 0xFF << 16);
    // How long the ring is. Its channel is off, as long as nobody has switched it on (`STARTS`).
    #[cfg(feature = "two")]
    set(0x4002_005C, if phase_2 { two::SOUND } else { SOUND } as u32);
    #[cfg(not(feature = "two"))]
    set(0x4002_005C, SOUND as u32);
    timers(&STARTS);
    pin();
    go(strong, false);
}

/// The speaker's pin is the timer's.
#[inline(never)]
fn pin() {
    set(A + 0x24, get(A + 0x24) & !(15 << 12) | 2 << 12);
    set(A, get(A) & !(3 << 22) | 2 << 22);
}

/// Timer 1, its flag for a new value, and the value in its fourth channel.
const PULSES: usize = 0x4001_2C00;

/// One of our own beeps (`beeps.rs`) out of the processor's pin, as the digital voices come out of it, with nothing but this loop. It lasts as long as it lasts, a quarter of a second at most. The radio chip has no
/// part in it: whatever that sounds while it transmits could go out on the air, and this is for the owner alone. Not while a digital voice is heard, which needs the same timer: `parts::ring` looks after that.
#[link_section = ".errand17"]
pub fn our_beep_plays(tune: &[u8; LONG]) {
    let (mut player, mut phase, mut turn) = (Player::NEW, 0i32, 0);
    loop {
        // Behind the end there's a moment of silence.
        let next = player.next(tune);
        let hz = next.unwrap_or(0) as i32;
        if hz > 0 {
            turn = hz * 8 + hz / 5;
        }
        for _ in 0..8 * STEP {
            // 8,000 times a second.
            while get(PULSES + 0x10) & 1 == 0 {}
            set(PULSES + 0x10, 0);
            phase = (phase + turn) as i16 as i32;
            // A tone ends where it goes through the middle, or it would click.
            if hz == 0 && phase.abs() < turn {
                (phase, turn) = (0, 0);
            }
            // A parabola up and one down: nobody hears that it isn't quite a sine.
            set(PULSES + 0x40, (MIDDLE as i32 + (phase * (0x8000 - phase.abs()) >> 19)) as u32);
        }
        crate::keys::look();
        if next.is_none() {
            break;
        }
    }
}

/// The pin is in the middle before the speaker is on, and until it's off: otherwise it would click.
#[link_section = ".errand17"]
pub fn our_beep_begins() {
    timers(&STARTS[..QUICK]);
    pin();
}

#[link_section = ".errand17"]
pub fn our_beep_ends() {
    set(PULSES + 0x44, 0);
}

/// Only to find out whether it's a digital voice: no sound, and nothing in the working memory has to make room.
#[inline(never)]
pub fn check(strong: u16) {
    unsafe { *addr_of_mut!(CHECK) = Check::NEW };
    timers(&STARTS[QUICK..]);
    go(strong, true);
}

/// These registers, and the clocks of both timers. The converter, the serial port and the memory chip have theirs in the same place, and they were on.
#[inline(never)]
fn timers(starts: &[[u16; 2]]) {
    set(0x4002_1018, 1 << 18 | 0x5A00);
    for &[at, v] in starts {
        set(0x4000_0000 + 4 * at as usize, v as u32);
    }
}

/// The modem begins, and the quick interrupt.
#[inline(never)]
fn go(strong: u16, checks: bool) {
    arm();
    unsafe {
        (CLOCK_, LAST, ODD, STRENGTH) = (0, 0, false, strong);
        #[cfg(feature = "lab")]
        lab::set(20, 0);
        (CHECKS, RUNS) = (checks, true);
        NVIC::unmask(pac::Interrupt::TMR17);
    }
    set(0x4001_4800, 1);
}

/// The music chip hangs on the data wire, too (`rda5807.rs`). While somebody talks to it, for a millisecond or two, the quick interrupt steps aside. What comes meanwhile comes too late to say when it
/// was, so the modem begins anew afterwards.
#[inline(never)]
pub fn aside(yes: bool) {
    if runs() {
        NVIC::mask(pac::Interrupt::TMR17);
        if !yes {
            arm();
            unsafe { NVIC::unmask(pac::Interrupt::TMR17) };
        }
    }
}

/// Everything off, right now, from anywhere in the program: the chip is free, the speaker's pin lets go, and the place in the working memory, too.
#[inline(never)]
pub fn halt() {
    if runs() {
        NVIC::mask(pac::Interrupt::TMR17);
        unsafe {
            (CHECKS, RUNS) = (false, false);
            // One that's been called for doesn't come any more.
            (*cortex_m::peripheral::SCB::PTR).icsr.write(1 << 27);
        }
        cortex_m::asm::dsb();
        cortex_m::asm::isb();
        for at in [0x4001_4800, 0x4001_2C44, 0x4002_0058] {
            set(at, 0);
        }
    }
}
