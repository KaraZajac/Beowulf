//! Radio sense, in two halves.
//!
//! The `Rover` wanders through the bands and finds who's on the air, on whatever frequency. It looks at how strong the signal is, some 200 times a second.
//! Where something stands out of the noise it stops, finds the middle of the signal, and listens for the tone under the voice.
//!
//! The other half notices that the radio is somewhere else. The only thing on the air everywhere and always are the weather stations, on seven channels. How
//! strong those are beside each other is an area's fingerprint, and the radio learns that of each of the owner's places. It isn't much to go by: worked out with
//! the real stations, one or two spots in a hundred at home seem strange, and two of three places far away are noticed at the first spot there. Every other spot
//! is another chance. So it's good for a question, not for changing anything by itself.

use crate::channels::is_am;
use crate::codes::Tone;
use crate::copying::{nearest_step, Answer, Ear, Probe};
use crate::kept::Vfo;
use crate::ui::Tuning;

/// Where people talk: from and to in megahertz, how far apart it looks, and the steps its channels keep to, one or the other, all in 1.25 kHz. The wide filter
/// hears 12.5 kHz to either side. Two meters, family and business radio, 70 centimeters, business, boats and trains, 1.25 meters, aircraft. Not the weather
/// stations: those never stop.
const BANDS: [(u16, u16, [u8; 3]); 6] =
    [(144, 148, [16, 4, 4]), (450, 470, [16, 10, 10]), (440, 450, [16, 10, 4]), (150, 162, [16, 2, 2]), (222, 225, [16, 4, 4]), (118, 137, [20, 20, 20])];
/// Somebody is this much stronger than the noise around, in dB, and at least this strong.
const OVER: i32 = 10;
const LEAST: i16 = -114;
/// Noise, before it has read any, in dBm.
pub const QUIET: i16 = -120;
/// The middle is looked for in steps of 2.5 kHz, this many of them: far enough that a signal between two looks of the sweep is wholly in view.
const LOOKS: usize = 15;
const LOOK: u32 = 2_500;
/// What reads so many dB less than the strongest look doesn't count for the middle.
const DEPTH: i16 = 14;
/// So long it waits for a tone, in milliseconds.
const TONE: u32 = 900;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Sweep,
    Middle(u8),
    Tone,
    Found,
    /// On to the next one, as soon as the part that wanders is there.
    Next,
}

pub struct Rover {
    band: u8,
    pub hz: u32,
    /// How strong the noise is here, in sixteenths of a dBm: what it has read lately.
    noise: i32,
    stage: Stage,
    levels: [i16; LOOKS],
    ear: Ear,
}

impl Rover {
    pub const NEW: Rover = Rover {
        band: 0,
        hz: BANDS[0].0 as u32 * 1_000_000,
        noise: QUIET as i32 * 16,
        stage: Stage::Sweep,
        levels: [0; LOOKS],
        ear: Ear::NEW,
    };

    /// What to measure next. Radio sense lies in the memory chip, in the part with the groups and lists, and the picture of the band has its own way to the middle of a signal (`closer`).
    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    pub fn probe(&mut self) -> Option<Probe> {
        if self.stage == Stage::Next {
            self.go_on();
        }
        match self.stage {
            Stage::Sweep => level(self.hz, true),
            Stage::Middle(i) => level(self.first() + i as u32 * LOOK, false),
            Stage::Tone => Some(Probe::Tone { hz: self.hz, least: LEAST }),
            _ => None,
        }
    }

    /// Enough of this one.
    #[inline(always)]
    pub fn leave(&mut self) {
        self.stage = Stage::Next;
    }

    /// The first of the looks for the middle.
    #[inline(always)]
    fn first(&self) -> u32 {
        self.hz - (LOOKS as u32 / 2) * LOOK
    }

    /// The receiver's answer, and the milliseconds since the last one. It passes frequencies that are among its `finds` already, or right beside one.
    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    pub fn hear(&mut self, a: Answer, ms: u32, finds: &[Vfo]) {
        match (self.stage, a) {
            (Stage::Sweep, Answer::Level(dbm)) => {
                let over = dbm as i32 * 16 - self.noise;
                if over > OVER * 16 && dbm > LEAST && !known(finds, self.hz) {
                    self.stage = Stage::Middle(0);
                } else {
                    // The noise is what most frequencies read, so one strong signal mustn't lift it much.
                    self.noise += over.clamp(-64, 32) / 8;
                    self.go_on();
                }
            }
            (Stage::Middle(i), Answer::Level(dbm)) => self.middle::<true>(i, dbm, finds),
            (Stage::Tone, a) => match self.ear.hear(a, ms, TONE) {
                Some(true) => self.stage = Stage::Found,
                Some(false) => self.go_on(),
                None => {}
            },
            _ => {}
        }
    }

