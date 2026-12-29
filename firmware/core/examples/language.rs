//! Makes what lies in the memory chip besides the lists: cargo run --features picture --example language -- WORDS.PACK LANGUAGES.PACK EXAMS.PACK
//! WORDS.PACK gets the English words of the program's parts and the large letters (the parts themselves are in apps.pack, by tools/elf2bin.py), and LANGUAGES.PACK
//! all languages with their letters. EXAMS.PACK gets the questions of the license exams.
use beowulf_core::exam;
use beowulf_core::tongues::{ALL, PACK};
use beowulf_core::words::pack;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [words, languages, exams] = &a[..] else { panic!("WORDS.PACK LANGUAGES.PACK EXAMS.PACK") };
    std::fs::write(words, pack()).unwrap();
    std::fs::write(languages, &*PACK).unwrap();
    std::fs::write(exams, &*exam::pack::PACK).unwrap();
    println!("languages {} bytes: English and {}", PACK.len(), ALL.iter().map(|t| t.name).collect::<Vec<_>>().join(", "));
    println!("exams {} bytes: {}", exam::pack::PACK.len(), exam::pack::ALL.iter().map(|s| format!("{} {}", s.name, s.questions.len())).collect::<Vec<_>>().join(", "));
}
