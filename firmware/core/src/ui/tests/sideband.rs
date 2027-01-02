//! SSB and Morse, as far as the screen and the keys go. How well Morse is read is tested where that's done (`morse.rs`).

use super::*;
use crate::morse::tests::{sent, Dice};

const HAM: Kept = Kept { owner: EVERYTHING, group: Group::Ham, ..USED };

fn at(b: &mut Bench) -> (u32, u8) {
    let (hz, place, _) = b.ui.rooms.sideband().at();
    assert_eq!(b.ui.probe(&mut b.chip), Some(Probe::Sideband(hz)), "the receiver is where the screen says");
    (hz, place)
}

#[test]
fn from_place_to_place() {
    let mut b = bench(HAM);
    b.open(Part::Sideband);
    b.check(&SILENCE);
    assert_eq!(at(&mut b), (144_200_000, 1));
    // Once around with the green key, and every place is one the chip can tune.
    let mut seen = vec![];
    loop {
        b.keys("m");
        b.check(&SILENCE);
        let (hz, place) = at(&mut b);
        assert!((LOWEST..=HIGHEST).contains(&hz));
        seen.push(hz);
        if place == 1 {
            break;
        }
    }
    assert_eq!((seen.len(), seen.iter().collect::<std::collections::HashSet<_>>().len()), (14, 14));
    // The arrows go along whole steps: 100 Hz at first, then 1 kHz, 10 kHz, and 10 Hz.
    for (keys, hz) in [("u", 144_200_100), ("uu", 144_200_300), ("bu", 144_201_000), ("d", 144_200_000), ("bu", 144_210_000), ("bu", 144_210_010), ("bd", 144_210_000), ("d", 144_209_900)] {
        b.keys(keys);
        b.check(&SILENCE);
        assert_eq!(at(&mut b), (hz, 0), "after {keys}");
    }
    // Held, an arrow goes on and on, and stops at what the chip can do.
    b.keys("18m");
    for _ in 0..5 {
        b.ui.key(Key::Down, Press::Repeat, &mut b.chip);
    }
    assert_eq!(at(&mut b), (LOWEST, 0));
    b.keys("960000");
    b.keys("uu");
    assert_eq!(at(&mut b), (HIGHEST, 0));
}

#[test]
fn typing_where_to_listen() {
    let mut b = bench(HAM);
    b.open(Part::Sideband);
    for (keys, hz) in [
        ("144300", 144_300_000),
        ("28400", 28_400_000),
        ("28m", 28_000_000),
        ("50125", 50_125_000),
        ("432100", 432_100_000),
        ("1442m", 144_200_000),
        ("222100", 222_100_000),
        // The chip is deaf there, and there are cell phones.
        ("7m", 222_100_000),
        ("87m", 222_100_000),
        ("836500", 222_100_000),
        ("903100", 903_100_000),
        ("222100", 222_100_000),
        ("999999", 222_100_000),
        ("000m", 222_100_000),
        ("14x", 222_100_000),
        ("20000", 20_000_000),
        ("18m", 18_000_000),
    ] {
        for (i, k) in keys.chars().enumerate() {
            b.keys(&k.to_string());
            b.check(&SILENCE);
            assert!(b.ui.screen == Screen::Extra, "{keys}, {i}");
        }
        assert_eq!(at(&mut b).0, hz, "after {keys}");
    }
    // Red leads to the list, side key 1 home, and the talk button to its own channel.
    b.keys("x");
    assert_eq!((b.ui.part, Ui::app(b.ui.row, !0).unwrap()), (Part::List, Part::Sideband));
    b.keys("ms");
    assert_eq!(b.ui.screen, Screen::Channel);
    b.open(Part::Sideband);
    b.talk(true);
    assert_eq!(b.ui.permit().unwrap().hz(), b.ui.here.talks);
    b.talk(false);
}

/// It's written down on three lines, and the oldest one makes room.
#[test]
fn morse_on_the_screen() {
    let mut b = bench(HAM);
    b.open(Part::Sideband);
    let mut d = Dice(4);
    let mut changes = 0;
    for (dbm, ms) in sent("VVV DE W1XQZ BEACON W1XQZ SEATTLE WA 10 WATTS AND A SMALL ANTENNA = ALL REPORTS ARE WELCOME = 73 DE W1XQZ", 20.0, -90.0, 1.0, 0.0, &mut d) {
        b.wait(ms as u32, &SILENCE);
        b.ui.answer(Answer::Level(dbm), ms as u32, &mut b.chip);
        let before = b.p.dots.clone();
        b.ui.draw(&mut b.p, &SILENCE, &mut b.chip);
        changes += (before != b.p.dots) as u32;
    }
    b.check(&SILENCE);
    let text = b.ui.rooms.sideband().at().2.to_string();
    let lines: Vec<_> = text.as_bytes().chunks(crate::morse::LINE).map(|l| std::str::from_utf8(l).unwrap().trim_end()).collect();
    assert_eq!(lines, ["ANTENNA = ALL REPORTS", "ARE WELCOME = 73 DE", "W1XQZ"]);
    // Every picture can be heard as a click. There's one for a letter, and for the meter eight a second at most.
    assert!(changes < 700, "{changes} times something was painted in a minute");
    // The hash key wipes it.
    b.keys("#");
    b.check(&SILENCE);
    assert_eq!(b.ui.rooms.sideband().at().2, "");
}

#[test]
fn every_screen_of_it() {
    in_every_language(|lang| {
        let mut b = bench(HAM);
        b.ui.speak(lang);
        b.open(Part::Sideband);
        for _ in 0..14 {
            b.keys("mb");
            b.check(&SILENCE);
        }
        for k in "143210".chars() {
            b.keys(&k.to_string());
            b.check(&SILENCE);
        }
        b.ui.rooms.sideband().write([b'W'; crate::morse::TEXT]);
        b.check(&SILENCE);
    });
}
