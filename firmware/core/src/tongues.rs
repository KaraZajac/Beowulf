//! The languages, made out of the files in `firmware/languages` into what lies in the memory chip from `letters::LANGUAGES` on. Only tools and tests need this: the radio reads the
//! result (`words.rs`, `letters.rs`). A new language is a file there and a line here.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::font::{font, write, Font, Side};
use crate::letters::{self, KNOWN, LANGUAGES, LANGUAGES_END, SHORT, TEN};
use crate::memory::{checksum, Memory, SECTOR};
use crate::picture::Picture;
use crate::words::{Lang, HEAD, PICTURE, ROOM, STEP, VERSION, WORDS_AT};
use crate::{extra_words, lingo, words};

/// In the order in which they stand in the radio's list, after English.
const FILES: &[(&str, &str)] = &[
    ("de", include_str!("../../languages/de.txt")),
    ("es", include_str!("../../languages/es.txt")),
    ("tl", include_str!("../../languages/tl.txt")),
    ("fr", include_str!("../../languages/fr.txt")),
    ("id", include_str!("../../languages/id.txt")),
    ("it", include_str!("../../languages/it.txt")),
    ("nl", include_str!("../../languages/nl.txt")),
    ("pl", include_str!("../../languages/pl.txt")),
    ("pt", include_str!("../../languages/pt.txt")),
    ("tr", include_str!("../../languages/tr.txt")),
    ("ru", include_str!("../../languages/ru.txt")),
    ("uk", include_str!("../../languages/uk.txt")),
    ("ja", include_str!("../../languages/ja.txt")),
    ("zh", include_str!("../../languages/zh.txt")),
    ("ko", include_str!("../../languages/ko.txt")),
];
/// The letters of all of them, as `tools/languages.py` has drawn them.
const LETTERS: &str = include_str!("../../languages/letters.txt");
/// Words that are text somewhere and a heading somewhere else.
const HEADINGS: [&str; 17] = [
    "OptBoth", "SetStorm", "MatchTitle", "StepWeather", "StepMusic", "StepPilot", "StepHam", "StepCatch", "StepHelp", "StepKeep", "StepTalk", "StepName", "StepText", "StepFox", "StepLetters", "StepTen", "StepPass",
];

/// A letter's width and its rows from the top.
type Glyph = (usize, Vec<u32>);

static GLYPHS: LazyLock<HashMap<(&str, usize, char), Glyph>> = LazyLock::new(|| {
    LETTERS.lines().filter(|l| !l.starts_with('#')).map(|l| {
        let c: Vec<&str> = l.split(' ').collect();
        ((c[0], c[1].parse().unwrap(), c[2].chars().next().unwrap()), (c[3].parse().unwrap(), c[4..].iter().map(|r| u32::from_str_radix(r, 16).unwrap()).collect()))
    }).collect()
});

/// One language, as its file has it.
pub struct Tongue {
    pub id: &'static str,
    pub name: &'static str,
    pub number: u8,
    alphabet: &'static str,
    /// In the order of the tables in `words.rs`, and in `extra_words.rs` and `lingo.rs`.
    words: Vec<&'static str>,
    said: Vec<&'static str>,
    /// The letters it brings along. Only so many of them are there as headings and names, too.
    letters: Vec<char>,
    headings: usize,
}

pub static ALL: LazyLock<Vec<Tongue>> = LazyLock::new(|| FILES.iter().map(|(id, text)| Tongue::read(id, text)).collect());

/// Everything from `LANGUAGES` on. Whole sectors, and the last two bytes are a checksum for the loader.
pub static PACK: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let mut b = b"BEOT".to_vec();
    b.extend(VERSION.to_le_bytes());
    b.extend([ALL.len() as u8, 0]);
    // Behind the list their names, for the loader. The radio has them as pictures.
    b.resize(8 + 4 * ALL.len(), 0);
    b.extend(ALL.iter().flat_map(|t| t.name.bytes().chain([0])));
    assert!(b.len() <= 512, "too many languages for the first pages");
    b.resize(512, 0xFF);
    for (i, t) in ALL.iter().enumerate() {
        assert!(ALL.iter().filter(|u| u.number == t.number).count() == 1 && t.number != 0, "{}: that number is taken", t.id);
        let at = b.len() as u32 / STEP;
        b[8 + 4 * i..][..4].copy_from_slice(&[t.number, 0, at as u8, (at >> 8) as u8]);
        b.extend(t.file());
    }
    b.resize((b.len() + 2).next_multiple_of(SECTOR as usize), 0xFF);
    assert!(b.len() as u32 <= LANGUAGES_END - LANGUAGES, "the languages take {} bytes", b.len());
    let end = b.len() - 2;
    let sum = checksum(&b[..end]).to_be_bytes();
    b[end..].copy_from_slice(&sum);
    b
});

