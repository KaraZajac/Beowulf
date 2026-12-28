//! A QR code, for the camera of any phone (ISO/IEC 18004). Only the one kind this radio needs: version 4, 33 dots wide, with the least of the four kinds of repair, up to 78 letters. It belongs to
//! "Share this channel" (`ui/share.rs`), which lies in the memory chip.

pub const SIZE: usize = 33;
pub const MOST: usize = 78;
/// 80 bytes of data, and 20 more by which a phone repairs what it couldn't read.
const DATA: usize = 80;
const REPAIR: usize = 20;
/// Which kind of repair this is, and which pattern is laid over the dots so that there are no large areas: every other one, like a chessboard.
const FORMAT: u16 = 0x77C4;

#[derive(Clone)]
pub struct Qr {
    /// A bit for each dot, row by row: 1 is dark.
    dots: [[u8; 5]; SIZE],
    bytes: [u8; DATA + REPAIR],
}

impl Qr {
    pub const NEW: Qr = Qr { dots: [[0; 5]; SIZE], bytes: [0; DATA + REPAIR] };

    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    pub fn dark(&self, row: usize, column: usize) -> bool {
        self.dots[row % SIZE][column / 8 % 5] >> (column % 8) & 1 != 0
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    fn set(&mut self, row: usize, column: usize, dark: bool) {
        let b = &mut self.dots[row % SIZE][column / 8 % 5];
        *b = *b & !(1 << (column % 8)) | (dark as u8) << (column % 8);
    }

    /// Makes the code for these letters.
    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    pub fn make(&mut self, text: &[u8]) {
        let n = if text.len() < MOST { text.len() } else { MOST };
        // Half a byte says that bytes follow, one how many, and then everything is off by half a byte.
        let mut i = 0;
        while i < DATA {
            // The rest is filled up with these two in turn.
            self.bytes[i] = if (i - n.min(i)) % 2 == 0 { 0xEC } else { 0x11 };
            i += 1;
        }
        self.bytes[0] = 0x40 | (n >> 4) as u8;
        self.bytes[1] = (n << 4) as u8;
        i = 0;
        while i < n {
            self.bytes[1 + i] |= text[i] >> 4;
            self.bytes[2 + i] = text[i] << 4;
            i += 1;
        }
        self.repair();
        self.frame();
        // The bits go up and down in columns two dots wide, from the lower right corner on, around everything that's there already.
        let (mut bit, mut column, mut up) = (0, SIZE - 1, true);
        loop {
            let mut k = 0;
            while k < SIZE {
                let row = if up { SIZE - 1 - k } else { k };
                let mut side = 0;
                while side < 2 {
                    let c = column - side;
                    if !taken(row, c) {
                        let on = bit < 8 * (DATA + REPAIR) && self.bytes[bit / 8] >> (7 - bit % 8) & 1 != 0;
                        self.set(row, c, on != ((row + c) % 2 == 0));
                        bit += 1;
                    }
                    side += 1;
                }
                k += 1;
            }
            up = !up;
            if column < 3 {
                return;
            }
            // The column with the marks for the rows doesn't count.
            column -= if column == 8 { 3 } else { 2 };
        }
    }

    /// The bytes by which a phone repairs what it couldn't read: what's left when the data is divided by the product of (x - 2^i), i from 0 to 19, in the field with 256 elements.
    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    fn repair(&mut self) {
        let mut by = [0u8; REPAIR];
        by[REPAIR - 1] = 1;
        let (mut root, mut i) = (1, 0);
        while i < REPAIR {
            let mut k = 0;
            while k < REPAIR {
                by[k] = times(by[k], root) ^ if k + 1 < REPAIR { by[k + 1] } else { 0 };
                k += 1;
            }
            root = times(root, 2);
            i += 1;
        }
        let mut rest = [0u8; REPAIR];
        i = 0;
        while i < DATA {
            let first = self.bytes[i] ^ rest[0];
            let mut k = 0;
            while k < REPAIR {
                rest[k] = if k + 1 < REPAIR { rest[k + 1] } else { 0 } ^ times(by[k], first);
                k += 1;
            }
            i += 1;
        }
        i = 0;
        while i < REPAIR {
            self.bytes[DATA + i] = rest[i];
            i += 1;
        }
    }

    /// What every code of this size has: three corners, a small mark in the fourth, the rulers between them, and which kind it is, twice.
    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    fn frame(&mut self) {
        let mut row = 0;
        while row < SIZE {
            let mut c = 0;
            while c < SIZE {
                let dark = if row < 8 && c < 8 {
                    corner(row, c, 3, 3)
                } else if row < 8 && c > 24 {
                    corner(row, c, 3, SIZE - 4)
                } else if row > 24 && c < 8 {
                    corner(row, c, SIZE - 4, 3)
                } else if row >= 24 && row <= 28 && c >= 24 && c <= 28 {
                    far(row, c, 26, 26) != 1
                } else {
                    (row + c) % 2 == 0
                };
                if taken(row, c) {
                    self.set(row, c, dark);
                }
                c += 1;
            }
            row += 1;
        }
        let mut i = 0;
        while i < 15 {
            let on = FORMAT >> (14 - i) & 1 != 0;
            // Around the upper left corner, and the same once more in two parts at the other two.
            let a = if i < 6 { i } else if i < 8 { i + 1 } else { 8 };
            let b = if i < 8 { 8 } else if i == 8 { 7 } else { 14 - i };
            self.set(b, a, on);
            if i < 7 {
                self.set(SIZE - 1 - i, 8, on);
            } else {
                self.set(8, SIZE - 15 + i, on);
            }
            i += 1;
        }
        self.set(SIZE - 8, 8, true);
    }
}

/// How far a dot is from the middle of a mark, sideways or up and down, whichever is more.
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
fn far(row: usize, column: usize, r: usize, c: usize) -> usize {
    let (a, b) = (row.abs_diff(r), column.abs_diff(c));
    if a > b { a } else { b }
}

/// A corner: seven dots wide, dark outside and in the middle, light between them and around it.
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
fn corner(row: usize, column: usize, r: usize, c: usize) -> bool {
    let far = far(row, column, r, c);
    far == 3 || far < 2
}

/// These dots are no data.
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
fn taken(row: usize, column: usize) -> bool {
    row == 6 || column == 6 || row < 9 && (column < 9 || column > 24) || row > 24 && column < 9 || row >= 24 && row <= 28 && column >= 24 && column <= 28
}

/// Multiplication in the field with 256 elements that QR codes use.
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
fn times(a: u8, b: u8) -> u8 {
    let (mut out, mut i) = (0u8, 8);
    while i > 0 {
        i -= 1;
        out = out << 1 ^ (out >> 7) * 0x1D ^ (b >> i & 1) * a;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads it as a phone does, from the dots alone: which kind, the pattern off, the bytes in their order, nothing to repair, and then the letters.
    fn read(q: &Qr) -> Vec<u8> {
        // The three corners, with a light line around them.
        for (r, c) in [(0, 0), (0, SIZE - 7), (SIZE - 7, 0)] {
            let picture: Vec<String> = (0..7).map(|i| (0..7).map(|k| if q.dark(r + i, c + k) { '#' } else { '.' }).collect()).collect();
            assert_eq!(picture, ["#######", "#.....#", "#.###.#", "#.###.#", "#.###.#", "#.....#", "#######"]);
        }
        assert!((0..8).all(|i| !q.dark(7, i) && !q.dark(i, 7) && !q.dark(7, SIZE - 1 - i) && !q.dark(i, SIZE - 8) && !q.dark(SIZE - 8, i) && !q.dark(SIZE - 1 - i, 7)));
        assert!((8..25).all(|i| q.dark(6, i) == (i % 2 == 0) && q.dark(i, 6) == (i % 2 == 0)), "the rulers");
        let small: Vec<String> = (24..29).map(|r| (24..29).map(|c| if q.dark(r, c) { '#' } else { '.' }).collect()).collect();
        assert_eq!(small, ["#####", "#...#", "#.#.#", "#...#", "#####"]);
        assert!(q.dark(25, 8));
        let one: Vec<(usize, usize)> = (0..6).map(|i| (8, i)).chain([(8, 7), (8, 8), (7, 8)]).chain((0..6).rev().map(|i| (i, 8))).collect();
        let two: Vec<(usize, usize)> = (0..7).map(|i| (32 - i, 8)).chain((25..33).map(|i| (8, i))).collect();
        for places in [one, two] {
            let bits = places.iter().fold(0, |n, &(r, c)| n << 1 | q.dark(r, c) as u16) ^ 0x5412;
            // Its five bits of data, and the ten that belong to them.
            let mut rest = bits & 0x7C00;
            for i in (10..15).rev() {
                if rest >> i & 1 != 0 {
                    rest ^= 0x537 << (i - 10);
                }
            }
            assert_eq!((bits >> 10, rest & 0x3FF), (0b01000, bits & 0x3FF), "least repair, chessboard");
        }
        let (mut bits, mut c, mut up) = (vec![], 32i32, true);
        while c > 0 {
            if c == 6 {
                c -= 1;
            }
            for k in 0..33 {
                let r = if up { 32 - k } else { k };
                for c in [c as usize, c as usize - 1] {
                    let corner = r < 9 && !(9..25).contains(&c) || r > 24 && c < 9;
                    if !corner && r != 6 && c != 6 && !((24..29).contains(&r) && (24..29).contains(&c)) {
                        bits.push(q.dark(r, c) != ((r + c) % 2 == 0));
                    }
                }
            }
            up = !up;
            c -= 2;
        }
        assert_eq!(bits.len(), 807);
        let bytes: Vec<u8> = bits[..800].chunks(8).map(|b| b.iter().fold(0, |n, &x| n << 1 | x as u8)).collect();
        // Divisible by each of the factors: then it's whole.
        let (mut log, mut exp, mut x) = ([0usize; 256], [0u8; 255], 1u16);
        for (i, e) in exp.iter_mut().enumerate() {
            (*e, log[x as usize]) = (x as u8, i);
            x = x << 1 ^ if x & 0x80 != 0 { 0x11D } else { 0 };
        }
        for i in 0..20 {
            let v = bytes.iter().fold(0u8, |v, &b| if v == 0 { b } else { exp[(log[v as usize] + i) % 255] ^ b });
            assert_eq!(v, 0, "there's something to repair");
        }
        assert_eq!(bytes[0] >> 4, 4, "bytes");
        let n = (bytes[0] << 4 | bytes[1] >> 4) as usize;
        let text = (0..n).map(|i| bytes[1 + i] << 4 | bytes[2 + i] >> 4).collect();
        if n < MOST {
            assert_eq!(bytes[1 + n] & 15, 0, "the end");
            assert!(bytes[2 + n..80].iter().enumerate().all(|(i, &b)| b == [0xEC, 0x11][i % 2]), "the rest");
        }
        text
    }

    #[test]
    fn a_phone_can_read_it() {
        for n in 0..=90 {
            let text: Vec<u8> = (0..n).map(|i| b" MHz146.520\nKJ7XQZ+-,"[(i * 7 + n) % 21]).collect();
            // From whatever was there before.
            let mut q = Qr { dots: [[0xA5; 5]; SIZE], bytes: [0x5A; DATA + REPAIR] };
            q.make(&text);
            assert_eq!(read(&q), text[..n.min(MOST)], "{n} letters");
        }
    }
}
