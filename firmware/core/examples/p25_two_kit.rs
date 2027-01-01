//! Phase 2 as the radio's slow interrupt does it (`two::Two::work`), with bytes as `emu/p25-two.bytes` has them and a speaker that plays 8,000 samples a second: `p25_two_kit IN`. For studies.
use beowulf_core::p25::two::{Two, SOUND};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let n = u32::from_le_bytes(d[4..8].try_into().unwrap()) as usize;
    let mut two = Box::new(Two::NEW);
    let mut left: u32;
    let (mut first, mut shown) = (None, (0, 0, 9));
    for (i, r) in d[12..12 + 6 * n].chunks_exact(6).enumerate() {
        let at = u32::from_le_bytes(r[2..6].try_into().unwrap());
        // The interrupt hands over microseconds, and the file has 39ths of them.
        let micros = at / 39;
        let t0 = *first.get_or_insert(micros);
        let played = ((micros - t0) as u64 * 8 / 1000) as usize;
        left = (SOUND - played % SOUND) as u32;
        two.put(r[0], micros & 0xFF_FFFF);
        // A number that stands still, in place of the timer's.
        unsafe { two.work(&left as *const u32) };
        let now = (two.pieces, two.heads, two.open as u8);
        if now != shown {
            if i % 50 == 0 || now.2 != shown.2 {
                println!("{:6} ms: pieces {} heads {} open {}", (micros - t0) / 1000, now.0, now.1, now.2);
            }
            shown = now;
        }
    }
    println!("end: pieces {} heads {} open {}", two.pieces, two.heads, two.open as u8);
}
