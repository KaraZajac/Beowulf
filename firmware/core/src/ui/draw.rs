//! How the screens look. Each is made of parts, and a part is painted again only when what it shows is new: every dot sent to the display
//! can be heard in the speaker as a faint click.

use super::{Digital, Notice, Screen, Status, Ui, LAST};
use crate::channels::{Channel, Group, Name, Place};
use crate::codes::{self, Tone};
use crate::extra::Part;
use crate::extra_words::{self, Say, WIDE};
use crate::family;
use crate::font::{font, label, write, Font, Side};
use crate::fonts::BODY;
use crate::keycaps::{self, Cap};
use crate::memory::Memory;
use crate::paint::{self, Canvas, Color, H, W};
use crate::words::{self, Line, Word};

const PARTS: usize = 60;
/// From the left edge of a name to the right edge of the screen.
const NAME_ROOM: i16 = 148;

/// What is on the display now.
///
/// Nothing at all is all zeros, which takes no room in the program. That's why these numbers are a little odd.
pub struct Shown {
    /// The number of the screen and one.
    screen: u8,
    /// What each part showed when it was painted, as one number, all its bits turned over.
    parts: [u32; PARTS],
    /// Lit steps of the meter and one; 0 is not drawn yet.
    meter: u8,
    /// The last picture of the start animation, in milliseconds and one.
    start: u32,
}

impl Shown {
    pub const NOTHING: Shown = Shown { screen: 0, parts: [0; PARTS], meter: 0, start: 0 };

    /// The animation: what the last picture showed, if this one has something new.
    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    pub(super) fn start(&mut self, ms: u32) -> Option<Option<u32>> {
        let before = core::mem::replace(&mut self.start, ms + 1);
        (before != ms + 1).then(|| before.checked_sub(1))
    }

    pub(super) fn new(&mut self, part: usize, value: u32) -> bool {
        core::mem::replace(&mut self.parts[part], !value) != !value
    }
}

// The parts of the channel screen; the talking screen has some of them. Lists have a part for each line.
pub(super) const TITLE: usize = 0;
const BATTERY: usize = 1;
const EDGE: usize = 2;
const LAYOUT: usize = 3;
pub(super) const NUMBER: usize = 4;
const CODE: usize = 5;
pub(super) const DETAIL: usize = 6;
const STATE: usize = 7;
const HEARD: usize = 8;
const KEYS: usize = 9;
const METER: usize = 10;

/// A colour, as its number in the palette. A number of four bits fits beside a text's place, a colour doesn't.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Tint(pub(super) u8);

pub(super) const PAPER: Tint = Tint(0);
pub(super) const BAR: Tint = Tint(1);
pub(super) const LINE: Tint = Tint(2);
pub(super) const DIM: Tint = Tint(3);
pub(super) const SOFT: Tint = Tint(4);
pub(super) const INK: Tint = Tint(5);
pub(super) const MARK: Tint = Tint(6);
pub(super) const GREEN: Tint = Tint(7);
pub(super) const RED: Tint = Tint(8);
pub(super) const ORANGE: Tint = Tint(9);
/// Behind everything while the radio is sending, and a dark step of the meter on it.
pub(super) const GLOW: Tint = Tint(10);
const UNLIT: Tint = Tint(11);
/// Small text on the marking colour, once in options and once in lists.
const SOFT_ON_MARK: Tint = Tint(12);
pub(super) const DIM_ON_MARK: Tint = Tint(13);
/// A marked bar with nobody there, and the mark of somebody heard a while ago.
pub(super) const MARK_DARK: Tint = Tint(14);
pub(super) const GREEN_DARK: Tint = Tint(15);

const PALETTE: [Color; 16] = {
    use crate::paint::*;
    let glow = mix(PAPER, RED, 5);
    [PAPER, BAR, LINE, DIM, SOFT, INK, MARK, GREEN, RED, ORANGE, glow, mix(glow, INK, 4), mix(MARK, PAPER, 24), mix(MARK, PAPER, 22), mix(PAPER, MARK, 14), mix(PAPER, GREEN, 20)]
};

impl Tint {
    pub(super) fn color(self) -> Color {
        PALETTE[self.0 as usize & 15]
    }
}

pub(super) fn fill<C: Canvas>(c: &mut C, x: i16, y: i16, w: i16, h: i16, t: Tint) {
    paint::fill(c, x, y, w, h, t.color());
}

