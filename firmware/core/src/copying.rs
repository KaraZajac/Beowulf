//! Finding out what another radio is set to: somebody holds its talk button close by, and this one works out the frequency and the tone.
//!
//! The radio chip can count the frequency of the strongest signal it gets, below or above 300 MHz, about five times a second. When three
//! readings agree it's believed, and the chip listens there for a tone. How to ask the chip is from Kestrel's app for this.

use crate::codes::Tone;
use crate::family;
use crate::ui::Tuning;
use crate::within;

/// A question to the receiver. While somebody asks, it does nothing else.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Probe {
    /// How strong is the signal there?
    Level(Tuning),
    /// Which frequency is strongest, below or above 300 MHz? Ask until there's an answer.
    Count { high: bool },
    /// Which tone does the signal on this frequency carry? Ask until there's an answer. Weaker than `least`, in dBm, is nobody.
    Tone { hz: u32, least: i16 },
    /// SSB and Morse from this frequency into the speaker, for as long as somebody asks, and how strong is it?
    Sideband(u32),
    /// How strong is it on this frequency, over and over, with or without what's heard there, and perhaps a beep first? `ui/finder.rs` says how that fits into one number.
    Trace(u32),
    /// A tone for Morse, on the air or in the speaker, or none, as `ui/keying.rs` says. What the answer is doesn't matter.
    Morse(u32),
    /// How strong does the FM chip hear this frequency, in hertz? Nothing of it is in the speaker. Ask until there's an answer: that always comes at the same moment after the chip was tuned.
    Dial(u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    /// In dBm.
    Level(i16),
    Count(Option<u32>),
    Tone(Option<Tone>),
    /// Nobody transmits there any more.
    Gone,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// Looking for a signal.
    Hunt,
    /// It has one, and listens for its tone.
    Tone,
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Copying {
    pub phase: Phase,
    /// The answer: hertz, and the tone in `ear`.
    pub hz: u32,
    high: bool,
    /// The last reading, and how many in a row agree with it.
    last: u32,
    agree: u8,
    /// Milliseconds spent on this half.
    spent: u32,
    pub ear: Ear,
}

/// Two readings of the tone are two only if they're so many milliseconds apart. (Quansheng's firmware waits 210 ms for one with the same kind of chip.)
const APART: u32 = 100;

/// Works out the tone under a voice.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ear {
    pub tone: Tone,
    agree: u8,
    /// Milliseconds it has listened, how many it was at the last reading that counted, and since the voice went silent.
    spent: u32,
    read: u32,
    gone: u32,
}

impl Ear {
    pub const NEW: Ear = Ear { tone: Tone::None, agree: 0, spent: 0, read: 0, gone: 0 };

    /// The receiver's answer, and the milliseconds since the last one. True when it's sure of the tone, or after `patience` that there's none; false when
    /// the voice has gone too early.
    #[inline(always)]
    pub fn hear(&mut self, a: Answer, ms: u32, patience: u32) -> Option<bool> {
        self.spent += ms;
        self.gone = if a == Answer::Gone { self.gone + ms } else { 0 };
        if let Answer::Tone(Some(t)) = a {
            // The chip measures a few times a second, and it's asked far more often: the same reading doesn't count twice.
            if t != self.tone {
                (self.tone, self.agree, self.read) = (t, 1, self.spent);
            } else if self.spent - self.read >= APART {
                (self.agree, self.read) = (self.agree + 1, self.spent);
            }
        }
        if self.gone >= GONE {
            return Some(false);
        }
        if self.agree < 3 {
            if self.spent < patience {
                return None;
            }
            self.tone = Tone::None;
        }
        Some(true)
    }
}

/// Family radios are above 300 MHz, so it begins there. After this long without two readings that agree it tries the other half.
const HALF: u32 = 650;
/// A radio next to this one is much stronger than this, in dBm.
const CLOSE_BY: i16 = -90;
/// Readings count as the same within a kilohertz.
const SAME: u32 = 1_000;
/// So far off may two family radios be together: 2.5 millionths each (47 CFR 95.565), and a little more. The channels are 12.5 kHz apart.
const OFF: u32 = 3_000;
/// Somebody without a code has no tone. After this long that's the answer.
const TONE: u32 = 3_000;
/// Shorter gaps in a voice mean nothing.
const GONE: u32 = 150;

/// What a reading means. Strong signals below 300 MHz can read as twice their frequency; anything outside the bands is a mistake.
#[cfg_attr(target_arch = "arm", link_section = ".extra2")]
fn plausible(high: bool, hz: u32) -> Option<u32> {
    let hz = if !high && within(hz, 272_000_000, 348_000_000) { hz / 2 } else { hz };
    let band = if high { 400_000_000..=520_000_000 } else { 136_000_000..=260_000_000 };
    band.contains(&hz).then_some(hz)
}

/// The nearest channel for a measured frequency, if channels keep to one of these steps, counted in 1.25 kHz. The first one wins if there are two.
#[inline(always)]
pub fn nearest_step(hz: u32, steps: &[u8]) -> u32 {
    let (mut best, mut i) = (0, 0);
    while i < steps.len() {
        let step = steps[i] as u32 * 1_250;
        let c = (hz + step / 2) / step * step;
        if c.abs_diff(hz) < hz.abs_diff(best) {
            best = c;
        }
        i += 1;
    }
    best
}

impl Copying {
    pub const NEW: Copying = Copying { phase: Phase::Hunt, hz: 0, high: true, last: 0, agree: 0, spent: 0, ear: Ear::NEW };

    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub fn probe(&self) -> Option<Probe> {
        match self.phase {
            Phase::Hunt => Some(Probe::Count { high: self.high }),
            Phase::Tone => Some(Probe::Tone { hz: self.hz, least: CLOSE_BY }),
            Phase::Done => None,
        }
    }

