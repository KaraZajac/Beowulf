//! Finding a transmitter: somebody walks towards it, turns around, loses it, and comes so close that the receiver can't measure it any more.

use super::*;
use crate::extra_words::Say;
use crate::ui::finder::{BEEP, UNCLEAN, VOICE};

const FOX: Kept = Kept { owner: EVERYTHING, group: Group::Ham, ..USED };

/// A transmitter, and this radio's receiver. `dbm` is what arrives at the antenna, and `noise` what does all the time: next to nothing out in the woods, a lot beside a computer.
struct Fox {
    b: Bench,
    dbm: f32,
    noise: f32,
    dice: u32,
    /// What the chip's filter holds back 10 and 25 kHz beside a signal, and from where on it can't measure any more.
    holds: [f32; 2],
    most: f32,
    beeps: Vec<(u32, u32)>,
    voiced: u32,
    rounds: u32,
}

impl Fox {
    fn new() -> Fox {
        let mut b = bench(FOX);
        b.ui.settle(&mut b.chip);
        b.open(Part::Finder);
        Fox { b, dbm: -150.0, noise: -121.0, dice: 5, holds: [31.0, 58.0], most: -42.0, beeps: vec![], voiced: 0, rounds: 0 }
    }

    /// What the chip reads there: noise and the signal without what the filter holds back, and it wobbles. It says so if there's hardly more than noise.
    fn reads(&mut self, off: u32) -> i16 {
        self.dice = self.dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let wobble = (self.dice >> 16) as f32 / 65_536.0 * 4.0 - 2.0;
        let back = match off {
            0 => 0.0,
            10_000 => self.holds[0],
            25_000 => self.holds[1],
            _ => panic!("it listens {off} Hz beside it"),
        };
        let left = self.dbm - back;
        let both = 10.0 * (10f32.powf(left / 10.0) + 10f32.powf(self.noise / 10.0)).log10();
        (both.min(self.most) + wobble) as i16 - if left < self.noise + 8.0 { UNCLEAN } else { 0 }
    }

    /// So many milliseconds, a round of the main loop at a time.
    fn go(&mut self, ms: u32) {
        let end = self.b.ui.now + ms;
        let here = self.b.ui.here.hears;
        while self.b.ui.now < end {
            let Some(Probe::Trace(what)) = self.b.ui.probe(&mut self.b.chip) else { panic!("it doesn't look") };
            let (hz, beep) = ((what & (VOICE - 1)) * 50, what >> BEEP);
            let mut took = 6;
            if beep > 0 {
                self.beeps.push((self.b.ui.now, beep));
                took += 34;
            }
            self.voiced += (what & VOICE != 0) as u32;
            self.rounds += 1;
            assert!(beep == 0 || what & VOICE == 0, "a beep into somebody's words");
            let dbm = self.reads(hz - here);
            self.b.ui.answer(Answer::Level(dbm), took, &mut self.b.chip);
            self.b.wait(took, &SILENCE);
        }
    }

    fn number(&mut self) -> u8 {
        self.b.ui.rooms.finder().now().0
    }
    fn range(&mut self) -> u8 {
        self.b.ui.rooms.finder().now().1
    }
}

/// From where it can barely be heard up to standing on it, and away again. The number goes with it all the way, also where the receiver alone has long been at its end.
#[test]
fn a_walk_to_the_fox() {
    // Nobody knows where the real chip's meter ends, or what its filter holds back.
    for (most, holds) in [(-42.0, [31.0, 58.0]), (-54.0, [31.0, 58.0]), (-30.0, [20.0, 45.0]), (-50.0, [20.0, 48.0]), (-42.0, [45.0, 70.0]), (0.0, [31.0, 58.0]), (-52.0, [22.0, 70.0])] {
        walk(most, holds, -121.0);
    }
    // Beside a computer the noise is as strong as somebody far away. Then there's less room beside the frequency.
    for (most, holds) in [(-42.0, [31.0, 58.0]), (-54.0, [31.0, 58.0]), (-30.0, [20.0, 45.0]), (0.0, [31.0, 58.0])] {
        for noise in [-109.0, -100.0, -94.0, -90.0] {
            walk(most, holds, noise);
        }
    }
}

fn walk(most: f32, holds: [f32; 2], noise: f32) {
    let mut f = Fox::new();
    (f.most, f.holds, f.noise) = (most, holds, noise);
    // It gets to know the noise, and never takes it for somebody.
    f.go(2_000);
    assert!(f.beeps.is_empty() && f.voiced == 0, "it beeps at noise of {noise} dBm");
    assert_eq!((f.number(), f.range()), (0, 0), "nobody there");
    f.b.check(&SILENCE);
    let mut seen = vec![];
    for dbm in (-108..=-2).step_by(2).chain((-108..=-4).rev().step_by(2)) {
        f.dbm = dbm as f32;
        f.go(700);
        let n = f.number() as i32;
        if (dbm as f32) < noise + 6.0 {
            assert_eq!(n, 0, "{n} at {dbm} dBm, with noise of {noise}");
        } else if (dbm as f32) > noise + 10.0 {
            assert!((n - (dbm + 125)).abs() <= 6, "{n} at {dbm} dBm, range {}, {most} dBm at most, {holds:?}, noise {noise}", f.range());
        }
        seen.push(f.range());
        f.b.check(&SILENCE);
    }
    assert_eq!((seen[0], *seen.iter().max().unwrap(), *seen.last().unwrap()), (0, 2, 0), "{seen:?}");
}

