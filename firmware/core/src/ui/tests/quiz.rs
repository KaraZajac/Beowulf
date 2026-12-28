//! Practicing for the license: is every question on the screen as the examiners wrote it, does one get through all of them, and is an exam a real one?

use super::*;
use crate::exam::pack::ALL;
use crate::exam::{GROUPS, PASSES};
use crate::letters::LANGUAGES;
use crate::ui::quiz::KNOWN;

/// A radio with the questions in its memory chip.
fn student() -> Bench {
    let mut b = bench(USED);
    b.chip.bytes[LANGUAGES as usize..][..tongues::PACK.len()].copy_from_slice(&tongues::PACK);
    b.open(Part::Exam);
    b
}

fn answer(b: &mut Bench, right: bool) -> u16 {
    let (q, r, picked, ..) = b.ui.rooms.quiz().now();
    assert_eq!(picked, 0, "answered already");
    b.tap(Key::Digit(if right { r } else { r % 4 + 1 }));
    q
}

/// Without its questions, or with a chip from another version, it says that a computer can bring them.
#[test]
fn without_questions() {
    let mut b = bench(USED);
    b.open(Part::Exam);
    b.check(&SILENCE);
    b.keys("1234mbud#");
    b.check(&SILENCE);
    assert_eq!(b.ui.part, Part::Exam);
    b.keys("x");
    assert_eq!((b.ui.part, Ui::other(b.ui.row).1), (Part::List, Part::Exam));
}

/// Every question with its answers, word for word, in lines that fit, and with a number in front of each answer.
#[test]
fn as_the_examiners_wrote_them() {
    let mut b = student();
    let mut seen = vec![false; ALL.len()];
    for _ in 0..ALL.len() {
        let q = b.ui.rooms.quiz().now().0 as usize;
        assert!(!std::mem::replace(&mut seen[q], true), "{} for the second time", ALL[q].id);
        let mut parts = vec![String::new(); 5];
        let lines = b.ui.rooms.quiz().all();
        assert!(lines.len() < 48);
        for (what, line) in &lines {
            let part = &mut parts[(what & 7) as usize];
            assert_eq!(what & 8 != 0, what & 7 > 0 && part.is_empty(), "{}: a number in front of {line:?}", ALL[q].id);
            assert!(crate::fonts::BODY.width(line.as_bytes()) <= if what & 7 == 0 { 147 } else { 133 }, "{}: {line:?} is too long", ALL[q].id);
            if !part.is_empty() && !line.is_empty() && !part.ends_with('-') {
                part.push(' ');
            }
            part.push_str(line);
        }
        assert_eq!(parts.iter().map(String::as_str).collect::<Vec<_>>(), ALL[q].text, "{}", ALL[q].id);
        assert_eq!(b.ui.rooms.quiz().now().1, ALL[q].right + 1);
        answer(&mut b, true);
        b.keys("m");
    }
    // All of them are known now. It says so, also the next day.
    assert_eq!(b.ui.rooms.quiz().now().3 as usize, ALL.len());
    b.check(&SILENCE);
    b.keys("x");
    assert_eq!(b.ui.part, Part::List, "red doesn't lead back");
    b.open_again();
    b.check(&SILENCE);
    // Another exam is always possible, and says how it was. Then it's still true that all of them are known.
    b.keys("b");
    for n in 0..GROUPS {
        answer(&mut b, n >= 20);
        b.keys("m");
    }
    let now = b.ui.rooms.quiz().now();
    assert_eq!((now.4, now.5, now.3 as usize), (99, GROUPS - 20, ALL.len()));
    b.check(&SILENCE);
    b.keys("m");
    assert_eq!((b.ui.part, b.ui.rooms.quiz().now().4, b.ui.rooms.quiz().now().3 as usize), (Part::Exam, 101, ALL.len()));
    b.check(&SILENCE);
    // Green begins anew.
    b.keys("m");
    assert_eq!(b.ui.rooms.quiz().now().3, 0);
    b.check(&SILENCE);
}

impl Bench {
    /// Out to the channel, and into the practice again, as on the next day.
    fn open_again(&mut self) {
        self.hold(Key::Exit);
        self.open(Part::Exam);
    }
}