    /// One more look beside a signal, and when all are there, where its middle is. Both parts that look for one have this: radio sense (`SENSE`) also passes what it has found already, and goes on
    /// to the next frequency if there's no middle. For the picture of the band there's simply none then.
    #[inline(always)]
    fn middle<const SENSE: bool>(&mut self, i: u8, dbm: i16, finds: &[Vfo]) {
        self.levels[i as usize] = dbm;
        if (i as usize) < LOOKS - 1 {
            self.stage = Stage::Middle(i + 1);
            return;
        }
        let top = self.levels.iter().copied().max().unwrap_or(0);
        // The middle of the signal: where it would balance. What the noise adds would pull it to one side.
        let low = (top - DEPTH).max((self.noise / 16) as i16 + 3);
        let (mut all, mut sum) = (0, 0);
        for (k, l) in self.levels.iter().enumerate() {
            let weight = (l - low).max(0) as u32;
            all += weight;
            sum += weight * k as u32;
        }
        let (one, other) = (self.levels[0], self.levels[LOOKS - 1]);
        let edge = one.max(other) > top - 6;
        let hz = nearest_step(self.first() + sum * LOOK / all.max(1), &BANDS[self.band as usize].2[1..]);
        // Still strong at the edge: that's only the skirt of a signal next door. Or it's strong everywhere, and that's the noise here. Looking twice at every frequency would take for ever, so it
        // gets used to that.
        if edge || top <= LEAST || SENSE && known(finds, hz) {
            if !SENSE {
                self.stage = Stage::Sweep;
                return;
            }
            self.noise += (one.min(other) as i32 * 16 - self.noise).max(0) / 2;
            return self.go_on();
        }
        self.hz = hz;
        (self.stage, self.ear) = (if is_am(hz) { Stage::Found } else { Stage::Tone }, Ear::NEW);
    }

    /// For the picture of the band, which aims at a signal (`aim`): the next look beside it, as `probe` has it.
    #[cfg_attr(target_arch = "arm", link_section = ".extra1")]
    pub fn closer(&self) -> Option<Probe> {
        match self.stage {
            Stage::Middle(i) => level(self.first() + i as u32 * LOOK, false),
            _ => None,
        }
    }

    /// And what it reads there.
    #[cfg_attr(target_arch = "arm", link_section = ".extra1")]
    pub fn closer_reads(&mut self, dbm: i16) {
        if let Stage::Middle(i) = self.stage {
            self.middle::<false>(i, dbm, &[]);
        }
    }

    /// Somebody else has seen a signal here, over noise that reads `QUIET`: where's its middle? Then `closer` and `closer_reads` until `aimed` says so.
    #[cfg_attr(target_arch = "arm", link_section = ".extra1")]
    pub fn aim(&mut self, hz: u32) {
        // Everywhere else it's as careful as among boats and trains.
        self.band = BANDS.iter().position(|b| (b.0 as u32..b.1 as u32).contains(&(hz / 1_000_000))).unwrap_or(3) as u8;
        (self.hz, self.noise, self.stage) = (hz, QUIET as i32 * 16, Stage::Middle(0));
    }

    /// The frequency, 0 if there's no middle, and None as long as it's looking.
    #[cfg_attr(target_arch = "arm", link_section = ".extra1")]
    pub fn aimed(&self) -> Option<u32> {
        match self.stage {
            Stage::Middle(_) => None,
            Stage::Sweep => Some(0),
            _ => Some(self.hz),
        }
    }

    /// Hertz and tone.
    pub fn found(&self) -> Option<(u32, Tone)> {
        (self.stage == Stage::Found).then_some((self.hz, self.ear.tone))
    }

