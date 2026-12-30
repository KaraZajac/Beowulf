//! The radio's own voice for numbers from somewhere else: `p25_say < IN > OUT`. For each 20 milliseconds IN has 60 numbers of four bytes: the height, how many harmonics, which groups are tones, whether to say
//! anything at all, and 56 strengths (2,048 for a power of two). For studies on a computer.
use beowulf_core::p25::voice::{Voice, FRAME};
use std::io::{Read, Write};

fn main() {
    let (mut d, mut out, mut v) = (vec![], vec![], Voice::NEW);
    std::io::stdin().read_to_end(&mut d).unwrap();
    for f in d.chunks_exact(240) {
        let n = |i: usize| i32::from_le_bytes(f[4 * i..4 * i + 4].try_into().unwrap());
        (v.height, v.many, v.toned) = (n(0) as usize, n(1) as usize, n(2) as usize);
        for i in 0..56 {
            v.last[i + 1] = if n(3) != 0 { n(4 + i).clamp(-30_000, 30_000) as i16 } else { 0 };
        }
        v.speak();
        out.extend(v.out[..FRAME].iter().flat_map(|x| x.to_le_bytes()));
    }
    std::io::stdout().write_all(&out).unwrap();
}
