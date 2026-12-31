//! Practicing for the license: does one choose the exam, is every question on the screen as the examiners wrote it, does one get through all of them, is an exam a real one, and does each of the three
//! remember by itself?

use super::*;
use crate::exam::pack::{Set, ALL, PACK};
use crate::exam::{EXAMS, MOST};
use crate::memory::SECTOR;
use crate::extra_words::Say;
use crate::ui::draw::{at, bar, fill, put, GREEN, INK, PAPER, SOFT};
use crate::ui::quiz::{CHOICES, KNOWN};

const TECHNICIAN: usize = 0;
const GENERAL: usize = 1;
const EXTRA: usize = 2;

/// A radio with the questions in its memory chip, and the list of the exams on its screen.
fn school() -> Bench {
    let mut b = bench(USED);
    b.chip.bytes[EXAMS as usize..][..PACK.len()].copy_from_slice(&PACK);
    b.open(Part::Exam);
    b
}

/// And somebody who has chosen one of them.
fn student(n: usize) -> Bench {
    let mut b = school();
    b.choose(n);
    b
}

fn answer(b: &mut Bench, right: bool) -> u16 {
    let (q, r, picked, ..) = b.ui.rooms.quiz().now();
    assert_eq!(picked, 0, "answered already");
    b.tap(Key::Digit(if right { r } else { r % 4 + 1 }));
    q
}

impl Bench {
    /// From the list of the exams into the n-th one.
    fn choose(&mut self, n: usize) {
        assert_eq!(self.ui.rooms.quiz().of().many, 0, "there's no list");
        while self.ui.row != n as u8 {
            self.keys("d");
        }
        self.keys("m");
        assert_eq!(self.ui.rooms.quiz().of().many as usize, ALL[n].questions.len());
    }

    /// Out to the channel, and into the practice again, as on the next day. The mark is at the exam that one had.
    fn open_again(&mut self, n: usize) {
        self.hold(Key::Exit);
        self.open(Part::Exam);
        assert_eq!((self.ui.rooms.quiz().of().many, self.ui.row as usize), (0, n));
        self.keys("m");
    }

    fn knows(&mut self) -> usize {
        self.ui.rooms.quiz().now().3 as usize
    }

    /// Between these two rows the screen looks like a sheet of paper with this on it.
    fn looks(&mut self, from: i16, to: i16, with: impl Fn(&mut Picture, &mut Chip)) {
        self.check(&SILENCE);
        let mut want = Picture::new();
        fill(&mut want, 0, 0, W, H, PAPER);
        with(&mut want, &mut self.chip);
        for y in from..to {
            for x in 0..W {
                assert_eq!(self.p.at(x, y), want.at(x, y), "at {x}, {y}");
            }
        }
    }
}

/// Without its questions, or with half of them, it says that a computer can bring them.
#[test]
fn without_questions() {
    for half in [false, true] {
        let mut b = bench(USED);
        if half {
            b.chip.bytes[EXAMS as usize..][..PACK.len()].copy_from_slice(&PACK);
            b.chip.bytes[EXAMS as usize..][..64].fill(0xFF);
        }
        let before = b.chip.bytes.clone();
        b.open(Part::Exam);
        b.check(&SILENCE);
        b.keys("1234mbud#");
        b.check(&SILENCE);
        assert_eq!(b.ui.part, Part::Exam);
        b.keys("x");
        assert_eq!((b.ui.part, Ui::other(b.ui.row, !0).unwrap().1), (Part::List, Part::Exam));
        assert!(b.chip.bytes == before, "it has written something down");
    }
}

/// First one chooses. Red leads from the questions back to the exams, with the mark at the same one, and from there to the other extras.
#[test]
fn which_exam() {
    let mut b = school();
    b.check(&SILENCE);
    assert_eq!(b.ui.row, 0);
    // Around both ends. Other keys mean nothing here.
    for (keys, row) in [("u", 2), ("d", 0), ("1234567890*#b", 0), ("dd", 2), ("d", 0), ("d", 1)] {
        b.keys(keys);
        b.check(&SILENCE);
        assert_eq!((b.ui.part, b.ui.row), (Part::Exam, row), "{keys}");
    }
    for (n, set) in ALL.iter().enumerate() {
        b.choose(n);
        b.check(&SILENCE);
        let of = b.ui.rooms.quiz().of();
        assert_eq!((of.many as usize, of.groups, of.passes), (set.questions.len(), set.groups, set.passes));
        b.keys("x");
        b.check(&SILENCE);
        assert_eq!((b.ui.part, b.ui.row as usize), (Part::Exam, n));
    }
    b.keys("x");
    assert_eq!((b.ui.part, Ui::other(b.ui.row, !0).unwrap().1), (Part::List, Part::Exam));
    // A side key leads out of the list, and out of the questions.
    for keys in ["", "m"] {
        b.hold(Key::Exit);
        b.open(Part::Exam);
        b.keys(keys);
        b.tap(Key::Side1);
        assert_eq!(b.ui.screen, Screen::Channel, "{keys}");
    }
}

