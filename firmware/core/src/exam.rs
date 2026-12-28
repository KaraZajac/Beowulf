//! The questions of the three ham exams as they lie in the memory chip, in a place of their own. 324 KB of text take 200 there: in each exam the pairs of letters that turn up most are one byte
//! each, and pairs of such pairs again. The radio unpacks one question at a time (`ui/quiz.rs`), and this file has both ends of it: the packer is only for tools and tests.

use crate::memory::{checksum, Memory, SECTOR};

/// Where they are, and how far they may go.
pub const EXAMS: u32 = 0x1B_0000;
pub const EXAMS_END: u32 = 0x1E_8000;
/// What it all begins with. Then how many exams there are, one byte, a checksum of what stands behind it, two bytes, and there a few words about each exam. The loader writes this sector last, so
/// nobody takes one half for the whole, and the checksum is for the moment in which the power goes just then.
pub const MARK: [u8; 5] = *b"BEOX\x01";
/// So many at most: they stand on one screen, and what one knows has a sector for each.
pub const MOST: u8 = 3;
const HEADS: u32 = 8;
const HEAD: usize = 40;
/// Each one begins with its pairs. Then three bytes for each question, and the questions.
pub const PAIRS: u32 = 0;
pub const LIST: u32 = PAIRS + 256;
/// The longest question, unpacked: its number, the question and four answers, each closed by a zero.
pub const LONGEST: usize = 736;

/// What there is to say about an exam.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Exam {
    pub at: u32,
    /// So many questions there are. None: it's not there.
    pub many: u16,
    /// The checksum of all that. It says which questions they are, so what one knew of others doesn't count.
    pub sum: u16,
    /// A line of the list has 16 bits for a question's place. From this question on it's 64 KB further back.
    pub far: u16,
    /// So many groups of questions there are, and an exam has one from each. So many right answers it takes.
    pub groups: u8,
    pub passes: u8,
    /// Its name, and from when to when its questions are asked. Zeros close them.
    pub name: [u8; 12],
    pub dates: [u8; 16],
}

impl Exam {
    pub const NONE: Exam = Exam { at: 0, many: 0, sum: 0, far: 0, groups: 0, passes: 0, name: [0; 12], dates: [0; 16] };
}

/// How many exams there are. 0 if there's something else in the chip, or only half of them.
#[cfg_attr(target_arch = "arm", link_section = ".extra7")]
pub fn exams<M: Memory>(m: &mut M) -> u8 {
    let mut b = [0; HEADS as usize + HEAD * MOST as usize];
    m.read(EXAMS, &mut b);
    let mut i = 0;
    while i < MARK.len() {
        if b[i] != MARK[i] {
            return 0;
        }
        i += 1;
    }
    let n = b[5].min(MOST);
    if n != b[5] || checksum(&b[HEADS as usize..HEADS as usize + HEAD * n as usize]) != two(&b, 6) {
        return 0;
    }
    n
}

#[cfg_attr(target_arch = "arm", link_section = ".extra7")]
fn two(b: &[u8], i: usize) -> u16 {
    b[i] as u16 | (b[i + 1] as u16) << 8
}

/// The n-th of them.
#[cfg_attr(target_arch = "arm", link_section = ".extra7")]
pub fn exam<M: Memory>(m: &mut M, n: u8) -> Exam {
    let mut b = [0; HEAD];
    m.read(EXAMS + HEADS + n as u32 * HEAD as u32, &mut b);
    let mut e = Exam { at: EXAMS + b[0] as u32 * SECTOR, many: two(&b, 4), sum: two(&b, 6), far: two(&b, 8), groups: b[1], passes: b[2], ..Exam::NONE };
    let mut i = 0;
    while i < e.dates.len() {
        if i < e.name.len() {
            e.name[i] = b[10 + i];
        }
        e.dates[i] = b[22 + i];
        i += 1;
    }
    e
}