/// Where a text goes and how it looks, all in one number: the program has a hundred of these, and passing each thing by itself takes three
/// times the room. From the lowest bit: x and y (8 bits each), font (2), side (2), double size (1), ink and paper (4 each).
#[derive(Clone, Copy)]
pub(super) struct Put(u32);

/// Standing on `y`, from `x` on, in the text font, light on dark.
#[inline(always)]
pub(super) const fn at(x: i16, y: i16) -> Put {
    Put(x as u32 & 255 | (y as u32 & 255) << 8 | (INK.0 as u32) << 21)
}

#[inline(always)]
const fn set(p: Put, to: u32, bits: u32, shift: u32) -> Put {
    Put(p.0 & !(((1 << bits) - 1) << shift) | to << shift)
}

impl Put {
    #[inline(always)]
    pub(super) const fn font(self, n: u8) -> Put {
        set(self, n as u32, 2, 16)
    }
    #[inline(always)]
    pub(super) const fn head(self) -> Put {
        self.font(1)
    }
    #[inline(always)]
    pub(super) const fn name(self) -> Put {
        self.font(2)
    }
    #[inline(always)]
    pub(super) const fn big(self) -> Put {
        self.font(3)
    }
    #[inline(always)]
    pub(super) const fn mid(self) -> Put {
        set(self, 1, 2, 18)
    }
    #[inline(always)]
    pub(super) const fn right(self) -> Put {
        set(self, 2, 2, 18)
    }
    #[inline(always)]
    pub(super) const fn double(self) -> Put {
        set(self, 1, 1, 20)
    }
    #[inline(always)]
    pub(super) const fn ink(self, t: Tint) -> Put {
        set(self, t.0 as u32, 4, 21)
    }
    #[inline(always)]
    pub(super) const fn on(self, t: Tint) -> Put {
        set(self, t.0 as u32, 4, 25)
    }

    fn side(self) -> Side {
        match self.0 >> 18 & 3 {
            0 => Side::Left,
            1 => Side::Middle,
            _ => Side::Right,
        }
    }
    fn tint(self, shift: u32) -> Color {
        PALETTE[(self.0 >> shift) as usize & 15]
    }
    fn the_font(self) -> &'static Font {
        font((self.0 >> 16) as usize)
    }
}

/// Writes a text. Returns where the next letter would go.
#[inline(never)]
pub(super) fn put<C: Canvas>(c: &mut C, s: &[u8], p: Put) -> i16 {
    write(c, p.the_font(), s, (p.0 & 255) as i16, (p.0 >> 8 & 255) as i16, p.side(), 1 + (p.0 >> 20 & 1) as i16, p.tint(21), p.tint(25))
}

/// Writes a text between the place's x and `to`, and wipes the rest of that.
#[inline(never)]
pub(super) fn put_in<C: Canvas>(c: &mut C, s: &[u8], p: Put, to: i16) {
    label(c, p.the_font(), s, (p.0 & 255) as i16, to, (p.0 >> 8 & 255) as i16, p.side(), p.tint(21), p.tint(25));
}