    /// To the next frequency, and after the last one to the next band.
    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    pub fn go_on(&mut self) {
        self.stage = Stage::Sweep;
        let (from, to, step) = BANDS[self.band as usize % BANDS.len()];
        // Back onto the grid first: the last find may have been beside it.
        let (from, step) = (from as u32 * 1_000_000, step[0] as u32 * 1_250);
        self.hz = from + ((self.hz.max(from) - from) / step + 1) * step;
        if self.hz >= to as u32 * 1_000_000 {
            self.band = (self.band + 1) % BANDS.len() as u8;
            self.hz = BANDS[self.band as usize].0 as u32 * 1_000_000;
        }
    }
}

/// To measure there, wide or narrow, AM where aircraft are.
#[inline(always)]
fn level(hz: u32, wide: bool) -> Option<Probe> {
    Some(Probe::Level(Tuning { hears: hz, wide, am: is_am(hz), tone: Tone::None, squelch: 0 }))
}

/// Among the finds already, or right beside one.
#[inline(always)]
fn known(finds: &[Vfo], hz: u32) -> bool {
    let mut i = 0;
    while i < finds.len() {
        if finds[i].hz.abs_diff(hz) <= 15_000 {
            return true;
        }
        i += 1;
    }
    false
}

/// How strong the seven weather channels are, compared with the strongest: four bits each, the first channel lowest, in steps of 2 dB up to 15.
pub type Area = u32;
/// Nothing has been learned yet.
pub const UNKNOWN: Area = u32::MAX;
/// Without at least one station this strong, in dBm as the chip reads it, there's nothing to go by. Silence reads around -122.
const AUDIBLE: i16 = -106;
/// Differences up to 10 dB are shadows, of a house or a hill. What's beyond that may add up to 18.
const SHADOW: u32 = 5;
const STRANGE: u32 = 9;

/// The part with the first question has all of this (`Ui::whereabouts`).
#[cfg_attr(target_arch = "arm", link_section = ".extra14")]
pub fn area(levels: &[i16]) -> Option<Area> {
    let (mut top, mut a) = (AUDIBLE - 1, 0);
    for &l in levels {
        top = if l > top { l } else { top };
    }
    for (i, l) in levels.iter().enumerate() {
        let step = (15 - (top - l) / 2).max(0) as u32;
        a |= step << (i * 4);
    }
    (top >= AUDIBLE).then_some(a)
}

/// One of the seven steps of an area.
#[inline(always)]
fn step(a: Area, i: usize) -> u32 {
    a >> (i * 4) & 15
}

#[cfg_attr(target_arch = "arm", link_section = ".extra14")]
pub fn strange(a: Area, b: Area) -> bool {
    let (mut sum, mut i) = (0, 0);
    while i < 7 {
        sum += step(a, i).abs_diff(step(b, i)).saturating_sub(SHADOW);
        i += 1;
    }
    sum > STRANGE
}