/// A question's line in the list: where it is in the chip, which group it belongs to, and which answer is right.
#[cfg_attr(target_arch = "arm", link_section = ".extra7")]
pub fn entry<M: Memory>(m: &mut M, e: &Exam, q: u16) -> (u32, u8, u8) {
    let mut b = [0; 3];
    m.read(e.at + LIST + 3 * q as u32, &mut b);
    let at = b[0] as u32 | (b[1] as u32) << 8 | ((q >= e.far) as u32) << 16;
    (e.at + LIST + 3 * e.many as u32 + at, b[2] >> 2, b[2] & 3)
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
    use super::*;
    use std::sync::LazyLock;

    /// Their names, from when to when they're asked, how many groups there are, how many right answers it takes, and the questions.
    const FILES: [(&str, &str, u8, u8, &str); 3] = [
        ("Technician", "7/2026-6/2030", 35, 26, include_str!("../../exam/technician.txt")),
        ("General", "7/2023-6/2027", 35, 26, include_str!("../../exam/general.txt")),
        ("Extra", "7/2024-6/2028", 50, 37, include_str!("../../exam/extra.txt")),
    ];

    pub struct Question {
        pub id: &'static str,
        pub right: u8,
        /// The question, and four answers.
        pub text: [&'static str; 5],
    }

    pub struct Set {
        pub name: &'static str,
        pub dates: &'static str,
        pub groups: u8,
        pub passes: u8,
        /// The ones that need no drawing.
        pub questions: Vec<Question>,
    }

    pub static ALL: LazyLock<Vec<Set>> = LazyLock::new(|| FILES.iter().map(|&(name, dates, groups, passes, text)| Set { name, dates, groups, passes, questions: read(text) }).collect());

    fn read(text: &'static str) -> Vec<Question> {
        text.split("\n\n").map(|q| q.lines().filter(|l| !l.starts_with('#')).collect::<Vec<_>>()).filter(|q| !q.is_empty() && !q[0].ends_with('*')).map(|q| {
            let (id, right) = q[0].split_once(' ').unwrap();
            assert!(q.len() == 6 && q.iter().all(|l| l.is_ascii() && !l.is_empty()), "{id}");
            Question { id, right: b"ABCD".iter().position(|&c| c == right.as_bytes()[0]).unwrap() as u8, text: std::array::from_fn(|i| q[i + 1]) }
        }).collect()
    }

    /// Everything about all of them, as it lies in the chip: whole sectors, and the last two bytes are a checksum for the loader.
    pub static PACK: LazyLock<Vec<u8>> = LazyLock::new(|| {
        let mut b = MARK.to_vec();
        b.push(ALL.len() as u8);
        assert!(ALL.len() <= MOST as usize);
        b.resize(HEADS as usize + HEAD * ALL.len(), 0);
        for (i, set) in ALL.iter().enumerate() {
            b.resize(b.len().next_multiple_of(SECTOR as usize), 0xFF);
            let (block, far) = set.pack();
            let mut head = vec![u8::try_from(b.len() / SECTOR as usize).unwrap(), set.groups, set.passes, 0];
            for n in [set.questions.len() as u16, checksum(&block), far] {
                head.extend(n.to_le_bytes());
            }
            // Both keep a zero at their end.
            assert!(set.name.len() < 12 && set.dates.len() < 16);
            head.extend(set.name.bytes());
            head.resize(22, 0);
            head.extend(set.dates.bytes());
            b[HEADS as usize + HEAD * i..][..head.len()].copy_from_slice(&head);
            b.extend(block);
        }
        let sum = checksum(&b[HEADS as usize..HEADS as usize + HEAD * ALL.len()]).to_le_bytes();
        b[6..8].copy_from_slice(&sum);
        b.resize((b.len() + 2).next_multiple_of(SECTOR as usize), 0xFF);
        assert!(b.len() as u32 <= EXAMS_END - EXAMS, "the questions take {} bytes", b.len());
        let end = b.len() - 2;
        let sum = checksum(&b[..end]).to_be_bytes();
        b[end..].copy_from_slice(&sum);
        b
    });

    impl Set {
        /// Its pairs, its list and its questions, and from which question on their places take more than 16 bits.
        fn pack(&self) -> (Vec<u8>, u16) {
            let mut all: Vec<Vec<u8>> = self.questions.iter().map(|q| [&q.id[1..]].iter().chain(&q.text).flat_map(|t| t.bytes().chain([0])).collect()).collect();
            assert!(all.iter().all(|t| t.len() < LONGEST));
            let mut b = vec![];
            for code in 128..=255u8 {
                let mut many = vec![0u32; 0x1_0000];
                for t in &all {
                    for w in t.windows(2).filter(|w| w[0] != 0 && w[1] != 0) {
                        many[(w[0] as usize) << 8 | w[1] as usize] += 1;
                    }
                }
                // The most frequent one, and among equals always the same.
                let best = (many.iter().enumerate().max_by_key(|&(p, n)| (n, p)).unwrap().0 as u16).to_be_bytes();
                b.extend(best);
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
            let mut groups: Vec<&str> = self.questions.iter().map(|q| &q.id[..3]).collect();
            groups.dedup();
            assert_eq!(groups.len(), self.groups as usize);
            let (mut at, mut far) = (0, all.len() as u16);
            for (i, (q, t)) in self.questions.iter().zip(&all).enumerate() {
                if at >= 0x1_0000 {
                    far = far.min(i as u16);
                }
                b.extend((at as u16).to_le_bytes());
                b.push((groups.iter().position(|g| *g == &q.id[..3]).unwrap() as u8) << 2 | q.right);
                at += t.len();
            }
            assert!(at < 0x2_0000, "{}: {at} bytes of questions", self.name);
            b.extend(all.concat());
            (b, far)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::Chip;

    fn text(b: &[u8]) -> &str {
        std::str::from_utf8(b.split(|c| *c == 0).next().unwrap()).unwrap()
    }

    /// Every one of them comes out of the chip as it went in.
    #[test]
    fn all_questions_come_back() {
        let mut chip = Chip::blank();
        assert_eq!(exams(&mut chip), 0, "none in an empty chip");
        chip.bytes[EXAMS as usize..][..pack::PACK.len()].copy_from_slice(&pack::PACK);
        assert_eq!(exams(&mut chip), 3);
        for (n, set) in pack::ALL.iter().enumerate() {
            let e = exam(&mut chip, n as u8);
            assert_eq!((text(&e.name), text(&e.dates), e.groups, e.passes, e.many as usize), (set.name, set.dates, set.groups, set.passes, set.questions.len()));
            let mut pairs = [0; 256];
            chip.read(e.at + PAIRS, &mut pairs);
            let (mut groups, mut end) = (vec![0; set.groups as usize], 0);
            for (i, q) in set.questions.iter().enumerate() {
                let (from, group, right) = entry(&mut chip, &e, i as u16);
                assert!(from >= end, "{} isn't behind the one before", q.id);
                end = from;
                let mut b = [0; LONGEST];
                let long = unpack(&mut chip, from, &pairs, &mut b);
                let parts: Vec<&str> = std::str::from_utf8(&b[..long - 1]).unwrap().split('\0').collect();
                assert_eq!((parts[0], &parts[1..], right), (&q.id[1..], &q.text[..], q.right), "{}", q.id);
                // What one sees in front of the number is the first letter of the exam's name.
                assert_eq!((q.id.as_bytes()[0], &q.id[1..]), (e.name[0], parts[0]));
                groups[group as usize] += 1;
            }
            assert!(groups.iter().all(|&g| g >= 2), "{}: {groups:?}", set.name);
            // The checksum is the one of all it has, up to the next one or the end.
            let mut whole = vec![0; (end - e.at) as usize];
            chip.read(e.at, &mut whole);
            let last = &pack::PACK[(end - EXAMS) as usize..];
            let mut zeros = 0;
            whole.extend(last.iter().take_while(|&&c| { zeros += (c == 0) as u32; zeros < 6 }));
            whole.push(0);
            assert_eq!(checksum(&whole), e.sum, "{}", set.name);
        }
        assert_eq!(pack::ALL.iter().map(|s| s.questions.len()).collect::<Vec<_>>(), [397, 418, 571]);
        assert!((200_000..=EXAMS_END - EXAMS).contains(&(pack::PACK.len() as u32)), "{} bytes", pack::PACK.len());
    }

    /// Who has practiced with 0.4.0 keeps what they know: it's the same checksum as there.
    #[test]
    fn the_technician_questions_are_the_ones_of_0_4_0() {
        let mut chip = Chip::blank();
        chip.bytes[EXAMS as usize..][..pack::PACK.len()].copy_from_slice(&pack::PACK);
        assert_eq!(exam(&mut chip, 0).sum, 0xB2BD);
    }

    /// Something else in its place, or half of it: there are none.
    #[test]
    fn only_a_whole_one_counts() {
        let mut chip = Chip::blank();
        chip.bytes[EXAMS as usize..][..pack::PACK.len()].copy_from_slice(&pack::PACK);
        for i in 0..MARK.len() {
            chip.bytes[EXAMS as usize + i] ^= 1;
            assert_eq!(exams(&mut chip), 0, "byte {i}");
            chip.bytes[EXAMS as usize + i] ^= 1;
        }
        chip.bytes[EXAMS as usize + MARK.len()] = MOST + 1;
        assert_eq!(exams(&mut chip), 0);
        // The power goes while its first sector is written, which comes last: everything up to some byte is there, and nothing behind it.
        for cut in 0..(HEADS as usize + HEAD * 3) {
            chip.bytes[EXAMS as usize..][..SECTOR as usize].fill(0xFF);
            chip.bytes[EXAMS as usize..][..cut].copy_from_slice(&pack::PACK[..cut]);
            assert_eq!(exams(&mut chip), if pack::PACK[cut..HEADS as usize + HEAD * 3].iter().all(|b| *b == 0xFF) { 3 } else { 0 }, "after {cut} bytes");
        }
    }

    /// Whatever stands where a question should be: it ends, and stays in its room.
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
            chip.read(EXAMS + 256 * i, &mut pairs);
            assert!(unpack(&mut chip, EXAMS + 777 * i, &pairs, &mut [0; LONGEST]) <= LONGEST);
        }
        // A pair that's made of itself.
        for (i, p) in pairs.iter_mut().enumerate() {
            *p = 128 + (i / 2) as u8;
        }
        assert!(unpack(&mut chip, EXAMS, &pairs, &mut [0; LONGEST]) <= LONGEST);
    }
}