/// A number that stands for a text.
pub(super) fn sum(s: &[u8]) -> u32 {
    s.iter().fold(0x811C_9DC5, |h: u32, &b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// The larger one of the two fonts for names, if the text fits.
pub(super) fn fitting(s: &[u8], room: i16) -> u8 {
    if font(2).width(s) <= room {
        2
    } else {
        1
    }
}

impl Ui {
    /// Lists read their channels from the memory chip while they're drawn.
    pub fn draw<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M) {
        // If it can't be had, there's a notice on the screen now instead.
        self.at_home(m);
        // The meter would come and go with the receiver, or show the other channel's noise. So it waits until somebody is there.
        let mut seen = if st.audio { *st } else { self.heard_here(st) };
        if self.music() == 0 && (self.outlook != 0 || !st.signal && st.digital == Digital::None && self.saves()) {
            (seen.audio, seen.signal, seen.dbm, seen.digital) = (false, false, -125, Digital::None);
        }
        let st = &seen;
        let fresh = self.shown.screen != self.screen as u8 + 1;
        if fresh {
            let paper = if self.screen == Screen::Talking { GLOW } else { PAPER };
            // The bars at the top and at the bottom are painted anew by every screen, so they needn't go dark. Only these two haven't got both.
            let (y, h) = if matches!(self.screen, Screen::Start | Screen::Cable) { (0, H) } else { (14, 99) };
            fill(c, 0, y, W, h, paper);
            *c.wiped() = Some(paper.color());
            self.shown = Shown::NOTHING;
            self.shown.screen = self.screen as u8 + 1;
        }
        match self.screen {
            Screen::Start if self.part != Part::Start => {}
            Screen::Channel | Screen::Scan => self.draw_channel(c, st, m, fresh),
            Screen::Extra | Screen::Start => self.draw_extra(c, st, m, fresh),
            Screen::Cable => self.draw_cable(c, fresh),
            Screen::Talking if !self.reads => self.draw_talking(c, st, fresh),
            Screen::Notice => {
                self.draw_top(c, st);
                if fresh {
                    self.draw_notice(c, self.notice, m);
                }
            }
            // All others live in the memory chip, and by now they're here.
            _ => self.draw_extra(c, st, m, fresh),
        }
        *c.wiped() = None;
    }

    #[inline(never)]
    pub(super) fn text(&self, w: Word) -> &'static [u8] {
        self.lang.text(w)
    }

    /// The bottom line: one or two keys and what they do here.
    #[inline(never)]
    pub(super) fn keys<C: Canvas>(&self, c: &mut C, one: Cap, does: Word, two: Cap, does_too: Word) {
        keycaps::line(c, &[(one, self.text(does)), (two, self.text(does_too))]);
    }

    /// The same for an app, with its own words.
    #[inline(never)]
    pub(super) fn more_keys<C: Canvas, M: Memory>(&self, c: &mut C, m: &mut M, one: Cap, does: Say, two: Cap, does_too: Say) {
        let (mut a, mut b) = (Line::new(), Line::new());
        keycaps::line(c, &[(one, a.say(does, m).text()), (two, b.say(does_too, m).text())]);
    }

    #[inline(never)]
    pub(super) fn say<C: Canvas>(&self, c: &mut C, w: Word, p: Put) {
        put(c, self.text(w), p);
    }

    /// The group, a repeater's call sign, and the battery.
    pub(super) fn draw_top<C: Canvas>(&mut self, c: &mut C, st: &Status) {
        let mut call = Line::new();
        call.own(&self.here.call);
        let help = self.kept.owner.anywhere || matches!(self.notice(), Some(Notice::Emergency));
        let title = match self.screen {
            _ if help => Word::Emergency,
            _ if self.wanders() => Word::Looking,
            Screen::Scan if !self.stopped => Word::Scanning,
            _ => self.on().group.word(),
        };
        if self.shown.new(TITLE, title as u32 ^ sum(call.text())) {
            bar(c, b"", b"");
            self.say(c, title, at(5, 10).ink(if help { ORANGE } else { INK }).on(BAR));
            put(c, call.text(), at(132, 10).right().ink(SOFT).on(BAR));
            // Which has wiped it.
            self.shown.parts[BATTERY] = 0;
        }
        if self.shown.new(BATTERY, st.battery as u32) {
            battery(c, 139, 3, st.battery);
        }
    }

    // --- the channel ---

    fn draw_channel<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        let scan = self.screen == Screen::Scan;
        if fresh {
            fill(c, 5, 72, 150, 1, LINE);
        }
        let back = self.leads_back();
        if self.shown.new(KEYS, if back { self.kept.last.key() as u32 } else { 0 }) {
            if scan {
                self.keys(c, Cap::Menu, Word::KeyStay, Cap::Exit, Word::KeyStop);
            } else if back {
                // The channel that the red key leads back to.
                let mut t = Line::new();
                if self.kept.last.group == Group::Vfo {
                    t.frequency(self.there.hears);
                } else {
                    self.name_of(&mut t, self.kept.last, &self.there);
                }
                keycaps::line(c, &[(Cap::Exit, t.text())]);
            } else {
                self.keys(c, Cap::UpDown, Word::KeyChannel, Cap::Menu, Word::KeyOptions);
            }
        }
        self.draw_top(c, st);
        let edge = if st.audio { GREEN } else { PAPER };
        if self.shown.new(EDGE, edge.0 as u32) {
            fill(c, 0, 14, 3, 99, edge);
        }
        match self.on().group {
            Group::Family => self.draw_family(c),
            g if g == Group::Vfo || self.wanders() => self.draw_dial(c, m),
            _ => self.draw_name(c, m),
        }
        self.draw_signal(c, st, 88);
        // When somebody was last heard here, and how far away the station is.
        let ago = self.heard.ago(self.logged(self.on()), self.now).unwrap_or(u32::MAX - 1);
        let music = self.here.is_music();
        let mut far = Line::new();
        let mut group = 0;
        if st.digital != Digital::None && st.network != 0 {
            // Everybody writes it with three digits of sixteen kinds.
            far.add(b"NAC ");
            for i in [8, 4, 0] {
                far.add(&[b"0123456789ABCDEF"[(st.network >> i) as usize & 15]]);
            }
        } else if self.under.1 != 0 && self.under.0 == self.here.hears {
            // The tone under whoever was heard last on a frequency that somebody has typed.
            far.short_tone(codes::sorted(self.under.1));
        } else if let Some(n) = self.here.near {
            far.distance(&n, self.lang);
        }
        if st.digital != Digital::None {
            group = st.group;
        }
        if self.shown.new(HEARD, ago ^ (self.on().key() as u32) << 13 ^ (music as u32) << 31 ^ (group as u32) << 7 ^ sum(far.text())) {
            // With music it says nothing here: somebody always plays.
            // The short ones where something stands on the right.
            let words = if !far.text().is_empty() { [Word::Now, Word::Minutes, Word::Hours, Word::NotYet] } else { [Word::HeardNow, Word::HeardMinutes, Word::HeardHours, Word::NothingYet] };
            let mut t = Line::new();
            match ago {
                _ if music => &mut t,
                _ if group != 0 => t.add(b"TG ").number(group as u32, 1),
                0 => t.word(words[0], self.lang, 0),
                1..=59 => t.word(words[1], self.lang, ago),
                60..=5_999 => t.word(words[2], self.lang, ago / 60),
                _ => t.word(words[3], self.lang, 0),
            };
            let from = 156 - BODY.width(far.text());
            put_in(c, t.text(), at(6, 106).ink(DIM), from);
            put(c, far.text(), at(from, 106).ink(SOFT));
        }
    }

    /// Family radio: the number twice as large as everything else, the code beside it.
    fn draw_family<C: Canvas>(&mut self, c: &mut C) {
        let n = self.on().n as u8;
        let typed = self.typing.so_far();
        let repeater = typed.is_none() && n > family::CHANNELS;
        let mut number = Line::new();
        match typed {
            Some(d) => number.number(d as u32, 1).add(b"_"),
            None => number.number(if repeater { n - 8 } else { n } as u32, 1),
        };
        let wide = font(3).width(number.text()) * 2;
        let beside = if number.text().len() > 1 { 80 } else { 48 };
        self.lay_out(c, beside as u32);
        if self.shown.new(NUMBER, n as u32 | (typed.map_or(0, |t| t as u32 + 1)) << 8) {
            put(c, number.text(), at(8, 62).big().double());
            fill(c, 8 + wide, 16, beside - 8 - wide, 55, PAPER);
            if repeater {
                put(c, b"R", at(8 + wide, 35).head().ink(SOFT));
            }
        }
        let code = self.kept.codes[(n as usize - 1) % self.kept.codes.len()];
        if self.shown.new(CODE, code as u32) {
            let mut t = Line::new();
            self.code_text(&mut t, code);
            fill(c, beside, 16, W - beside, 27, PAPER);
            // Large if there's room, which two-digit channels and long words don't leave.
            put(c, t.text(), at(beside, 38).font(fitting(t.text(), W - 2 - beside)).ink(if code == 0 { DIM } else { MARK }));
        }
        if self.shown.new(DETAIL, self.here.hears + n as u32) {
            let mut t = Line::new();
            t.frequency(self.here.hears);
            if n > family::CHANNELS {
                t.add(b" ").shift(self.here.hears, self.here.talks);
            }
            put_in(c, t.text(), at(beside, 54).ink(DIM), W);
        }
    }

    /// Code 12, or the tone itself if it has no number on family radios.
    pub(super) fn code_text(&self, t: &mut Line, code: u8) {
        match code {
            0 => t.word(Word::NoCode, self.lang, 0),
            1..=codes::CODES => t.word(Word::Code, self.lang, code as u32),
            _ => t.tone(codes::numbered(code)),
        };
    }

    /// Frequency mode: the frequency large, with what's typed so far, and what is known about it.
    fn draw_dial<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M) {
        self.lay_out(c, 1);
        let hz = self.here.hears;
        if self.shown.new(NUMBER, if self.digits > 0 { self.code << 3 | self.digits as u32 } else { hz }) {
            let mut t = Line::new();
            if self.digits > 0 {
                let (d, k) = (self.digits as u32, self.code);
                if d > 3 {
                    let after = 10u32.pow(d - 3);
                    t.number(k / after, 3).add(b".").number(k % after, d as usize - 3);
                } else {
                    t.number(k, d as usize);
                }
                t.add(b"_");
            } else {
                t.frequency(hz);
            }
            let end = put(c, t.text(), at(8, 42).big());
            fill(c, end, 22, W - end, 24, PAPER);
        }
        // The repeater the lists know there, or who uses it, and how to talk.
        let mut left = Line::new();
        if self.here.name != Name::Number {
            self.name(&mut left);
        }
        let mut right = Line::new();
        self.detail(&mut right, &self.here, m);
        if self.shown.new(DETAIL, sum(left.text()) ^ sum(right.text()).rotate_left(9)) {
            left.fit(&BODY, 140 - BODY.width(right.text()));
            fill(c, 4, 46, W - 4, 24, PAPER);
            put(c, left.text(), at(8, 62).ink(SOFT));
            put(c, right.text(), at(154, 62).right().ink(DIM));
        }
    }

    /// Every other channel: its name, and small under it what an old hat wants to know.
    fn draw_name<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M) {
        self.lay_out(c, 0);
        let typed = self.typing.so_far();
        // A find of radio sense can give its number to another one.
        let here = (self.on().key() as u32) << 16 ^ self.here.hears;
        // While it looks through a station's frequencies, only who that is stands there. Each change of the screen can be heard a little, and that would be ten a second.
        let looks = self.looks && self.here.many > 1 && self.screen == Screen::Scan && !self.stopped;
        let who = if self.here.many > 1 { (self.on().key() as u32) << 16 } else { here };
        let here = if looks { who | 1 } else { here };
        if self.shown.new(NUMBER, who.rotate_left(5) ^ typed.map_or(0, |t| t as u32 + 1)) {
            let mut t = Line::new();
            match typed {
                Some(n) => {
                    t.word(Word::ChannelNo, self.lang, n as u32).add(b"_");
                }
                None => self.name(&mut t),
            }
            fill(c, 4, 16, W - 4, 27, PAPER);
            put(c, t.text(), at(8, 37).font(fitting(t.text(), 146)));
        }
        if self.shown.new(DETAIL, here) {
            let h = &self.here;
            let mut t = Line::new();
            if !looks {
                t.frequency(h.hears);
            }
            fill(c, 4, 45, W - 4, 24, PAPER);
            put(c, t.text(), at(8, 60).head().ink(SOFT));
            let mut t = Line::new();
            self.detail(&mut t, h, m);
            put(c, t.text(), at(154, 59).right().ink(DIM));
        }
    }

    /// The area under the top bar is used differently by family radio, by other channels, and by numbers of one and two digits.
    fn lay_out<C: Canvas>(&mut self, c: &mut C, how: u32) {
        if self.shown.new(LAYOUT, how) {
            fill(c, 4, 16, W - 4, 55, PAPER);
            for p in [NUMBER, CODE, DETAIL] {
                self.shown.parts[p] = 0;
            }
        }
    }

    /// What to know about a channel besides its frequency: what it's for, or how to talk there.
    pub(super) fn detail<M: Memory>(&self, t: &mut Line, h: &Channel, m: &mut M) {
        if h.kind > 0 {
            let mut b = [0; WIDE];
            extra_words::fetch(Say::AsPolice as usize + h.kind as usize - 1, m, &mut b);
            t.add(b.split(|&x| x == 0).next().unwrap_or(&[]));
            return;
        }
        if let Some(w) = h.what {
            t.add(self.text(w));
            return;
        }
        if h.am {
            t.add(b"AM");
        }
        t.shift(h.hears, h.talks);
        // The tone it takes to talk here, or else the one it takes to be heard.
        let tone = if h.talks != 0 && h.sends != Tone::None { h.sends } else { h.wants };
        if tone != Tone::None {
            t.add(if t.text().is_empty() { b"" } else { b" " }).short_tone(tone);
        }
    }

    /// The channel's name, or its number.
    pub(super) fn name(&self, t: &mut Line) {
        self.name_of(t, self.on(), &self.here);
    }

    pub(super) fn name_of(&self, t: &mut Line, p: Place, h: &Channel) {
        match h.name {
            Name::Own(name) => {
                t.own(&name);
            }
            Name::Word(w, n) => {
                t.word(w, self.lang, n as u32);
            }
            Name::Number => {
                let repeater = p.group == Group::Family && p.n > family::CHANNELS as u16;
                t.word(Word::ChannelNo, self.lang, if repeater { p.n - 8 } else { p.n } as u32);
                if repeater {
                    t.add(b"R");
                }
            }
        }
    }

    /// The meter and one word about what's going on, standing on `y`.
    pub(super) fn draw_signal<C: Canvas>(&mut self, c: &mut C, st: &Status, y: i16) {
        // 24 steps of 3 dB from -122 dBm. Noise has a strength, too, a lot of it in some places. But nobody's there, so then they're gray.
        let ink = if st.audio || st.signal || st.music { GREEN } else { DIM };
        if self.shown.new(METER, ink.0 as u32) {
            self.shown.meter = 0;
        }
        self.draw_meter(c, y - 8, ((st.dbm + 122) / 3).clamp(0, 24) as u8, ink, LINE);
        if st.digital != Digital::None {
            if self.shown.new(STATE, 1 << 16 | st.digital as u32) {
                let ink = if st.digital == Digital::Clear { GREEN } else { SOFT };
                put_in(c, b"P25", at(104, y).right().ink(ink), 156);
                if st.digital == Digital::Secret {
                    // A padlock, as high as the letters: they are wiped, and nothing above them.
                    for (x, up, w, h) in [(0, 5, 8, 6), (1, 8, 1, 3), (6, 8, 1, 3), (2, 9, 4, 1)] {
                        fill(c, 118 + x, y - up, w, h, ink);
                    }
                }
            }
            return;
        }
        let (word, ink) = match (st.audio, st.signal) {
            _ if self.direct => (Word::Direct, ORANGE),
            _ if self.noisy() && (self.open || !st.signal) => (Word::Open, ORANGE),
            (true, _) => (Word::Hearing, GREEN),
            (_, true) => (Word::Others, SOFT),
            _ if self.invites() => (Word::Speak, INK),
            _ => (Word::Quiet, SOFT),
        };
        if self.shown.new(STATE, word as u32) {
            put_in(c, self.text(word), at(104, y).right().ink(ink), 156);
        }
    }

    /// Only the steps that changed are painted.
    pub(super) fn draw_meter<C: Canvas>(&mut self, c: &mut C, y: i16, lit: u8, ink: Tint, dark: Tint) {
        let was = self.shown.meter;
        if lit + 1 == was {
            return;
        }
        let (from, to) = if was == 0 { (0, 24) } else { (lit.min(was - 1), lit.max(was - 1)) };
        for i in from..to {
            fill(c, 6 + i as i16 * 4, y, 3, 9, if i < lit { ink } else { dark });
        }
        self.shown.meter = lit + 1;
    }

    // --- talking ---

    fn draw_talking<C: Canvas>(&mut self, c: &mut C, st: &Status, fresh: bool) {
        self.draw_top(c, st);
        if fresh {
            fill(c, 0, 14, 3, 99, RED);
            self.say(c, Word::YoureOn, at(9, 33).head().ink(RED).on(GLOW));
            let mut t = Line::new();
            self.name(&mut t);
            put(c, t.text(), at(9, 58).font(fitting(t.text(), 146)).on(GLOW));
            let mut t = Line::new();
            t.frequency(self.here.talks);
            if self.kept.group == Group::Family {
                t.add(b"  ");
                self.code_text(&mut t, self.privacy_code());
            } else {
                t.add(b"  ").tone(self.here.sends);
            }
            put(c, t.text(), at(9, 75).ink(SOFT).on(GLOW));
        }
        if self.shown.new(KEYS, self.by_voice as u32) {
            fill(c, 0, 113, W, 15, BAR);
            self.say(c, if self.by_voice { Word::Pause } else { Word::LetGo }, at(W / 2, 124).mid().ink(RED).on(BAR));
        }
        let ms = self.now.wrapping_sub(self.since);
        let (s, left) = (ms / 1_000, (self.limit().saturating_sub(ms)).div_ceil(1_000));
        if self.shown.new(NUMBER, s) {
            let mut t = Line::new();
            t.number(s / 60, 1).add(b":").number(s % 60, 2);
            put_in(c, t.text(), at(118, 33).head().right().on(GLOW), 154);
        }
        // The end is near, or else the touch tones so far.
        let ends = left <= LAST;
        if self.shown.new(HEARD, if ends { left } else { self.code.wrapping_mul(31) + self.digits as u32 + LAST + 1 }) {
            let mut t = Line::new();
            if ends {
                t.word(Word::SecondsLeft, self.lang, left);
            }
            for i in (0..if ends { 0 } else { self.digits }).rev() {
                t.ascii(codes::TOUCH[(self.code >> (4 * i) & 15) as usize]);
            }
            put_in(c, t.text(), at(9, 106).ink(if ends { ORANGE } else { INK }).on(GLOW), 156);
        }
        self.draw_meter(c, 83, st.voice.min(24), RED, UNLIT);
    }

    // --- lists ---

    // --- the first questions, and places ---

    // --- looking for somebody ---

    /// Under the bars: a name, or the frequency if there's none. Below it whether somebody is there, and the frequency if there's a name.
    #[inline(always)]
    pub(super) fn draw_who<C: Canvas>(&self, c: &mut C, name: &mut Line, hz: &[u8], somebody: bool) {
        name.fit(font(1), NAME_ROOM);
        fill(c, 0, 83, W, 30, PAPER);
        put(c, name.text(), at(6, 96).head());
        self.say(c, if somebody { Word::TalkingNow } else { Word::Quiet }, at(6, 109).ink(if somebody { GREEN } else { DIM }));
        put(c, hz, at(155, 109).right().ink(DIM));
    }

    fn draw_cable<C: Canvas>(&mut self, c: &mut C, fresh: bool) {
        if fresh {
            bar(c, self.text(Word::Computer), b"");
            self.say(c, Word::Connected, at(W / 2, 50).head().mid());
            self.say(c, Word::LeaveOn, at(W / 2, 104).mid().ink(SOFT));
        }
        if self.shown.new(1, self.value as u32) {
            let done = self.value as i16 * 14 / 10;
            fill(c, 10, 68, done, 8, MARK);
            fill(c, 10 + done, 68, 140 - done, 8, LINE);
        }
    }

    // --- one number ---

    // --- pages with something to read ---

    fn draw_notice<C: Canvas, M: Memory>(&self, c: &mut C, n: Notice, m: &mut M) {
        if let Notice::NoTalking(_) | Notice::Locked = n {
            // A padlock.
            fill(c, 73, 22, 14, 2, SOFT);
            fill(c, 71, 24, 3, 8, SOFT);
            fill(c, 86, 24, 3, 8, SOFT);
            fill(c, 68, 31, 24, 17, ORANGE);
            fill(c, 79, 36, 2, 7, PAPER);
        } else if let Notice::Kept(_) | Notice::Watched(_) = n {
            fill(c, 69, 24, 22, 24, GREEN);
            fill(c, 68, 25, 24, 22, GREEN);
            check(c, 75, 29, PAPER);
            check(c, 75, 30, PAPER);
        } else {
            // An exclamation mark.
            fill(c, 69, 24, 22, 24, ORANGE);
            fill(c, 68, 25, 24, 22, ORANGE);
            fill(c, 78, 28, 4, 10, PAPER);
            fill(c, 78, 41, 4, 4, PAPER);
        }
        let [title, one, two] = n.says();
        let (mut t, mut says) = (Line::new(), |n: u8| {
            let mut t = Line::new();
            match (n as usize).checked_sub(words::COUNT) {
                Some(k) => t.nth(Say::Kept_ as usize + k, m),
                None => t.add(self.lang.nth(n as usize)),
            };
            t
        });
        let number = match n {
            Notice::Kept(n) => n as u32,
            Notice::Watched(n) => n as u32,
            _ => 0,
        };
        t.with(says(title).text(), number);
        put(c, t.text(), at(W / 2, 67).head().mid());
        put(c, says(one).text(), at(W / 2, 86).mid().ink(SOFT));
        put(c, says(two).text(), at(W / 2, 100).mid().ink(SOFT));
        match n.green() {
            Some(does) => self.keys(c, Cap::Menu, does, Cap::Exit, Word::KeyBack),
            None => self.keys(c, Cap::Exit, Word::KeyBack, Cap::None, Word::Blank),
        }
    }
}

