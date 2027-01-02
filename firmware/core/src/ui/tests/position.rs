//! "Where am I?": does it find the place, and does the answer get to where it's wanted? What the radio hears is what the lists say about that place (`position::heard`). How well it does with hills and houses in between,
//! `tools/position.py` and `examples/position.rs` find out.

use super::*;
use crate::lists::Spot;
use crate::position::{heard, LOWEST as FIRST_STEP, STEPS as DIAL};
use crate::ui::position::Stage;

/// Downtown Seattle, and a town an hour away.
const SEATTLE: Spot = Spot { y: 7_836, x: 15_018 };
const TACOMA: Spot = Spot { y: 7_750, x: 14_987 };

/// The radio listens at this place until it has an answer, or for so many milliseconds. Returns the milliseconds.
fn listen(b: &mut Bench, at: Option<Spot>, most: u32) -> u32 {
    let (dial, weather) = at.map_or(([30; DIAL], [-121; 7]), |at| heard(&mut b.chip, at));
    let (began, mut tuned, mut steps) = (b.ui.now, (0, 0), vec![]);
    while b.ui.now - began < most && !matches!(b.ui.rooms.position().stage, Stage::Tells | Stage::Done) {
        // Nothing of it is in the speaker, and the radio's own channel stays what it was.
        assert_eq!((b.ui.music(), b.ui.screen), (0, Screen::Extra));
        let t = b.ui.now;
        match b.ui.probe(&mut b.chip) {
            Some(Probe::Level(t)) => {
                assert!(t.wide && !t.am && t.squelch > 0);
                let c = (0..7).find(|&c| channels::weather(c) == t.hears).expect("not a weather channel");
                b.ui.answer(Answer::Level(weather[c as usize] as i16), 6, &mut b.chip);
            }
            Some(Probe::Dial(hz)) => {
                if hz != tuned.0 {
                    tuned = (hz, t);
                    steps.push(hz);
                }
                // That takes its time (`Radio::answer`).
                let a = if t - tuned.1 < 150 { Answer::Gone } else { Answer::Level(dial[(hz - FIRST_STEP) as usize / 100_000] as i16 - 107) };
                b.ui.answer(a, 5, &mut b.chip);
            }
            p => assert_eq!(p, None),
        }
        b.wait(5, &SILENCE);
        if b.ui.now % 500 < 5 {
            b.check(&SILENCE);
        }
    }
    // Every step of the dial once, in order.
    assert!(steps.iter().enumerate().all(|(i, &hz)| hz == FIRST_STEP + i as u32 * 100_000), "{steps:?}");
    assert!(steps.len() == DIAL || b.ui.now - began >= most, "{}", steps.len());
    b.check(&SILENCE);
    b.ui.now - began
}

fn stage(b: &mut Bench) -> Stage {
    b.ui.rooms.position().stage
}

/// From the apps: half a minute later it says where it is, and the green key gives that to a place, the one for journeys unless somebody chooses another.
#[test]
fn from_the_apps() {
    let mut b = bench(Kept { zips: [98_101, 0, 0, 0, 0], areas: [7; 5], ..USED });
    b.open(Part::Position);
    b.check(&SILENCE);
    assert_eq!(b.ui.probe(&mut b.chip), None, "it waits until somebody wants it to listen");
    b.keys("m");
    b.check(&SILENCE);
    let took = listen(&mut b, Some(TACOMA), 90_000);
    assert!((30_000..36_000).contains(&took), "{took} ms");
    let f = b.ui.rooms.position().answer().unwrap();
    assert!(f.sure && f.code / 100 == 984 && f.state == *b"WA" && f.town.starts_with(b"Tacoma"), "{f:?}");
    assert_eq!(b.ui.probe(&mut b.chip), None, "the radio is back on its channel");
    // Which place is that?
    b.keys("m");
    b.check(&SILENCE);
    assert_eq!((b.ui.screen, b.ui.row, b.ui.kept.place, b.ui.kept.zips), (Screen::Places, 4, 0, [98_101, 0, 0, 0, 0]), "nothing has changed yet");
    b.keys("m");
    b.check(&SILENCE);
    assert_eq!((b.ui.screen, b.ui.kept.place, b.ui.kept.zips, b.ui.kept.areas), (Screen::Found, 4, [98_101, 0, 0, 0, f.code], [7, 7, 7, 7, UNKNOWN]));
    // What was found is used up: whoever opens the places now goes there, and nothing is written over.
    b.keys("m");
    assert_eq!(b.ui.screen, Screen::Channel);
    b.hold(Key::Band);
    assert_eq!((b.ui.screen, b.ui.zip), (Screen::Places, None));
    b.keys("dm");
    assert_eq!((b.ui.screen, b.ui.kept.place, b.ui.kept.zips), (Screen::Found, 0, [98_101, 0, 0, 0, f.code]));
}

