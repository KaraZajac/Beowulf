//! The cable to a computer: what it may ask, and what it may write into the memory chip.
//!
//! Two languages are spoken. Beowulf's own has checksums and is for its loader. The other one is the factory firmware's, so that CHIRP can read
//! and write the owner's channels as on any other Baofeng. In both the computer asks and the radio answers.
//!
//! A frame of ours, numbers with the high byte first: `A6`, what to do, a number (2 bytes), how many bytes of data (2), the data, and a checksum of
//! everything after the `A6` (2). The answer looks the same.

use crate::exam::{EXAMS, EXAMS_END};
use crate::extra::{APPS, APPS_END};
use crate::letters::{LANGUAGES, LANGUAGES_END};
use crate::memory::{checksum, Memory, CHANNELS, SECTOR};
use crate::within;

/// The most data in one frame.
pub const MOST: usize = 1_024;
/// The largest frame.
pub const FRAME: usize = MOST + 8;
const MARK: u8 = 0xA6;
/// Addresses in the memory chip count in steps of 64 bytes.
const STEP: u32 = 64;
const CHIP: u32 = 0x20_0000;

// What the computer can ask for.
/// Who are you?
pub const HELLO: u8 = b'H';
/// CRC-32 of the first so many KB of the program itself.
pub const PROGRAM: u8 = b'F';
/// So many bytes from an address.
pub const READ: u8 = b'R';
/// CRC-32 of so many sectors, from the one at an address on.
pub const CHECK: u8 = b'C';
/// Data for an address, within one sector.
pub const WRITE: u8 = b'W';
/// How far the work is, in percent, for the screen.
pub const PERCENT: u8 = b'P';
/// Press a key: 0 to 9, then * # green red up down orange blue lime and the two side keys. 256 more holds it.
pub const KEY: u8 = b'K';
/// Paint the screen anew and send a copy. After the answer come rectangles without a frame: x, y, width and height, then runs of dots, how many (1 to 255) and
/// their colour, until it's full. 255 instead of an x is the end, and after that the sum of all these bytes before it (2).
/// While the radio transmits there's no answer: each picture takes half a second, and whoever lets go of the talk button would be on the air for longer.
pub const SCREEN: u8 = b'S';
/// One of the radio chip's 128 registers (2 bytes), or, with 128 for a number, the battery as it's measured.
pub const GAUGE: u8 = b'G';
/// That was all. Everything is in the chip, and the radio starts anew.
pub const END: u8 = b'E';
/// The answer when something is wrong, with one of these as its data.
pub const NO: u8 = b'!';
pub const GARBLED: u8 = 1;
pub const NOT_ALLOWED: u8 = 2;
/// The memory chip didn't take what was written.
pub const NOT_TAKEN: u8 = 3;

/// The parts of the memory chip a computer may write: the owner's channels, then the lists, the words with the large letters, and behind them police, fire and towns, the languages, and the questions of
/// the license exams. Never the factory's calibration or its settings, nor what Beowulf itself keeps. Until 0.8.1 the factory's start picture and its voice were left alone, too, where police and fire are now.
pub const LISTS: core::ops::Range<u32> = 0x1_0000..crate::around::END;
pub const TONGUES: core::ops::Range<u32> = LANGUAGES..LANGUAGES_END;
pub const QUESTIONS: core::ops::Range<u32> = EXAMS..EXAMS_END;
pub const PARTS: core::ops::Range<u32> = APPS..APPS_END;

pub fn may_write(at: u32, n: u32) -> bool {
    at + n <= CHANNELS || at >= LISTS.start && at + n <= LISTS.end || at >= TONGUES.start && at + n <= TONGUES.end || at >= QUESTIONS.start && at + n <= QUESTIONS.end || at >= PARTS.start && at + n <= PARTS.end
}

