//! Writing with the number keys, as on a telephone: 2 is A, B, C, and the same key again at once is the next letter. The hash key makes the last letter large or small, and
//! those after it the same. Every part of the program from the memory chip that needs it has its own copy (`typist!`), because one part can't call another.

/// A key that's pressed again within this time, in milliseconds, still means the same letter.
pub(super) const AGAIN: u32 = 1_000;

/// `typist!(Name, 12, true, ".extra3")`: writes up to twelve letters, in part 3. True: it's a name, so every word begins with a capital letter. False: it's a sentence, where only the first one
/// does, and the signs that belong into sentences come first.
macro_rules! typist {
    ($name:ident, $room:literal, $names:literal, $section:literal) => {
        #[derive(Clone)]
        pub struct $name {
            b: [u8; $room],
            n: u8,
            /// The key of the last letter, how often it was pressed, and when. No such key: the letter is finished.
            key: u8,
            turn: u8,
            at: u32,
            /// Only capitals from now on. Without that it's the first letter of every word.
            caps: bool,
        }

        impl $name {
            const NO_KEY: u8 = 99;
            pub const NEW: $name = $name { b: [0; $room], n: 0, key: Self::NO_KEY, turn: 0, at: 0, caps: false };

            /// What a key means when it's pressed so many times more.
            #[cfg_attr(target_arch = "arm", link_section = $section)]
            fn letter(key: u8, turn: u8) -> u8 {
                match key {
                    0 if turn % 2 == 0 => b' ',
                    0 => b'0',
                    1 if $names => match turn % 7 {
                        0 => b'1',
                        1 => b'.',
                        2 => b'-',
                        3 => b'/',
                        4 => b'?',
                        5 => b'!',
                        _ => b'&',
                    },
                    1 => match turn % 9 {
                        0 => b'.',
                        1 => b',',
                        2 => b'?',
                        3 => b'!',
                        4 => b'1',
                        5 => b'\'',
                        6 => b'-',
                        7 => b'/',
                        _ => b':',
                    },
                    _ => {
                        // Three letters, four on 7 and 9, and then the number itself.
                        let many = 3 + (key == 7 || key == 9) as u8;
                        let k = turn % (many + 1);
                        if k == many {
                            b'0' + key
                        } else {
                            b'a' + (key - 2) * 3 + (key > 7) as u8 + k
                        }
                    }
                }
            }

            #[cfg_attr(target_arch = "arm", link_section = $section)]
            fn digit(&mut self, key: u8, now: u32) {
                if key == self.key && now.wrapping_sub(self.at) < AGAIN {
                    self.turn = self.turn.wrapping_add(1);
                } else if (self.n as usize) < $room {
                    self.n += 1;
                    self.turn = 0;
                } else {
                    return;
                }
                (self.key, self.at) = (key, now);
                let i = self.n as usize - 1;
                let begins = i == 0 || $names && self.b[(i - 1) % $room] == b' ';
                let c = Self::letter(key, self.turn);
                self.b[i % $room] = if self.caps || begins { c.to_ascii_uppercase() } else { c };
            }

            #[cfg_attr(target_arch = "arm", link_section = $section)]
            fn hash(&mut self) {
                self.key = Self::NO_KEY;
                let i = (self.n as usize + $room - 1) % $room;
                if self.n > 0 && self.b[i].is_ascii_alphabetic() {
                    self.b[i] ^= 0x20;
                    self.caps = self.b[i].is_ascii_uppercase();
                } else {
                    self.caps = !self.caps;
                }
            }

            /// Takes the last letter away.
            #[cfg_attr(target_arch = "arm", link_section = $section)]
            fn wipe(&mut self) {
                self.key = Self::NO_KEY;
                self.n = self.n.saturating_sub(1);
            }

            /// The same key would still change the last letter.
            #[cfg_attr(target_arch = "arm", link_section = $section)]
            fn open(&self, now: u32) -> bool {
                self.key != Self::NO_KEY && now.wrapping_sub(self.at) < AGAIN
            }

            #[cfg_attr(target_arch = "arm", link_section = $section)]
            fn text(&self, letters: u8) -> Line {
                let mut t = Line::new();
                let mut i = 0;
                while i < letters as usize {
                    t.ascii(self.b[i % $room]);
                    i += 1;
                }
                t
            }

            /// Which letters are on which key, twelve of them as they lie on the radio, the first line on `y`.
            #[cfg_attr(target_arch = "arm", link_section = $section)]
            fn draw_keys<C: Canvas>(&self, c: &mut C, y: i16) {
                let mut i = 0u8;
                while i < 12 {
                    let key = if i == 10 { 0 } else { i + 1 };
                    let (x, y) = (6 + (i % 3) as i16 * 53, y + (i / 3) as i16 * 13);
                    let mut t = Line::new();
                    match i {
                        9 => {}
                        10 => {}
                        11 => {
                            t.add(if self.caps { b"AA" } else { b"Aa" });
                        }
                        _ => {
                            let mut k = ($names && i == 0) as u8;
                            while k < 5 && Self::letter(key, k) != b'0' + key {
                                t.ascii(Self::letter(key, k));
                                k += 1;
                            }
                        }
                    }
                    if i != 9 {
                        let mut k = Line::new();
                        k.ascii(if i == 11 { b'#' } else { b'0' + key });
                        put(c, k.text(), at(x, y).ink(MARK));
                        put_in(c, t.text(), at(x + 11, y).ink(SOFT), x + 53);
                    }
                    if i == 10 {
                        // A space, as it's drawn on telephones.
                        fill(c, x + 11, y - 1, 13, 1, SOFT);
                        fill(c, x + 11, y - 4, 1, 3, SOFT);
                        fill(c, x + 23, y - 4, 1, 3, SOFT);
                    }
                    i += 1;
                }
            }
        }
    };
}
pub(super) use typist;
