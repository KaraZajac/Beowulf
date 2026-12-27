//! A part of the program that lies in the memory chip and is only fetched when somebody wants it.
//!
//! The processor has room for 60 KB of program, and that's full. It can't run anything straight from the memory chip, but from its working memory: 4 KB of
//! that nobody needs while the radio runs. Such a part is compiled together with everything else, for that place, and calls the rest of the program like any
//! other part. `tools/elf2bin.py` takes it out of the program again and puts its checksum in instead. So the radio only runs a part that was made with this very
//! program, whole and unchanged; to every other one it says that the lists are missing, and that a computer can bring them.
//!
//! Whatever belongs to it says `link_section = ".extra"`, constants included: those would end up in the program otherwise. `extra.x` has the places.
//! Everywhere else, in the browser and in tests, it's simply a part of the program.

use crate::memory::Memory;

/// Where it lies in the memory chip: the last of the sectors that the languages have (`words::LANGUAGES`).
pub const AT: u32 = 0x0B_C000;
/// So much of the 4 KB is for what the part remembers while it runs. `extra.x` has the same number.
#[cfg(target_arch = "arm")]
pub const REMEMBERS: usize = 608;

/// Fetches it. False: it isn't there, or it's another program's.
#[cfg(target_arch = "arm")]
pub fn fetch<M: Memory>(m: &mut M) -> bool {
    /// Its checksum. The real one is only known when the program is finished, and gets in here then.
    #[no_mangle]
    static EXTRA_SUM: [u8; 2] = [0xFF; 2];
    extern "C" {
        static mut __extra_start: u8;
        static __extra_end: u8;
    }
    // Nothing of it runs right now: only what's in the program itself calls this.
    let b = unsafe {
        let start = core::ptr::addr_of_mut!(__extra_start);
        core::slice::from_raw_parts_mut(start, core::ptr::addr_of!(__extra_end) as usize - start as usize)
    };
    m.read(AT, b);
    let whole = crate::memory::checksum(b) == u16::from_le_bytes(unsafe { core::ptr::read_volatile(&EXTRA_SUM) });
    // The processor may have fetched ahead what was there before.
    unsafe { core::arch::asm!("dsb", "isb") };
    whole
}

#[cfg(not(target_arch = "arm"))]
pub fn fetch<M: Memory>(_: &mut M) -> bool {
    true
}
