//! Drawing letters. The small ones are in `fonts.rs`, the large ones in the memory chip. Without those the small ones have to do. What a language has beyond them comes with its
//! words (`letters.rs`).

use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::fonts::{BIG, BODY, HEAD, LARGE, NAME};
use crate::letters::{self, next, KNOWN};
use crate::memory::Memory;
use crate::paint::{fill, Canvas, Color, H, W};

/// Where the large letters are in the memory chip: up to the factory's pictures.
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
    /// Its number: text, headings, names, numbers.
    pub no: u8,
    /// What it has, or nothing: then it's all the letters that the radio knows.
    pub chars: &'static [u8],
    /// The narrowest letter's width, and how much wider each one is, two in a byte. An empty list: they're all the same.
    pub least: u8,
    pub widths: &'static [u8],
    /// Row by row, letter after letter, without gaps: a 1 if the row is the same as the one above, or a 0 and its dots. Empty: they're in the memory chip,
    /// from `at` on, three bytes for each row.
    pub bits: &'static [u8],
    pub at: u16,
}

impl Font {
    /// The next letter of a text, as this font has it. One that it doesn't have is its first one: a space, but in the font for numbers a zero, so the tests don't let it happen there.
    fn letter(&self, s: &[u8], at: &mut usize) -> Option<usize> {
        let c = s.get(*at).copied();
        #[cfg(any(test, feature = "picture"))]
        assert!(self.chars.is_empty() || c.is_none_or(|c| self.chars.contains(&c)), "the font for numbers has no {:?}", String::from_utf8_lossy(s));
        let i = next(s, at)?;
        Some(if self.chars.is_empty() { i } else { self.chars.iter().position(|&x| Some(x) == c).unwrap_or(0) })
    }

    fn wide(&self, i: usize) -> usize {
        let more = if i < KNOWN || !self.chars.is_empty() {
            self.widths.get(i / 2).map_or(0, |w| w >> (i % 2 * 4))
        } else {
            let l = letters::now();
            match l.wide[self.no as usize % 3] {
                0 => l.widths.get(i - KNOWN).map_or(0, |w| w >> (self.no / 2 * 4)),
                w => return w as usize,
            }
        };
        (self.least + (more & 15)) as usize
    }

    pub fn width(&self, s: &[u8]) -> i16 {
        let (mut at, mut w) = (0, 0);
        while let Some(i) = self.letter(s, &mut at) {
            w += self.wide(i) as i16;
        }
        w
    }

    /// The dots of a letter, row by row, the last column in the lowest bit. Says how many bytes each row has.
    fn dots<C: Canvas>(&self, c: &mut C, i: usize, to: &mut [u8; CELL]) -> usize {
        let own = i.checked_sub(KNOWN).filter(|_| self.chars.is_empty());
        if own.is_some() || self.bits.is_empty() {
            let (l, no) = (letters::now(), self.no as usize % 3);
            let (from, n, deep) = own.map_or((LARGE_AT + self.at as u32, i, 3), |n| (l.at[no], n, letters::deep(l.wide[no])));
            let size = self.rows as usize * deep;
            c.letters(from + (n * size) as u32, &mut to[..size]);
            return deep;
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
        for r in to[..self.rows as usize * 3].chunks_exact_mut(3) {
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
        3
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
pub fn write<C: Canvas>(c: &mut C, f: &'static Font, s: &[u8], x: i16, y: i16, side: Side, size: i16, ink: Color, paper: Color) -> i16 {
    let w = f.width(s) * size;
    let mut x = match side {
        Side::Left => x,
        Side::Middle => x - w / 2,
        Side::Right => x - w,
    };
    let top = y - f.ascent as i16 * size;
    let rows = f.rows as i16 * size;
    let mut at = 0;
    while let Some(i) = f.letter(s, &mut at) {
        let wide = f.wide(i) as i16 * size;
        // Text that leaves the screen is a mistake the tests find; the radio leaves the letter out rather than write over an edge.
        if x >= 0 && x + wide <= W && top >= 0 && top + rows <= H {
            let mut dots = [0; CELL];
            let deep = f.dots(c, i, &mut dots);
            c.open(x, top, wide, rows);
            for r in dots.chunks_exact(deep).take(f.rows as usize) {
                let row = r.iter().fold(0, |row, &b| row << 8 | b as u32);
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
pub fn label<C: Canvas>(c: &mut C, f: &'static Font, s: &[u8], from: i16, to: i16, y: i16, side: Side, ink: Color, paper: Color) {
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
