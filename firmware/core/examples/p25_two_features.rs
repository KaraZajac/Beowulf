//! What the net of Phase 2's voice sees, for `tools/p25_two_net.py`: `p25_two_features IN OUT`. IN has seven bytes for each piece of voice, its 49 bits as the coder made them. For each piece OUT gets a
//! byte that says whether it's worth learning from, and then what the net sees for the right answer and for the other one (33 numbers of two bytes each). The voice goes on with the right answers.
use beowulf_core::p25::two::half::{Half, IN, NO_VOICE};
use beowulf_core::p25::voice::Voice;

/// Where each of the nine numbers is among the coder's 49 bits.
static WHERE: [&[usize]; 9] = [&[0, 1, 2, 3, 37, 38, 39], &[4, 5, 6, 7, 35], &[8, 9, 10, 11, 36], &[12, 13, 14, 15, 16, 17, 18, 19, 40], &[20, 21, 22, 23, 41, 42, 43], &[24, 25, 26, 27, 44], &[28, 29, 30, 45], &[31, 32, 33, 46], &[34, 47, 48]];

/// The nine numbers as the radio hears them, the right answer to the open question and the other one.
pub fn heard(f: &[u8]) -> ([u16; 9], [u16; 9]) {
    let bit = |i: usize| (f[i / 8] >> (7 - i % 8) & 1) as u16;
    let b: Vec<u16> = WHERE.iter().map(|w| w.iter().fold(0, |v, &i| v << 1 | bit(i))).collect();
    let h = [b[0] & 0x78, b[1] & 0x1E, b[2] & 0x1E, b[3] & 0x1FE, b[4] & 0x78, b[5] & 0x1E, b[6] & 0x0E, 0, 0];
    let u1 = ((h[3] << 3 | h[4] >> 3) ^ 0xC75) as u16;
    let mut o = h;
    (o[3], o[4]) = (u1 >> 3 & 0x1FE, u1 << 3 & 0x78);
    (h, o)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let (mut half, mut v, mut out, mut since) = (Half::NEW, Voice::NEW, vec![], 0);
    let (mut x, mut y) = ([0i16; IN], [0i16; IN]);
    for f in d.chunks_exact(7) {
        let (h, o) = heard(f);
        if h[0] >= NO_VOICE {
            half.learn(&h, &mut v);
            since = 0;
            continue;
        }
        half.features(&h, &mut x);
        half.features(&o, &mut y);
        // Not right at the beginning, and not when it's quiet: the gain, in 256ths.
        out.push((since > 3 && x[21] > 3 * 64) as u8);
        out.extend(x.iter().chain(y.iter()).flat_map(|v| v.to_le_bytes()));
        half.learn(&h, &mut v);
        since += 1;
    }
    std::fs::write(&a[2], out).unwrap();
}