/// The mark is at the exam that was chosen last, also when somebody has changed their mind a thousand times.
#[test]
fn it_remembers_which_exam() {
    let mut b = school();
    for turn in 0..2_100 {
        let n = [EXTRA, GENERAL, GENERAL, TECHNICIAN, GENERAL][turn % 5];
        b.choose(n);
        if turn % 100 == 7 || turn > 2_090 {
            b.open_again(n);
        }
        b.keys("x");
    }
    // Only another one is written down, and the sector is made new when it's full.
    let n = b.chip.bytes[CHOICES as usize + 2..][..SECTOR as usize - 2].iter().filter(|b| **b != 0xFF).count();
    assert!((1_000..2_000).contains(&n), "{n}");
    for turn in 0..3_200 {
        b.choose([GENERAL, EXTRA][turn % 2]);
        b.keys("x");
    }
    b.keys("m");
    b.open_again(EXTRA);
    let all = &b.chip.bytes[CHOICES as usize..][..SECTOR as usize];
    let n = all[2..].iter().filter(|b| **b != 0xFF).count();
    assert!(n < 1_500 && all[2 + n..].iter().all(|b| *b == 0xFF), "it wasn't made new: {n}");
}

/// Every question with its answers, word for word, in lines that fit, and with a number in front of each answer.
fn as_the_examiners_wrote_them(n: usize) {
    let mut b = student(n);
    let all = &ALL[n].questions;
    let mut seen = vec![false; all.len()];
    for turn in 0..all.len() {
        let q = b.ui.rooms.quiz().now().0 as usize;
        if turn < 12 {
            b.looks(0, 13, |c, _| bar(c, all[q].id.as_bytes(), format!("{turn}/{}", all.len()).as_bytes()));
        }
        assert!(!std::mem::replace(&mut seen[q], true), "{} for the second time", all[q].id);
        let mut parts = vec![String::new(); 5];
        let lines = b.ui.rooms.quiz().all();
        assert!(lines.len() < 52);
        for (what, line) in &lines {
            let part = &mut parts[(what & 7) as usize];
            assert_eq!(what & 8 != 0, what & 7 > 0 && part.is_empty(), "{}: a number in front of {line:?}", all[q].id);
            assert!(crate::fonts::BODY.width(line.as_bytes()) <= if what & 7 == 0 { 147 } else { 133 }, "{}: {line:?} is too long", all[q].id);
            // Between words a line ends where a space was, behind a hyphen where there was none.
            if !line.is_empty() && all[q].text[(what & 7) as usize].as_bytes().get(part.len()) == Some(&b' ') {
                part.push(' ');
            }
            part.push_str(line);
        }
        assert_eq!(parts.iter().map(String::as_str).collect::<Vec<_>>(), all[q].text, "{}", all[q].id);
        assert_eq!(b.ui.rooms.quiz().now().1, all[q].right + 1);
        answer(&mut b, true);
        b.keys("m");
    }
    // All of them are known now. It says so, also the next day.
    assert_eq!(b.knows(), all.len());
    b.check(&SILENCE);
    b.keys("x");
    b.check(&SILENCE);
    assert_eq!((b.ui.part, b.ui.rooms.quiz().of().many), (Part::Exam, 0), "red doesn't lead back");
    b.open_again(n);
    b.check(&SILENCE);
    // Another exam is always possible, and says how it was. Then it's still true that all of them are known.
    b.keys("b");
    let groups = ALL[n].groups;
    for i in 0..groups {
        answer(&mut b, i >= 20);
        b.keys("m");
    }
    let now = b.ui.rooms.quiz().now();
    assert_eq!((now.4, now.5, now.3 as usize), (99, groups - 20, all.len()));
    b.check(&SILENCE);
    b.keys("m");
    assert_eq!((b.ui.part, b.ui.rooms.quiz().now().4, b.knows()), (Part::Exam, 101, all.len()));
    b.check(&SILENCE);
    // Green begins anew.
    b.keys("m");
    assert_eq!(b.knows(), 0);
    b.check(&SILENCE);
}

#[test]
fn technician_as_the_examiners_wrote_it() {
    as_the_examiners_wrote_them(TECHNICIAN);
}

