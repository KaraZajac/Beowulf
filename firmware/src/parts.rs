//! The beginnings of the parts that lie in the memory chip (`core/src/extra.rs`): each one's doors, for this display and this memory chip.

use beowulf_core::ui::extras::Doors;

use crate::drivers::norflash::NorFlash;
use crate::drivers::st7735::St7735;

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
