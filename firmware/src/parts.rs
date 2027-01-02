//! The beginnings of the parts that lie in the memory chip (`core/src/extra.rs`): each one's doors, for this display and this memory chip.

use beowulf_core::around::answer;
use beowulf_core::channels::Channel;
use beowulf_core::extra::RUNS_AT;
use beowulf_core::ui::extras::Doors;
use beowulf_core::extra::Part;
use beowulf_core::lists::Near;
use beowulf_core::ui::{Status, Ui};
use beowulf_core::words::{self, Lang};
use cortex_m::peripheral::SYST;

use crate::drivers::norflash::NorFlash;
use crate::drivers::st7735::St7735;
use crate::modem;
use crate::radio::Radio;

macro_rules! part {
    ($name:ident, $number:literal, $section:literal) => {
        #[used]
        #[link_section = $section]
        static $name: Doors = Doors::of::<St7735<'static>, NorFlash<'static>>($number);
    };
}

part!(BAND, 1, ".extra1.doors");
part!(EDIT, 3, ".extra3.doors");

part!(EXAM, 7, ".extra7.doors");
part!(SETTINGS, 8, ".extra8.doors");
part!(LISTS, 9, ".extra9.doors");
part!(AREA, 11, ".extra11.doors");
part!(STEPS, 14, ".extra14.doors");
part!(PHRASES, 15, ".extra15.doors");
part!(LINGO, 16, ".extra16.doors");
part!(POSITION, 19, ".extra19.doors");

/// What digital voices need beside their program: numbers, and room to work in. Behind them the way to `p25::group_in`, which only a digital voice needs.
#[repr(C)]
struct Digital(beowulf_core::p25::Kit, Group);
type Group = fn(&[u8; beowulf_core::p25::GROUP.len()], &[u32; 4]) -> (u16, bool);

#[used]
#[link_section = ".extra10.doors"]
static DIGITAL: Digital = Digital(beowulf_core::p25::Kit::NEW, beowulf_core::p25::group_in);

/// Which group a digital voice calls (`p25::group_in`), while it's heard: its kit is there then.
pub fn group(table: &[u8; beowulf_core::p25::GROUP.len()], field: &[u32; 4]) -> (u16, bool) {
    let at = RUNS_AT + core::mem::size_of::<beowulf_core::p25::Kit>();
    let group: Group = unsafe { core::mem::transmute(core::ptr::read_volatile(at as *const usize)) };
    group(table, field)
}

/// Phase 2's digital voices: their program, too, and its way in at the beginning (`two::Kit`).
#[cfg(feature = "two")]
#[used]
#[link_section = ".extra13.doors"]
static TWO: beowulf_core::p25::two::Kit = beowulf_core::p25::two::Kit::NEW;

/// And a table that stays in the memory chip.
#[used]
#[link_section = ".extra12.doors"]
static GROUP: [u8; beowulf_core::p25::GROUP.len()] = *beowulf_core::p25::GROUP;
/// Our own beeps are an errand (`extra::errand`).
type Ring = fn(&mut Radio, &mut SYST, u8);
#[used]
#[link_section = ".errand17.doors"]
static BEEPS: Ring = our_beep;

#[link_section = ".errand17"]
fn our_beep(radio: &mut Radio, syst: &mut SYST, n: u8) {
    radio.our_beep(syst, n);
}

/// One of them, by its number (`core/src/beeps.rs`), 0 for none: for the owner alone, or on the air at the end of a transmission. Without the memory chip there are none, and none during a digital voice: that needs the
/// same timer, and while it's worked out the stack gets almost down to the place of the errands.
#[inline(never)]
pub fn ring(radio: &mut Radio, syst: &mut SYST, m: &mut NorFlash, n: u8) {
    if n > 0 && !crate::digital::runs() && beowulf_core::extra::errand(m, Part::Beeps) {
        let door: Ring = unsafe { core::mem::transmute(core::ptr::read_volatile(beowulf_core::extra::ERRANDS_AT as *const usize)) };
        door(radio, syst, n);
    }
}

