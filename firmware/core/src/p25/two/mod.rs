//! P25's Phase 2, which isn't finished: two calls take turns on one frequency, thirty milliseconds each, at 6,000 symbols a second. Only with `--features two`, so the program has no byte of it until it's done.
//!
//! The signs come from `signs.rs`, the same as for Phase 1, with the clock set to Phase 2's symbols: the real chip keeps its side through the short moments between two of them on the same side, and so the
//! runs of its bits say the same as for Phase 1 (docs/P25.md).

pub mod half;
pub mod slots;

#[cfg(test)]
pub(crate) mod tests {
    use crate::p25::signs::{Signs, SYMBOL_TWO};

    /// A call of 2.9 seconds as the modem gives it (`emu/p25_two.py`, with the chip's dead band), and which symbols were below the middle.
    pub const CALL: &[u8] = include_bytes!("../../../../emu/p25-two.bytes");

    /// The same, encrypted.
    pub const SECRET: &[u8] = include_bytes!("../../../../emu/p25-two-secret.bytes");

    pub fn call() -> (Vec<(u8, u32)>, Vec<bool>) {
        call_of(CALL)
    }

    pub fn call_of(file: &[u8]) -> (Vec<(u8, u32)>, Vec<bool>) {
        let (n, m) = (u32::from_le_bytes(file[4..8].try_into().unwrap()) as usize, u32::from_le_bytes(file[8..12].try_into().unwrap()) as usize);
        let b = file[12..12 + 6 * n].chunks_exact(6).map(|r| (r[0], u32::from_le_bytes(r[2..6].try_into().unwrap()))).collect();
        let t = &file[12 + 6 * n..];
        (b, (0..m).map(|i| t[i / 8] >> (7 - i % 8) & 1 != 0).collect())
    }

    /// The pieces of a call as the slots give them out, whether it said it's in the clear, each time, and how often it was over.
    pub fn slots_of(file: &[u8]) -> (Vec<u64>, Vec<bool>, usize) {
        use super::slots::{seed, Said, Slots};
        let (bytes, _) = call_of(file);
        let (mut s, mut slots) = (Signs::NEW, Slots::NEW);
        slots.seed = seed(0xB_EE00, 0x1A4, 0x293);
        s.rate(SYMBOL_TWO);
        let (mut pieces, mut open, mut over) = (vec![], vec![], 0);
        for (i, &(b, at)) in bytes.iter().enumerate() {
            s.calm = i > 60;
            s.hear(b, at);
            while let Some(x) = s.next() {
                match slots.hear(x.below) {
                    Said::Voice => pieces.extend(slots.said[..slots.many as usize].iter().copied()),
                    Said::Open(c) => {
                        pieces.extend(slots.said[..slots.many as usize].iter().copied());
                        open.push(c);
                    }
                    Said::Over => over += 1,
                    Said::Nothing => {}
                }
            }
        }
        (pieces, open, over)
    }

    /// The signs, against those that were sent: where they fit best, either way up, and how many are wrong there. The first 130 are while it finds the clock.
    pub fn wrong(got: &[bool], sent: &[bool]) -> f64 {
        let fit = |k: usize, up: bool, n: usize| (0..n).filter(|&i| (got[k + i] ^ up) != sent[i]).count();
        let (k, up) = (0..260).flat_map(|k| [(k, false), (k, true)]).min_by_key(|&(k, up)| fit(k, up, 1_500)).unwrap();
        let n = (got.len() - k).min(sent.len()) - 130;
        (fit(k, up, n) - fit(k, up, 130)) as f64 / (n - 130) as f64
    }

    #[test]
    fn signs_at_phase_twos_speed() {
        let (bytes, sent) = call();
        let mut s = Signs::NEW;
        s.rate(SYMBOL_TWO);
        let mut got = vec![];
        for (i, &(b, at)) in bytes.iter().enumerate() {
            // As the program does once it has recognized a voice: from then on the clock follows only slowly.
            s.calm = i > 60;
            s.hear(b, at);
            while let Some(x) = s.next() {
                got.push(x.below);
            }
        }
        assert!(got.len() > sent.len() - 60, "{} signs for {} symbols", got.len(), sent.len());
        let w = wrong(&got, &sent);
        assert!(w < 0.002, "{:.2} percent of the signs are wrong", 100.0 * w);
    }
}
