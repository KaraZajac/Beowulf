//! The picture of the band: how strong it is on every frequency, as a row of bars, and under them how that was in the last rounds. The mark goes to the
//! strongest, finds out the exact frequency, and says who that is if the lists know it. So it's a picture one can read without knowing any frequency.
//!
//! All of it lies in the memory chip (`extra.rs`), so every function in here says so, and there are no tables: those would end up in the program. What it needs from
//! the rest it simply calls. The four that the rest calls are `band_open`, `band_key`, `band_probe` with `band_answer`, and `draw_band`, and only while it's there.

use super::draw::{bar, fill, Tint, GREEN, LINE, MARK, MARK_DARK, PAPER, TITLE};
use super::*;
use crate::channels::is_am;
use crate::keycaps::Cap;
use crate::paint::{Canvas, W};
use crate::rules::{used_for, Use};
use crate::sense::QUIET;

/// A bar is two dots wide.
const COLUMNS: usize = 80;
/// How many rounds it remembers.
const ROWS: usize = 24;
/// It looks every 12.5 kHz: whoever is between two looks is heard at both of them.
const STEP: u32 = 12_500;
/// The picture is one megahertz wide with one look for each bar, or twice that, so many times over. It begins with four megahertz.
const WIDEST: u8 = 3;
const USUAL: u8 = 2;
/// So much stronger than the noise, in dB, and it's somebody.
const OVER: u8 = 10;
/// A frequency that was found this close to a channel's is that channel, in hertz.
const NEAR: u32 = 5_000;
/// What a level of 0 is, in dBm.
const LOWEST_LEVEL: i16 = -160;
/// The mark's column has been looked at closely: now the middle of the signal.
const MIDDLE: u8 = 255;

/// What it remembers. On the radio there may be anything in it before `band_open`.
pub struct Band {
    /// Where the picture begins, in megahertz, and how often its width is doubled.
    from: u16,
    span: u8,
    /// The mark, and whether it goes where it's strongest by itself.
    mark: u8,
    follow: bool,
    /// Finding out what's at the mark: 0 is nothing to do, then a close look at each frequency of the column and at one more to either side, then `MIDDLE`.
    aim: u8,
    close: [u8; 1 + (1 << WIDEST) + 1],
    /// What the frequencies of this column have read at most so far.
    best: u8,
    /// The noise: a quarter of the columns read less. In the first round it's what has read least so far, and nobody is somebody yet.
    floor: u8,
    settled: bool,
    /// The row of the last round, and whether it has been painted.
    newest: u8,
    painted: bool,
    /// The next look of this round.
    next: u16,
    /// The frequency at the mark, and the channel there. `sure`: that was measured, and nobody has stopped talking since.
    hz: u32,
    place: Option<Place>,
    sure: bool,
    /// Columns that have to be painted again, a bit for each.
    fresh: [u32; COLUMNS.div_ceil(32)],
    levels: [u8; COLUMNS],
    /// Four columns in a byte.
    past: [[u8; COLUMNS / 4]; ROWS],
}

/// The place of what it remembers: on the radio behind the part itself in the working memory, and everywhere else in here.
pub struct Room {
    #[cfg(not(target_arch = "arm"))]
    here: Band,
    /// For a test: so much stronger is everything, noise included.
    #[cfg(test)]
    pub shift: i16,
}

#[cfg(target_arch = "arm")]
const _: () = assert!(core::mem::size_of::<Band>() <= crate::extra::REMEMBERS);

impl Room {
    #[cfg(target_arch = "arm")]
    pub const NEW: Room = Room {};
    /// Full of nonsense, as on the radio.
    #[cfg(not(target_arch = "arm"))]
    pub const NEW: Room = Room { #[cfg(test)] shift: 0, here: Band {
        from: 0xA5A5, span: 165, mark: 165, follow: true, aim: 165, close: [165; 1 + (1 << WIDEST) + 1], best: 165, floor: 165, settled: true, newest: 165, painted: true, next: 0xA5A5,
        hz: 0xA5A5_A5A5, place: None, sure: true, fresh: [0xA5A5_A5A5; COLUMNS.div_ceil(32)], levels: [165; COLUMNS], past: [[165; COLUMNS / 4]; ROWS],
    } };

    #[cfg(target_arch = "arm")]
    #[inline(always)]
    fn get(&mut self) -> &mut Band {
        extern "C" {
            static mut __extra_state: u8;
        }
        // Only the part itself calls this, so the place is its own. Whoever has it has borrowed the only `Room` there is.
        unsafe { &mut *core::ptr::addr_of_mut!(__extra_state).cast() }
    }

    #[cfg(not(target_arch = "arm"))]
    fn get(&mut self) -> &mut Band {
        &mut self.here
    }
}

