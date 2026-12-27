//! Drawing letters. The bitmaps are in `fonts.rs`.

use crate::paint::{fill, Canvas, Color, H, W};
use crate::within;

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
    /// Row by row, letter after letter, without gaps: a 1 if the row is the same as the one above, or a 0 and its dots.
    pub bits: &'static [u8],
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

    fn bit(&self, at: usize) -> bool {
        self.bits.get(at / 8).is_some_and(|b| b & (0x80 >> (at % 8)) != 0)
    }

    /// Gets ready to read a letter's rows from the top.
    pub fn letter(&'static self, ch: char) -> Rows {
        let i = self.index(ch);
        let mut r = Rows { font: self, at: usize::MAX / 2, width: self.wide(i.unwrap_or(0)) as i16, row: 0 };
        if let Some(i) = i {
            // Past all the letters before it.
            r.at = 0;
            for w in (0..i).map(|i| self.wide(i)) {
                for _ in 0..self.rows {
                    r.at += if self.bit(r.at) { 1 } else { 1 + w };
                }
            }
        }
        r
    }
}

/// A letter, read row by row.
#[derive(Clone, Copy)]
pub struct Rows {
    font: &'static Font,
    at: usize,
    pub width: i16,
    /// The dots of the last row, the leftmost in the highest used bit.
    row: u32,
}

impl Rows {
    /// The next row. Past the font's end, where unknown letters are, everything is empty.
    pub fn next_row(&mut self) -> u32 {
        self.at += 1;
        if self.at < self.font.bits.len() * 8 && !self.font.bit(self.at - 1) {
            self.row = 0;
            for _ in 0..self.width {
                self.row = self.row << 1 | self.font.bit(self.at) as u32;
                self.at += 1;
            }
        }
        self.row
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
        let mut letter = f.letter(ch);
        let wide = letter.width * size;
        // Text that leaves the screen is a mistake the tests find; the radio leaves the letter out rather than write over an edge.
        if x >= 0 && x + wide <= W && top >= 0 && top + rows <= H {
            c.open(x, top, wide, rows);
            for _ in 0..f.rows {
                let row = letter.next_row();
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