/// The bar at the top.
pub(super) fn bar<C: Canvas>(c: &mut C, title: &[u8], right: &[u8]) {
    // Neither runs into the other, in any language.
    debug_assert!(right.is_empty() || font(0).width(title) + font(0).width(right) <= 148, "{} and {} letters in one bar: {:?}", title.len(), right.len(), core::str::from_utf8(title));
    fill(c, 0, 0, W, 14, BAR);
    put(c, title, at(5, 10).on(BAR));
    put(c, right, at(155, 10).right().ink(DIM).on(BAR));
}

/// Which page of how many, for the right end of the top bar. Nothing if there's only one.
pub(super) fn pages(page: u32, of: u32) -> Line {
    let mut t = Line::new();
    if of > 1 {
        t.number(page + 1, 1).add(b"/").number(of, 1);
    }
    t
}

/// One line of a list; the chosen one is on the marking colour.
pub(super) fn line<C: Canvas>(c: &mut C, y: i16, h: i16, chosen: bool, f: u8, what: &[u8], value: &[u8]) {
    let (paper, ink, soft) = if chosen { (MARK, PAPER, SOFT_ON_MARK) } else { (PAPER, INK, SOFT) };
    fill(c, 0, y, W, h, paper);
    let base = y + h - 4;
    put(c, what, at(8, base).font(f).ink(ink).on(paper));
    put(c, value, at(152, base).right().ink(soft).on(paper));
}

