//! Makes the file of a language: cargo run --features picture --example language -- es FILE
//! With a second file, that one gets what belongs into the memory chip from `extra::AT` on: the parts of the program that are fetched from there, which are the third file, their words, the
//! languages, and the large letters.
use beowulf_core::words::{file, pack, SPANISH};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (name, words) = match a.first().map(String::as_str) {
        Some("es") => ("Español", SPANISH),
        _ => panic!("which language? There is es"),
    };
    let language = file(name, words);
    std::fs::write(&a[1], &language).unwrap();
    if let Some(to) = a.get(2) {
        std::fs::write(to, pack(&[language], &std::fs::read(&a[3]).unwrap())).unwrap();
    }
}
