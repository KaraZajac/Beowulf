//! The beginnings of the parts that lie in the memory chip (`core/src/extra.rs`): each one's doors, for this display and this memory chip.

use beowulf_core::extra::RUNS_AT;
use beowulf_core::ui::extras::Doors;
use beowulf_core::ui::{Status, Ui};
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

part!(SMALL, 0, ".extra0.doors");
part!(BAND, 1, ".extra1.doors");
part!(MATCH, 2, ".extra2.doors");
part!(EDIT, 3, ".extra3.doors");

type Round = fn(&mut Radio, &mut SYST, &mut Ui, &Status, &mut NorFlash);
type Hear = fn(&mut Radio, &mut SYST, u32) -> i16;

/// Two of them have a sixth door, for what they do with the radio chip.
#[repr(C)]
struct AndOne<F>(Doors, F);

#[used]
#[link_section = ".extra4.doors"]
static TEXTS: AndOne<Round> = AndOne(Doors::of::<St7735<'static>, NorFlash<'static>>(4), modem::round);
#[used]
#[link_section = ".extra5.doors"]
static SIDEBAND: AndOne<Hear> = AndOne(Doors::of::<St7735<'static>, NorFlash<'static>>(5), hear);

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

/// Only when the part itself has asked for it.
pub fn sideband(radio: &mut Radio, syst: &mut SYST, hz: u32) -> i16 {
    let hear: Hear = unsafe { core::mem::transmute(sixth()) };
    hear(radio, syst, hz)
}
