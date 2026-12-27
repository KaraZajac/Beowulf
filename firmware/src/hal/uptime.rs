use at32f421_pac as pac;

use crate::hal::clock::SCLK_HZ;

const TICK_HZ: u32 = 10_000;
const DIV: u16 = ((SCLK_HZ + TICK_HZ / 2) / TICK_HZ - 1) as u16;

/// TMR3 (TMR14 dims the backlight: it is the only timer on its pin).
pub fn init() {
    let tmr = unsafe { &*pac::Tmr3::ptr() };
    tmr.ctrl1().write(|w| w.tmren().clear_bit());
    tmr.div().write(|w| unsafe { w.div().bits(DIV) });
    tmr.pr().write(|w| unsafe { w.pr().bits(0xFFFF) });
    tmr.swevt().write(|w| w.ovfswtr().set_bit());
    // Channel 1 compare raises an interrupt request that the NVIC leaves
    // disabled: with SEVONPEND it only wakes `sleep()`'s WFE.
    tmr.iden().write(|w| w.c1ien().set_bit());
    unsafe { (*cortex_m::peripheral::SCB::PTR).scr.modify(|v| v | 1 << 4) };
    tmr.ctrl1().write(|w| w.tmren().set_bit());
}

/// Waits `n` ticks (100 us each) with the CPU asleep instead of spinning
/// (the processor rests when nothing needs it). The
/// compare at start + n wakes it; any other event just loops.
///
/// First the last call is cleared, and has arrived where it's cleared, then comes the look at the clock. In Kestrel it's the other way round, which is fine for
/// the 2 ms it always sleeps. With our 0.1 ms a tick in between would clear the new call as well, and the radio would stand still until
/// the timer has gone round: 6.5 s.
pub fn sleep(n: u16) {
    let tmr = unsafe { &*pac::Tmr3::ptr() };
    let start = now();
    tmr.c1dt().write(|w| unsafe { w.c1dt().bits(start.wrapping_add(n)) });
    loop {
        tmr.ists().write(|w| w.c1if().clear_bit());
        let _ = tmr.ists().read();
        cortex_m::peripheral::NVIC::unpend(pac::Interrupt::TMR3);
        if now().wrapping_sub(start) >= n {
            return;
        }
        // Not while the speaker amp (PB7) is on: the processor's
        // sleep-to-redraw current step dips the supply, heard as a faint
        // click with every screen update.
        if unsafe { (*pac::Gpiob::ptr()).odt().read().bits() } & 1 << 7 == 0 {
            cortex_m::asm::wfe();
        }
    }
}

/// Current tick count, in units of 100us. Wraps every 6.5536s.
pub fn now() -> u16 {
    let tmr = unsafe { &*pac::Tmr3::ptr() };
    tmr.cval().read().cval().bits()
}

static mut LAST16: u16 = 0;
static mut HIGH: u32 = 0;

pub fn now32() -> u32 {
    let n = now();
    unsafe {
        if n < LAST16 {
            HIGH = HIGH.wrapping_add(0x1_0000);
        }
        LAST16 = n;
        HIGH.wrapping_add(n as u32)
    }
}
