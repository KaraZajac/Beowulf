//! A quiet channel: is it really the quietest, and does the green key lead there?

use super::*;

/// Listens for so many milliseconds. `busy` says for how many of a hundred moments somebody is on this frequency.
fn listen(b: &mut Bench, ms: u32, busy: &dyn Fn(u32) -> u32, dice: &mut u32) -> std::collections::BTreeSet<u32> {
    let mut seen = std::collections::BTreeSet::new();
    let end = b.ui.now + ms;
    while b.ui.now < end {
        let Some(p) = b.ui.probe(&mut b.chip) else {
            b.wait(5, &SILENCE);
            continue;
        };
        let Probe::Level(t) = p else { panic!("{p:?}") };
        seen.insert(t.hears);
        *dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let on = (*dice >> 12) % 100 < busy(t.hears);
        b.ui.answer(Answer::Level(if on { -80 } else { -119 }), if on { 34 } else { 14 }, &mut b.chip);
        b.wait(if on { 34 } else { 14 }, &SILENCE);
    }
    seen
}

#[test]
fn the_quietest_family_channel() {
    let mut dice = 3;
    for quiet in [2u8, 5, 9, 17, 22] {
        let mut b = bench(USED);
        b.open(Part::Quiet);
        b.check(&SILENCE);
        // Somebody everywhere, but only half as much there.
        let seen = listen(&mut b, 30_000, &|hz| if hz == family::hears(quiet) { 10 } else { 30 }, &mut dice);
        assert_eq!(seen, (1..=22).map(family::hears).collect());
        b.check(&SILENCE);
        listen(&mut b, 31_000, &|hz| if hz == family::hears(quiet) { 10 } else { 30 }, &mut dice);
        let (_, rounds, spent) = b.ui.rooms.quiet().so_far();
        assert!(rounds > 100 && (60_000..60_100).contains(&spent), "{rounds} rounds in {spent} ms");
        // After a minute the radio hears its channel again.
        assert_eq!(b.ui.probe(&mut b.chip), None);
        b.check(&SILENCE);
        b.keys("m");
        assert_eq!((b.ui.screen, b.at()), (Screen::Channel, (Group::Family, quiet as u16)));
        b.check(&SILENCE);
    }
    // If all of them are quiet it's none that has a drawback: not 1, where everybody begins, and none with little power.
    let mut b = bench(USED);
    b.open(Part::Quiet);
    listen(&mut b, 61_000, &|_| 0, &mut dice);
    b.keys("m");
    assert_eq!(b.at(), (Group::Family, 2));
    // Lime does it once more, and red leads back to the list.
    b.open(Part::Quiet);
    listen(&mut b, 61_000, &|_| 0, &mut dice);
    b.keys("b");
    assert!(b.ui.probe(&mut b.chip).is_some());
    b.check(&SILENCE);
    b.keys("x");
    assert_eq!((b.ui.part, Ui::app(b.ui.row, !0).unwrap()), (Part::List, Part::Quiet));
}

/// A ham on a ham channel gets a frequency where radios talk directly, never the one where everybody calls, and may talk there.
#[test]
fn a_quiet_frequency_for_hams() {
    let mut dice = 9;
    let ham = Kept { owner: EVERYTHING, group: Group::Ham, ..USED };
    let mut b = bench(ham);
    b.ui.settle(&mut b.chip);
    b.open(Part::Quiet);
    let seen = listen(&mut b, 61_000, &|hz| if hz == 147_480_000 { 0 } else { 20 }, &mut dice);
    assert_eq!(seen.len(), 22);
    assert!(seen.iter().all(|hz| (146_400_000..=146_580_000).contains(hz) || (147_420_000..=147_570_000).contains(hz)) && !seen.contains(&146_520_000), "{seen:?}");
    b.check(&SILENCE);
    b.keys("m");
    assert_eq!((b.ui.screen, b.ui.here.hears, b.ui.here.talks, b.ui.here.sends), (Screen::Channel, 147_480_000, 147_480_000, Tone::None));
    b.check(&SILENCE);
    b.talk(true);
    assert_eq!(b.ui.permit().map(|p| p.hz()), Some(147_480_000));
    b.talk(false);
    // Without the license it's about family channels, wherever the radio is.
    let mut b = bench(Kept { owner: Owner { ham: false, ..EVERYTHING }, group: Group::Ham, ..USED });
    b.open(Part::Quiet);
    assert!(listen(&mut b, 2_000, &|_| 0, &mut dice).iter().all(|&hz| family::on(hz).is_some()));
}

#[test]
fn every_screen_of_the_quiet_channel() {
    in_every_language(|lang| {
        for ham in [false, true] {
            let mut b = bench(Kept { owner: EVERYTHING, group: if ham { Group::Ham } else { Group::Family }, ..USED });
            b.ui.speak(lang);
            b.open(Part::Quiet);
            let mut dice = 5;
            for _ in 0..8 {
                b.check(&SILENCE);
                listen(&mut b, 8_000, &|hz| hz / 5_000 % 7 * 14, &mut dice);
            }
            b.check(&SILENCE);
        }
    });
}
