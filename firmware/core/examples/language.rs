//! Makes the file of a language for the memory chip: cargo run --features picture --example language -- es FILE
use beowulf_core::words::{file, SPANISH};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (name, words) = match a.first().map(String::as_str) {
        Some("es") => ("Español", SPANISH),
        _ => panic!("which language? There is es"),
    };
    std::fs::write(&a[1], file(name, words)).unwrap();
}
