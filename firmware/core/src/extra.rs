//! Parts of the program that lie in the memory chip and are only fetched when somebody wants them.
//!
//! The processor has room for 60 KB of program. It can't run anything straight from the memory chip, but from its working memory: 6.25 KB of that nobody needs while the radio runs. So there's
//! one part there at a time, with what it remembers. Some parts are the apps, and others are screens of the program itself, like the settings, that nobody needs all day (`Screen::house`).
//! All of them are compiled together with everything else, for that place, and call the rest of the program like any other function does. `tools/elf2bin.py` takes them out of the finished
//! program and makes `apps.pack` of them: a table of contents, and then one behind the other. It carries the stamp of the very program they were made with. So the radio only runs a part
//! that belongs to it, whole and unchanged; to every other one it says that the lists are missing, and that a computer can bring them. A part that isn't in the table isn't there, and
//! nothing else suffers from it.
//!
//! The program doesn't know where in a part something is. So every part begins with a table of the functions that the program calls: its doors (`ui/extras.rs`). Whatever
//! belongs to a part says so with `link_section`, and what can't say that, closures and tables, has no business there: `elf2bin.py` looks. `extra.x` has the places.
//! Everywhere else, in the browser and in tests, the parts are simply compiled in.

use crate::memory::Memory;

/// Their place at the end of the memory chip, for the loader.
pub const APPS: u32 = 0x1E_8000;
pub const APPS_END: u32 = 0x20_0000;
/// Where they run, and how much room they have there. The stack never gets down to its end, and what the program always remembers ends below it. `memory.x` has the same numbers. Only while a computer works on the radio the
/// stack is deeper: nothing is fetched then (`src/cable.rs`).
pub const RUNS_AT: usize = 0x2000_0D00;
pub const ROOM: usize = 6_400;
/// And behind them the place for errands: small routines that run for a moment, whatever part is in the other place, and are forgotten then. That's the lowest kilobyte of the stack. It gets down there only while the
/// radio starts, and close to it while a digital voice is worked out: there are none then. Otherwise there are 1.7 KB between them, and the emulated radio looks at that whenever one is fetched. So only
/// the main loop sends for one, and what it calls may not need much.
pub const ERRANDS_AT: usize = RUNS_AT + ROOM;
pub const ERRAND: usize = 1_024;

/// What there is. Some are so small that they share a part with others: see `number`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Part {
    /// The animation when the radio is turned on.
    Start,
    /// The list of the apps.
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
    /// Screens of the program's own (`Screen::house`): options, settings, and the numbers and ticks that belong to them.
    Settings,
    /// More of them: groups, channels, and who's on the air.
    Lists,
    /// No program at all, but what digital voices need beside theirs (`p25::Kit`).
    Digital,
    /// Places, what's near them, and the first questions.
    Area,
    /// Fifteen small adventures for whoever has their first radio.
    Steps,
    /// What one says on the air.
    Phrases,
    /// Kilo, Alfa, Romeo, Alfa.
    Spell,
    /// What hams say, and what it means.
    Lingo,
    /// Only a table, which nobody fetches as a whole (`p25::GROUP`).
    Group,
    /// Our own beeps (`beeps.rs`). That's an errand.
    Beeps,
    /// What's in the list of police, fire and towns (`around.rs`). An errand, too.
    Around,
    /// What the radio is for, the first question.
    Uses,
    /// Is this still the same place? By the weather stations (`sense.rs`).
    Sense,
    /// Where am I? By the FM stations (`position.rs`).
    Position,
    /// Phase 2's digital voices: their program, numbers, and room to work in (`p25::two::Kit`).
    #[cfg(feature = "two")]
    Two,
}
/// No part: what's in the working memory is something else.
pub const NOBODY: u8 = 0xFF;

