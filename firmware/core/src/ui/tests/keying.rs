//! Morse from this radio: is it right, does a hidden radio keep to the rules, and does one learn something?

use super::*;
use crate::extra_words::Say;
use crate::morse::Morse;
use crate::ui::keying::{Step, AIR, DOWN, LEARNED};

const HAM: Kept = Kept { owner: EVERYTHING, group: Group::Ham, ..USED };

/// Rounds of the main loop, one of them so many milliseconds. Whether the key was down in each, and nothing while the receiver has its own questions.
const ROUND: u32 = 5;

struct Table {
    b: Bench,
    /// Since when the key has been up or down, and how it was: in milliseconds.
    keyed: Vec<(bool, u32)>,
    /// How long it has been on the air, each time.
    sent: Vec<u32>,
    dbm: i16,
    /// The memory chip has something to erase, and so long nothing else happens.
    late: u32,
}

impl Table {
    fn new(kept: Kept, part: Part) -> Table {
        let mut b = bench(kept);
        b.ui.settle(&mut b.chip);
        if kept.owner.ham {
            b.sign("KJ7XQZ");
        }
        b.open(part);
        Table { b, keyed: vec![], sent: vec![], dbm: -121, late: 0 }
    }

    /// As `src/main.rs` does it.
    fn go(&mut self, ms: u32) {
        for _ in 0..ms / ROUND {
            let b = &mut self.b;
            b.wait(ROUND + core::mem::take(&mut self.late), &SILENCE);
            let kept = b.chip.bytes[LEARNED as usize..][..4].to_vec();
            let sends = b.ui.permit().is_some();
            if sends {
                match self.sent.last_mut() {
                    Some(t) if self.keyed.last().is_some_and(|k| k.1 != u32::MAX) => *t += ROUND,
                    _ => self.sent.push(ROUND),
                }
                assert!(*self.sent.last().unwrap() < 15_000, "it's on the air for too long: {:?}, {:?}", &self.sent[self.sent.len().saturating_sub(4)..], self.keyed);
            } else if self.keyed.last().is_some_and(|k| k.1 != u32::MAX) && b.ui.hides() {
                self.keyed.push((false, u32::MAX));
            }
            let asked = if sends && !b.ui.hides() { None } else { b.ui.probe(&mut b.chip) };
            match asked {
                Some(Probe::Morse(what)) => {
                    assert_eq!(what & AIR != 0, b.ui.part == Part::Hide);
                    let down = what & DOWN != 0;
                    match self.keyed.last_mut() {
                        Some((was, t)) if *was == down && *t != u32::MAX => *t += ROUND,
                        _ => self.keyed.push((down, ROUND)),
                    }
                    b.ui.answer(Answer::Level(0), ROUND, &mut b.chip);
                }
                Some(Probe::Level(t)) => {
                    assert!(b.ui.part == Part::Hide && t.hears == b.ui.here.hears);
                    b.ui.answer(Answer::Level(self.dbm), ROUND, &mut b.chip);
                }
                None => {}
                p => panic!("{p:?}"),
            }
            if b.chip.bytes[LEARNED as usize..][..4] != kept[..] {
                self.late = 400;
            }
        }
    }

    /// What was sent since the last time, read by the length of the signs. `|` is the end of a transmission.
    fn read(&mut self, dot: u32) -> String {
        let (mut out, mut code) = (String::new(), 1usize);
        let letters = b"__ETIANMSURWDKGOHVF_L_PJBXCYZQ__54_3___2__+____16=/_____7___8_90";
        for (down, ms) in self.keyed.drain(..) {
            if down {
                assert!((ms as i32 - dot as i32).abs() <= 10 || (ms as i32 - 3 * dot as i32).abs() <= 10, "a sign of {ms} ms, a dot is {dot}");
                code = code << 1 | (ms > 2 * dot) as usize;
            } else if ms > 2 * dot {
                if code > 1 {
                    out.push(letters[code] as char);
                }
                code = 1;
                if ms == u32::MAX {
                    out.push('|');
                } else if ms > 5 * dot && !out.is_empty() {
                    out.push(' ');
                }
            }
        }
        if code > 1 {
            out.push(letters[code] as char);
        }
        out
    }
}