/// A memory chip with nothing but the languages.
struct Rom<'a>(&'a [u8]);

impl Memory for Rom<'_> {
    fn read(&mut self, at: u32, to: &mut [u8]) {
        to.copy_from_slice(&self.0[(at - LANGUAGES) as usize..][..to.len()]);
    }
    fn write(&mut self, _: u32, _: &[u8]) {}
    fn erase(&mut self, _: u32) {}
}

/// Loads a language as the radio does. `en` is always there.
pub fn lang(id: &str) -> Lang {
    let number = ALL.iter().find(|t| t.id == id).map_or(0, |t| t.number);
    assert!(id == "en" || number != 0, "no language {id}");
    Lang::read(&mut Rom(&PACK), number, Box::leak(Box::new([0; ROOM])))
}

/// All of them, English first.
pub fn ids() -> Vec<&'static str> {
    std::iter::once("en").chain(ALL.iter().map(|t| t.id)).collect()
}

fn known(c: char) -> bool {
    matches!(c, ' '..='~') || TEN.contains(&c)
}

impl Tongue {
    fn read(id: &'static str, text: &'static str) -> Tongue {
        let (mut head, mut part) = (HashMap::new(), "");
        let mut found: HashMap<(&str, &str), (&str, &str)> = HashMap::new();
        for l in text.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            if let Some(p) = l.strip_prefix('[') {
                part = p.trim_end_matches(']');
            } else if part.is_empty() {
                let (k, v) = l.split_once(": ").unwrap();
                head.insert(k, v);
            } else {
                let c: Vec<&str> = l.split('|').map(str::trim).collect();
                assert!(c.len() == 4 && found.insert((part, c[0]), (c[2], c[3])).is_none(), "{id}: {l}");
            }
        }
        let mut all = |part: &'static str, table: &[(&'static str, &'static str, i16, &'static str)]| -> Vec<&'static str> {
            table.iter().map(|&(name, _, _, english)| {
                if english.is_empty() {
                    return "";
                }
                let (was, word) = found.remove(&(part, name)).unwrap_or_else(|| panic!("{id} has no word for {name}, {english:?}. Run tools/languages.py"));
                assert!(was == english && !word.is_empty(), "{id}: {name} is {english:?} now, not {was:?}. Run tools/languages.py");
                word
            }).collect()
        };
        let (words, mut said) = (all("the radio", &words::TABLE), all("the apps", &extra_words::TABLE));
        said.extend(all("ham lingo", &lingo::TABLE));
        assert!(found.is_empty(), "{id} has words that aren't on the radio any more: {:?}. Run tools/languages.py", found.keys());
        // Which letters it needs, those of headings and names first.
        let table = words::TABLE.iter().chain(&extra_words::TABLE).chain(&lingo::TABLE).zip(words.iter().chain(&said));
        let (alphabet, name) = (head["alphabet"], head["name"]);
        let fixed = matches!(alphabet, "ja" | "zh" | "ko");
        let (mut large, mut small) = (vec![], vec![]);
        for ((id, font, ..), w) in table {
            let to = if !fixed || *font != "BODY" || HEADINGS.contains(id) { &mut large } else { &mut small };
            to.extend(w.chars().filter(|&c| !known(c)));
        }
        small.extend(name.chars().filter(|&c| !known(c)));
        // The most frequent ones first: they have one byte.
        let count = |c: char| words.iter().chain(&said).flat_map(|w| w.chars()).filter(|&x| x == c).count();
        let sorted = |mut v: Vec<char>| {
            v.sort();
            v.dedup();
            v.sort_by_key(|&c| std::cmp::Reverse(count(c)));
            v
        };
        let mut letters = sorted(large);
        let headings = letters.len();
        letters.extend(sorted(small).into_iter().filter(|c| !letters.contains(c)).collect::<Vec<_>>());
        Tongue { id, name, number: head["number"].parse().unwrap(), alphabet, words, said, letters, headings }
    }

    /// A word as the radio has it.
    fn code(&self, s: &str) -> Vec<u8> {
        s.chars().flat_map(|c| match TEN.iter().position(|&t| t == c) {
            Some(i) => vec![0x80 + i as u8],
            None if known(c) => vec![c as u8],
            None => match self.letters.iter().position(|&l| l == c).unwrap() {
                i if i < SHORT => vec![0x8A + i as u8],
                i => vec![0xF0 + ((i - SHORT) / 112) as u8, 0x80 + ((i - SHORT) % 112) as u8],
            },
        }).collect()
    }

    /// And back, for tests and messages.
    pub fn plain(&self, s: &[u8]) -> String {
        let mut at = 0;
        std::iter::from_fn(|| letters::next(s, &mut at)).map(|i| match i {
            0..=94 => (b' ' + i as u8) as char,
            i if i < KNOWN => TEN[i - 95],
            i => self.letters[i - KNOWN],
        }).collect()
    }

    fn glyph(&self, size: usize, c: char) -> &'static Glyph {
        GLYPHS.get(&(self.alphabet, size, c)).unwrap_or_else(|| panic!("{}: nobody has drawn the letter {c}. Run tools/languages.py", self.id))
    }

    /// What lies in the memory chip: see `words::HEAD`.
    fn file(&self) -> Vec<u8> {
        let mut ram: Vec<u8> = self.words.iter().flat_map(|w| [self.code(w), vec![0]].concat()).collect();
        let words = ram.len();
        // All as wide as each other, or each as it is.
        let wide: Vec<usize> = (0..3).map(|size| {
            let all: Vec<usize> = self.letters[..if size == 0 { self.letters.len() } else { self.headings }].iter().map(|&c| self.glyph(size, c).0).collect();
            if all.windows(2).all(|w| w[0] == w[1]) && (size == 0 || self.alphabet != "latin") { all.first().copied().unwrap_or(1) } else { 0 }
        }).collect();
        assert!(wide[0] > 0, "{}: small letters of different widths", self.id);
        if wide[1] == 0 || wide[2] == 0 {
            assert_eq!(self.letters.len(), self.headings);
            ram.extend(self.letters.iter().map(|&c| {
                let more = |size: usize| {
                    let more = if wide[size] > 0 { 0 } else { self.glyph(size, c).0 - font(size).least as usize };
                    assert!(more < 16, "{}: {c} is too wide", self.id);
                    more as u8
                };
                more(1) | more(2) << 4
            }));
        }
        assert!(ram.len() <= ROOM, "{} takes {} bytes of the working memory", self.id, ram.len());
        let mut b = vec![0; WORDS_AT as usize];
        b.extend(&ram);
        let mut places = vec![b.len()];
        let said: Vec<Vec<u8>> = self.said.iter().map(|w| self.code(w)).collect();
        b.extend(extra_words::table(said.iter().map(Vec::as_slice)));
        for size in 0..3 {
            places.push(b.len());
            for &c in &self.letters[..if size == 0 { self.letters.len() } else { self.headings }] {
                b.extend(self.glyph(size, c).1.iter().flat_map(|r| r.to_be_bytes()[4 - letters::deep(wide[size] as u8)..].to_vec()));
            }
        }
        b.resize(b.len().next_multiple_of(STEP as usize), 0xFF);
        let mut head: Vec<u8> = [0, b.len() / STEP as usize, ram.len(), words].iter().flat_map(|&n| u16::try_from(n).unwrap().to_le_bytes()).collect();
        head.extend(wide.iter().map(|&w| w as u8).chain([0]));
        head.extend(places.iter().flat_map(|&n| u16::try_from(n).unwrap().to_le_bytes()));
        let sum = checksum(&ram) ^ checksum(&head[2..]);
        head[..2].copy_from_slice(&sum.to_le_bytes());
        assert_eq!(head.len(), HEAD);
        b[..HEAD].copy_from_slice(&head);
        let picture = self.picture(&b);
        b[HEAD..][..PICTURE].copy_from_slice(&picture);
        b
    }

    /// Its own name for itself, painted with its own letters by the radio's own hand.
    fn picture(&self, file: &[u8]) -> Vec<u8> {
        let mut chip = b"BEOT".to_vec();
        chip.extend(VERSION.to_le_bytes());
        chip.extend([1, 0, self.number, 0, 1, 0]);
        chip.resize(STEP as usize, 0);
        chip.extend(file);
        let l = Lang::read(&mut Rom(&chip), self.number, Box::leak(Box::new([0; ROOM])));
        let before = letters::now();
        letters::speak(l.letters);
        let (mut p, name) = (Picture::new(), self.code(self.name));
        let body: &'static Font = font(0);
        let wide = write(&mut p, body, &name, 0, body.ascent as i16, Side::Left, 1, 1, 0);
        letters::speak(before);
        assert!(wide <= 96, "{}: {} is too long", self.id, self.name);
        let mut out = vec![wide as u8];
        for y in 0..11 {
            let row = (0..wide).fold(0u128, |r, x| r | ((p.at(x, y) == 1) as u128) << (95 - x));
            out.extend(&row.to_be_bytes()[4..]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::{BODY, HEAD, NAME};

    #[test]
    fn every_word_fits_in_every_language() {
        let mut bad = vec![];
        for id in ids() {
            let l = lang(id);
            letters::speak(l.letters);
            let t = ALL.iter().find(|t| t.id == id);
            for (i, &(name, font, room, english)) in words::TABLE.iter().chain(&extra_words::TABLE).enumerate() {
                let n = words::TABLE.len();
                let text = match t {
                    None => english.as_bytes().to_vec(),
                    Some(t) if i < n => t.code(t.words[i]),
                    Some(t) => t.code(t.said[i - n]),
                };
                // The longest number each can show: codes to 121, minutes to 59.
                let number: &[u8] = if name.contains("Code") { b"121" } else if name == "ChannelNo" { b"22R" } else { b"59" };
                let text: Vec<u8> = text.iter().flat_map(|&c| if c == b'#' { number.to_vec() } else { vec![c] }).collect();
                if i < n && !text.contains(&b'5') && !text.contains(&b'1') && !text.contains(&b'2') {
                    // SAFETY of the order: the radio finds the same word at this place.
                    assert_eq!(l.text(unsafe { std::mem::transmute::<u8, words::Word>(i as u8) }), &text[..], "{id}: {name}");
                }
                let f: &Font = match font {
                    "HEAD" => &HEAD,
                    "NAME" => &NAME,
                    _ => &BODY,
                };
                // Of the eight ways each one stands alone, behind a distance.
                let (w, room) = if name == "Ways" { (text.split(|&c| c == b' ').map(|w| f.width(w)).max().unwrap(), 26) } else { (f.width(&text), room) };
                if w > room {
                    bad.push(format!("{id} {name:12} {:3} of {room:3}  {:?}", w, t.map_or(english.into(), |t| t.plain(&text))));
                }
                // As many numbers as in English, and in "Ways" as many words.
                let shown = t.map_or(english, |t| if i < n { t.words[i] } else { t.said[i - n] });
                if shown.matches('#').count() != english.matches('#').count() || name == "Ways" && shown.split(' ').count() != 8 {
                    bad.push(format!("{id} {name}: {shown:?} for {english:?}"));
                }
            }
        }
        letters::speak(letters::Letters::NONE);
        assert!(bad.is_empty(), "{} words:\n{}", bad.len(), bad.join("\n"));
    }

    /// Into the memory chip and back. Whatever is wrong with it, the radio stays with English.
    #[test]
    fn a_language_from_the_memory_chip() {
        let mut m = crate::memory::Chip::blank();
        let room = || Box::leak(Box::new([0; ROOM]));
        let mine = |l: Lang| l.text(words::Word::Mine);
        assert_eq!((words::languages(&mut m), mine(Lang::read(&mut m, 1, room()))), (0, &b"Mine"[..]));
        m.bytes[LANGUAGES as usize..][..PACK.len()].copy_from_slice(&PACK);
        assert_eq!(words::languages(&mut m) as usize, ALL.len());
        for (i, t) in ALL.iter().enumerate() {
            let (number, at) = words::language(&mut m, i as u8);
            assert_eq!(number, t.number);
            let l = Lang::read(&mut m, number, room());
            letters::speak(l.letters);
            assert_eq!(t.plain(l.text(words::Word::Mine)), t.words[2]);
            assert_eq!(t.plain(words::Line::new().say(extra_words::Say::SeeBand, &mut m).text()), t.said[1]);
            letters::speak(letters::Letters::NONE);
            // A bit that's wrong anywhere in the words, or in what's in front of them.
            let all = u16::from_le_bytes([m.bytes[at as usize + 4], m.bytes[at as usize + 5]]) as usize;
            for k in (0..all).step_by(97).map(|k| WORDS_AT as usize + k).chain(0..words::HEAD) {
                m.bytes[at as usize + k] ^= 0x10;
                assert_eq!(mine(Lang::read(&mut m, number, room())), b"Mine", "{}: byte {k} is wrong, and it was taken", t.id);
                m.bytes[at as usize + k] ^= 0x10;
            }
        }
        assert_eq!(mine(Lang::read(&mut m, 200, room())), b"Mine", "no such language");
        // Made for other words than this program's.
        m.bytes[LANGUAGES as usize + 4] ^= 1;
        assert_eq!((words::languages(&mut m), mine(Lang::read(&mut m, 1, room()))), (0, &b"Mine"[..]));
        assert_eq!(checksum(&PACK), 0, "the loader's checksum");
    }
}
