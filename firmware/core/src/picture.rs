//! A screen in memory, for tests and previews on the computer. It is stricter than the display: a rectangle that leaves the screen
//! or gets the wrong number of dots is an error.

use crate::paint::{Canvas, Color, H, W};
use std::io::Write;

pub struct Picture {
    pub dots: Vec<Color>,
    now: Option<(i16, i16, i16, i16, i32)>,
    /// Dots sent since the last look, to see how busy the display's wire is.
    pub sent: usize,
    wiped: Option<Color>,
}

impl Picture {
    /// Magenta, so a dot nobody has drawn shows.
    pub const NOTHING: Color = 0xF81F;

    #[allow(clippy::new_without_default)]
    pub fn new() -> Picture {
        Picture { dots: vec![Self::NOTHING; W as usize * H as usize], now: None, sent: 0, wiped: None }
    }

    pub fn at(&self, x: i16, y: i16) -> Color {
        self.dots[y as usize * W as usize + x as usize]
    }

    /// A PNG, each dot `size` times as large.
    pub fn png(&self, path: &str, size: usize) -> std::io::Result<()> {
        let mut raw = Vec::new();
        for y in 0..H as usize {
            let mut row = vec![0u8];
            for x in 0..W as usize {
                let c = self.dots[y * W as usize + x] as u32;
                let rgb = [(c >> 11) * 255 / 31, (c >> 5 & 63) * 255 / 63, (c & 31) * 255 / 31];
                for _ in 0..size {
                    row.extend(rgb.map(|v| v as u8));
                }
            }
            for _ in 0..size {
                raw.extend(&row);
            }
        }
        let mut z = vec![0x78, 0x01];
        let blocks = raw.chunks(65_535).count();
        for (i, b) in raw.chunks(65_535).enumerate() {
            z.push((i + 1 == blocks) as u8);
            z.extend((b.len() as u16).to_le_bytes());
            z.extend((!(b.len() as u16)).to_le_bytes());
            z.extend(b);
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &v in &raw {
            a = (a + v as u32) % 65_521;
            b = (b + a) % 65_521;
        }
        z.extend((b << 16 | a).to_be_bytes());
        let mut out = std::fs::File::create(path)?;
        out.write_all(b"\x89PNG\r\n\x1a\n")?;
        let mut head = Vec::new();
        head.extend((W as u32 * size as u32).to_be_bytes());
        head.extend((H as u32 * size as u32).to_be_bytes());
        head.extend([8, 2, 0, 0, 0]);
        for (kind, data) in [(b"IHDR", &head), (b"IDAT", &z), (b"IEND", &Vec::new())] {
            let mut crc = !0u32;
            for &v in kind.iter().chain(data.iter()) {
                crc ^= v as u32;
                for _ in 0..8 {
                    crc = crc >> 1 ^ 0xEDB8_8320 & (crc & 1).wrapping_neg();
                }
            }
            out.write_all(&(data.len() as u32).to_be_bytes())?;
            out.write_all(kind)?;
            out.write_all(data)?;
            out.write_all(&(!crc).to_be_bytes())?;
        }
        Ok(())
    }
}

impl Canvas for Picture {
    fn open(&mut self, x: i16, y: i16, w: i16, h: i16) {
        assert!(self.now.is_none(), "a rectangle inside a rectangle");
        assert!(x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= W && y + h <= H, "{x},{y} {w}x{h} leaves the screen");
        self.now = Some((x, y, w, h, 0));
    }

    fn dot(&mut self, c: Color) {
        let (x, y, w, h, n) = self.now.as_mut().expect("a dot outside a rectangle");
        assert!(*n < *w as i32 * *h as i32, "too many dots");
        let (px, py) = (*x as i32 + *n % *w as i32, *y as i32 + *n / *w as i32);
        self.dots[(py * W as i32 + px) as usize] = c;
        *n += 1;
        self.sent += 1;
    }

    fn close(&mut self) {
        let (_, _, w, h, n) = self.now.take().expect("nothing to close");
        assert_eq!(n, w as i32 * h as i32, "too few dots");
    }

    fn wiped(&mut self) -> &mut Option<Color> {
        &mut self.wiped
    }

    fn left_out(&self, x: i16, y: i16, w: i16, h: i16, color: Color) {
        assert!((y..y + h).all(|y| (x..x + w).all(|x| self.at(x, y) == color)), "{x},{y} {w}x{h} isn't wiped, but something has been painted there");
    }
}