/// The sectors of the chip those are in. What else is in the last sector of the channels is put back as it was.
pub fn may_erase(at: u32) -> bool {
    at < CHANNELS.next_multiple_of(SECTOR) || LISTS.contains(&at) || TONGUES.contains(&at) || QUESTIONS.contains(&at) || PARTS.contains(&at)
}

/// The factory's greeting, as CHIRP sends it for this radio, and the ones after it with the number of bytes they're answered with.
const FACTORY: &[u8; 16] = b"PROGRAMBFNORMALU";
const OK: u8 = 6;
/// The factory's veil: a byte is changed with one of these four, unless one of the two would look special.
const VEIL: [u8; 4] = *b"CO 7";

/// What came in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Got {
    /// Nothing complete yet.
    Nothing,
    /// A frame, with so many bytes of data. It stays in the buffer until the next byte.
    Frame(usize),
    /// One that was damaged on the way.
    Garbled,
    /// The factory's greeting.
    Factory,
}

/// Puts frames together from bytes.
#[derive(Clone, Copy)]
pub struct Reader {
    n: usize,
    greeting: u8,
}

impl Reader {
    pub const NEW: Reader = Reader { n: 0, greeting: 0 };

    pub fn feed(&mut self, buf: &mut [u8], b: u8) -> Got {
        if self.n == 0 && b != MARK {
            let k = self.greeting as usize;
            self.greeting = if b == FACTORY[k % 16] { self.greeting + 1 } else { (b == FACTORY[0]) as u8 };
            if self.greeting == 16 {
                self.greeting = 0;
                return Got::Factory;
            }
            return Got::Nothing;
        }
        buf[self.n] = b;
        self.n += 1;
        if self.n < 6 {
            return Got::Nothing;
        }
        let data = u16::from_be_bytes([buf[4], buf[5]]) as usize;
        if data + 8 > buf.len() {
            // Too long to be meant for us.
            self.n = 0;
        } else if self.n == data + 8 {
            self.n = 0;
            let sum = u16::from_be_bytes([buf[data + 6], buf[data + 7]]);
            return if checksum(&buf[1..data + 6]) == sum { Got::Frame(data) } else { Got::Garbled };
        }
        Got::Nothing
    }

    /// The computer has fallen silent in the middle of something: what comes next is a new frame.
    pub fn silence(&mut self) {
        self.n = 0;
    }
}

/// Makes an answer of a buffer that has its data in place, and says how long it is.
pub fn seal(buf: &mut [u8], what: u8, data: usize) -> usize {
    buf[0] = MARK;
    buf[1] = what;
    buf[4..6].copy_from_slice(&(data as u16).to_be_bytes());
    let sum = checksum(&buf[1..data + 6]);
    buf[data + 6..data + 8].copy_from_slice(&sum.to_be_bytes());
    data + 8
}

/// The usual CRC-32, as zip files have it. Begin with 0; a piece can follow a piece.
pub fn crc32(before: u32, b: &[u8]) -> u32 {
    let mut crc = !before;
    for &x in b {
        crc ^= x as u32;
        for _ in 0..8 {
            crc = crc >> 1 ^ if crc & 1 != 0 { 0xEDB8_8320 } else { 0 };
        }
    }
    !crc
}

/// What the computer writes, one sector of the chip at a time. A sector is put together here first and goes to the chip as a whole, so the time in
/// which a power cut can hurt is short, and a sector that doesn't change isn't worn.
pub struct Desk {
    sector: [u8; SECTOR as usize],
    /// Where it belongs, if there's one.
    at: Option<u32>,
    changed: bool,
}

impl Desk {
    pub const EMPTY: Desk = Desk { sector: [0; SECTOR as usize], at: None, changed: false };

    /// Brings the sector to the chip. False: the chip didn't take it.
    pub fn flush<M: Memory>(&mut self, m: &mut M) -> bool {
        let Some(at) = self.at.filter(|_| core::mem::take(&mut self.changed)) else { return true };
        m.erase(at);
        m.write(at, &self.sector);
        let mut b = [0; 64];
        self.sector.chunks_exact(64).zip((at..).step_by(64)).all(|(want, at)| {
            m.read(at, &mut b);
            want == b
        })
    }

