//! Phase 2's voice as it comes in: `p25_two_damaged IN [OUT] [bet]`. IN has 15 bytes for each piece, the coder's 49 bits in seven, and in eight more what the slots make of what's heard of it: the signs, right or wrong, and which
//! weren't certain. Says how much of that comes out right, and how far the harmonics'
//! strengths are from what they'd be with every sign and every answer right, in decibels. With `bet` the likeliest answer is taken whole. OUT gets the sound, 8,000 samples a second of two bytes. For studies on a computer.
use beowulf_core::p25::two::half::{Half, NO_VOICE};
use beowulf_core::p25::vcw::words;
use beowulf_core::p25::voice::{Voice, FRAME};

#[path = "p25_two_features.rs"]
#[allow(dead_code)]
mod features;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let (mut half, mut v, mut out, mut b, mut damaged) = (Half::NEW, Voice::NEW, vec![], [0; 9], 0);
    let (mut n, mut seven, mut apart) = ([0usize; 6], [0; 7], 0.0);
    let (mut right, mut w) = (Half::NEW, Voice::NEW);
    let bet = a.last().unwrap() == "bet";
    for r in d.chunks_exact(15) {
        let truth = features::heard(&r[..7], 0);
        damaged += 1;
        let heard = words(u64::from_le_bytes(r[7..].try_into().unwrap()));
        let lost = heard.is_none();
        if let Some(h) = heard {
            (b, damaged) = (half.read(&h, &mut seven), 0);
        } else if damaged > 3 {
            b[0] = NO_VOICE;
        }
        if bet {
            half.learn(&b, &mut v);
        } else {
            half.say(&b, &seven, &mut v);
        }
        right.learn(&truth, &mut w);
        v.speak();
        out.extend(v.out[..FRAME].iter().flat_map(|x| x.to_le_bytes()));
        if truth[0] < NO_VOICE {
            n[0] += 1;
            n[1] += lost as usize;
            let k = v.many.min(w.many);
            let far = |l: usize| (v.last[l].max(-20_000) as f64 - w.last[l].max(-20_000) as f64) * 6.0206 / 2_048.0;
            apart += ((1..=k).map(|l| far(l).powi(2)).sum::<f64>() / k as f64).sqrt().min(40.0);
            let first = b[..3] == truth[..3];
            n[2] += (!lost && !first) as usize;
            n[3] += (!lost && first && b[3..5] == truth[3..5]) as usize;
        }
    }
    println!("{} {} {} {} {:.3}", n[0], n[1], n[2], n[3], apart / n[0] as f64);
    if a.len() > 2 && a[2] != "bet" {
        std::fs::write(&a[2], out).unwrap();
    }
}
