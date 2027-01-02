//! How far off is the radio when it works out where it is? Takes made-up places from `tools/position.py`, lets the radio's own search (`position.rs`) find each one, and says how far off it was.
//!
//!     cargo run --release --features picture --example position -- FILE [LISTS]
//!
//! Of up to 40 places it also says each one's own. For each place the file has 8 bytes for where it is (two floats: degrees north, degrees east), 206 for how strong every 100 kHz from 87.5 MHz on came in, and 7 for the weather channels (dBm and 200; 80 is nobody). A fourth of the
//! places each are in the open, among hills, in a house, and beside a computer.

use beowulf_core::lists::AT;
use beowulf_core::memory::{Chip, Memory};
use beowulf_core::position::{Found, Search, STEPS};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

const LONG: usize = 8 + 206 + 7;

/// Counts what's read, as it takes the radio's time: a byte 2.3 microseconds, and four more bytes for every question.
struct Counting<'a>(&'a mut Chip, u64);
impl Memory for Counting<'_> {
    fn read(&mut self, at: u32, to: &mut [u8]) {
        self.1 += to.len() as u64 + 4;
        self.0.read(at, to);
    }
    fn write(&mut self, _: u32, _: &[u8]) {}
    fn erase(&mut self, _: u32) {}
}

fn miles(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (y, x) = ((a.0 - b.0) * 69.09, (a.1 - b.1) * 69.09 * ((a.0 + b.0) / 2.0).to_radians().cos());
    y.hypot(x)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let places = std::fs::read(args.next().expect("which file?")).unwrap();
    let pack = std::fs::read(args.next().unwrap_or("../lists/us.pack".into())).unwrap();
    let many = places.len() / LONG;
    let (next, bytes, pieces, rough) = (AtomicUsize::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0));
    let results: Mutex<Vec<(usize, f64, Found)>> = Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                let mut chip = Chip::blank();
                chip.bytes[AT as usize..][..pack.len()].copy_from_slice(&pack);
                loop {
                    let n = next.fetch_add(1, Ordering::Relaxed);
                    if n >= many {
                        break;
                    }
                    let p = &places[n * LONG..][..LONG];
                    let here = |i: usize| f32::from_le_bytes(p[i..i + 4].try_into().unwrap()) as f64;
                    let mut search = Search::NEW;
                    search.dial[..STEPS].copy_from_slice(&p[8 + 3..][..STEPS]);
                    for i in 0..7 {
                        search.weather[i] = (p[214 + i] as i16 - 200) as i8;
                    }
                    let mut m = Counting(&mut chip, 0);
                    let mut work = 1;
                    while !search.work(&mut m) {
                        work += 1;
                        if work == 492 {
                            rough.fetch_add(m.1, Ordering::Relaxed);
                        }
                    }
                    let f = search.found(&mut m);
                    bytes.fetch_add(m.1, Ordering::Relaxed);
                    pieces.fetch_add(work, Ordering::Relaxed);
                    results.lock().unwrap().push((n, miles((here(0), here(4)), (17.0 + f.at.y as f64 / 256.0, -181.0 + f.at.x as f64 / 256.0)), f));
                }
            });
        }
    });
    let mut all = results.into_inner().unwrap();
    all.sort_by_key(|r| r.0);
    println!("{many} places, each {} KB read in {} pieces of work, {} KB of that in the rough round", bytes.into_inner() / many as u64 / 1_000, pieces.into_inner() / many as u64, rough.into_inner() / many as u64 / 1_000);
    if many <= 40 {
        for (n, off, f) in &all {
            println!("{:2}: {off:5.1} miles off, give or take {:2}, {}", n + 1, f.miles, if f.sure { "sure" } else { "not sure" });
        }
    }
    for (k, name) in ["in the open", "among hills", "in a house", "beside a computer"].into_iter().enumerate() {
        let mine: Vec<_> = all.iter().filter(|r| r.0 * 4 / many == k).collect();
        if mine.is_empty() {
            continue;
        }
        let sorted = |sure: bool| {
            let mut v: Vec<f64> = mine.iter().filter(|r| !sure || r.2.sure).map(|r| r.1).collect();
            v.sort_by(f64::total_cmp);
            v
        };
        let (e, s) = (sorted(false), sorted(true));
        let at = |v: &[f64], percent: usize| v.get(v.len() * percent / 100).copied().unwrap_or(0.0);
        let far = |v: &[f64]| v.iter().filter(|&&d| d > 60.0).count() as f64 * 100.0 / v.len().max(1) as f64;
        let within = mine.iter().filter(|r| r.2.sure && r.1 <= r.2.miles as f64).count() * 100 / s.len().max(1);
        println!(
            "{name:18} half within {:5.1} miles, two thirds {:5.1}, nine of ten {:6.1}, farther than 60: {:4.1}% | sure: {:3}%, and then half within {:4.1}, nine of ten {:5.1}, farther than 60: {:.1}%, and in {within}% no farther than it says",
            at(&e, 50), at(&e, 67), at(&e, 90), far(&e), s.len() * 100 / e.len(), at(&s, 50), at(&s, 90), far(&s)
        );
    }
}