/// What was wrong comes back after four others, and what one knew doesn't, also on the next day.
#[test]
fn what_was_wrong_comes_back() {
    let mut b = student();
    let mut known = vec![];
    for round in 0..12 {
        let wrong = answer(&mut b, false);
        b.check(&SILENCE);
        assert_eq!(b.ui.rooms.quiz().now().3 as usize, known.len());
        for _ in 0..3 {
            b.keys("m");
            let q = answer(&mut b, true);
            assert!(q != wrong && !known.contains(&q), "round {round}");
            known.push(q);
        }
        b.keys("m");
        assert_eq!(answer(&mut b, true), wrong, "round {round}");
        known.push(wrong);
        assert_eq!(b.ui.rooms.quiz().now().3 as usize, known.len());
        b.keys("m");
        if round % 4 == 3 {
            b.open_again();
            assert_eq!(b.ui.rooms.quiz().now().3 as usize, known.len(), "it forgot");
        }
        assert!(!known.contains(&b.ui.rooms.quiz().now().0));
    }
    // An answer counts once. Other keys mean nothing here.
    let before = b.ui.rooms.quiz().now();
    b.keys("5678900#*m");
    assert_eq!(b.ui.rooms.quiz().now(), before);
    answer(&mut b, true);
    let after = b.ui.rooms.quiz().now();
    b.keys("12341234");
    assert_eq!(b.ui.rooms.quiz().now(), after);
    // Questions of another year: nothing of the old ones counts.
    b.chip.bytes[KNOWN as usize] ^= 1;
    b.open_again();
    assert_eq!(b.ui.rooms.quiz().now().3, 0);
}

/// One question of each group, in their order, and 26 right ones pass. The red key ends it early.
#[test]
fn an_exam() {
    for rights in [0, PASSES - 1, PASSES, GROUPS] {
        let mut b = student();
        b.keys("b");
        let mut groups = vec![];
        for n in 1..=GROUPS {
            assert_eq!(b.ui.rooms.quiz().now().4, n);
            b.check(&SILENCE);
            let q = answer(&mut b, n <= rights) as usize;
            groups.push(&ALL[q].id[..3]);
            b.check(&SILENCE);
            b.keys("m");
        }
        assert_eq!(groups.windows(2).filter(|w| w[0] != w[1]).count(), 34, "{groups:?}");
        assert_eq!(b.ui.rooms.quiz().now().5, rights);
        b.check(&SILENCE);
        // Nothing to answer any more.
        b.keys("1234ud");
        b.check(&SILENCE);
        b.keys("m");
        assert_eq!(b.ui.rooms.quiz().now().4, 0);
        assert_eq!(b.ui.rooms.quiz().now().3, rights as u16, "what one knew in the exam counts");
        b.check(&SILENCE);
        b.keys("b");
        answer(&mut b, true);
        b.keys("mx");
        assert_eq!((b.ui.part, b.ui.rooms.quiz().now().4), (Part::Exam, 0));
        b.keys("x");
        assert_eq!(b.ui.part, Part::List);
    }
}

/// Long ones can be scrolled, and the right answer is on the screen as soon as one has answered.
#[test]
fn long_questions() {
    let mut b = student();
    let mut longest = 0;
    for turn in 0..ALL.len() {
        let lines = b.ui.rooms.quiz().all();
        longest = longest.max(lines.len());
        for keys in ["u", "d", "d", "d", "d", "d", "d", "d", "d", "u"] {
            if turn % 9 == 0 {
                b.keys(keys);
                b.check(&SILENCE);
            }
        }
        let right = b.ui.rooms.quiz().now().1;
        answer(&mut b, true);
        let top = b.ui.rooms.quiz().top() as usize;
        assert!(lines[top..].iter().take(8).any(|l| l.0 == right | 8), "the right one can't be seen");
        if turn % 9 == 0 {
            b.check(&SILENCE);
        }
        b.keys("m");
    }
    assert!((25..48).contains(&longest), "{longest} lines at most");
}

#[test]
fn every_screen_of_the_exam() {
    in_every_language(|lang| {
        let mut b = student();
        b.ui.speak(lang);
        b.ui.repaint();
        for keys in ["", "1", "m", "2", "d", "b", "3", "m", "x"] {
            b.keys(keys);
            b.check(&SILENCE);
        }
        b.keys("b");
        for n in 0..GROUPS {
            answer(&mut b, n % 4 > 0);
            b.keys("m");
        }
        b.check(&SILENCE);
        assert!(Line::new().say(crate::extra_words::Say::Exam, &mut b.chip).text().len() <= 18);
    });
}
