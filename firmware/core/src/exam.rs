//! The questions of the ham exam as they lie in the memory chip, behind the languages. 88 KB of text take 48 there: the pairs of letters that turn up most are one byte each, and pairs of such
//! pairs again. The radio unpacks one question at a time (`ui/quiz.rs`), and this file has both ends of it: the packer is only for tools and tests.

use crate::letters::LANGUAGES;
use crate::memory::Memory;

/// What it begins with. Then how many questions there are and a checksum of all that follows, two bytes each: the pairs, three bytes for each question, and the questions.
pub const MARK: [u8; 4] = *b"EXAM";
pub const PAIRS: u32 = 8;
pub const LIST: u32 = PAIRS + 256;
/// The first sector of the languages says which sector the questions begin with, counted from there, or 0 or 255: there are none.
pub const WHERE: u32 = LANGUAGES + 7;
/// So many groups of questions there are, and an exam has one from each. So many right answers it takes.
pub const GROUPS: u8 = 35;
pub const PASSES: u8 = 26;
/// The longest one, unpacked: its number, the question and four answers, each closed by a zero.
pub const LONGEST: usize = 600;

/// Where the questions are, how many, and their checksum. How many is 0 if there are none.
#[cfg_attr(target_arch = "arm", link_section = ".extra7")]
pub fn find<M: Memory>(m: &mut M) -> (u32, u16, u16) {
    let mut b = [0; 8];
    m.read(WHERE, &mut b[..1]);
    let at = LANGUAGES + b[0] as u32 * crate::memory::SECTOR;
    if b[0] == 0 || b[0] > 63 {
        return (0, 0, 0);
    }
    m.read(at, &mut b);
    if b[0] != MARK[0] || b[1] != MARK[1] || b[2] != MARK[2] || b[3] != MARK[3] {
        return (0, 0, 0);
    }
    (at, b[4] as u16 | (b[5] as u16) << 8, b[6] as u16 | (b[7] as u16) << 8)
}

/// A question's line in the list: where it is behind the list, which group it belongs to, and which answer is right.
#[cfg_attr(target_arch = "arm", link_section = ".extra7")]
pub fn entry<M: Memory>(m: &mut M, at: u32, q: u16) -> (u16, u8, u8) {
    let mut b = [0; 3];
    m.read(at + LIST + 3 * q as u32, &mut b);
    (b[0] as u16 | (b[1] as u16) << 8, b[2] >> 2, b[2] & 3)
}

/// Unpacks a question. `pairs` are the ones from the chip. Returns how long it is.
#[cfg_attr(target_arch = "arm", link_section = ".extra7")]
pub fn unpack<M: Memory>(m: &mut M, mut from: u32, pairs: &[u8; 256], to: &mut [u8; LONGEST]) -> usize {
    // A pair of pairs waits here for its second half.
    let mut waits = [0u8; 12];
    let (mut n, mut parts, mut some) = (0, 0, [0u8; 32]);
    let mut have = some.len();
    // Pairs that are made of each other would never end. Nothing in the chip has them, unless it's something else altogether.
    let mut steps = 0;
    while parts < 6 && n < LONGEST && steps < 5_000 {
        if have == some.len() {
            m.read(from, &mut some);
            from += some.len() as u32;
            have = 0;
        }
        waits[0] = some[have];
        have += 1;
        let mut left = 1;
        while left > 0 && n < LONGEST && steps < 5_000 {
            steps += 1;
            left -= 1;
            let c = waits[left];
            if c < 128 {
                to[n] = c;
                n += 1;
                parts += (c == 0) as u8;
            } else if left + 2 <= waits.len() {
                let k = 2 * (c as usize - 128);
                waits[left] = pairs[k + 1];
                waits[left + 1] = pairs[k];
                left += 2;
            }
        }
    }
    n
}

#[cfg(any(test, feature = "picture"))]
pub mod pack {
    use std::collections::HashMap;
    use std::sync::LazyLock;

    const TEXT: &str = include_str!("../../exam/technician.txt");

    pub struct Question {
        pub id: &'static str,
        pub right: u8,
        /// The question, and four answers.
        pub text: [&'static str; 5],
    }

    /// The ones that need no drawing.
    pub static ALL: LazyLock<Vec<Question>> = LazyLock::new(|| {
        TEXT.split("\n\n").map(|q| q.lines().filter(|l| !l.starts_with('#')).collect::<Vec<_>>()).filter(|q| !q.is_empty() && !q[0].ends_with('*')).map(|q| {
            let (id, right) = q[0].split_once(' ').unwrap();
            assert!(q.len() == 6 && q.iter().all(|l| l.is_ascii() && !l.is_empty()), "{id}");
            Question { id, right: b"ABCD".iter().position(|&c| c == right.as_bytes()[0]).unwrap() as u8, text: std::array::from_fn(|i| q[i + 1]) }
        }).collect()
    });

