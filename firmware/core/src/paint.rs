//! The screen and its colours.

pub const W: i16 = 160;
pub const H: i16 = 128;

/// Five bits red, six green, five blue: what the display takes.
pub type Color = u16;

/// Where dots go: the radio's display, or a picture in a test.
pub trait Canvas {
    /// Starts a rectangle that lies wholly on the screen. `dot` follows once for each of its dots, row by row, then `close`.
    fn open(&mut self, x: i16, y: i16, w: i16, h: i16);
    fn dot(&mut self, c: Color);
    fn close(&mut self);
    /// The colour the whole screen has just been wiped with, while a new picture is painted on it: wiping a part of it with the same can be left out.
    fn wiped(&mut self) -> &mut Option<Color>;
    /// Fetches the dots of a letter from the memory chip: a large one, or one that a language has brought along. Never while a rectangle is open.
    #[cfg(not(any(test, feature = "letters")))]
    fn letters(&mut self, at: u32, to: &mut [u8]);
    #[cfg(any(test, feature = "letters"))]
    fn letters(&mut self, at: u32, to: &mut [u8]) {
        let l = crate::letters::now();
        let (from, there) = if at < crate::font::LARGE_END { (crate::font::LARGE_AT, &include_bytes!("large.bin")[..]) } else { (l.from, l.there) };
        to.copy_from_slice(&there[(at - from) as usize..][..to.len()]);
    }
    /// A part that isn't wiped again. The test picture sees to it that nothing has been painted there.
    fn left_out(&self, _x: i16, _y: i16, _w: i16, _h: i16, _color: Color) {}
}

/// The display's nearest colour.
pub const fn rgb(hex: u32) -> Color {
    let (r, g, b) = (hex >> 16 & 255, hex >> 8 & 255, hex & 255);
    (((r * 31 + 127) / 255) << 11 | ((g * 63 + 127) / 255) << 5 | (b * 31 + 127) / 255) as u16
}

/// `a` with `t` of 32 parts of `b` in it.
pub const fn mix(a: Color, b: Color, t: u32) -> Color {
    const fn part(a: u32, b: u32, t: u32) -> u32 {
        (a * (32 - t) + b * t + 16) / 32
    }
    let (a, b) = (a as u32, b as u32);
    (part(a >> 11, b >> 11, t) << 11 | part(a >> 5 & 63, b >> 5 & 63, t) << 5 | part(a & 31, b & 31, t)) as u16
}

pub const PAPER: Color = rgb(0x0b0c0f);
pub const BAR: Color = rgb(0x15171c);
pub const LINE: Color = rgb(0x262a33);
pub const DIM: Color = rgb(0x6f7787);
pub const SOFT: Color = rgb(0xa3abbb);
pub const INK: Color = rgb(0xeef1f6);
/// The one colour that means "this one".
pub const MARK: Color = rgb(0xb4befe);
pub const GREEN: Color = rgb(0xa6e3a1);
pub const RED: Color = rgb(0xf38ba8);
pub const ORANGE: Color = rgb(0xfab387);

/// So many rows are filled in one go. After each the radio looks at its keys (`close`): a whole screen takes it 22 ms, and a quick finger is gone by then.
const STRIP: i16 = 32;

/// Fills what of the rectangle is on the screen.
pub fn fill<C: Canvas>(c: &mut C, x: i16, y: i16, w: i16, h: i16, color: Color) {
    let (x0, mut y0, x1, y1) = (x.max(0), y.max(0), (x + w).min(W), (y + h).min(H));
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let w = x1 - x0;
    // The small ones are part of a drawing: a keyhole, the inside of a box.
    if w as i32 * (y1 - y0) as i32 >= 256 && *c.wiped() == Some(color) {
        return c.left_out(x0, y0, w, y1 - y0, color);
    }
    while y0 < y1 {
        let h = (y1 - y0).min(STRIP);
        c.open(x0, y0, w, h);
        for _ in 0..w as i32 * h as i32 {
            c.dot(color);
        }
        c.close();
        y0 += h;
    }
}

/// A small picture of one colour: 16 dots wide at most, one number per row, its highest used bit on the left. None that would reach over the edge: beside a word without an end, as in a radio whose words are missing.
pub fn stamp<C: Canvas>(c: &mut C, x: i16, y: i16, w: i16, rows: &[u16], ink: Color, paper: Color) {
    if x < 0 || x + w > W {
        return;
    }
    c.open(x, y, w, rows.len() as i16);
    for r in rows {
        for k in (0..w).rev() {
            c.dot(if r >> k & 1 != 0 { ink } else { paper });
        }
    }
    c.close();
}
