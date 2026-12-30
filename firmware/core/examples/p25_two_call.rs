//! A Phase 2 call from the modem's bytes to the sound, as the radio will do it: `p25_two_call IN OUT`. IN as `emu/p25-two.bytes` has it, OUT gets 8,000 samples a second of two bytes. For studies on a computer.
use beowulf_core::p25::signs::{Signs, SYMBOL_TWO};
use beowulf_core::p25::two::half::Half;
use beowulf_core::p25::two::slots::{seed, Said, Slots};
use beowulf_core::p25::vcw::readings;
use beowulf_core::p25::voice::{Voice, FRAME};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let n = u32::from_le_bytes(d[4..8].try_into().unwrap()) as usize;
    let (mut s, mut slots, mut half, mut v) = (Signs::NEW, Slots::NEW, Half::NEW, Voice::NEW);
    slots.seed = seed(0xB_EE00, 0x1A4, 0x293);
    s.rate(SYMBOL_TWO);
    let (mut out, mut last, mut damaged, mut pieces) = (vec![], None, 0, 0);
    for (i, r) in d[12..12 + 6 * n].chunks_exact(6).enumerate() {
        s.calm = i > 60;
        s.hear(r[0], u32::from_le_bytes(r[2..6].try_into().unwrap()));
        while let Some(x) = s.next() {
            if let Said::Voice | Said::Open(_) = slots.hear(x.below) {
                for &p in &slots.pieces[..slots.many as usize] {
                    let (h, o, whole) = readings(p);
                    // A piece whose first word is damaged: the last one once more.
                    let (h, o) = if whole { (h, o) } else { damaged += 1; last.unwrap_or((h, o)) };
                    last = Some((h, o));
                    let b = if half.first(&h, &o) { h } else { o };
                    half.learn(&b, &mut v);
                    v.speak();
                    out.extend(v.out[..FRAME].iter().flat_map(|x| x.to_le_bytes()));
                    pieces += 1;
                }
            }
        }
    }
    eprintln!("{pieces} pieces, {damaged} of them damaged");
    std::fs::write(&a[2], out).unwrap();
}
