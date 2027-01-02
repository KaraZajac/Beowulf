//! Faults that somebody who only read the code found on 2027-01-01, after 700,000 random key presses had found none. Each test says what happened until 0.8.0.

use super::*;
use crate::exam::pack::{ALL as EXAMS_THERE, PACK};
use crate::exam::EXAMS;
use crate::ui::finder::VOICE;
use crate::ui::texts::OWNER;

const EVERYWHERE: Kept = Kept { owner: EVERYTHING, zips: [98101, 98040, 0, 0, 0], ..USED };

/// The app with this name, from the orange key on.
fn orange(b: &mut Bench, app: Part) {
    b.keys("e");
    let at = (0..).position(|n| Ui::app(n, !0).unwrap() == app).unwrap();
    b.keys(&"d".repeat(at));
    b.keys("m");
}

/// Somebody hears the hams directly, where a repeater listens, and opens an app with the orange key. That ends it: "Hide a radio" and "Messages" would think that it's an ordinary channel, and send into the repeater.
#[test]
fn nothing_goes_into_a_repeater_after_hearing_directly() {
    for app in [Part::Hide, Part::Texts, Part::Share] {
        let mut b = bench(EVERYWHERE);
        b.sign("KJ7XQZ");
        b.keys("b24");
        b.wait(1_500, &SILENCE);
        let c = b.ui.here;
        assert!(c.talks != 0 && c.talks != c.hears, "a repeater");
        b.option(Row::Direct);
        assert!(b.ui.direct && b.ui.here.hears == c.talks);
        orange(&mut b, app);
        assert!(!b.ui.direct && b.ui.here.hears == c.hears, "{app:?}");
        b.keys("m");
        for _ in 0..1_000 {
            b.wait(5, &SILENCE);
            if let Some(Probe::Level(_)) = b.ui.probe(&mut b.chip) {
                b.ui.answer(Answer::Level(-121), 5, &mut b.chip);
            }
            b.ui.text_round(false, false, &mut b.chip);
            assert_eq!(b.ui.permit(), None, "{app:?} sends");
        }
    }
}

/// All channels at once, and the scan, in frequency mode: never where the chip can't tune to, and never where the law forbids to listen. From 868.950 the mark went to a cell phone's tower by itself.
#[test]
fn nobody_gets_past_the_ends() {
    for (khz, step) in [("868950", 7), ("868975", 4), ("619500", 7), ("018100", 7), ("896000", 7), ("960000", 7)] {
        let mut b = bench(EVERYWHERE);
        b.keys("o");
        b.keys(khz);
        b.wait(2_100, &SILENCE);
        b.ui.kept.vfo.step = step;
        b.keys("s");
        assert_eq!(b.ui.screen, Screen::Busy);
        for _ in 0..3 * 49 {
            let Some(Probe::Level(t)) = b.ui.probe(&mut b.chip) else { panic!() };
            assert!(tunes(t.hears), "on {khz} it listens to {}", t.hears);
            b.ui.answer(Answer::Level(if t.hears > 868_900_000 { -60 } else { -120 }), 10, &mut b.chip);
        }
        b.check(&SILENCE);
        b.keys("m");
        assert!(tunes(b.ui.here.hears));
    }
    for khz in ["018000", "087500", "108000", "137000", "174000", "200000", "260000", "350000", "390000", "400000", "520000", "619975", "851000", "868975", "896000", "902000", "928000", "960000"] {
        for step in 0..STEPS.len() as u8 {
            for key in [Key::Up, Key::Down] {
                let mut b = bench(EVERYWHERE);
                b.keys("o");
                b.keys(khz);
                b.wait(2_100, &SILENCE);
                b.ui.kept.vfo.step = step;
                b.hold(key);
                for _ in 0..30 {
                    assert!(tunes(b.ui.here.hears), "from {khz} in steps of {}: {}", STEPS[step as usize], b.ui.here.hears);
                    b.wait(HOP, &SILENCE);
                }
            }
        }
    }
}

/// "Find a transmitter" listens where the channel is. Above 671 MHz it listened 671 MHz lower, with the speaker on.
#[test]
fn the_finder_on_high_channels() {
    for khz in ["146520", "446006", "619000", "851012", "868900", "902500", "935012", "960000"] {
        let mut b = bench(EVERYWHERE);
        b.keys("o");
        b.keys(khz);
        b.wait(2_100, &SILENCE);
        b.open(Part::Finder);
        let Some(Probe::Trace(what)) = b.ui.probe(&mut b.chip) else { panic!("it doesn't look") };
        assert_eq!(((what & (VOICE - 1)) * 50, what & VOICE), (b.ui.here.hears, 0), "{khz}");
    }
}

/// Whoever passes a whole practice exam has done that first step, also if the last answer was wrong.
#[test]
fn a_passed_exam_with_a_wrong_end() {
    for right in [true, false] {
        let mut b = bench(USED);
        b.chip.bytes[EXAMS as usize..][..PACK.len()].copy_from_slice(&PACK);
        b.open(Part::Exam);
        b.keys("mb");
        for i in 1..=EXAMS_THERE[0].groups {
            let (_, r, ..) = b.ui.rooms.quiz().now();
            b.tap(Key::Digit(if right || i < EXAMS_THERE[0].groups { r } else { r % 4 + 1 }));
            b.keys("m");
        }
        let done = &b.chip.bytes[steps::DONE as usize..][..4];
        assert_eq!(!u16::from_le_bytes([done[2], done[3]]) >> steps::PASS & 1, 1, "the last one right: {right}");
    }
}