/// A line of a list with a box, ticked or empty.
#[inline(always)]
pub(super) fn ticked<C: Canvas>(c: &mut C, y: i16, chosen: bool, on: bool, f: u8, what: &[u8]) {
    line(c, y, 21, chosen, f, b"", b"");
    let (paper, ink) = if chosen { (MARK, PAPER) } else { (PAPER, INK) };
    put(c, what, at(32, y + (21 + font(f as usize).ascent as i16 - 1) / 2 + 1).font(f).ink(ink).on(paper));
    fill(c, 12, y + 4, 13, 13, ink);
    if on {
        check(c, 14, y + 4, paper);
    } else {
        fill(c, 13, y + 5, 11, 11, paper);
    }
}

pub(super) fn check<C: Canvas>(c: &mut C, x: i16, y: i16, ink: Tint) {
    for (i, dy) in [6i16, 7, 8, 7, 6, 5, 4, 3].into_iter().enumerate() {
        fill(c, x + i as i16, y + dy, 2, 2, ink);
    }
}

/// Four bars; the last one is orange, an empty shell red.
fn battery<C: Canvas>(c: &mut C, x: i16, y: i16, bars: u8) {
    let shell = if bars == 0 { RED } else { DIM };
    fill(c, x, y, 16, 8, shell);
    fill(c, x + 1, y + 1, 14, 6, BAR);
    fill(c, x + 16, y + 2, 1, 4, shell);
    let ink = if bars == 1 { ORANGE } else { GREEN };
    for i in 0..bars.min(4) as i16 {
        fill(c, x + 2 + i * 3, y + 2, 2, 4, ink);
    }
}