/// Who somebody is in the list of police, fire and towns: an errand, too. The logic asks it by itself (`around::tell`).
type Who = fn(&mut NorFlash<'static>, &[Near], u32, &mut Channel) -> bool;
#[used]
#[link_section = ".errand18.doors"]
static AROUND: Who = who;

#[link_section = ".errand18"]
fn who(m: &mut NorFlash<'static>, near: &[Near], what: u32, c: &mut Channel) -> bool {
    answer(m, near, what, c)
}

type Round = fn(&mut Radio, &mut SYST, &mut Ui, &Status, &mut NorFlash);
type Read = fn(&mut NorFlash, u8, &'static mut [u8; words::ROOM]) -> Lang;
type Hear = fn(&mut Radio, &mut SYST, u32) -> i16;

/// Four of them have a sixth door, for what they do with the radio chip.
#[repr(C)]
struct AndOne<F>(Doors, F);

/// The part with the list of the apps and the languages also has the way to the words of another one.
#[used]
#[link_section = ".extra0.doors"]
static SMALL: AndOne<Read> = AndOne(Doors::of::<St7735<'static>, NorFlash<'static>>(0), read);

#[link_section = ".extra0"]
fn read(m: &mut NorFlash, number: u8, room: &'static mut [u8; words::ROOM]) -> Lang {
    Lang::read(m, number, room)
}

#[used]
#[link_section = ".extra2.doors"]
static MATCH: AndOne<Hear> = AndOne(Doors::of::<St7735<'static>, NorFlash<'static>>(2), trace);
#[used]
#[link_section = ".extra4.doors"]
static TEXTS: AndOne<Round> = AndOne(Doors::of::<St7735<'static>, NorFlash<'static>>(4), modem::round);
#[used]
#[link_section = ".extra5.doors"]
static SIDEBAND: AndOne<Hear> = AndOne(Doors::of::<St7735<'static>, NorFlash<'static>>(5), hear);

#[used]
#[link_section = ".extra6.doors"]
static KEYING: AndOne<Hear> = AndOne(Doors::of::<St7735<'static>, NorFlash<'static>>(6), morse);

#[link_section = ".extra6"]
fn morse(radio: &mut Radio, syst: &mut SYST, what: u32) -> i16 {
    radio.key(syst, what)
}

#[link_section = ".extra2"]
fn trace(radio: &mut Radio, syst: &mut SYST, what: u32) -> i16 {
    radio.trace(syst, what)
}

#[link_section = ".extra5"]
fn hear(radio: &mut Radio, syst: &mut SYST, hz: u32) -> i16 {
    radio.sideband(syst, hz)
}

/// What's behind it: an address in the part that's there right now.
#[inline(always)]
fn sixth() -> usize {
    unsafe { core::ptr::read_volatile((RUNS_AT as *const usize).add(5)) }
}

/// Only while `Ui::texts` says that the part is there.
pub fn modem(radio: &mut Radio, syst: &mut SYST, ui: &mut Ui, st: &Status, m: &mut NorFlash) {
    let round: Round = unsafe { core::mem::transmute(sixth()) };
    round(radio, syst, ui, st, m)
}

/// The words of another language than English, if the part with the languages can be had. Otherwise English, from the program.
pub fn words(ui: &mut Ui, m: &mut NorFlash, number: u8, room: &'static mut [u8; words::ROOM]) -> Lang {
    if number == 0 || !ui.borrow(Part::Tongues, m) {
        return Lang::english(room);
    }
    let read: Read = unsafe { core::mem::transmute(sixth()) };
    read(m, number, room)
}

/// Only when the part itself has asked for it: how strong it is, after whatever this part does with the receiver.
pub fn own(radio: &mut Radio, syst: &mut SYST, what: u32) -> i16 {
    let hear: Hear = unsafe { core::mem::transmute(sixth()) };
    hear(radio, syst, what)
}
