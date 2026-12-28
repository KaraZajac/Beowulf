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

/// The one for texts has a sixth door, for the modem.
#[repr(C)]
struct WithModem(Doors, Round);

#[used]
#[link_section = ".extra4.doors"]
static TEXTS: WithModem = WithModem(Doors::of::<St7735<'static>, NorFlash<'static>>(4), modem::round);

/// Through that. Only while `Ui::texts` says that the part is there.
pub fn modem(radio: &mut Radio, syst: &mut SYST, ui: &mut Ui, st: &Status, m: &mut NorFlash) {
    let round: Round = unsafe { core::mem::transmute(core::ptr::read_volatile((RUNS_AT as *const usize).add(5))) };
    round(radio, syst, ui, st, m)
}
