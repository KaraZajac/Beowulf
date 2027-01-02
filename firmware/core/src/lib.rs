//! Beowulf without the hardware: channels, codes, who may talk where, words and screens.
//!
//! The radio links this, and so do the tests on the computer. Nothing in here touches a pin.
#![cfg_attr(not(any(test, feature = "letters")), no_std)]

pub mod around;
pub mod beeps;
pub mod cable;
pub mod channels;
pub mod codes;
pub mod exam;
pub mod copying;
pub mod extra;
pub mod extra_words;
pub mod family;
pub mod font;
pub mod fonts;
pub mod kept;
pub mod keycaps;
pub mod letters;
pub mod lingo;
pub mod lists;
pub mod memory;
pub mod morse;
pub mod p25;
mod pairs;
pub mod paint;
#[cfg(any(test, feature = "picture"))]
pub mod picture;
pub mod position;
pub mod qr;
pub mod rules;
pub mod sense;
pub mod start;
#[cfg(any(test, feature = "picture"))]
pub mod tongues;
pub mod typing;
pub mod ui;
pub mod words;

/// From `least` to `most`, both of them included. The language's own ranges can do that, too, but they carry a flag around, and that takes room in the
/// radio wherever one is used.
#[inline(always)]
pub(crate) fn within<T: PartialOrd>(v: T, least: T, most: T) -> bool {
    v >= least && v <= most
}
