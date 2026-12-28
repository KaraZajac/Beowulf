//! Parts of the program that lie in the memory chip and are only fetched when somebody wants them.
//!
//! The processor has room for 60 KB of program, and that's full. It can't run anything straight from the memory chip, but from its working memory: 6 KB of
//! that nobody needs while the radio runs. So there's one part there at a time, with what it remembers. All parts are compiled together with everything else, for
//! that place, and call the rest of the program like any other function does. `tools/elf2bin.py` takes them out of the finished program, puts them one behind the other, and
//! writes into the program where each one is, how long, and its checksum. So the radio only runs a part that was made with this very program, whole and unchanged; to every other
//! one it says that the lists are missing, and that a computer can bring them.
//!
//! The program doesn't know where in a part something is. So every part begins with a table of the functions that the program calls: its doors (`ui/extras.rs`). Whatever
//! belongs to a part says so with `link_section`, and what can't say that, closures and tables, has no business there: `elf2bin.py` looks. `extra.x` has the places.
//! Everywhere else, in the browser and in tests, the parts are simply compiled in.

use crate::memory::Memory;

/// Where they lie in the memory chip. In the last of these sectors are their words (`extra_words.rs`), and right behind that are the large letters (`font.rs`).
pub const AT: u32 = 0x0B_0000;
pub const SECTOR: usize = 4_096;
pub const SECTORS: usize = 13;
/// Where they run, and how much room they have there. The stack never gets down to its end, and what the program always remembers ends below it. `memory.x` has the same numbers.
pub const RUNS_AT: usize = 0x2000_0E00;
pub const ROOM: usize = 6 * 1024;

/// What there is. The first six are so small that they're one part together, and some others share one, too: see `number`.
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
    /// Which language it speaks.
    Tongues,
    /// What short texts ask now and then.
    Asks,
    /// The picture of the band.
    Band,
    /// Finding out what another radio is set to.
    Match,
    /// Finding out where a transmitter is.
    Finder,
    /// Finding out which channel nobody uses.
    Quiet,
    /// Changing the owner's channels.
    Edit,
    /// Short texts.
    Texts,
    /// Listening to SSB and Morse.
    Sideband,
    /// The channel as a QR code.
    Share,
    /// Being the transmitter that others look for.
    Hide,
    /// Learning Morse.
    Learn,
    /// Practicing for the license.
    Exam,
}
/// So many parts.
pub const PARTS: usize = Part::Exam.number() + 1;

impl Part {
    /// Which part it's in.
    pub const fn number(self) -> usize {
        match self {
            Part::Band => 1,
            Part::Match | Part::Finder | Part::Quiet => 2,
            Part::Edit => 3,
            Part::Texts => 4,
            Part::Sideband | Part::Share => 5,
            Part::Hide | Part::Learn => 6,
            Part::Exam => 7,
            _ => 0,
        }
    }
}

/// Fetches one. False: it isn't there, or it's another program's.
#[cfg(target_arch = "arm")]
pub fn fetch<M: Memory>(m: &mut M, part: Part) -> bool {
    /// For each part: where it begins behind `AT`, its length, and its checksum. The real numbers are only known when the program is finished, and get in here then.
    #[no_mangle]
    static EXTRA_TABLE: [[u16; 3]; PARTS] = [[0xFFFF; 3]; PARTS];
    let [at, long, sum] = unsafe { core::ptr::read_volatile(&EXTRA_TABLE[part.number() % PARTS]) };
    // Nothing in there runs right now: only what's in the program itself calls this.
    let b = unsafe { core::slice::from_raw_parts_mut(RUNS_AT as *mut u8, (long as usize).min(ROOM)) };
    m.read(AT + at as u32, b);
    // The processor may have fetched ahead what was there before.
    unsafe { core::arch::asm!("dsb", "isb") };
    crate::memory::checksum(b) == sum
}

#[cfg(not(target_arch = "arm"))]
pub fn fetch<M: Memory>(_: &mut M, _: Part) -> bool {
    true
}