/// Home instead: then its old ZIP code is gone, and somebody has seen the new one beside it first.
#[test]
fn another_place() {
    let mut b = bench(Kept { zips: [98_101, 98_052, 0, 0, 0], ..USED });
    b.open(Part::Position);
    b.keys("m");
    listen(&mut b, Some(TACOMA), 90_000);
    b.keys("mdm");
    assert_eq!((b.ui.screen, b.ui.kept.place, b.ui.kept.zips[0] / 100, b.ui.kept.zips[1..] == [98_052, 0, 0, 0]), (Screen::Found, 0, 984, true));
    // Or nowhere: red leads out, and nothing has changed.
    let mut b = bench(Kept { zips: [98_101, 98_052, 0, 0, 0], ..USED });
    b.open(Part::Position);
    b.keys("m");
    listen(&mut b, Some(TACOMA), 90_000);
    b.keys("mx");
    assert_eq!((b.ui.screen, b.ui.kept.zips), (Screen::Channel, [98_101, 98_052, 0, 0, 0]));
    // A digit types another code over the marked one, as always.
    b.open(Part::Position);
    b.keys("m");
    listen(&mut b, Some(TACOMA), 90_000);
    b.keys("m9");
    assert_eq!((b.ui.screen, b.ui.slot, b.ui.code, b.ui.digits), (Screen::Zip, 4, 9, 1));
}

/// The very first questions: the lime key finds the ZIP code, and it stands there as if somebody had typed it. Red leads back to the question at any time.
#[test]
fn from_the_first_questions() {
    let mut b = bench(Kept::NEW);
    b.keys("b");
    assert_eq!((b.ui.screen, b.ui.asking), (Screen::Zip, true));
    b.check(&SILENCE);
    b.keys("b");
    assert_eq!((b.ui.part, b.ui.screen, stage(&mut b)), (Part::Position, Screen::Extra, Stage::Tells));
    b.check(&SILENCE);
    b.keys("x");
    assert_eq!((b.ui.screen, b.ui.asking, b.ui.digits), (Screen::Zip, true, 0), "back to the question");
    b.keys("bm");
    listen(&mut b, Some(SEATTLE), 90_000);
    b.keys("m");
    b.check(&SILENCE);
    let code = b.ui.code;
    assert_eq!((b.ui.screen, b.ui.asking, b.ui.slot, b.ui.digits, code / 100, b.ui.zip.map(|z| z.code)), (Screen::Zip, true, 0, 5, 981, Some(code)));
    assert_eq!(b.ui.kept.zips, [0; 5], "it's only typed in");
    // Whoever knows better changes it. Green goes on, as always.
    b.keys("m");
    assert_eq!((b.ui.screen, b.ui.asking, b.ui.kept.zips), (Screen::Found, true, [code, 0, 0, 0, 0]));
    b.keys("m");
    assert_eq!((b.ui.screen, b.ui.asking), (Screen::Licenses, true));
}

/// Somewhere new: the radio asks for a ZIP code, for the place for journeys, and the lime key finds that.
#[test]
fn on_a_journey() {
    let mut b = bench(Kept { zips: [98_101, 0, 0, 0, 0], ..USED });
    b.ui.tell(Notice::Elsewhere);
    b.keys("mb");
    assert_eq!((b.ui.part, b.ui.slot), (Part::Position, 4));
    b.keys("m");
    listen(&mut b, Some(TACOMA), 90_000);
    b.keys("mm");
    assert_eq!((b.ui.screen, b.ui.kept.place, b.ui.kept.zips[0], b.ui.kept.zips[4] / 100), (Screen::Found, 4, 98_101, 984));
}