/// On the family channels one text in thirty seconds is allowed. One that somebody breaks off was on the air as well: three of them went out within two and a half seconds.
#[test]
fn a_text_that_is_broken_off_counts() {
    let mut b = bench(EVERYWHERE);
    b.sign("KIM");
    // They've read what the rules say about it, and agreed.
    b.chip.bytes[OWNER as usize + 1] = 1;
    let sum = memory::checksum(&b.chip.bytes[OWNER as usize..][..10]).to_le_bytes();
    b.chip.bytes[OWNER as usize + 10..][..2].copy_from_slice(&sum);
    b.open(Part::Texts);
    b.wait(35_000, &SILENCE);
    b.keys("mdm");
    let mut ended = None;
    for _ in 0..3 {
        while !b.ui.texting {
            b.wait(5, &SILENCE);
            b.ui.text_round(false, false, &mut b.chip);
        }
        let now = b.ui.now;
        assert!(ended.is_none_or(|e| now - e >= 29_000), "{} ms after the last one", now - ended.unwrap_or(0));
        for _ in 0..160 {
            b.wait(5, &SILENCE);
        }
        assert!(b.ui.permit().is_some(), "it isn't on the air");
        ended = Some(b.ui.now);
        b.keys("xmmdm");
    }
}

/// What the scan of the watch list leaves out is a channel. When another one is deleted, the lines move up, and it isn't that line: 5 was skipped instead of 2.
#[test]
fn what_is_left_out_after_deleting() {
    let mhz = |n: u32| 146_000_000 + n * 100_000;
    let seen = |b: &mut Bench| {
        let mut t = turns(&rounds(b, 3_000, &SILENCE));
        t.sort();
        t.dedup();
        t
    };
    let mut b = listener(9, &[2, 5, 7]);
    b.keys("aa");
    while b.ui.tuning().hears != mhz(2) {
        b.wait(10, &SILENCE);
    }
    b.keys("*");
    assert_eq!(seen(&mut b), [mhz(5), mhz(7)]);
    b.keys("x");
    b.open(Part::Edit);
    while b.ui.rank != 1 {
        b.keys("d");
    }
    b.keys("mddddmm");
    b.work();
    b.hold(Key::Exit);
    b.keys("aa");
    assert_eq!(seen(&mut b).len(), 2, "both that are still on the list");
}

/// The talk button ends the first questions. Afterwards nothing is asked any more: red led from the licenses to "What's it for?", and saving one's call sign to family channel 1.
#[test]
fn the_talk_button_ends_the_first_questions() {
    let mut b = bench(Kept::NEW);
    assert_eq!(b.ui.screen, Screen::Uses);
    b.talk(true);
    b.talk(false);
    b.wait(OFFER, &SILENCE);
    assert!(b.ui.screen == Screen::Channel && !b.ui.asking);
    b.option(Row::License);
    b.keys("x");
    assert_eq!(b.ui.screen, Screen::Options);
    b.hold(Key::Exit);
    b.keys("b3");
    let was = b.at();
    b.hold(Key::Menu);
    let (rows, n) = b.ui.rows();
    b.keys(&"d".repeat(rows[..n as usize].iter().position(|&r| r == Row::Call).unwrap()));
    b.keys("m");
    b.write("KJ7XQZ");
    b.keys("m");
    assert_eq!((b.ui.screen, b.at()), (Screen::Settings, was));
}

/// A call has stopped the music, and its owner goes on to another of their places. The music doesn't come back there: what came instead was family channel 1, by itself.
#[test]
fn another_place_while_a_call_stops_the_music() {
    let mut b = bench(EVERYWHERE);
    b.keys("b24");
    b.wait(STAYED, &SILENCE);
    b.keys("b5");
    b.wait(STAYED, &SILENCE);
    assert!(b.ui.music() != 0);
    b.wait(3_000, &SPEECH);
    assert!(b.ui.guest && b.ui.music() == 0);
    b.hold(Key::Band);
    b.keys("dm");
    b.wait(1_000, &SILENCE);
    b.keys("m");
    let at = b.at();
    b.wait(10_000, &SILENCE);
    assert_eq!((b.at(), b.ui.guest), (at, false));
}

/// The talk button while music plays, and the channel before that was the weather. Nobody can talk there, so the music stays on, and the radio says why: it went to the weather, and the music never came back.
#[test]
fn the_talk_button_between_music_and_the_weather() {
    let mut b = bench(EVERYWHERE);
    b.keys("*");
    b.wait(STAYED, &SILENCE);
    b.keys("b1");
    b.wait(1_000, &SILENCE);
    b.keys("b5");
    b.wait(20_000, &SILENCE);
    let (at, music) = (b.at(), b.ui.music());
    assert!(music != 0 && b.ui.kept.last.group == Group::Weather);
    b.talk(true);
    assert_eq!(b.ui.notice(), Some(Notice::NoTalking(Why::OnlyListening(Use::Music))));
    b.talk(false);
    b.wait(20_000, &SILENCE);
    assert_eq!((b.at(), b.ui.music()), (at, music));
}

/// Red ends hearing directly on a GMRS repeater's channel, and then the screen has the channel's own frequency again, not the one where the repeater listens.
#[test]
fn the_frequency_after_hearing_a_repeater_directly() {
    let mut b = bench(EVERYWHERE);
    b.ui.tune(Place { group: Group::Family, n: 25 }, &mut b.chip);
    b.check(&SILENCE);
    b.option(Row::Direct);
    b.check(&SILENCE);
    assert!(b.ui.direct);
    b.keys("x");
    assert!(!b.ui.direct);
    b.check(&SILENCE);
}