/// For tests: paints everything anew without forgetting what is on the real display.
#[cfg(any(test, feature = "picture"))]
impl Ui {
    pub fn draw_fresh<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M) {
        let kept = core::mem::replace(&mut self.shown, Shown::NOTHING);
        self.draw(c, st, m);
        self.shown = kept;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kept::Kept;
    use crate::memory::Chip;

    /// Names are shortened by whole words, and a number is the last word: it must never come to that.
    #[test]
    fn every_channel_keeps_its_number() {
        let mut m = Chip::blank();
        let mut kept = Kept::NEW;
        kept.owner.gmrs = true;
        let mut ui = Ui::start(kept, &mut m);
        for id in crate::tongues::ids() {
            ui.speak(crate::tongues::lang(id));
            for g in Group::ALL {
                for p in (1..=ui.book.last(g, true).min(100)).map(|n| Place { group: g, n }).filter(|&p| ui.book.exists(p, true)).collect::<Vec<_>>() {
                    let c = ui.book.at(&mut m, p, &kept).unwrap();
                    let mut t = Line::new();
                    ui.name_of(&mut t, p, &c);
                    assert!(font(1).width(t.text()) <= NAME_ROOM, "{id}: {:?} is too wide", t.text());
                    // In the title of its options, too.
                    ui.tune(p, &mut m);
                    ui.screen = Screen::Options;
                    for rows in [5, ui.rows().1] {
                        assert_eq!(ui.title_of_options(rows, &mut m).0.text(), t.text());
                    }
                    ui.screen = Screen::Channel;
                }
            }
        }
    }
}