impl Part {
    /// Which part it's in.
    pub const fn number(self) -> usize {
        match self {
            Part::Band | Part::Calls => 1,
            Part::Match | Part::Finder | Part::Quiet => 2,
            Part::Edit => 3,
            Part::Texts => 4,
            Part::Sideband | Part::Share => 5,
            Part::Hide | Part::Learn => 6,
            Part::Exam => 7,
            Part::Settings => 8,
            Part::Lists => 9,
            Part::Digital => 10,
            Part::Area => 11,
            Part::Group => 12,
            #[cfg(feature = "two")]
            Part::Two => 13,
            Part::Steps | Part::Uses | Part::Sense => 14,
            Part::Phrases | Part::Spell => 15,
            Part::Lingo => 16,
            Part::Beeps => 17,
            Part::Around => 18,
            Part::Position => 19,
            _ => 0,
        }
    }
}

/// The table of contents: `BEOA`, the program's stamp, and how many there are. Then for each one its number, a byte that says nothing yet, where it begins in steps of 16 bytes, its length,
/// and its checksum.
#[cfg(target_arch = "arm")]
fn find<M: Memory>(m: &mut M, number: usize) -> Option<[u16; 3]> {
    /// Which program this is. The real number is only known when it's finished, and gets in here then.
    #[no_mangle]
    static APPS_STAMP: [u8; 4] = [0xFF; 4];
    let mut b = [0; 12];
    m.read(APPS, &mut b);
    if b[..4] != *b"BEOA" || b[4..8] != unsafe { core::ptr::read_volatile(&APPS_STAMP) } {
        return None;
    }
    let mut at = APPS + 12;
    for _ in 0..b[8] {
        let mut e = [0; 8];
        m.read(at, &mut e);
        if e[0] as usize == number {
            return Some([u16::from_le_bytes([e[2], e[3]]), u16::from_le_bytes([e[4], e[5]]), u16::from_le_bytes([e[6], e[7]])]);
        }
        at += 8;
    }
    None
}

/// Which ones are in the memory chip, a bit for each number. So a radio can do without some of them.
pub fn there<M: Memory>(m: &mut M) -> u32 {
    #[cfg(not(target_arch = "arm"))]
    let _ = m;
    #[cfg(not(target_arch = "arm"))]
    return !0;
    #[cfg(target_arch = "arm")]
    {
        // Whoever asks has come from there just now, so the table is right (`find`).
        let (mut all, mut e) = (0, [0; 8]);
        m.read(APPS + 8, &mut e);
        for i in 0..e[0] as u32 {
            m.read(APPS + 12 + 8 * i, &mut e);
            all |= 1 << (e[0] & 31);
        }
        all
    }
}

/// A copy of one that isn't a program, only a table. False: it isn't there.
#[cfg(target_arch = "arm")]
#[inline(never)]
pub fn look_up<M: Memory>(m: &mut M, part: Part, b: &mut [u8]) -> bool {
    let there = find(m, part.number());
    if let Some([from, ..]) = there {
        m.read(APPS + from as u32 * 16, b);
    }
    there.is_some()
}

#[cfg(not(target_arch = "arm"))]
pub fn look_up<M: Memory>(_: &mut M, _: Part, b: &mut [u8]) -> bool {
    b.copy_from_slice(crate::p25::GROUP);
    true
}

/// Fetches one. False: it isn't there, or it's another program's.
#[cfg(target_arch = "arm")]
pub fn fetch<M: Memory>(m: &mut M, part: Part) -> bool {
    m.clear_out();
    bring(m, part, RUNS_AT, ROOM)
}

/// Fetches an errand. Its door is at the very beginning.
#[cfg(target_arch = "arm")]
pub fn errand<M: Memory>(m: &mut M, part: Part) -> bool {
    bring(m, part, ERRANDS_AT, ERRAND)
}

#[cfg(target_arch = "arm")]
#[inline(never)]
fn bring<M: Memory>(m: &mut M, part: Part, to: usize, room: usize) -> bool {
    let Some([at, long, sum]) = find(m, part.number()) else { return false };
    // Nothing in there runs right now: only what's in the program itself calls this.
    let b = unsafe { core::slice::from_raw_parts_mut(to as *mut u8, (long as usize).min(room)) };
    m.read(APPS + at as u32 * 16, b);
    // The processor may have fetched ahead what was there before.
    unsafe { core::arch::asm!("dsb", "isb") };
    crate::memory::checksum(b) == sum
}

#[cfg(not(target_arch = "arm"))]
pub fn fetch<M: Memory>(_: &mut M, _: Part) -> bool {
    true
}