/// Whoever turns around with the radio at the chest sees where it's weakest.
#[test]
fn turning_around() {
    for dbm in [-95.0, -70.0, -30.0, -8.0] {
        let mut f = Fox::new();
        f.dbm = dbm;
        f.go(3_000);
        // Once around in twelve seconds. Behind the body there are 14 dB less.
        let behind = 200.0;
        for step in 0..120 {
            let away = ((step as f32 * 3.0 - behind) / 40.0).abs().min(1.0);
            f.dbm = dbm - 14.0 * (1.0 - away);
            f.go(100);
        }
        let v = f.b.ui.rooms.finder().bars();
        let (at, least) = v[v.len() - 60..].iter().enumerate().min_by_key(|e| e.1).unwrap();
        assert!((at as f32 * 6.0 - behind).abs() < 25.0, "{dbm} dBm: weakest at {} degrees, it's at {behind}", at * 6);
        assert!((*least as f32 - (dbm - 14.0 + 125.0)).abs() < 6.0, "{dbm} dBm: {least}");
        f.b.check(&SILENCE);
    }
}

/// It goes off and comes back, as foxes do, also in the middle of a look beside its frequency. The number is right again soon, and never far too high.
#[test]
fn a_fox_with_pauses() {
    for noise in [-121.0, -100.0, -94.0, -90.0] {
        pauses(noise);
    }
    // A signal as wide as an FM station isn't weaker beside its middle: then it stays where it is.
    let mut f = Fox::new();
    (f.holds, f.dbm) = ([0.0, 3.0], -30.0);
    f.go(5_000);
    assert_eq!(f.range(), 0);
}

fn pauses(noise: f32) {
    let mut f = Fox::new();
    f.noise = noise;
    // The first time it comes from nowhere, and much too strong: the number is only roughly right, until it has been weaker once.
    f.dbm = -20.0;
    f.go(3_000);
    assert!((f.number() as i32 - 105).abs() <= 10, "{}", f.number());
    f.dbm = -55.0;
    f.go(3_000);
    for round in 0..60 {
        f.dbm = -20.0;
        f.go(2_500 + 37 * round);
        let n = f.number() as i32;
        assert!((n - 105).abs() <= 6, "round {round}: {n}, noise {noise}");
        f.dbm = -150.0;
        // The first time it doesn't know the noise here yet. Then only the look at the frequency itself tells it, once a second.
        f.go(if round == 0 { 1_500 } else { 200 * 3 });
        for _ in 0..5 {
            f.go(100);
            let n = f.number();
            assert!(n == 0, "round {round}: {n}, and it's off, noise {noise}");
        }
    }
}

/// Beside a computer, and nobody there: nothing to see, no beep, and with the lime key no noise either.
#[test]
fn noise_is_nobody() {
    for noise in [-121.0, -105.0, -94.0, -85.0] {
        let mut f = Fox::new();
        f.noise = noise;
        for key in ["", "b"] {
            f.b.keys(key);
            f.go(30_000);
            assert!(f.beeps.is_empty() && f.voiced == 0 && f.b.ui.rooms.finder().bars().iter().all(|&v| v == 0), "{noise} dBm");
            f.b.check(&SILENCE);
        }
        // Somebody a little stronger than that is found all the same.
        f.dbm = noise + 14.0;
        f.go(1_000);
        assert!((f.number() as f32 - (f.dbm + 125.0)).abs() < 5.0 && f.voiced > 0, "{} with noise of {noise}", f.number());
    }
}

/// Faster and higher the stronger it is, and silent if there's nobody. Or what's on the air instead.
#[test]
fn it_beeps() {
    let mut f = Fox::new();
    f.go(3_000);
    assert!(f.beeps.is_empty() && f.voiced == 0);
    let mut before = (0, 0);
    for dbm in [-100.0, -80.0, -60.0, -40.0, -15.0] {
        f.dbm = dbm;
        f.go(1_000);
        f.beeps.clear();
        f.go(4_000);
        let now = (f.beeps.len(), f.beeps.last().unwrap().1);
        assert!(now.0 > before.0 && now.1 > before.1, "{dbm} dBm: {now:?} after {before:?}");
        before = now;
    }
    assert!(before.0 >= 16, "{before:?}");
    assert_eq!(f.voiced, 0);
    // The lime key: to hear it. Close by it has to beep all the same, because it doesn't listen on its frequency then.
    f.b.keys("b");
    f.b.check(&SILENCE);
    f.beeps.clear();
    f.go(2_000);
    assert!(f.range() > 0 && f.beeps.len() > 5 && f.voiced == 0);
    f.dbm = -80.0;
    f.go(3_000);
    (f.beeps, f.voiced, f.rounds) = (vec![], 0, 0);
    f.go(2_000);
    assert!(f.beeps.is_empty() && f.voiced == f.rounds, "{} of {} rounds", f.voiced, f.rounds);
    f.dbm = -150.0;
    f.go(1_000);
    f.voiced = 0;
    f.go(1_000);
    assert_eq!(f.voiced, 0, "noise in the speaker");
    // Red leads back to the list, to its line.
    f.b.keys("x");
    assert_eq!((f.b.ui.part, Ui::app(f.b.ui.row, !0).unwrap()), (Part::List, Part::Finder));
    f.b.check(&SILENCE);
}

#[test]
fn every_screen_of_the_finder() {
    in_every_language(|lang| {
        let mut f = Fox::new();
        f.b.ui.speak(lang);
        f.b.check(&SILENCE);
        for dbm in [-150.0, -99.0, -101.0, -60.0, -45.0, -3.0, -150.0, -80.0] {
            f.dbm = dbm;
            for _ in 0..12 {
                f.go(230);
                f.b.check(&SILENCE);
            }
            f.b.keys("b");
        }
        assert!(Line::new().say(Say::Finder, &mut f.b.chip).text().len() <= 18);
    });
}
