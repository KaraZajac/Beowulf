//! What the symbol clock makes of the modem's bytes: `p25_signs TWO < IN > OUT`. IN as for the example `p25`; for each symbol OUT gets three bytes: below, how sure that is, and how far it reaches. For studies on a computer.
use beowulf_core::p25::signs::{Signs, SYMBOL, SYMBOL_TWO};
use std::io::{Read, Write};

fn main() {
    let two = std::env::args().nth(1).is_some_and(|a| a == "2");
    let (mut d, mut out, mut s) = (vec![], vec![], Signs::NEW);
    std::io::stdin().read_to_end(&mut d).unwrap();
    s.rate(if two { SYMBOL_TWO } else { SYMBOL });
    for (n, r) in d[4..].chunks_exact(6).enumerate() {
        if r[0] != 0 {
            s.lost();
        }
        s.calm = n > 60;
        s.hear(r[1], u32::from_le_bytes(r[2..6].try_into().unwrap()));
        while let Some(x) = s.next() {
            out.extend([x.below as u8, x.sure, x.reach as u8]);
        }
    }
    std::io::stdout().write_all(&out).unwrap();
}