#[test]
fn general_as_the_examiners_wrote_it() {
    as_the_examiners_wrote_them(GENERAL);
}

#[test]
fn extra_as_the_examiners_wrote_it() {
    as_the_examiners_wrote_them(EXTRA);
}

/// What was wrong comes back after three others, and what one knew doesn't, also on the next day.
#[test]
fn what_was_wrong_comes_back() {
    for n in 0..ALL.len() {
        let mut b = student(n);
        let mut known = vec![];
        for round in 0..12 {
            let wrong = answer(&mut b, false);
            b.check(&SILENCE);
            assert_eq!(b.knows(), known.len());
            for _ in 0..3 {
                b.keys("m");
                let q = answer(&mut b, true);
                assert!(q != wrong && !known.contains(&q), "round {round}");
                known.push(q);
            }
            b.keys("m");
            assert_eq!(answer(&mut b, true), wrong, "round {round}");
            known.push(wrong);
            assert_eq!(b.knows(), known.len());
            b.keys("m");
            if round % 4 == 3 {
                b.open_again(n);
                assert_eq!(b.knows(), known.len(), "it forgot");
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
    }
}

/// Each exam has its own memory. One that begins anew, or gets other questions, takes nothing from the others.
#[test]
fn each_exam_remembers_by_itself() {
    let mut b = school();
    let many = [5, 11, 3];
    for round in 1..=2 {
        for (n, many) in many.into_iter().enumerate() {
            b.choose(n);
            assert_eq!(b.knows(), (round - 1) * many);
            for i in 0..many {
                answer(&mut b, true);
                if i + 1 < many {
                    b.keys("m");
                }
            }
            b.keys("x");
            b.check(&SILENCE);
        }
    }
    b.choose(EXTRA);
    b.open_again(EXTRA);
    // General has other questions the next year. What one knew of the old ones doesn't count, but everything else does.
    b.chip.bytes[(KNOWN + GENERAL as u32 * SECTOR) as usize] ^= 1;
    b.open_again(EXTRA);
    b.keys("x");
    for (n, knows) in [10, 0, 6].into_iter().enumerate() {
        b.choose(n);
        assert_eq!(b.knows(), knows, "{}", ALL[n].name);
        answer(&mut b, true);
        b.keys("x");
    }
    // Everything it writes down is in its own four sectors, but for the ten right answers that are one of the first steps.
    let before = school().chip.bytes;
    let changed: Vec<u32> = (0..before.len() as u32 / SECTOR).filter(|i| before[(i * SECTOR) as usize..][..SECTOR as usize] != b.chip.bytes[(i * SECTOR) as usize..][..SECTOR as usize]).collect();
    assert_eq!(changed, (KNOWN / SECTOR..=CHOICES / SECTOR).chain([steps::DONE / SECTOR]).collect::<Vec<_>>());
    assert_eq!((CHOICES - KNOWN) / SECTOR, MOST as u32);
}

/// What was wrong in one exam comes back there and not in another one, where the same number is another question or none at all.
#[test]
fn a_wrong_one_stays_in_its_exam() {
    let mut b = student(EXTRA);
    let mut wrong = 0;
    while wrong < ALL[GENERAL].questions.len() as u16 {
        wrong = answer(&mut b, false);
        b.keys("m");
    }
    b.keys("x");
    for n in [GENERAL, TECHNICIAN] {
        b.choose(n);
        for _ in 0..12 {
            let q = answer(&mut b, true) as usize;
            assert!(q < ALL[n].questions.len(), "{} has no question {q}", ALL[n].name);
            b.keys("m");
        }
        assert_eq!(b.knows(), 12);
        b.keys("x");
    }
}

/// What somebody knew with 0.4.0, which had only the first exam, still counts.
#[test]
fn what_one_knew_with_0_4_0_counts() {
    let mut b = school();
    b.chip.bytes[KNOWN as usize..CHOICES as usize + SECTOR as usize].fill(0xFF);
    // Its checksum, and then 64 bytes for the questions. These four are known.
    b.chip.bytes[KNOWN as usize..][..2].copy_from_slice(&[0xBD, 0xB2]);
    let known = [0u16, 9, 200, 396];
    for q in known {
        b.chip.bytes[KNOWN as usize + 2 + q as usize / 8] &= !(1 << (q % 8));
    }
    b.hold(Key::Exit);
    b.open(Part::Exam);
    b.check(&SILENCE);
    b.keys("m");
    assert_eq!(b.knows(), 4);
    for _ in 0..393 {
        assert!(!known.contains(&answer(&mut b, true)));
        b.keys("m");
    }
    assert_eq!((b.ui.rooms.quiz().now().4, b.knows()), (101, 397));
}

/// One question of each group, in their order, and 26 or 37 right ones pass. The red key ends it early.
#[test]
fn an_exam() {
    for (n, Set { groups, passes, questions, .. }) in ALL.iter().enumerate() {
        for rights in [0, passes - 1, *passes, *groups] {
            let mut b = student(n);
            b.keys("b");
            let mut had = vec![];
            for i in 1..=*groups {
                assert_eq!(b.ui.rooms.quiz().now().4, i);
                b.check(&SILENCE);
                let q = answer(&mut b, i <= rights) as usize;
                had.push(&questions[q].id[..3]);
                b.check(&SILENCE);
                b.keys("m");
            }
            assert_eq!(had.windows(2).filter(|w| w[0] != w[1]).count(), *groups as usize - 1, "{had:?}");
            assert_eq!(b.ui.rooms.quiz().now().5, rights);
            let (word, ink) = if rights >= *passes { (Say::Passed, GREEN) } else { (Say::NotPassed, INK) };
            b.looks(20, 100, |c, m| {
                put(c, format!("{rights}/{groups}").as_bytes(), at(W / 2, 46).name().mid().ink(ink));
                put(c, Line::new().say(word, m).text(), at(W / 2, 72).head().mid());
                put(c, Line::new().say_with(Say::Enough, *passes as u32, m).text(), at(W / 2, 92).mid().ink(SOFT));
            });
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
            assert_eq!((b.ui.part, b.ui.rooms.quiz().now().4, b.ui.rooms.quiz().of().many as usize), (Part::Exam, 0, questions.len()));
            b.keys("x");
            assert_eq!((b.ui.part, b.ui.rooms.quiz().of().many), (Part::Exam, 0));
            b.keys("x");
            assert_eq!(b.ui.part, Part::List);
        }
    }
}

/// The end of an exam, and that one knows everything, are screens of their own. Whatever comes after them is painted as a whole, also if it's the same question as before.
#[test]
fn after_the_end_every_question_is_painted_anew() {
    let mut b = student(TECHNICIAN);
    // Everything is known. An exam begins, is broken off, and begins again, often with the same question.
    for _ in 0..ALL[TECHNICIAN].questions.len() {
        answer(&mut b, true);
        b.keys("m");
    }
    b.check(&SILENCE);
    let (mut last, mut same) = (u16::MAX, 0);
    for turn in 0..60 {
        b.keys("b");
        b.check(&SILENCE);
        let q = b.ui.rooms.quiz().now().0;
        same += (std::mem::replace(&mut last, q) == q) as u32;
        // Sometimes with an answer, or scrolled.
        b.keys(["", "", "1", "d"][turn % 4]);
        b.check(&SILENCE);
        b.keys("x");
        b.check(&SILENCE);
        assert_eq!(b.ui.rooms.quiz().now().4, 101);
    }
    assert!(same > 2, "never the same question twice");
}

/// Long ones can be scrolled, and the right answer is on the screen as soon as one has answered.
#[test]
fn long_questions() {
    let mut longest = 0;
    for (n, set) in ALL.iter().enumerate() {
        let mut b = student(n);
        for turn in 0..set.questions.len() {
            let lines = b.ui.rooms.quiz().all();
            longest = longest.max(lines.len());
            for keys in ["u", "d", "d", "d", "d", "d", "d", "d", "d", "d", "u"] {
                if turn % 19 == 0 || lines.len() > 40 {
                    b.keys(keys);
                    b.check(&SILENCE);
                }
            }
            let right = b.ui.rooms.quiz().now().1;
            answer(&mut b, true);
            let top = b.ui.rooms.quiz().top() as usize;
            assert!(lines[top..].iter().take(8).any(|l| l.0 == right | 8), "the right one can't be seen");
            if turn % 19 == 0 {
                b.check(&SILENCE);
            }
            b.keys("m");
        }
    }
    assert!((45..52).contains(&longest), "{longest} lines at most");
}

#[test]
fn every_screen_of_the_exam() {
    in_every_language(|lang| {
        let mut b = school();
        b.ui.speak(lang);
        b.ui.repaint();
        for keys in ["", "d", "d", "m", "1", "m", "2", "d", "b", "3", "m", "x", "x", "u", "m"] {
            b.keys(keys);
            b.check(&SILENCE);
        }
        b.keys("b");
        for n in 0..ALL[GENERAL].groups {
            answer(&mut b, n % 4 > 0);
            b.keys("m");
        }
        b.check(&SILENCE);
        assert!(Line::new().say(Say::Exam, &mut b.chip).text().len() <= 18);
    });
}