    /// One of the numbers above if it doesn't work.
    fn put<M: Memory>(&mut self, m: &mut M, at: u32, data: &[u8]) -> Result<(), u8> {
        let (start, from) = (at / SECTOR * SECTOR, (at % SECTOR) as usize);
        if !may_write(at, data.len() as u32) || from + data.len() > self.sector.len() {
            return Err(NOT_ALLOWED);
        }
        if self.at != Some(start) {
            if !self.flush(m) {
                return Err(NOT_TAKEN);
            }
            self.at = Some(start);
            m.read(start, &mut self.sector);
        }
        let to = &mut self.sector[from..from + data.len()];
        self.changed |= to != data;
        to.copy_from_slice(data);
        Ok(())
    }

    /// Answers a frame that has to do with the memory chip, in place. Returns the length of the whole answer.
    pub fn answer<M: Memory>(&mut self, m: &mut M, buf: &mut [u8; FRAME], data: usize) -> usize {
        let at = u16::from_be_bytes([buf[2], buf[3]]) as u32 * STEP;
        let n = match self.act(m, buf, at, data) {
            Ok(n) => n,
            Err(why) => {
                buf[6] = why;
                return seal(buf, NO, 1);
            }
        };
        let what = buf[1];
        seal(buf, what, n)
    }

    fn act<M: Memory>(&mut self, m: &mut M, buf: &mut [u8; FRAME], at: u32, data: usize) -> Result<usize, u8> {
        let what = buf[1];
        let room = &mut buf[6..6 + MOST];
        if what == WRITE {
            return self.put(m, at, &room[..data]).map(|_| 0);
        }
        // Whatever is asked now, it's about what the chip has.
        if !self.flush(m) {
            return Err(NOT_TAKEN);
        }
        let n = u16::from_be_bytes([room[0], room[1]]) as usize;
        match what {
            READ if data == 2 && within(n, 1, MOST) && at + n as u32 <= CHIP => {
                m.read(at, &mut room[..n]);
                Ok(n)
            }
            CHECK if data == 2 && within(n, 1, MOST / 4) && at % SECTOR == 0 && at + n as u32 * SECTOR <= CHIP => {
                for (i, sum) in room[..n * 4].chunks_exact_mut(4).enumerate() {
                    let (mut crc, mut b) = (0, [0; 64]);
                    for k in 0..SECTOR / 64 {
                        m.read(at + i as u32 * SECTOR + k * 64, &mut b);
                        crc = crc32(crc, &b);
                    }
                    sum.copy_from_slice(&crc.to_be_bytes());
                }
                Ok(n * 4)
            }
            END => Ok(0),
            _ => Err(NOT_ALLOWED),
        }
    }

    /// The factory's language: bytes come in one by one, `n` of them are in the buffer already. Returns how many are in there now, and how long the
    /// answer is that's to be sent from its beginning.
    pub fn factory<M: Memory>(&mut self, m: &mut M, buf: &mut [u8; FRAME], n: usize, b: u8) -> (usize, usize) {
        buf[n] = b;
        let n = n + 1;
        // The rest of the greeting, then reading and writing.
        let whole = match buf[0] {
            b'F' | b'M' => 1,
            b'S' => 25,
            b'R' => 4,
            b'W' if n < 4 => 4,
            b'W' => 4 + buf[3] as usize,
            _ => return (0, 0),
        };
        if n < whole {
            return (n, 0);
        }
        let (at, len) = (u16::from_be_bytes([buf[1], buf[2]]) as u32, buf[3] as usize);
        let answer = match buf[0] {
            // Nobody has written down what these two mean, and CHIRP doesn't look at them.
            b'F' => 16,
            b'M' => 15,
            b'R' => {
                self.flush(m);
                m.read(at, &mut buf[4..4 + len]);
                veil(&mut buf[4..4 + len]);
                return (0, 4 + len);
            }
            b'W' => {
                veil(&mut buf[4..4 + len]);
                // Settings of the factory's come along, too: Beowulf has its own, so those are left out without a word.
                let done = self.put(m, at, &buf[4..4 + len]) != Err(NOT_TAKEN);
                buf[0] = if done { OK } else { 0 };
                return (0, 1);
            }
            // Behind "SEND" stands which veil it wants. CHIRP's "UV-5RM Plus" greets the same way and means another one: everything it wrote would be nonsense. Without an answer it gives up.
            _ if buf[4] != b'!' => return (0, 0),
            _ => {
                buf[0] = OK;
                return (0, 1);
            }
        };
        buf[..16].copy_from_slice(b"Beowulf         ");
        (0, answer)
    }
}

