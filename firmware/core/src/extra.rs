//! Parts of the program that lie in the memory chip and are only fetched when somebody wants them.
//!
//! The processor has room for 60 KB of program, and that's full. It can't run anything straight from the memory chip, but from its working memory: 4 KB of
//! that nobody needs while the radio runs. So there's one part there at a time, with what it remembers. All parts are compiled together with everything else, for
//! that place, and call the rest of the program like any other function does. `tools/elf2bin.py` takes them out of the finished program and puts their checksums in.
//! So the radio only runs a part that was made with this very program, whole and unchanged; to every other one it says that the lists are missing, and that a computer can bring them.
//!
//! The program doesn't know where in a part something is. So every part begins with a table of the functions that the program calls: its doors (`ui/extras.rs`). Whatever
//! belongs to a part says so with `link_section`, and what can't say that, closures and tables, has no business there: `elf2bin.py` looks. `extra.x` has the places.
//! Everywhere else, in the browser and in tests, the parts are simply compiled in.

use crate::memory::Memory;

/// Where they lie in the memory chip, a sector each, and in the last of the eight sectors their words (`extra_words.rs`).
pub const AT: u32 = 0x0B_0000;
pub const SECTOR: usize = 4_096;
pub const SECTORS: usize = 8;
/// Where they run. The stack never gets down to its end, and what the program always remembers ends below it.
pub const RUNS_AT: usize = 0x2000_1000;

/// What there is. The first four are so small that they lie in one sector together, and every other one has a sector of its own, in this order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Part {
    /// The animation when the radio is turned on.
    Start,
    /// The list of the extras.
    List,
    /// The version, and how old the lists are.
    About,
    /// Who was on the air.
    Calls,
    /// The picture of the band.
    Band,
    /// Finding out what another radio is set to.
    Match,
}

impl Part {
    /// Which sector it's in.
    pub const fn sector(self) -> usize {
        (self as usize).saturating_sub(3)
    }
}

/// Fetches one. False: it isn't there, or it's another program's.
#[cfg(target_arch = "arm")]
pub fn fetch<M: Memory>(m: &mut M, part: Part) -> bool {
    /// Their checksums. The real ones are only known when the program is finished, and get in here then.
    #[no_mangle]
    static EXTRA_SUMS: [u16; SECTORS] = [0xFFFF; SECTORS];
    // Nothing in there runs right now: only what's in the program itself calls this.
    let b = unsafe { core::slice::from_raw_parts_mut(RUNS_AT as *mut u8, SECTOR) };
    m.read(AT + (part.sector() * SECTOR) as u32, b);
    // The processor may have fetched ahead what was there before.
    unsafe { core::arch::asm!("dsb", "isb") };
    crate::memory::checksum(b) == unsafe { core::ptr::read_volatile(&EXTRA_SUMS[part.sector() % SECTORS]) }
}

#[cfg(not(target_arch = "arm"))]
pub fn fetch<M: Memory>(_: &mut M, _: Part) -> bool {
    true
}