    /// Everything about them, as it lies in the chip.
    pub static PACK: LazyLock<Vec<u8>> = LazyLock::new(|| {
        let mut all: Vec<Vec<u8>> = ALL.iter().map(|q| [&q.id[1..]].iter().chain(&q.text).flat_map(|t| t.bytes().chain([0])).collect()).collect();
        assert!(all.iter().all(|t| t.len() < super::LONGEST));
        let mut pairs = vec![];
        for code in 128..=255u8 {
            let mut many: HashMap<[u8; 2], u32> = HashMap::new();
            for t in &all {
                for w in t.windows(2).filter(|w| w[0] != 0 && w[1] != 0) {
                    *many.entry([w[0], w[1]]).or_default() += 1;
                }
            }
            // The most frequent one, and among equals always the same.
            let best = many.into_iter().max_by_key(|&(p, n)| (n, p)).unwrap().0;
            pairs.extend(best);
            for t in &mut all {
                let (mut out, mut i) = (Vec::with_capacity(t.len()), 0);
                while i < t.len() {
                    if t[i..].starts_with(&best) {
                        out.push(code);
                        i += 2;
                    } else {
                        out.push(t[i]);
                        i += 1;
                    }
                }
                *t = out;
            }
        }
        let mut groups: Vec<&str> = ALL.iter().map(|q| &q.id[..3]).collect();
        groups.dedup();
        assert_eq!(groups.len(), super::GROUPS as usize);
        let (mut rest, mut at) = (pairs, 0u16);
        for (q, t) in ALL.iter().zip(&all) {
            rest.extend(at.to_le_bytes());
            rest.push((groups.iter().position(|g| *g == &q.id[..3]).unwrap() as u8) << 2 | q.right);
            at += t.len() as u16;
        }
        rest.extend(all.concat());
        let mut b = super::MARK.to_vec();
        b.extend((ALL.len() as u16).to_le_bytes());
        b.extend(crate::memory::checksum(&rest).to_le_bytes());
        b.extend(rest);
        b
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::Chip;
    use crate::tongues;

    /// Every one of them comes out of the chip as it went in.
    #[test]
    fn all_questions_come_back() {
        let mut chip = Chip::blank();
        assert_eq!(find(&mut chip).1, 0, "none in an empty chip");
        chip.bytes[LANGUAGES as usize..][..tongues::PACK.len()].copy_from_slice(&tongues::PACK);
        let (at, n, sum) = find(&mut chip);
        assert_eq!((n as usize, sum), (pack::ALL.len(), crate::memory::checksum(&pack::PACK[8..])));
        assert_eq!(n, 397);
        let mut pairs = [0; 256];
        chip.read(at + PAIRS, &mut pairs);
        let mut groups = vec![0; GROUPS as usize];
        for (i, q) in pack::ALL.iter().enumerate() {
            let (from, group, right) = entry(&mut chip, at, i as u16);
            let mut b = [0; LONGEST];
            let long = unpack(&mut chip, at + LIST + 3 * n as u32 + from as u32, &pairs, &mut b);
            let parts: Vec<&str> = std::str::from_utf8(&b[..long - 1]).unwrap().split('\0').collect();
            assert_eq!((parts[0], &parts[1..], right), (&q.id[1..], &q.text[..], q.right), "{}", q.id);
            groups[group as usize] += 1;
        }
        assert!(groups.iter().all(|&g| g >= 2), "{groups:?}");
        assert!(pack::PACK.len() < 53_000, "{} bytes", pack::PACK.len());
    }

    /// Something else in its place, or half of it: it ends, and stays in its room.
    #[test]
    fn nonsense_ends() {
        let mut x = 7u32;
        let mut chip = Chip::blank();
        for b in chip.bytes.iter_mut() {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *b = (x >> 24) as u8;
        }
        let mut pairs = [0; 256];
        for i in 0..200 {
            chip.read(LANGUAGES + 256 * i, &mut pairs);
            assert!(unpack(&mut chip, LANGUAGES + 777 * i, &pairs, &mut [0; LONGEST]) <= LONGEST);
        }
        // A pair that's made of itself.
        for (i, p) in pairs.iter_mut().enumerate() {
            *p = 128 + (i / 2) as u8;
        }
        assert!(unpack(&mut chip, LANGUAGES, &pairs, &mut [0; LONGEST]) <= LONGEST);
    }
}