/// Puts the factory's veil on, or takes it off.
fn veil(b: &mut [u8]) {
    for (i, x) in b.iter_mut().enumerate() {
        let k = VEIL[i % 4];
        if k != b' ' && ![0, 0xFF, k, !k].contains(x) {
            *x ^= k;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::Chip;

    fn frame(what: u8, number: u16, data: &[u8]) -> Vec<u8> {
        let mut b = vec![0; data.len() + 8];
        b[2..4].copy_from_slice(&number.to_be_bytes());
        b[6..6 + data.len()].copy_from_slice(data);
        seal(&mut b, what, data.len());
        b
    }

    /// A radio at the other end of the cable.
    struct Radio {
        chip: Chip,
        desk: Desk,
        reader: Reader,
        buf: [u8; FRAME],
    }

    fn chip(bytes: Vec<u8>) -> Chip {
        let mut m = Chip::blank();
        (m.bytes, m.cable) = (bytes, true);
        m
    }

    fn radio(bytes: Vec<u8>) -> Radio {
        Radio { chip: chip(bytes), desk: Desk::EMPTY, reader: Reader::NEW, buf: [0; FRAME] }
    }

    impl Radio {
        /// What it says to a request: the kind of answer and its data.
        fn ask(&mut self, what: u8, at: u32, data: &[u8]) -> (u8, Vec<u8>) {
            let f = frame(what, (at / STEP) as u16, data);
            for (i, &b) in f.iter().enumerate() {
                let got = self.reader.feed(&mut self.buf, b);
                assert_eq!(got, if i + 1 == f.len() { Got::Frame(data.len()) } else { Got::Nothing });
            }
            let n = self.desk.answer(&mut self.chip, &mut self.buf, data.len());
            let a = &self.buf[..n];
            assert_eq!((a[0], checksum(&a[1..n - 2]).to_be_bytes(), &a[2..4]), (MARK, [a[n - 2], a[n - 1]], &f[2..4]));
            (a[1], a[6..n - 2].to_vec())
        }
    }

    /// A chip as it could come from the factory: something different everywhere, blank parts in between.
    fn factory_chip() -> Vec<u8> {
        (0..0x20_0000u32).map(|i| if i >> 15 & 3 == 3 { 0xFF } else { (i.wrapping_mul(2_654_435_761) >> 23) as u8 }).collect()
    }

    #[test]
    fn finds_frames_among_noise() {
        let mut r = Reader::NEW;
        let mut buf = [0; FRAME];
        let good = frame(WRITE, 77, b"some data");
        let mut bad = good.clone();
        bad[8] ^= 1;
        let too_long = [MARK, b'W', 0, 0, 0xFF, 0xFF];
        // Something else, a greeting, a frame, a damaged one, one that breaks off.
        let mut got = vec![];
        for part in [&b"AT\r\nPROGRAMB"[..], FACTORY, &too_long, &good, &[0; 40], &bad, &good, &good[..7], &[], &good] {
            if part.is_empty() {
                r.silence();
            }
            got.extend(part.iter().map(|&b| r.feed(&mut buf, b)).filter(|g| *g != Got::Nothing));
        }
        assert_eq!(got, [Got::Factory, Got::Frame(9), Got::Garbled, Got::Frame(9), Got::Frame(9)]);
        // The greeting at any place in a stream, also after half of one.
        for n in 0..16 {
            let s = [&FACTORY[..n], FACTORY].concat();
            assert_eq!(s.iter().filter(|&&b| r.feed(&mut buf, b) == Got::Factory).count(), 1, "after {n} bytes of one");
        }
    }

    #[test]
    fn copies_the_whole_chip() {
        let all = factory_chip();
        let mut r = radio(all.clone());
        let mut copy = vec![];
        while copy.len() < all.len() {
            let (what, data) = r.ask(READ, copy.len() as u32, &1_024u16.to_be_bytes());
            assert_eq!(what, READ);
            copy.extend(data);
        }
        assert!(copy == all);
        // And the sums are those of any zip program.
        assert_eq!(crc32(0, b"123456789"), 0xCBF4_3926);
        let (_, sums) = r.ask(CHECK, 0, &64u16.to_be_bytes());
        for (i, s) in sums.chunks(4).enumerate() {
            assert_eq!(s, crc32(0, &all[i * 4_096..][..4_096]).to_be_bytes());
        }
    }

    #[test]
    fn writes_only_what_it_may() {
        let all = factory_chip();
        let mut r = radio(all.clone());
        for at in (0..CHIP).step_by(64) {
            let open = at + 64 <= 32_000 || (0x1_0000..0x14_C000).contains(&at) || (0x16_0000..0x1A_0000).contains(&at) || (0x1B_0000..0x20_0000).contains(&at);
            let (what, data) = r.ask(WRITE, at, &[0x5A; 64]);
            assert_eq!((what, &data[..]), if open { (WRITE, &[][..]) } else { (NO, &[NOT_ALLOWED][..]) }, "at {at:#x}");
        }
        assert_eq!(r.ask(END, 0, &[]), (END, vec![]));
        for (i, (was, is)) in all.iter().zip(&r.chip.bytes).enumerate() {
            let open = i < 32_000 || (0x1_0000..0x14_C000).contains(&i) || (0x16_0000..0x1A_0000).contains(&i) || (0x1B_0000..0x20_0000).contains(&i);
            assert_eq!(*is, if open { 0x5A } else { *was }, "at {i:#x}");
        }
        // Not across the end of a sector either, and nothing longer than a frame.
        assert_eq!(r.ask(WRITE, 0x1_0FC0, &[0; 65]), (NO, vec![NOT_ALLOWED]));
        // Nor a byte beyond the last channel.
        assert_eq!(r.ask(WRITE, 31_936, &[0; 65]), (NO, vec![NOT_ALLOWED]));
        for (what, at, n) in [(READ, 0, 0), (READ, 0, 1_025), (READ, 0x1F_FFC0, 65), (CHECK, 64, 1), (CHECK, 0, 257), (CHECK, 0x1F_F000, 2), (b'?', 0, 1)] {
            assert_eq!(r.ask(what, at, &(n as u16).to_be_bytes()), (NO, vec![NOT_ALLOWED]), "{what} {at:#x} {n}");
        }
    }

    #[test]
    fn a_sector_that_stays_the_same_is_not_worn() {
        let mut r = radio(factory_chip());
        let same = r.chip.bytes[0x2_0000..0x2_1000].to_vec();
        for (i, part) in same.chunks(1_024).enumerate() {
            r.ask(WRITE, 0x2_0000 + i as u32 * 1_024, part);
        }
        r.ask(END, 0, &[]);
        assert_eq!(r.chip.erased, 0);
        r.ask(WRITE, 0x2_0000, &[1, 2, 3]);
        r.ask(END, 0, &[]);
        assert_eq!((r.chip.erased, &r.chip.bytes[0x2_0000..0x2_0004]), (1, &[1, 2, 3, same[3]][..]));
    }

    /// The power goes at any moment of an update. Only the sector on its way can be damaged.
    #[test]
    fn a_power_cut_while_writing() {
        let all = factory_chip();
        for cut in (0..13_000).step_by(37) {
            let mut r = radio(all.clone());
            r.chip.steps = Some(cut);
            for at in (0x1_2000..0x1_5000).step_by(1_024) {
                r.ask(WRITE, at, &[0x33; 1_024]);
            }
            r.ask(END, 0, &[]);
            let damaged = (0..512)
                .filter(|s| {
                    let sector = s * 4_096..(s + 1) * 4_096;
                    let is = &r.chip.bytes[sector.clone()];
                    is != &all[sector] && is.iter().any(|&b| b != 0x33)
                })
                .count();
            assert!(damaged <= 1, "{damaged} sectors, cut at {cut}");
            assert!(r.chip.dead == (cut < 3 * (4_096 + 16)), "cut at {cut}");
        }
    }

    /// CHIRP reads everything, changes a channel and writes everything back.
    #[test]
    fn talks_to_chirp() {
        let mut m = chip(factory_chip());
        let before = m.bytes.clone();
        let (mut d, mut buf, mut n) = (Desk::EMPTY, [0; FRAME], 0);
        let mut say = |m: &mut Chip, d: &mut Desk, words: &[u8]| -> Vec<u8> {
            let mut out = vec![];
            for &b in words {
                let (left, answer) = d.factory(m, &mut buf, n, b);
                n = left;
                out.extend(&buf[..answer]);
            }
            out
        };
        // CHIRP's "UV-5RM Plus" means another veil. It gets no answer, so nothing it would write can do any harm. Then the right one.
        assert_eq!((say(&mut m, &mut d, b"F").len(), say(&mut m, &mut d, b"M").len()), (16, 15));
        assert_eq!(say(&mut m, &mut d, b"SEND\x13\x0F\x0D\x13\x0E\x0E\x0E\x0D\x0A\x0E\x0E\x02\x0F\x08\x04\x11\x0C\x00\x0D\x0E\x00"), []);
        assert_eq!((say(&mut m, &mut d, b"F").len(), say(&mut m, &mut d, b"M").len()), (16, 15));
        assert_eq!(say(&mut m, &mut d, b"SEND!\x05\x0D\x01\x01\x01\x04\x11\x08\x05\x0D\x0D\x01\x11\x0F\x09\x12\x09\x10\x04\x00"), [6]);
        let places = || (0..0x8040u32).chain(0x9000..0x9040).chain(0xA000..0xA2C0).chain(0xD000..0xD040).step_by(64);
        let mut image = vec![];
        for at in places() {
            let a = say(&mut m, &mut d, &[b'R', (at >> 8) as u8, at as u8, 64]);
            assert_eq!((a.len(), &a[..4]), (68, &[b'R', (at >> 8) as u8, at as u8, 64][..]));
            let mut data = a[4..].to_vec();
            veil(&mut data);
            assert!(data == before[at as usize..][..64], "at {at:#x}");
            image.push(data);
        }
        for block in image.iter_mut() {
            block[5] ^= 0x11;
        }
        for (at, block) in places().zip(&image) {
            let mut data = block.clone();
            veil(&mut data);
            let f = [&[b'W', (at >> 8) as u8, at as u8, 64][..], &data].concat();
            assert_eq!(say(&mut m, &mut d, &f), [6]);
        }
        assert!(d.flush(&mut m));
        for (i, (was, is)) in before.iter().zip(&m.bytes).enumerate() {
            assert_eq!(*is, if i < 32_000 && i % 64 == 5 { was ^ 0x11 } else { *was }, "at {i:#x}");
        }
    }
}
