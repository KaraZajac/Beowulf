//! Beeps of Beowulf's own (a user's wish, and Kara's idea that they should sound like nobody else's, 2026-12-31). One says "now you can talk": only the owner hears it, and the microphone opens behind it.
//! Whoever has their first radio often speaks too early, and then the first word is lost. The other one comes at the end, for everybody: over to you.
//!
//! - Morse: two notes of a horn, a fifth apart. The first beep is an R, for ready, and the second one a K, which is how hams say "over to you". Each is the other one turned around, and K is the first letter that
//!   "Learn Morse" teaches.
//! - The horn of the king's hall: up, and down again.
//! - The dragon: he rises, and growls.
//! - The sword: two strikes, and four.
//!
//! Each is a few stretches of one pure tone, three bytes for each: where it begins, in tens of hertz, or 0 for silence; how far it moves with every step (253 is 3 down), and how many steps of four milliseconds. 0 steps are the end.
//! They lie in the memory chip with what plays them (`extra::Part::Beeps`), and so do three plain ones: for a key, for the end of the time one may talk, and for a new message.

/// So many of each kind. The first ones are for the beginning, those behind them for the end.
pub const MANY: u8 = 4;
/// The other three, by their numbers: these count from 1.
pub const KEY: u8 = 2 * MANY + 1;
pub const TIME: u8 = KEY + 1;
pub const NEWS: u8 = TIME + 1;
/// Five stretches, and the end.
pub const LONG: usize = 16;
/// How long a step is, in milliseconds.
pub const STEP: u32 = 4;

pub const TUNES: [[u8; LONG]; NEWS as usize] = [
    [99, 0, 8, 0, 0, 6, 66, 0, 22, 0, 0, 6, 99, 0, 8, 0],
    [66, 0, 11, 99, 0, 22, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [48, 5, 22, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [157, 0, 6, 209, 0, 15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [66, 0, 22, 0, 0, 6, 99, 0, 8, 0, 0, 6, 66, 0, 22, 0],
    [99, 0, 17, 66, 0, 32, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [155, 253, 35, 0, 0, 5, 36, 0, 11, 0, 0, 0, 0, 0, 0, 0],
    [209, 0, 6, 157, 0, 6, 209, 0, 6, 157, 0, 19, 0, 0, 0, 0],
    [120, 0, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [100, 0, 20, 60, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [132, 0, 24, 157, 0, 24, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
];

/// What comes next: the frequency for the next four milliseconds, 0 for silence, or None at the end.
pub struct Player {
    at: usize,
    left: u8,
    hz: u8,
}

impl Player {
    pub const NEW: Player = Player { at: 0, left: 0, hz: 0 };

    #[inline(always)]
    pub fn next(&mut self, tune: &[u8; LONG]) -> Option<u32> {
        if self.left == 0 {
            // The last byte is never part of a stretch, so behind five of them it ends, too.
            let Some(&[hz, _, steps]) = tune.get(self.at..self.at + 3).and_then(|s| s.first_chunk()) else { return None };
            if steps == 0 {
                return None;
            }
            (self.hz, self.left) = (hz, steps);
            self.at += 3;
        } else {
            self.hz = self.hz.wrapping_add(tune[self.at - 2]);
        }
        self.left -= 1;
        Some(self.hz as u32 * 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every one of them, as it's heard.
    fn heard(n: usize) -> Vec<u32> {
        let mut p = Player::NEW;
        std::iter::from_fn(|| p.next(&TUNES[n])).collect()
    }

    /// None is longer than a quarter of a second or has a tone that a radio couldn't pass on, and each has an end.
    #[test]
    fn short_and_clear() {
        for n in 0..2 * MANY as usize {
            let t = heard(n);
            assert!((80..=264).contains(&(t.len() as u32 * STEP)), "{n}: {} ms", t.len() as u32 * STEP);
            assert!(t.iter().all(|&hz| hz == 0 || (330..=2_500).contains(&hz)), "{n}: {t:?}");
            assert!(t[0] > 0 && *t.last().unwrap() > 0);
        }
    }

    /// The first pair is Morse: R for ready, and K for over to you. Long is three times as long as short, as well as it goes, and the letters are as `morse.rs` has them.
    #[test]
    fn the_first_pair_is_morse() {
        for (n, letter) in [(0, b'R'), (MANY as usize, b'K')] {
            let (t, mut signs) = (heard(n), vec![]);
            for part in t.split(|&hz| hz == 0).filter(|p| !p.is_empty()) {
                signs.push(if part.len() > 15 { '-' } else { '.' });
            }
            assert_eq!(signs.iter().collect::<String>(), if letter == b'R' { ".-." } else { "-.-" });
        }
    }

    /// Dragons rise, and come down again.
    #[test]
    fn the_dragon() {
        let (up, down) = (heard(2), heard(6));
        assert!(up.is_sorted() && up[0] == 480 && *up.last().unwrap() == 1_530, "{up:?}");
        let end = down.iter().position(|&hz| hz == 0).unwrap();
        assert!(down[..end].is_sorted_by(|a, b| a > b) && down[0] == 1_550 && down[end - 1] == 530, "{down:?}");
    }
}
