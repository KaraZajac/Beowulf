//! Turning on: a wave runs in from the left and leaves the name behind. About a second, all of it calculated.

use crate::fonts::BIG;
use crate::paint::{mix, Canvas, INK, LINE, MARK, PAPER, W};

pub const NAME: &str = "BEOWULF";
/// How long it runs, in milliseconds, and how long the finished name stays.
pub const RUN: u32 = 1_000;
pub const STAY: u32 = 700;

/// The name's letters stand on this row; the wave swings around the other.
const BASE: i16 = 67;
const AXIS: i16 = 86;
const SWING: i16 = 20;
/// The part of the name the wave has just passed still glows.
const GLOW: i16 = 18;

/// A quarter of a sine, 0 to 127.
const SINE: [i8; 17] = [0, 12, 25, 37, 49, 60, 71, 81, 90, 98, 106, 112, 117, 122, 125, 126, 127];

/// 64 steps a turn, -127 to 127.
fn sine(a: i32) -> i32 {
    let a = a & 63;
    let q = (a & 31).min(32 - (a & 31)) as usize;
    let v = SINE[q] as i32;
    if a < 32 {
        v
    } else {
        -v
    }
}

/// How strong the wave is `d` dots from its middle, 0 to 256: a smooth hump 40 dots to each side.
fn hump(d: i32) -> i32 {
    let d = d.abs();
    if d >= 40 {
        return 0;
    }
    let k = 256 - d * d * 256 / 1_600;
    k * k / 256
}

/// Where the wave is after `ms`.
fn front(ms: u32) -> i16 {
    (ms.min(RUN) as i32 * 230 / RUN as i32 - 30) as i16
}

/// Draws the picture for `ms`, where `before` is what the last one showed (`None`: nothing yet, the screen is empty).
pub fn draw<C: Canvas>(c: &mut C, before: Option<u32>, ms: u32) {
    let f = &BIG;
    let left = (W - f.width(NAME)) / 2;
    let now = front(ms);
    let was = before.map_or(-30, front);
    // The name: only the columns the wave has moved over since the last picture.
    let (from, to) = ((was - GLOW).max(left), now.min(left + f.width(NAME)));
    if to > from {
        c.open(from, BASE - f.ascent as i16, to - from, f.ascent as i16 + 1);
        // All letters at once, row by row.
        let mut letters = [f.letter(' '); NAME.len()];
        for (l, ch) in letters.iter_mut().zip(NAME.chars()) {
            *l = f.letter(ch);
        }
        for _ in 0..f.ascent as i16 + 1 {
            let mut end = left;
            for l in &mut letters {
                let row = l.next_row();
                let x = end;
                end += l.width;
                for x in x.max(from)..end.min(to) {
                    let ink = if x < now - GLOW { INK } else { MARK };
                    c.dot(if row >> (end - 1 - x) & 1 != 0 { ink } else { PAPER });
                }
            }
        }
        c.close();
    }
    // The wave: a line from each dot's height to the next one's.
    let done = ms >= RUN;
    let mut height = [0i8; W as usize];
    let mut glow = [0u8; W as usize];
    for (x, (h, g)) in height.iter_mut().zip(&mut glow).enumerate() {
        let near = hump(x as i32 - now as i32);
        // Ahead of the wave the line hums a little; it goes still as the wave passes.
        let hum = 24 * (RUN - ms.min(RUN)) as i32 / RUN as i32;
        let turn = (x as i32 * 1_095) >> 8;
        *h = if done { 0 } else { ((near * 17 + hum * 17 / 4) * sine(turn - ms as i32 * 92 / 1_000) / (127 * 256)) as i8 };
        *g = (6 + near * 26 / 256).min(32) as u8;
    }
    c.open(0, AXIS - SWING, W, 2 * SWING + 1);
    for y in -SWING..=SWING {
        for x in 0..W as usize {
            let (a, b) = (height[x] as i16, height[x.saturating_sub(1)] as i16);
            let on = y >= a.min(b) && y <= a.max(b);
            c.dot(match (on, done) {
                (false, _) => PAPER,
                (true, true) => LINE,
                (true, false) => mix(LINE, MARK, glow[x] as u32),
            });
        }
    }
    c.close();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sine_is_a_sine() {
        for a in 0..64 {
            let real = (a as f64 * core::f64::consts::TAU / 64.0).sin() * 127.0;
            assert!((sine(a) as f64 - real).abs() < 1.6, "{a}: {} {real}", sine(a));
        }
    }

    #[test]
    fn the_wave_stays_in_its_strip() {
        for ms in 0..=RUN {
            for d in -200..200 {
                let h = (hump(d) * 17 + 24 * 17 / 4) * 127 / (127 * 256);
                assert!(h.abs() < SWING as i32, "{ms} {d} {h}");
            }
        }
        assert!(front(0) < 0 && front(RUN) > W);
    }
}