/// It calls, waits, and calls again, and everybody who reads Morse knows whose radio that is. So does this radio's own reader.
#[test]
fn a_hidden_radio() {
    let mut t = Table::new(HAM, Part::Hide);
    t.b.check(&SILENCE);
    t.go(3_000);
    assert!(t.keyed.is_empty() && t.b.ui.permit().is_none(), "nobody has started it");
    // The pauses: 30 seconds, and the arrows choose others.
    t.b.keys("uuuuuuu");
    t.b.check(&SILENCE);
    t.b.keys("ddddddd");
    t.b.check(&SILENCE);
    t.b.keys("um");
    t.b.check(&SILENCE);
    t.go(100_000);
    let heard = t.keyed.clone();
    assert_eq!(t.read(80), "FOX DE KJ7XQZ|FOX DE KJ7XQZ|FOX DE KJ7XQZ|", "{heard:?}");
    // Read as "SSB and Morse" does it, from how strong it is.
    let mut m = Morse::NEW;
    for (down, ms) in heard {
        for _ in 0..ms.min(3_000) / 5 {
            m.hear(if down { -85 } else { -119 }, 5);
        }
    }
    let text = String::from_utf8_lossy(&m.text[..m.n as usize]).to_string();
    assert!(text.contains("DE KJ7XQZ"), "{text}");
    // Any key ends it, at once.
    t.b.keys("x");
    for key in [Key::Exit, Key::Menu, Key::Up, Key::Digit(5), Key::Band, Key::Hash, Key::Side2] {
        t.b.keys("m");
        t.go(3_000);
        assert!(t.b.ui.permit().is_some(), "it doesn't send");
        t.b.tap(key);
        assert!(t.b.ui.permit().is_none() && t.b.ui.hides(), "{key:?} doesn't end it");
        t.b.check(&SILENCE);
        t.go(60_000);
        assert!(t.b.ui.permit().is_none(), "it's back");
    }
    // Also one that's held, and whatever it does elsewhere.
    for key in [Key::Side2, Key::Menu, Key::Band, Key::Up, Key::Digit(3), Key::Hash, Key::Vfo, Key::Ab, Key::Side1, Key::Star, Key::Exit] {
        if !t.b.ui.hides() {
            t.b.hold(Key::Exit);
            t.b.open(Part::Hide);
        }
        t.b.keys("m");
        t.go(3_000);
        assert!(t.b.ui.permit().is_some(), "it doesn't send");
        t.b.hold(key);
        assert!(t.b.ui.permit().is_none(), "{key:?}, held, doesn't end it");
        t.b.check(&SILENCE);
        t.b.ui.locked = false;
    }
    if !t.b.ui.hides() {
        t.b.hold(Key::Exit);
        t.b.open(Part::Hide);
    }
    // And the talk button is for talking.
    t.b.keys("m");
    t.go(3_000);
    t.b.talk(true);
    assert_eq!(t.b.ui.screen, Screen::Talking);
    t.b.talk(false);
    assert!(t.b.ui.permit().is_none());
}

