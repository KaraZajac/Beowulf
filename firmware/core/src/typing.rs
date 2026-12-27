//! Typing a number, digit by digit. It counts as finished when no further digit could follow, or after a moment without one.

/// How long it waits for another digit, in milliseconds.
pub const WAIT: u32 = 1_000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Typing {
    /// What's typed so far, and when the last digit came.
    begun: Option<(u16, u32)>,
}

impl Typing {
    pub const NONE: Typing = Typing { begun: None };

    /// One more digit of a number up to `max`. Some: that's it.
    pub fn digit(&mut self, d: u8, max: u16, now: u32) -> Option<u16> {
        let n = self.begun.map_or(0, |b| b.0) * 10 + d as u16;
        self.begun = None;
        if n > max {
            // There is no such number.
            return None;
        }
        // A zero in front doesn't lead anywhere.
        if n == 0 || n * 10 > max {
            return Some(n);
        }
        self.begun = Some((n, now));
        None
    }

    /// Time passes. Some: nothing more came.
    pub fn wait(&mut self, now: u32) -> Option<u16> {
        let (n, at) = self.begun?;
        if now.wrapping_sub(at) < WAIT {
            return None;
        }
        self.begun = None;
        Some(n)
    }

    pub fn so_far(&self) -> Option<u16> {
        self.begun.map(|b| b.0)
    }

    pub fn stop(&mut self) {
        self.begun = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(digits: &[u8], max: u16) -> Option<u16> {
        let mut t = Typing::NONE;
        for (i, &d) in digits.iter().enumerate() {
            if let Some(n) = t.digit(d, max, i as u32 * 300) {
                assert_eq!(i, digits.len() - 1, "{digits:?} was finished too early");
                return Some(n);
            }
        }
        t.wait(digits.len() as u32 * 300 + WAIT)
    }

    #[test]
    fn every_number_can_be_typed() {
        for max in [1, 3, 9, 22, 25, 30, 121, 1_000] {
            for n in 0..=max {
                let digits: Vec<u8> = n.to_string().bytes().map(|b| b - b'0').collect();
                assert_eq!(typed(&digits, max), Some(n), "{n} of {max}");
            }
        }
        assert_eq!(typed(&[2, 9], 22), None);
    }
}