/// Without any station it isn't sure, says so, and has nothing to give away. Green listens once more.
#[test]
fn not_sure() {
    let mut b = bench(Kept { zips: [98_101, 0, 0, 0, 0], ..USED });
    b.open(Part::Position);
    b.keys("m");
    listen(&mut b, None, 90_000);
    assert!(!b.ui.rooms.position().answer().unwrap().sure);
    assert_eq!(stage(&mut b), Stage::Done);
    b.keys("m");
    assert_eq!((b.ui.screen, stage(&mut b)), (Screen::Extra, Stage::Weather));
    // The second time it's outside.
    listen(&mut b, Some(SEATTLE), 90_000);
    assert!(b.ui.rooms.position().answer().unwrap().sure);
    b.keys("m");
    assert_eq!(b.ui.screen, Screen::Places);
}

/// Red stops it at any moment, and then back. The talk button talks on the radio's own channel, whatever it's listening to, and a held red key leads home.
#[test]
fn in_the_middle() {
    let mut b = bench(USED);
    b.open(Part::Position);
    b.keys("m");
    let all = listen(&mut b, Some(SEATTLE), 90_000);
    for ms in [3, 20, 60, 400, 9_000, all - 150, all - 60, all - 10] {
        let mut b = bench(Kept { owner: EVERYTHING, ..USED });
        b.keys("5");
        b.wait(2_000, &SILENCE);
        let own = family::hears(5);
        assert_eq!(b.ui.tuning().hears, own);
        b.open(Part::Position);
        b.keys("m");
        listen(&mut b, Some(SEATTLE), ms);
        b.talk(true);
        assert_eq!(b.ui.permit().map(|p| p.hz()), Some(family::talks(5)), "after {ms} ms");
        assert_eq!((b.ui.probe(&mut b.chip), b.ui.music()), (None, 0));
        b.talk(false);
        assert_eq!((b.ui.screen, b.ui.tuning().hears, b.ui.probe(&mut b.chip)), (Screen::Channel, own, None));
        b.open(Part::Position);
        b.keys("m");
        listen(&mut b, Some(SEATTLE), ms);
        assert_ne!(stage(&mut b), Stage::Done, "{ms} ms are too long for this");
        b.keys("x");
        assert_eq!((stage(&mut b), b.ui.screen, b.ui.probe(&mut b.chip)), (Stage::Tells, Screen::Extra, None));
        b.check(&SILENCE);
        b.keys("m");
        listen(&mut b, Some(SEATTLE), 90_000);
        assert!(b.ui.rooms.position().answer().unwrap().sure, "after it was stopped at {ms} ms");
        b.keys("x");
        assert_eq!((b.ui.part, Ui::app(b.ui.row, !0).unwrap()), (Part::List, Part::Position));
        b.keys("m");
        assert_eq!((b.ui.part, stage(&mut b)), (Part::Position, Stage::Tells));
        b.keys("m");
        listen(&mut b, Some(SEATTLE), ms);
        b.hold(Key::Exit);
        assert_eq!((b.ui.screen, b.ui.probe(&mut b.chip), b.ui.tuning().hears), (Screen::Channel, None, own));
    }
}

/// Without the lists there's nothing to compare with.
#[test]
fn without_lists() {
    let mut chip = Chip::blank();
    let mut ui = Ui::start(USED, &mut chip);
    ui.key(Key::Exit, Press::Tap, &mut chip);
    let mut b = Bench { ui, chip, p: Picture::new(), shift: 0 };
    b.open(Part::Position);
    b.keys("m");
    assert_eq!(b.ui.notice(), Some(Notice::NoLists));
}

/// All of its screens in all languages.
#[test]
fn in_all_languages() {
    in_every_language(|lang| {
        for at in [Some(TACOMA), None] {
            let mut b = bench(Kept { zips: [98_101, 0, 0, 0, 0], ..USED });
            b.ui.speak(lang);
            b.open(Part::Position);
            b.check(&SILENCE);
            b.keys("m");
            listen(&mut b, at, 90_000);
            if at.is_some() {
                b.keys("m");
                b.check(&SILENCE);
            }
        }
        let mut b = bench(Kept::NEW);
        b.ui.speak(lang);
        b.keys("b");
        b.check(&SILENCE);
    });
}