#[test]
fn a_hidden_radio_is_polite_and_ends() {
    let mut t = Table::new(HAM, Part::Hide);
    t.b.keys("m");
    // Somebody talks: it waits until they're through.
    t.dbm = -90;
    t.go(40_000);
    assert!(t.keyed.is_empty() && t.b.ui.permit().is_none(), "into somebody else's words");
    t.b.check(&SILENCE);
    t.dbm = -121;
    t.go(2_000);
    assert!(t.b.ui.permit().is_some());
    t.b.check(&SILENCE);
    // After an hour it's over.
    let begun = t.b.ui.now;
    while t.b.ui.now - begun < 3_540_000 {
        t.go(20_000);
    }
    t.keyed.clear();
    t.go(50_000);
    assert!(!t.keyed.is_empty(), "it ended too early");
    t.go(120_000);
    t.keyed.clear();
    t.go(120_000);
    assert!(t.keyed.is_empty() && t.b.ui.permit().is_none(), "it goes on and on");
    // The last of the battery is for its owner.
    t.b.keys("m");
    t.go(500);
    assert!(t.b.ui.permit().is_some());
    t.b.check(&Status { flat: true, ..SILENCE });
    assert!(t.b.ui.permit().is_none(), "the battery is flat, and it goes on");
    t.go(60_000);
    assert!(t.b.ui.permit().is_none());
    // And it doesn't even begin with it: it says why.
    t.b.keys("m");
    assert_eq!(t.b.ui.notice(), Some(Notice::Flat));
    for _ in 0..200 {
        t.go(ROUND);
        assert!(t.b.ui.permit().is_none());
    }
}

/// Not on family channels, not without the license, not into a repeater, not without a call sign. It says why, and green does nothing.
#[test]
fn who_may_not_hide_a_radio() {
    let nobody = |b: &mut Bench, why: &str| {
        b.open(Part::Hide);
        b.check(&SILENCE);
        for _ in 0..20 {
            b.keys("m");
            for _ in 0..200 {
                b.wait(5, &SILENCE);
                if let Some(p) = b.ui.probe(&mut b.chip) {
                    assert!(matches!(p, Probe::Level(_)), "{why}");
                    b.ui.answer(Answer::Level(-121), 5, &mut b.chip);
                }
                assert!(b.ui.permit().is_none() && !b.ui.texting, "{why}");
            }
        }
        b.check(&SILENCE);
        b.hold(Key::Exit);
    };
    in_every_language(|lang| {
        let mut b = bench(Kept { owner: EVERYTHING, ..USED });
        b.ui.speak(lang);
        b.sign("KJ7XQZ");
        nobody(&mut b, "a family channel");
        let mut b = bench(Kept { group: Group::Ham, ..USED });
        b.ui.speak(lang);
        nobody(&mut b, "without the license");
        let mut b = bench(HAM);
        b.ui.speak(lang);
        nobody(&mut b, "without a call sign");
        b.sign("KJ7XQZ");
        // "Long Lake" is a repeater.
        b.ui.tune(Place { group: Group::Mine, n: 1 }, &mut b.chip);
        nobody(&mut b, "a repeater");
    });
}

/// Somebody who knows every letter at once gets through all of them, and the radio remembers how far they were.
#[test]
fn a_good_student() {
    let mut t = Table::new(USED, Part::Learn);
    t.b.check(&SILENCE);
    let (mut answers, mut met, mut asked, mut first) = (0, vec![], vec![0; 37], false);
    let order = b"KMURESNAPTLWIJZFOYVG5/Q92H38B47C1D60X";
    for turn in 0..2_000_000 {
        t.go(ROUND);
        let (step, known, _, letter, offers) = t.b.ui.rooms.keying().lesson();
        if turn % 2_000 == 0 {
            t.b.check(&SILENCE);
        }
        match step {
            Step::New(left) => {
                if met.last() != Some(&letter) {
                    met.push(letter);
                    t.keyed.clear();
                    first = true;
                }
                if first && left < 3 {
                    // It has been played once, and that was all of it, also when the memory chip was busy just before.
                    first = false;
                    let heard = t.read(66);
                    assert_eq!(heard.trim(), (order[letter as usize] as char).to_string(), "a new letter, for the first time");
                }
                assert_eq!(letter, known - 1);
            }
            Step::Asks => {
                t.keyed.clear();
                t.go(1_800);
                let heard = t.read(66);
                assert_eq!(heard.trim_matches(|c| c == ' ' || c == '|').chars().last(), Some(order[letter as usize] as char), "it plays something else: {heard:?}");
                let many = known.min(4) as usize;
                let mut o = offers[..many].to_vec();
                assert!(o.contains(&letter) && o.iter().all(|&x| x < known));
                o.sort();
                o.dedup();
                assert_eq!(o.len(), many, "the same letter twice: {offers:?}");
                asked[letter as usize] += 1;
                let key = offers[..many].iter().position(|&x| x == letter).unwrap() as u8 + 1;
                t.b.tap(Key::Digit(key));
                assert_eq!(t.b.ui.rooms.keying().lesson().0, Step::Right);
                t.keyed.clear();
                answers += 1;
            }
            _ => {}
        }
        if known == 37 && answers > 500 {
            break;
        }
    }
    assert_eq!(met, (0..37).collect::<Vec<u8>>());
    assert!((280..620).contains(&answers), "{answers} answers");
    assert!(asked.iter().all(|&n| n > 0), "{asked:?}");
    // The next day.
    t.b.keys("x");
    assert_eq!(t.b.ui.part, Part::List);
    let chip = t.b.chip.clone();
    let mut b = bench(USED);
    b.chip = chip;
    b.open(Part::Learn);
    assert_eq!(b.ui.rooms.keying().lesson().1, 37);
    // Something else at that place isn't a lesson.
    b.keys("x");
    b.chip.bytes[LEARNED as usize + 1] = 200;
    b.keys("m");
    assert_eq!(b.ui.rooms.keying().lesson().1, 1);
}

