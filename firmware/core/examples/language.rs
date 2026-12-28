//! Makes what lies in the memory chip besides the lists: cargo run --features picture --example language -- PARTS WORDS.PACK LANGUAGES.PACK
//! PARTS are the parts of the program that are fetched from there, as tools/elf2bin.py has taken them out. WORDS.PACK gets them, their English words and the large letters, and LANGUAGES.PACK
//! all languages with their letters.
use beowulf_core::tongues::{ALL, PACK};
use beowulf_core::words::pack;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [parts, words, languages] = &a[..] else { panic!("PARTS WORDS.PACK LANGUAGES.PACK") };
    std::fs::write(words, pack(&std::fs::read(parts).unwrap())).unwrap();
    std::fs::write(languages, &*PACK).unwrap();
    println!("languages {} bytes: English and {}", PACK.len(), ALL.iter().map(|t| t.name).collect::<Vec<_>>().join(", "));
}
