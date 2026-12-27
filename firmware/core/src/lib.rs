//! Beowulf without the hardware: channels, codes, who may talk where, words and screens.
//!
//! The radio links this, and so do the tests on the computer. Nothing in here touches a pin.
#![cfg_attr(not(any(test, feature = "picture")), no_std)]

pub mod cable;
pub mod channels;
pub mod codes;
pub mod copying;
pub mod family;
pub mod font;
pub mod fonts;
pub mod kept;
pub mod keycaps;
pub mod lists;
pub mod memory;
mod pairs;
pub mod paint;
#[cfg(any(test, feature = "picture"))]
pub mod picture;
pub mod rules;
pub mod sense;
pub mod start;
pub mod typing;
pub mod ui;
pub mod words;
