//! Turning on: a line runs across, and the name lights up behind it, letter by letter. About a second, all of it calculated.

use crate::font::{font, write, Side};
use crate::paint::{fill, Canvas, INK, LINE, MARK, PAPER, W};

pub const NAME: &[u8] = b"BEOWULF";
/// How long it runs, in milliseconds, and how long the finished name stays.
pub const RUN: u32 = 1_000;
pub const STAY: u32 = 700;

/// The letters stand on this row, twice their size, and the line is below them.
const BASE: i16 = 72;
const UNDER: i16 = 82;
/// So many dots behind its front the line still glows, and so does a letter.
const GLOW: i16 = 24;

/// Where the front of the line is after `ms`. In the end everything has stopped glowing.
#[cfg_attr(target_arch = "arm", link_section = ".extra0")]
fn front(ms: u32) -> i16 {
    (ms.min(RUN) * (W + GLOW) as u32 / RUN) as i16
}

/// Draws the picture for `ms`, where `before` is what the last one showed (`None`: nothing yet, the screen is empty).
#[cfg_attr(target_arch = "arm", link_section = ".extra0")]
pub fn draw<C: Canvas>(c: &mut C, before: Option<u32>, ms: u32) {
    let (was, now) = (before.map_or(0, front), front(ms));
    let mut x = (W - 2 * font(1).width(NAME)) / 2;
    for i in 0..NAME.len() {
        let letter = &NAME[i..=i];
        let next = x + 2 * font(1).width(letter);
        // Dark, glowing, or like the others.
        let look = |front: i16| (front >= next) as u8 + (front >= next + GLOW) as u8;
        if look(now) != look(was) {
            write(c, font(1), letter, x, BASE, Side::Left, 2, if look(now) == 1 { MARK } else { INK }, PAPER);
        }
        x = next;
    }
    for (behind, color) in [(0, MARK), (GLOW, LINE)] {
        let (from, to) = ((was - behind).max(0), (now - behind).min(W));
        if to > from {
            fill(c, from, UNDER, to - from, 2, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::picture::Picture;

    /// However the time is cut into pieces, the end is the same: the whole name, and nothing glows any more.
    #[test]
    fn it_always_ends_the_same() {
        let run = |step: usize| {
            let (mut p, mut before) = (Picture::new(), None);
            for ms in (0..=RUN).step_by(step).chain([RUN]) {
                draw(&mut p, before, ms);
                before = Some(ms);
            }
            p
        };
        let whole = run(1_000);
        for step in [1, 7, 30, 33, 250, 999] {
            assert!(run(step).dots == whole.dots, "{step}");
        }
        assert!(whole.dots.iter().any(|&d| d == INK) && !whole.dots.iter().any(|&d| d == MARK));
        assert_eq!((front(0), front(RUN)), (0, W + GLOW));
    }
}
