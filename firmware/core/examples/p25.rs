//! What the radio makes of P25 signals, in real time: `p25 IN OUT`. IN has six bytes for each one of the modem's: 1 if it doesn't follow from the one before, the byte, and when it was ready, in 1/39
//! microseconds. OUT gets what the speaker plays, 8,000 samples a second of two bytes. With a third word, whatever it is, encryption isn't looked at.
use beowulf_core::memory::Memory;
use beowulf_core::p25::{group, Digital, Open, LOST, MIDDLE, SOUND};
use std::sync::atomic::{AtomicUsize, Ordering};

static PLAYED: AtomicUsize = AtomicUsize::new(0);

/// Nothing has to be read here.
struct None;
impl Memory for None {
    fn read(&mut self, _: u32, _: &mut [u8]) {}
    fn write(&mut self, _: u32, _: &[u8]) {}
    fn erase(&mut self, _: u32) {}
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let (mut p, mut out, mut now, mut open, mut groups) = (Digital::NEW, vec![], 0u64, 0, vec![]);
    for r in d[4..].chunks_exact(6) {
        let micros = u32::from_le_bytes(r[2..6].try_into().unwrap()) as u64 / 39;
        // The speaker goes on meanwhile.
        while now < micros * 8 / 1_000 {
            out.extend((((p.sound[now as usize % SOUND] as i32 - MIDDLE as i32) * 13).clamp(-32_768, 32_767) as i16).to_le_bytes());
            now += 1;
        }
        if r[0] != 0 {
            p.put(0, LOST);
        }
        p.put(r[1], micros as u32 & 0xFF_FFFF);
        if a.len() > 3 {
            p.open = Open::Clear;
        }
        PLAYED.store(now as usize % SOUND, Ordering::Relaxed);
        let calls = p.calls;
        p.work(|| PLAYED.load(Ordering::Relaxed));
        if p.calls != calls {
            groups.push(group(&mut None, &p.frames.field).0);
        }
        open += (p.open == Open::Clear) as usize;
    }
    eprintln!("{} pieces, network {:03X}, groups {:?}, in the clear {:.0}% of the time, {} bytes in all", p.pieces, p.frames.net, &groups[..groups.len().min(12)], 100.0 * open as f64 / (d.len() / 6) as f64, std::mem::size_of::<beowulf_core::p25::Kit>());
    std::fs::write(&a[2], out).unwrap();
}