impl Band {
    /// So many looks for each column.
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn looks(&self) -> u16 {
        1 << self.span
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn frequency(&self, look: u16) -> u32 {
        (self.from as u32 * 1_000_000 + look as u32 * STEP).clamp(LOWEST, HIGHEST)
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn column(&self, hz: u32) -> u8 {
        let look = (hz + STEP / 2).saturating_sub(self.from as u32 * 1_000_000) / STEP;
        (look >> self.span).min(COLUMNS as u32 - 1) as u8
    }

    /// How strong a column is over the noise.
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn over(&self, c: u8) -> u8 {
        self.levels[c as usize % COLUMNS].saturating_sub(self.floor)
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn loud(&self, c: u8) -> bool {
        self.settled && self.over(c) >= OVER
    }

    /// Somebody is there, or right beside it.
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn somebody(&self) -> bool {
        self.loud(self.mark) || self.loud(self.mark.saturating_sub(1)) || self.mark + 1 < COLUMNS as u8 && self.loud(self.mark + 1)
    }

    /// This column looks different now.
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn paint(&mut self, c: u8) {
        self.fresh[c as usize / 32 % COLUMNS.div_ceil(32)] |= 1 << (c % 32);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn put_mark(&mut self, c: u8) {
        self.paint(self.mark);
        self.mark = c;
        self.paint(c);
    }

    /// The mark goes to another column, and finds out what's there if there's somebody.
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn go_to(&mut self, c: u8) {
        self.put_mark(c);
        // This column's looks have to be together.
        self.next -= self.next % self.looks();
        self.hz = self.frequency(c as u16 * self.looks());
        (self.place, self.sure) = (None, false);
        self.aim = self.somebody() as u8;
    }

    /// Another piece of the band, with nothing measured yet.
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn show(&mut self, from: u16) {
        self.from = from;
        (self.next, self.aim, self.floor, self.settled, self.painted) = (0, 0, 255, false, false);
        self.fresh.fill(!0);
        self.levels.fill(0);
        for row in &mut self.past {
            row.fill(0);
        }
    }

    /// The piece this frequency is in. The pieces lie side by side, so a whole band fits into one: 144 to 148.
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn show_around(&mut self, hz: u32) {
        self.show((hz / 1_000_000) as u16 >> self.span << self.span);
        self.hz = hz;
        self.mark = self.column(hz);
    }

    /// The arrows go from one signal to the next, and after the last one to the next piece of the band.
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn turn(&mut self, up: bool) {
        let by = if up { 1 } else { u8::MAX };
        // Whoever is right beside the mark is the same one.
        let mut c = self.mark.wrapping_add(by);
        loop {
            let last = c;
            c = c.wrapping_add(by);
            if c >= COLUMNS as u8 {
                break;
            }
            // The top of a signal: nobody beside it is stronger.
            let next = c.wrapping_add(by);
            if self.loud(c) && self.over(last) <= self.over(c) && (next >= COLUMNS as u8 || self.over(next) < self.over(c)) {
                self.follow = false;
                return self.go_to(c);
            }
        }
        let wide = self.looks();
        let from = if up { self.from + wide } else { self.from.wrapping_sub(wide) };
        if (from as u32 * 1_000_000) < HIGHEST && (from + wide) as u32 * 1_000_000 > LOWEST {
            self.show(from);
            self.follow = true;
            self.go_to(COLUMNS as u8 / 2);
        }
    }

    /// The first of the close looks.
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn first(&self) -> u32 {
        self.frequency(self.mark as u16 * self.looks()) - STEP
    }

    /// The last close look is done: where the signal is, about, in steps of 2.5 kHz. If two looks side by side are equally strong it's between them.
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn about(&self) -> u32 {
        let mut top = 0;
        let (mut all, mut sum) = (0, 0);
        // First the strongest, then how much each one counts.
        for round in 0..2 {
            for k in 0..self.looks() as usize + 2 {
                let l = self.close[k % self.close.len()];
                if round == 0 {
                    top = if l > top { l } else { top };
                } else {
                    let weight = l.saturating_add(8).saturating_sub(top) as u32;
                    all += weight;
                    sum += weight * k as u32;
                }
            }
        }
        (self.first() + sum * STEP / if all == 0 { 1 } else { all } + 1_250) / 2_500 * 2_500
    }

    /// How strong it is at the next look.
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn take(&mut self, level: u8) {
        let looks = self.looks();
        self.best = if self.next % looks == 0 || level > self.best { level } else { self.best };
        self.next += 1;
        if self.next % looks == 0 {
            let c = (self.next / looks - 1) as u8;
            self.levels[c as usize % COLUMNS] = self.best;
            self.paint(c);
            if !self.settled && self.best < self.floor {
                self.floor = self.best;
                self.fresh.fill(!0);
            }
        }
    }

    /// A round is over: what's the noise, one more row, and where's the strongest?
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn round(&mut self) {
        self.next = 0;
        let mut floor = 0;
        while self.levels.iter().filter(|&&l| l <= floor).count() < COLUMNS / 4 {
            floor += 1;
        }
        // One decibel more or less is nothing, and all bars would have to be painted again.
        if floor.abs_diff(self.floor) > 1 || !self.settled {
            (self.floor, self.settled) = (floor, true);
            self.fresh.fill(!0);
        }
        self.newest = (self.newest + ROWS as u8 - 1) % ROWS as u8;
        self.painted = false;
        let mut top = 0;
        for c in 0..COLUMNS as u8 {
            let over = self.over(c);
            if over > self.over(top) {
                top = c;
            }
            let shade = (over >= 6) as u8 + (over >= 14) as u8 + (over >= 26) as u8;
            let four = &mut self.past[self.newest as usize % ROWS][c as usize / 4 % (COLUMNS / 4)];
            *four = if c % 4 == 0 { 0 } else { *four } | shade << (c % 4 * 2);
        }
        // It stays with a signal, even if that wavers a little.
        self.sure &= self.somebody();
        if self.follow && self.loud(top) && (top.abs_diff(self.mark) > 1 || !self.sure && self.aim == 0) {
            self.go_to(top);
        }
    }
}

impl Ui {
    /// Around the channel the radio is on.
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    #[inline(never)]
    pub(super) fn band_open(&mut self) {
        let here = self.kept.here();
        let b = self.band.get();
        (b.span, b.newest, b.follow, b.sure) = (USUAL, 0, true, false);
        b.show_around(self.here.hears);
        b.place = Some(here).filter(|p| p.group != Group::Vfo);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    #[inline(never)]
    pub(super) fn band_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        let b = self.band.get();
        match go {
            Go::Up | Go::Down => b.turn(go == Go::Up),
            Go::Lime => {
                b.span = if b.span == 0 { WIDEST } else { b.span - 1 };
                // With the same frequency at the mark. What's there is still known.
                b.show_around(b.hz);
            }
            Go::Ok => {
                let hz = b.hz;
                match b.place {
                    Some(p) => {
                        self.pick = p;
                        self.take(m);
                    }
                    None => {
                        self.go(Screen::Channel);
                        self.to_frequency(hz, m);
                    }
                }
            }
            Go::Back | Go::Side => self.home(m),
            _ => {}
        }
    }

    /// The next question to the receiver.
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    #[inline(never)]
    pub(super) fn band_probe<M: Memory>(&mut self, m: &mut M) -> Option<Probe> {
        let b = self.band.get();
        if b.next as usize >= COLUMNS * b.looks() as usize {
            b.round();
        }
        if b.aim == MIDDLE {
            match self.rover.aimed() {
                None => return self.rover.probe(),
                Some(found) => {
                    b.aim = 0;
                    if found != 0 {
                        (b.hz, b.sure) = (found, true);
                        b.put_mark(b.column(found));
                        if let Some((p, hz)) = self.who(found, m) {
                            let b = self.band.get();
                            (b.hz, b.place) = (hz, Some(p));
                        }
                    }
                }
            }
        }
        let b = self.band.get();
        let hears = if b.aim > 0 { b.first() + (b.aim as u32 - 1) * STEP } else { b.frequency(b.next) };
        Some(Probe::Level(Tuning { hears, wide: true, am: is_am(hears), tone: Tone::None, squelch: 0 }))
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    #[inline(never)]
    pub(super) fn band_answer(&mut self, a: Answer, ms: u32) {
        let b = self.band.get();
        let Answer::Level(dbm) = a else { return };
        if b.aim == MIDDLE {
            // Radio sense has a limit below which nobody counts, whatever the noise is. Here only that matters, so it gets to see a band where that's always the same.
            let over = dbm - LOWEST_LEVEL - b.floor as i16;
            return self.rover.hear(Answer::Level(over + QUIET), ms, &[]);
        }
        let level = (dbm - LOWEST_LEVEL).clamp(0, 255) as u8;
        if b.aim == 0 {
            return b.take(level);
        }
        let last = b.looks() as usize + 1;
        let k = b.aim as usize - 1;
        b.close[k % b.close.len()] = level;
        b.aim += 1;
        if k >= last {
            b.aim = MIDDLE;
            b.hz = b.about();
            self.rover.aim(b.hz);
        }
    }

    /// The channel on this frequency, and its exact one: among the owner's own, and in the group that belongs here.
    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    fn who<M: Memory>(&self, hz: u32, m: &mut M) -> Option<(Place, u32)> {
        let group = match used_for(hz) {
            Use::Ham => Group::Ham,
            Use::Aircraft => Group::Aircraft,
            Use::Weather => Group::Weather,
            Use::Boats => Group::Boats,
            Use::Trains => Group::Trains,
            _ if within(hz, 462_500_000, 467_750_000) => Group::Family,
            _ => Group::Emergency,
        };
        for group in [Group::Mine, group] {
            for n in 1..=self.book.last(group, self.kept.owner.gmrs) {
                let p = Place { group, n };
                if self.book.exists(p, self.kept.owner.gmrs) {
                    if let Some(c) = self.book.at(m, p, &self.kept).filter(|c| c.hears.abs_diff(hz) <= NEAR) {
                        return Some((p, c.hears));
                    }
                }
            }
        }
        None
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra")]
    #[inline(never)]
    pub(super) fn draw_band<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        const FLOOR: i16 = 53;
        const TALL: i16 = 37;
        const FALLS: i16 = 58;
        if fresh {
            self.keys(c, Cap::Menu, Word::KeyGo, Cap::Band, Word::KeyZoom);
            fill(c, 0, FLOOR, W, 1, LINE);
            let b = self.band.get();
            b.fresh.fill(!0);
            b.painted = false;
        }
        let b = self.band.get();
        if self.shown.new(TITLE, b.from as u32 | (b.span as u32) << 16) {
            let mut t = Line::new();
            t.number(b.from as u32, 1).add("-").number((b.from + (1 << b.span)) as u32, 1).add(" MHz");
            bar(c, t.as_str(), "");
        }
        if self.shown.new(2, b.mark as u32) {
            fill(c, 0, FLOOR + 1, W, 3, PAPER);
            for i in 0..3 {
                fill(c, 2 * b.mark as i16 - i, FLOOR + 1 + i, 2 + 2 * i, 1, MARK);
            }
        }
        for i in 0..COLUMNS as u8 {
            let bit = 1 << (i % 32);
            let word = i as usize / 32 % b.fresh.len();
            if b.fresh[word] & bit != 0 {
                b.fresh[word] &= !bit;
                let over = b.over(i);
                let high = ((over as i16 + 4) * TALL / 64).clamp(1, TALL);
                let ink = match (i == b.mark, b.loud(i)) {
                    (true, true) => MARK,
                    (true, false) => MARK_DARK,
                    (_, true) => GREEN,
                    _ => LINE,
                };
                fill(c, 2 * i as i16, FLOOR - TALL, 2, TALL - high, PAPER);
                fill(c, 2 * i as i16, FLOOR - high, 2, high, ink);
            }
        }
        if !core::mem::replace(&mut b.painted, true) {
            c.open(0, FALLS, W, ROWS as i16);
            for r in 0..ROWS {
                for four in b.past[(b.newest as usize + r) % ROWS] {
                    for k in 0..8 {
                        // Nothing, dark green, green, white: by their numbers in the palette.
                        c.dot(Tint((0x57F0 >> ((four >> (k & 6) & 3) * 4)) as u8 & 15).color());
                    }
                }
            }
            c.close();
        }
        let (hz, place, somebody) = (b.hz, b.place, b.somebody());
        if self.shown.new(1, hz ^ (place.map_or(0, |p| p.key() as u32 + 1)) << 1 ^ somebody as u32) {
            let (mut t, mut f) = (Line::new(), Line::new());
            f.frequency(hz);
            match place.and_then(|p| Some((p, self.book.at(m, p, &self.kept)?))) {
                Some((p, h)) => self.name_of(&mut t, p, &h),
                None => core::mem::swap(&mut t, &mut f),
            }
            self.draw_who(c, &mut t, f.as_str(), somebody);
        }
    }
}

#[cfg(test)]
impl Room {
    /// The frequency at the mark, and the channel there.
    pub fn marked(&self) -> (u32, Option<Place>) {
        (self.here.hz, self.here.place)
    }

    /// Does it say so under the picture?
    pub fn talks(&self) -> bool {
        self.here.somebody()
    }

    /// How many megahertz the picture is wide, and from where to where it goes.
    pub fn wide(&self) -> u16 {
        1 << self.here.span
    }

    pub fn piece(&self) -> (u32, u32) {
        (self.here.from as u32 * 1_000_000, (self.here.from + self.wide()) as u32 * 1_000_000)
    }
}