/// The area as it's remembered moves a third of the way to what it's like now.
#[cfg_attr(target_arch = "arm", link_section = ".extra14")]
pub fn learn(old: Area, new: Area) -> Area {
    if old == UNKNOWN {
        return new;
    }
    let (mut a, mut i) = (0, 0);
    while i < 7 {
        a |= (step(old, i) * 2 + step(new, i) + 1) / 3 << (i * 4);
        i += 1;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas() {
        let home = area(&[-70, -84, -118, -118, -95, -118, -118]).unwrap();
        assert_eq!(home, 0x3008F);
        assert_eq!(area(&[-107; 7]), None);
        // The same place in the cellar, and with other shadows.
        assert!(!strange(home, area(&[-90, -104, -118, -118, -115, -118, -118]).unwrap()));
        assert!(!strange(home, area(&[-79, -77, -110, -118, -104, -118, -118]).unwrap()));
        // Another town, where another channel is the strong one.
        let town = area(&[-118, -110, -118, -72, -118, -90, -118]).unwrap();
        assert!(strange(home, town) && strange(town, home));
        assert_eq!((learn(UNKNOWN, home), learn(home, home)), (home, home));
        // Learning goes there step by step, and gets there or right beside it.
        let mut a = home;
        for n in 0..12 {
            assert_eq!(strange(a, town), n < 2, "after {n}");
            a = learn(a, town);
        }
        assert!((0..7).all(|i| step(a, i).abs_diff(step(town, i)) <= 1), "{a:x} {town:x}");
    }

    /// The real stations, and a model of how far they're heard: at home it's quiet, elsewhere it notices.
    #[test]
    fn at_home_and_away() {
        let mut seed = 77;
        // Four areas as they could be: how far their stations are, in miles, on which channels.
        let places: [&[(usize, f64)]; 4] = [&[(0, 9.0), (1, 38.0), (4, 52.0)], &[(3, 14.0), (0, 41.0)], &[(2, 22.0), (5, 30.0), (1, 60.0)], &[(1, 6.0), (6, 45.0)]];
        let mut spot = |p: &[(usize, f64)]| {
            let house = (random(&mut seed) % 15) as f64;
            let mut l = [-118i16; 7];
            for &(c, miles) in p {
                let shadow = (0..4).map(|_| random(&mut seed) % 13).sum::<u32>() as f64 - 24.0;
                l[c] = l[c].max((-63.0 - 35.0 * (miles / 5.0).log10() - (miles - 45.0).max(0.0) * 0.35 - house + shadow) as i16);
            }
            area(&l)
        };
        for (i, home) in places.iter().enumerate() {
            let mut a = UNKNOWN;
            let (mut wrong, mut noticed) = (0, 0);
            for n in 0..300 {
                let Some(now) = spot(home) else { continue };
                if n < 5 || !strange(a, now) {
                    a = learn(a, now);
                } else {
                    wrong += 1;
                }
            }
            for _ in 0..300 {
                noticed += spot(places[(i + 1) % 4]).is_some_and(|now| strange(a, now)) as u32;
            }
            assert!(wrong <= 15 && noticed > 180, "place {i}: {wrong} false alarms, {noticed} times noticed of 300");
        }
    }

    /// Beside a computer noise is as strong as somebody far away, and on each band another way. Once around all bands takes about as long there as in the woods, and whoever stands out is found.
    #[test]
    fn a_round_in_the_noise() {
        let round = |noise: [i16; 6], talks: u32| {
            let (mut r, mut seed, mut looks, mut found, mut finds) = (Rover::NEW, 5, 0, vec![], vec![]);
            let mut bands = 0;
            // The first round is for getting used to it.
            while bands < 12 {
                let band = r.band;
                if let Some(Probe::Level(t)) = r.probe() {
                    let of = BANDS.iter().position(|b| (b.0 as u32 - 1..=b.1 as u32).contains(&(t.hears / 1_000_000))).unwrap();
                    let back = ((t.hears.abs_diff(talks) as i32 / 1_000 - if t.wide { 10 } else { 4 }) * 4).clamp(0, 100) as i16;
                    let dbm = (noise[of] + (random(&mut seed) % 5) as i16 - 2).max(-72 - back);
                    looks += (bands >= 6) as u32;
                    r.hear(Answer::Level(dbm), 5, &finds);
                } else {
                    // Somebody: there it would wait for a tone.
                    found.push(r.hz);
                    finds.push(Vfo { hz: r.hz, ..Vfo::NEW });
                    r.go_on();
                }
                bands += (r.band != band) as u32;
                assert!(looks < 100_000, "it never gets through");
            }
            found.dedup();
            (looks, found)
        };
        let (quiet, found) = round([-121; 6], 146_595_000);
        assert_eq!(found, [146_595_000; 1]);
        for noise in [[-95; 6], [-109, -112, -90, -100, -92, -104], [-88, -120, -88, -120, -88, -120]] {
            let (looks, found) = round(noise, 146_595_000);
            assert!(looks < quiet * 5 / 4, "{looks} looks in noise of {noise:?}, {quiet} without any");
            assert_eq!(found, [146_595_000; 1], "{noise:?}");
        }
    }

    fn random(seed: &mut u32) -> u32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        *seed
    }

    /// Somebody: hertz, dBm, tone.
    type Station = (u32, i16, Tone);

    /// What the chip reads there: flat to 4 kHz beside the middle with the narrow filter and to 10 with the wide one, then it falls, and there's noise.
    fn level(air: &[Station], hz: u32, wide: bool, noise: i16, seed: &mut u32) -> i16 {
        let flat = if wide { 10_000 } else { 4_000 };
        let best = air.iter().map(|s| s.1 as i32 - s.0.abs_diff(hz).saturating_sub(flat) as i32 / 280).max().unwrap_or(-200).max(noise as i32);
        best as i16 + (random(seed) % 5) as i16 - 2
    }

    /// Lets it wander for so many milliseconds and says what it found, and when.
    fn wander(air: &[Station], noise: i16, ms: u32, seed: u32) -> Vec<(u32, Tone)> {
        let (mut r, mut found, mut t, mut seed): (Rover, Vec<(u32, Tone)>, u32, u32) = (Rover::NEW, vec![], 0, seed);
        // Since when the chip listens for a tone, and how long it takes until it has read one. From then on it says the same until it's done with the next.
        let (mut since, mut takes) = (None, 0);
        while t < ms {
            if let Some(f) = r.found() {
                found.push(f);
                r.go_on();
                continue;
            }
            let known: Vec<_> = found.iter().map(|f| Vfo { hz: f.0, ..Vfo::NEW }).collect();
            let t_now = t;
            let p = r.probe().unwrap();
            if !matches!(p, Probe::Tone { .. }) {
                (since, takes) = (None, 200 + random(&mut seed) % 250);
            }
            let (a, took) = match p {
                Probe::Level(p) => (Answer::Level(level(air, p.hears, p.wide, noise, &mut seed)), if p.wide { 6 } else { 14 }),
                Probe::Tone { hz, least } => {
                    let who = air.iter().filter(|s| s.0.abs_diff(hz) < 6_000).max_by_key(|s| s.1);
                    assert!(hz != 0 && least < -100);
                    match who {
                        None => (Answer::Gone, 5),
                        Some(s) => (Answer::Tone(Some(s.2).filter(|t| *t != Tone::None && t_now - *since.get_or_insert(t_now) >= takes)), 5),
                    }
                }
                _ => unreachable!(),
            };
            r.hear(a, took, &known);
            t += took;
        }
        found
    }

    #[test]
    fn one_round_takes_twenty_seconds() {
        let looks: u32 = BANDS.iter().map(|&(a, b, step)| (b - a) as u32 * 800 / step[0] as u32).sum();
        assert!((3_000..3_500).contains(&looks), "{looks}");
        assert_eq!(wander(&[], -120, 60_000, 1), []);
    }

    #[test]
    fn finds_everybody() {
        // Repeaters, a family, a business, a train, a tower, and two neighbors 25 kHz apart. None of it is in any list.
        let air = [
            (146_910_000, -85, Tone::Ctcss(770)),
            (147_195_000, -104, Tone::None),
            (442_725_000, -90, Tone::Ctcss(1148)),
            (446_520_000, -80, Tone::None),
            (462_562_500, -70, Tone::Ctcss(1000)),
            (467_712_500, -95, Tone::None),
            (464_550_000, -100, Tone::Dcs(0o023)),
            (464_575_000, -98, Tone::None),
            (160_230_000, -92, Tone::None),
            (155_707_500, -88, Tone::Ctcss(1567)),
            (224_520_000, -97, Tone::Ctcss(1109)),
            (118_300_000, -99, Tone::None),
            (120_100_000, -60, Tone::None),
        ];
        for (noise, seed) in [-124, -112].into_iter().flat_map(|n| (1..30).map(move |s| (n, s))) {
            let found = wander(&air, noise, 60_000, seed);
            for s in &air {
                // In a noisy place the weakest drown.
                // Between 150 and 174 MHz the steps are so small that it can be one off.
                let off = if (150_000_000..174_000_000).contains(&s.0) { 2_500 } else { 0 };
                if s.1 > noise + 12 {
                    assert!(found.iter().any(|f| f.0.abs_diff(s.0) <= off && f.1 == s.2), "{s:?} with noise at {noise}: {found:?}");
                }
            }
            for f in &found {
                assert!(air.iter().any(|s| s.0.abs_diff(f.0) <= 2_500), "nobody is on {f:?}");
            }
        }
    }

    /// A strong station right next door, and everything around it: it's found once, and in its place.
    #[test]
    fn strong_signals_have_skirts() {
        for hz in (146_500_000..146_540_000).step_by(5_000) {
            let found = wander(&[(hz, -35, Tone::Ctcss(885))], -122, 45_000, hz);
            assert_eq!(found, [(hz, Tone::Ctcss(885))]);
        }
    }

    /// Every channel of family radio, wherever it lies between two looks.
    #[test]
    fn between_two_looks() {
        for n in 1..=22 {
            let hz = crate::family::hears(n);
            let found = wander(&[(hz, -90, Tone::None)], -122, 25_000, n as u32);
            assert_eq!(found, [(hz, Tone::None)], "channel {n}");
        }
    }
}
