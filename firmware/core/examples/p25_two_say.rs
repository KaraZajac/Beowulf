//! Phase 2's voice with the radio's own: `p25_two_say IN OUT`. IN has seven bytes for each piece, its 49 bits as the coder made them, and the right answer to the open question is taken. OUT gets the sound,
//! 8,000 samples a second of two bytes. For studies on a computer.
use beowulf_core::p25::two::half::Half;
use beowulf_core::p25::voice::{Voice, FRAME};

#[path = "p25_two_features.rs"]
#[allow(dead_code)]
mod features;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let (mut half, mut v, mut out) = (Half::NEW, Voice::NEW, vec![]);
    for f in d.chunks_exact(7) {
        let (h, _) = features::heard(f);
        half.learn(&h, &mut v);
        v.speak();
        out.extend(v.out[..FRAME].iter().flat_map(|x| x.to_le_bytes()));
    }
    std::fs::write(&a[2], out).unwrap();
}
