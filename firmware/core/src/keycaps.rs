//! Little pictures of the radio's own keys, in their colours, for the bottom line.

use crate::font::{write, Side};
use crate::fonts::BODY;
use crate::paint::{fill, rgb, stamp, Canvas, Color, BAR, INK, PAPER, SOFT};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cap {
    UpDown,
    /// Green, opens to the right.
    Menu,
    /// Red, opens to the left.
    Exit,
    /// Lime.
    Band,
    /// Blue.
    Ab,
    /// No key here.
    None,
}

const WIDE: i16 = 16;
const TALL: i16 = 11;
const DARK: Color = rgb(0x45475a);

const UP_DOWN: [u16; 5] = [0b0000000000000000, 0b0001000001111100, 0b0011100000111000, 0b0111110000010000, 0b0000000000000000];
const MENU: [u16; 6] = [0b110111111100, 0b110111111100, 0b110000000000, 0b110000000000, 0b111111111100, 0b111111111100];
const EXIT: [u16; 6] = [0b001111111011, 0b001111111011, 0b000000000011, 0b000000000011, 0b001111111111, 0b001111111111];
const AB: [u16; 5] = [0b01000010110, 0b10100010101, 0b11100100110, 0b10101000101, 0b10101000110];
const BAND: [u16; 7] = [0b11100111, 0b10000001, 0b00000000, 0b11111111, 0b00000000, 0b10000001, 0b11100111];

/// Draws one with its left edge at `x`, returns its right edge.
fn cap<C: Canvas>(c: &mut C, k: Cap, x: i16, y: i16) -> i16 {
    let face = match k {
        Cap::Band => rgb(0x8fce2b),
        Cap::Ab => rgb(0x1f79ee),
        _ => DARK,
    };
    fill(c, x + 1, y, WIDE - 2, TALL, face);
    fill(c, x, y + 1, 1, TALL - 2, face);
    fill(c, x + WIDE - 1, y + 1, 1, TALL - 2, face);
    match k {
        Cap::UpDown => stamp(c, x, y + 3, 16, &UP_DOWN, INK, face),
        Cap::Menu => stamp(c, x + 2, y + 3, 12, &MENU, rgb(0x3ddc5b), face),
        Cap::Exit => stamp(c, x + 2, y + 3, 12, &EXIT, rgb(0xff4343), face),
        Cap::Band => stamp(c, x + 4, y + 2, 8, &BAND, rgb(0xffffff), face),
        Cap::Ab => stamp(c, x + 3, y + 3, 11, &AB, rgb(0xffffff), face),
        Cap::None => {}
    }
    x + WIDE
}

/// One key and what it does, in the middle of a line that begins at `y`.
#[cfg_attr(target_arch = "arm", link_section = ".extra11")]
pub fn alone<C: Canvas>(c: &mut C, k: Cap, what: &[u8], y: i16) {
    // Without its words in the memory chip a radio has something endless there. Whoever writes there next wipes it from 2 on.
    let x = cap(c, k, ((160 - WIDE - 5 - BODY.width(what)) / 2).max(2), y) + 5;
    write(c, &BODY, what, x, y + 9, Side::Left, 1, SOFT, PAPER);
}

/// The bottom line: up to three keys and what they do here.
pub fn line<C: Canvas>(c: &mut C, keys: &[(Cap, &[u8])]) {
    fill(c, 0, 113, 160, 15, BAR);
    let mut x = 5;
    for &(k, what) in keys.iter().filter(|k| k.0 != Cap::None) {
        x = cap(c, k, x, 115) + 5;
        x = write(c, &BODY, what, x, 124, Side::Left, 1, SOFT, BAR) + 8;
        #[cfg(test)]
        assert!(x <= 158 + 8, "the keys at the bottom reach the edge: {what:?} ends at {}", x - 8);
    }
}
