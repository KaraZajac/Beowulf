//! Drawing letters. The small ones are in `fonts.rs`, the large ones in the memory chip. Without those the small ones have to do.

use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::fonts::{BIG, BODY, HEAD, LARGE, NAME};
use crate::memory::Memory;
use crate::paint::{fill, Canvas, Color, H, W};
use crate::within;

/// Where the large letters are in the memory chip: behind the languages, up to the factory's pictures.
pub const LARGE_AT: u32 = 0x0B_D000;
pub const LARGE_END: u32 = 0x0C_0000;
/// They're there.
static THERE: AtomicBool = AtomicBool::new(cfg!(any(test, feature = "letters")));

/// Looks whether the large letters are in the memory chip, the very ones this program was made with: their mark is behind them, where it's written last.
pub fn look<M: Memory>(m: &mut M) {
    let mut b = [0; 4];
    m.read(LARGE_AT + LARGE.0, &mut b);
    THERE.store(b == LARGE.1, Relaxed);
}

/// From now on only the small ones: a computer brings new ones.
pub fn small() {
    THERE.store(false, Relaxed);
}

/// The fonts by number: text, headings, names, numbers.
pub fn font(n: usize) -> &'static Font {
    if THERE.load(Relaxed) {
        [&BODY, &HEAD, &NAME, &BIG][n & 3]
    } else {
        &BODY
    }
}

/// Room for the largest letter, three bytes for each row.
const CELL: usize = 72;

pub struct Font {
    /// Height of a letter's cell, and how much of it is above the line the letters stand on.
    pub rows: u8,
    pub ascent: u8,
    /// With `ascii`: space to tilde come first, then these. Without: only these.
    pub chars: &'static str,
    pub ascii: bool,
    /// The narrowest letter's width, and how much wider each one is, two in a byte. An empty list: they're all the same.
    pub least: u8,
    pub widths: &'static [u8],
    /// Row by row, letter after letter, without gaps: a 1 if the row is the same as the one above, or a 0 and its dots. Empty: they're in the memory chip,
    /// from `at` on, three bytes for each row.
    pub bits: &'static [u8],
    pub at: u16,
}

const ASCII: usize = 95;

impl Font {
    fn index(&self, ch: char) -> Option<usize> {
        if self.ascii && within(ch, ' ', '~') {
            return Some(ch as usize - ' ' as usize);
        }
        self.chars.chars().position(|c| c == ch).map(|i| if self.ascii { i + ASCII } else { i })
    }

    pub fn has(&self, ch: char) -> bool {
        self.index(ch).is_some()
    }

    fn wide(&self, i: usize) -> usize {
        (self.least + (self.widths.get(i / 2).map_or(0, |w| w >> (i % 2 * 4)) & 15)) as usize
    }

    /// A letter the font doesn't have is as wide as a space.
    pub fn width(&self, s: &str) -> i16 {
        s.chars().map(|c| self.wide(self.index(c).unwrap_or(0)) as i16).sum()
    }

    /// The dots of a letter, three bytes for each row, the last column in the lowest bit.
    fn dots<C: Canvas>(&self, c: &mut C, i: usize, to: &mut [u8]) {
        if self.bits.is_empty() {
            return c.letters((self.at as usize + i * to.len()) as u32, to);
        }
        let bit = |at: usize| self.bits.get(at / 8).is_some_and(|b| b & (0x80 >> (at % 8)) != 0);
        let mut at = 0;
        // Past all the letters before it.
        for w in (0..i).map(|k| self.wide(k)) {
            for _ in 0..self.rows {
                at += if bit(at) { 1 } else { 1 + w };
            }
        }
        let mut row = 0u32;
        for r in to.chunks_exact_mut(3) {
            at += 1;
            if !bit(at - 1) {
                row = 0;
                for _ in 0..self.wide(i) {
                    row = row << 1 | bit(at) as u32;
                    at += 1;
                }
            }
            r.copy_from_slice(&row.to_be_bytes()[1..]);
        }
    }
}

/// Which side of `x` the text is on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

/// Writes `s` with its letters standing on `y`, `size` times as large. Each letter fills its whole cell, so new text covers the old
/// without a flicker. Returns where the next letter would go.
#[allow(clippy::too_many_arguments)]
pub fn write<C: Canvas>(c: &mut C, f: &'static Font, s: &str, x: i16, y: i16, side: Side, size: i16, ink: Color, paper: Color) -> i16 {
    let w = f.width(s) * size;
    let mut x = match side {
        Side::Left => x,
        Side::Middle => x - w / 2,
        Side::Right => x - w,
    };
    let top = y - f.ascent as i16 * size;
    let rows = f.rows as i16 * size;
    for ch in s.chars() {
        let i = f.index(ch);
        let wide = f.wide(i.unwrap_or(0)) as i16 * size;
        // Text that leaves the screen is a mistake the tests find; the radio leaves the letter out rather than write over an edge.
        if x >= 0 && x + wide <= W && top >= 0 && top + rows <= H {
            let mut dots = [0; CELL];
            let dots = &mut dots[..f.rows as usize * 3];
            if let Some(i) = i {
                f.dots(c, i, dots);
            }
            c.open(x, top, wide, rows);
            for r in dots.chunks_exact(3) {
                let row = u32::from_be_bytes([0, r[0], r[1], r[2]]);
                for _ in 0..size {
                    for k in (0..wide).rev() {
                        c.dot(if row >> (k / size) & 1 != 0 { ink } else { paper });
                    }
                }
            }
            c.close();
        }
        #[cfg(any(test, feature = "picture"))]
        assert!(x >= 0 && x + wide <= W && top >= 0 && top + rows <= H, "{s:?} leaves the screen at {x}, {y}");
        x += wide;
    }
    x
}

/// Text inside the columns `from..to`; what it doesn't cover of them is wiped, so a shorter text leaves nothing of a longer one.
#[allow(clippy::too_many_arguments)]
pub fn label<C: Canvas>(c: &mut C, f: &'static Font, s: &str, from: i16, to: i16, y: i16, side: Side, ink: Color, paper: Color) {
    let w = f.width(s);
    let x = match side {
        Side::Left => from,
        Side::Middle => (from + to - w) / 2,
        Side::Right => to - w,
    };
    let top = y - f.ascent as i16;
    fill(c, from, top, x - from, f.rows as i16, paper);
    write(c, f, s, x, y, Side::Left, 1, ink, paper);
    fill(c, x + w, top, to - x - w, f.rows as i16, paper);
}
