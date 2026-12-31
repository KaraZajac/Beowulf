//! What the net of Phase 2's voice sees, for `tools/p25_two_net.py`: `p25_two_features IN OUT`. IN has 15 bytes for each piece of voice: its 49 bits as the coder made them, in seven, and in eight more what the slots make of
//! what's heard of it, with signs that are wrong, too. For each piece OUT gets a byte that says whether it's worth learning from, and then 33 numbers of two bytes each, four times: what the net sees for the right
//! answer, for the other one to the open question, and for both if one of the signs were the other way round. The voice goes on as it does in the radio, with whatever the net says now.
use beowulf_core::p25::two::half::{Half, IN, NO_VOICE};
use beowulf_core::p25::vcw::{turned, words, OPEN};
use beowulf_core::p25::voice::Voice;

/// Where each of the nine numbers is among the coder's 49 bits.
static WHERE: [&[usize]; 9] = [&[0, 1, 2, 3, 37, 38, 39], &[4, 5, 6, 7, 35], &[8, 9, 10, 11, 36], &[12, 13, 14, 15, 16, 17, 18, 19, 40], &[20, 21, 22, 23, 41, 42, 43], &[24, 25, 26, 27, 44], &[28, 29, 30, 45], &[31, 32, 33, 46], &[34, 47, 48]];

/// The nine numbers as the radio hears them, if the second word is changed by `by`.
pub fn heard(f: &[u8], by: u16) -> [u16; 9] {
    let bit = |i: usize| (f[i / 8] >> (7 - i % 8) & 1) as u16;
    let b: Vec<u16> = WHERE.iter().map(|w| w.iter().fold(0, |v, &i| v << 1 | bit(i))).collect();
    let u1 = (b[3] & 0x1FE) << 3 | b[4] >> 3 & 0xF;
    let u1 = u1 ^ by;
    [b[0] & 0x78, b[1] & 0x1E, b[2] & 0x1E, u1 >> 3 & 0x1FE, u1 << 3 & 0x78, b[5] & 0x1E, b[6] & 0x0E, 0, 0]
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    let (mut half, mut v, mut out, mut since) = (Half::NEW, Voice::NEW, vec![], 0);
    let (mut b, mut seven, mut damaged) = ([0; 9], [0; 7], 0);
    for (n, r) in d.chunks_exact(15).enumerate() {
        let right = heard(r, 0);
        if right[0] < NO_VOICE {
            let j = (n * 7 % 11) as u32;
            let mut x = [[0i16; IN]; 4];
            for (x, by) in x.iter_mut().zip([0, OPEN, turned(j), turned(j) ^ OPEN]) {
                half.features(&heard(r, by), x);
            }
            // Not right at the beginning, and not when it's quiet: the gain, in 256ths.
            out.push((since > 3 && x[0][21] > 3 * 64) as u8);
            out.extend(x.iter().flatten().flat_map(|v| v.to_le_bytes()));
            since += 1;
        } else {
            since = 0;
        }
        damaged += 1;
        if let Some(h) = words(u64::from_le_bytes(r[7..].try_into().unwrap())) {
            (b, damaged) = (half.read(&h, &mut seven), 0);
        } else if damaged > 3 {
            b[0] = NO_VOICE;
        }
        half.say(&b, &seven, &mut v);
    }
    std::fs::write(&a[2], out).unwrap();
}
