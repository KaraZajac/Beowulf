//! For `tools/p25_net.py`, which trains the small net of the digital voices: what the radio's own code sees of a piece of voice, if it's told the right signs and if it's told wrong ones.
//!
//! `p25_net IN OUT`. IN: 75 bytes for each piece, whether somebody else begins to talk, and its 74 signs. OUT: nine times what the net sees, two bytes each: first with the right signs, then with either of
//! the two that nobody hears turned, then with one or two others turned, three times behind the first word and three times in it. -32,768 where it's no voice at all.

use beowulf_core::p25::guess::{sent, Guess, Look, Piece, HEARD, SIGNS};
use beowulf_core::p25::net::IN;
use beowulf_core::p25::voice::Voice;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let (mut g, mut l, mut v, mut p, mut out, mut any) = (Guess::NEW, Look::NEW, Voice::NEW, Piece::NEW, Vec::<u8>::new(), 1u32);
    let mut dice = |n: usize| {
        any = any.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((any >> 8) as u64 * n as u64 >> 24) as usize
    };
    // The signs that say something about a word.
    let of = |from: usize, to: usize| (from..to).filter_map(|p| (sent(p) % 2 == 0).then_some(sent(p) / 2)).collect::<Vec<_>>();
    let (first, next) = (of(0, 23), of(23, 92));
    for r in d.chunks_exact(1 + SIGNS) {
        if r[0] != 0 {
            (g, v) = (Guess::NEW, Voice::NEW);
        }
        let truth: [bool; SIGNS] = core::array::from_fn(|i| r[1 + i] != 0);
        for k in 0..9 {
            let mut neg = truth;
            match k {
                0 => {}
                1 | 2 => neg[HEARD + k - 1] ^= true,
                _ => {
                    let from = if k < 6 { &next } else { &first };
                    for _ in 0..1 + (dice(7) == 0) as usize {
                        neg[from[dice(from.len())]] ^= true;
                    }
                    // Whoever has a wrong sign doesn't know the unheard ones either.
                    if k > 6 {
                        neg[HEARD + dice(2)] ^= true;
                    }
                }
            }
            p.neg = neg;
            let x = if g.sees(&mut l, &p, &v) { l.x } else { [i16::MIN; IN] };
            out.extend(x.iter().flat_map(|x| x.to_le_bytes()));
        }
        // On with the right signs, but for a mistake now and then: on the radio the last piece isn't always right either.
        p.neg = truth;
        if dice(12) == 0 {
            p.neg[next[dice(next.len())]] ^= true;
        }
        if dice(6) == 0 {
            p.neg[HEARD + dice(2)] ^= true;
        }
        g.told(&mut l, &mut p, &mut v);
    }
    std::fs::write(&a[2], out).unwrap();
}