/// A wrong answer: it shows and plays the right one, and half of the way to the next letter is gone.
#[test]
fn a_wrong_answer() {
    let mut t = Table::new(USED, Part::Learn);
    let mut rights = 0;
    for _ in 0..4_000 {
        t.go(100);
        let (step, known, right, letter, offers) = t.b.ui.rooms.keying().lesson();
        if step != Step::Asks {
            continue;
        }
        t.go(600);
        if right < 6 {
            t.b.tap(Key::Digit(offers.iter().position(|&x| x == letter).unwrap() as u8 + 1));
            rights += 1;
            continue;
        }
        assert_eq!(known, 2);
        // Keys that mean nothing here.
        t.b.keys("34567890");
        assert_eq!(t.b.ui.rooms.keying().lesson().0, Step::Asks);
        t.b.tap(Key::Digit(offers[..2].iter().position(|&x| x != letter).unwrap() as u8 + 1));
        t.keyed.clear();
        assert_eq!((t.b.ui.rooms.keying().lesson().0, t.b.ui.rooms.keying().lesson().2), (Step::Wrong, 3));
        t.b.check(&SILENCE);
        t.go(1_000);
        assert_eq!(t.read(66).chars().next(), Some(b"KM"[letter as usize] as char), "it plays it once more");
        // Faster, slower, and never beyond what's sensible.
        t.b.keys("uuuuuuuuuuuuuuuuuuuuuuuu");
        t.b.check(&SILENCE);
        t.b.keys("dddddddddddddddddddddddddddddddddddd");
        t.b.check(&SILENCE);
        assert!(rights >= 6);
        return;
    }
    panic!("it never asked");
}

#[test]
fn every_screen_of_morse() {
    in_every_language(|lang| {
        let mut t = Table::new(HAM, Part::Hide);
        t.b.ui.speak(lang);
        t.b.ui.repaint();
        for keys in ["", "u", "u", "u", "m", "x", "dddddm"] {
            t.b.keys(keys);
            t.b.check(&SILENCE);
            for _ in 0..12 {
                t.go(1_900);
                t.b.check(&SILENCE);
            }
        }
        let mut t = Table::new(USED, Part::Learn);
        t.b.ui.speak(lang);
        t.b.ui.repaint();
        for i in 0..60 {
            t.go(700);
            t.b.check(&SILENCE);
            t.b.tap(Key::Digit(1 + i % 2));
            t.b.check(&SILENCE);
        }
        for w in [Say::Hide, Say::Learn] {
            assert!(Line::new().say(w, &mut t.b.chip).text().len() <= 18);
        }
    });
}
