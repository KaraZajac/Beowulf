//! The pictures beside the apps' names: a square with round corners in a color of its own, and twelve by twelve dots in white on it. `icons.txt` has them as drawings.

use super::draw::{Tint, PAPER};
use crate::paint::{rgb, Canvas, Color};

const TEXT: &[u8] = include_bytes!("icons.txt");
const SIDE: usize = 12;
/// How large they are on the screen, with the color around them.
pub(super) const WIDE: i16 = 16;

#[derive(Clone, Copy)]
struct Icon {
    color: Color,
    rows: [u16; SIDE],
}

const fn many() -> usize {
    let (mut at, mut n) = (1, 0);
    while at < TEXT.len() {
        // A name stands behind an empty line.
        n += (TEXT[at - 1] == b'\n' && at > 1 && TEXT[at - 2] == b'\n') as usize;
        at += 1;
    }
    n
}
pub(super) const MANY: usize = many();

/// Reads the drawings while the program is built.
const fn read() -> [Icon; MANY] {
    let mut all = [Icon { color: 0, rows: [0; SIDE] }; MANY];
    let (mut at, mut n) = (0, 0);
    while n < MANY {
        while !(TEXT[at] == b'\n' && TEXT[at + 1] == b'\n') {
            at += 1;
        }
        at += 2;
        while TEXT[at] != b' ' {
            at += 1;
        }
        let (mut hex, mut i) = (0, 1);
        while i < 7 {
            let c = TEXT[at + i];
            hex = hex << 4 | if c > b'9' { c - b'A' + 10 } else { c - b'0' } as u32;
            i += 1;
        }
        all[n].color = rgb(hex);
        at += 8;
        let mut y = 0;
        while y < SIDE {
            let mut x = 0;
            while x < SIDE {
                assert!(TEXT[at + x] == b'x' || TEXT[at + x] == b'.', "a drawing has another sign in it");
                all[n].rows[y] = all[n].rows[y] << 1 | (TEXT[at + x] == b'x') as u16;
                x += 1;
            }
            assert!(TEXT[at + SIDE] == b'\n', "a row isn't twelve dots wide");
            at += SIDE + 1;
            y += 1;
        }
        // Before the empty line, or the end.
        at -= 1;
        n += 1;
    }
    all
}

#[cfg_attr(target_arch = "arm", link_section = ".extra0")]
static ICONS: [Icon; MANY] = read();

/// The names in the drawings, for a test.
#[cfg(test)]
pub(super) fn names() -> Vec<String> {
    String::from_utf8_lossy(TEXT).split("\n\n").skip(1).map(|i| i.split(' ').next().unwrap().to_string()).collect()
}

/// Paints the n-th one.
#[cfg_attr(target_arch = "arm", link_section = ".extra0")]
pub(super) fn draw<C: Canvas>(c: &mut C, n: usize, x: i16, y: i16, paper: Tint) {
    let icon = &ICONS[n % MANY];
    c.open(x, y, WIDE, WIDE);
    let mut i = 0;
    while i < 256 {
        let (x, y) = (i & 15, i >> 4);
        // How far it is to the nearest corner. Six dots of each are missing, but not the one in the middle.
        let (dx, dy) = (x.min(15 - x), y.min(15 - y));
        c.dot(if dx + dy < 3 && dx * dy == 0 {
            paper.color()
        } else if dx > 1 && dy > 1 && icon.rows[y - 2] >> (13 - x) & 1 != 0 {
            rgb(0xFFFFFF)
        } else {
            icon.color
        });
        i += 1;
    }
    c.close();
}
const _: () = assert!(PAPER.0 == 0);