    /// The receiver's answer, and the milliseconds since the last one.
    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub fn found(&mut self, a: Answer, ms: u32) {
        self.spent += ms;
        match (self.phase, a) {
            (Phase::Hunt, Answer::Count(Some(hz))) => {
                match plausible(self.high, hz) {
                    Some(hz) if self.agree > 0 && hz.abs_diff(self.last) <= SAME => {
                        self.agree += 1;
                        self.spent = 0;
                        self.last = hz;
                    }
                    Some(hz) => (self.agree, self.last) = (1, hz),
                    None => self.agree = 0,
                }
                if self.agree >= 3 {
                    // Radios sit on steps of 6.25 or 2.5 kHz. A family radio may be a little off, and so may this one: with one of the family channels so close by, that's it.
                    (self.phase, self.hz) = (Phase::Tone, nearest_step(self.last, &[5, 2]));
                    let mut n = 1;
                    while n <= family::WITH_REPEATERS {
                        let hz = family::talks(n);
                        if hz.abs_diff(self.last) <= OFF {
                            self.hz = hz;
                        }
                        n += 1;
                    }
                }
            }
            (Phase::Hunt, _) if self.spent >= HALF => {
                self.high = !self.high;
                (self.agree, self.spent) = (0, 0);
            }
            (Phase::Tone, a) => match self.ear.hear(a, ms, TONE) {
                Some(true) => self.phase = Phase::Done,
                // The button was let go before the tone was found: it begins again.
                Some(false) => *self = Copying::NEW,
                None => {}
            },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody holds down talk from `after` until `until`, and again five seconds later for as long as it takes. The chip needs 200 ms for
    /// a reading and is a little off.
    fn copy(hz: u32, tone: Tone, off: i32, after: u32, until: u32) -> (u32, Tone, u32) {
        let mut c = Copying::NEW;
        let (mut t, mut counting, mut asked) = (0, 0, None);
        while c.phase != Phase::Done {
            t += 10;
            assert!(t < 20_000, "never finished: {c:?}");
            let there = (after..until).contains(&t) || t >= until + 5_000;
            let p = c.probe();
            counting = if p == asked { counting + 10 } else { 0 };
            asked = p;
            let a = match p.unwrap() {
                Probe::Count { .. } if counting < 200 => Answer::Count(None),
                Probe::Count { high } => {
                    counting = 0;
                    // Without a signal, and in the other half, it counts noise.
                    Answer::Count(Some(if there && high == (hz > 300_000_000) { (hz as i32 + off + (t as i32 / 10 % 3 - 1) * 90) as u32 } else { t * 77_777 % 500_000_000 }))
                }
                Probe::Tone { .. } if !there => Answer::Gone,
                Probe::Tone { hz: on, .. } => {
                    assert_eq!(on, hz);
                    Answer::Tone(if tone != Tone::None && c.ear.spent > 300 { Some(tone) } else { None })
                }
                _ => unreachable!(),
            };
            c.found(a, 10);
        }
        (c.hz, c.ear.tone, t - after)
    }

    #[test]
    fn finds_every_family_channel() {
        let mut longest = 0;
        for n in 1..=30 {
            for off in [-2_400, -900, 0, 900, 2_400] {
                for after in (0..1_400).step_by(50) {
                    let (hz, tone, took) = copy(crate::family::talks(n), Tone::Ctcss(1000), off, after, 9_000);
                    assert_eq!((hz, tone), (crate::family::talks(n), Tone::Ctcss(1000)), "channel {n}, {off} Hz off");
                    longest = longest.max(took);
                }
            }
        }
        assert!(longest < 2_100, "{longest} ms");
    }

    /// The chip shows its last reading until the next one is there. A wrong one at the beginning, such as the end of what was there before, doesn't become right by being read often.
    #[test]
    fn one_reading_is_one() {
        for wrong in (0..200).step_by(5) {
            let (mut e, mut t) = (Ear::NEW, 0);
            let sure = loop {
                t += 5;
                let a = Answer::Tone(Some(if t < wrong { Tone::Ctcss(670) } else { Tone::Ctcss(1000) }));
                if let Some(sure) = e.hear(a, 5, 900) {
                    break sure;
                }
            };
            assert_eq!((sure, e.tone), (true, Tone::Ctcss(1000)), "wrong for {wrong} ms");
            assert!((2 * APART..=200 + 2 * APART + 5).contains(&t), "{t} ms");
        }
    }

    #[test]
    fn letting_go_too_early() {
        // However long the button was down: what it says in the end is right.
        for held in (0..4_000).step_by(30) {
            let (hz, tone, _) = copy(462_662_500, Tone::Dcs(0o023), 200, 500, 500 + held);
            assert_eq!((hz, tone), (462_662_500, Tone::Dcs(0o023)), "held for {held} ms");
        }
    }

    #[test]
    fn finds_other_radios() {
        for (hz, tone) in [(146_520_000, Tone::None), (446_006_250, Tone::Dcs(0o023)), (151_820_000, Tone::Ctcss(670)), (222_100_000, Tone::None), (154_600_000, Tone::Ctcss(2541))] {
            let (got, t, _) = copy(hz, tone, 300, 900, 9_000);
            assert_eq!((got, t), (hz, tone));
        }
        // Twice the frequency.
        assert_eq!((plausible(false, 293_040_000), plausible(true, 293_040_000), plausible(false, 446_000_000)), (Some(146_520_000), None, None));
    }
}
