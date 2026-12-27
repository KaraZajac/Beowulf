//! How the screens look. Each is made of parts, and a part is painted again only when what it shows is new: every dot sent to the display
//! can be heard in the speaker as a faint click.

use super::{Notice, Row, Screen, Status, Ui, LAST, PLACES, SOMEBODY};
use crate::channels::{Channel, Group, Name, Place};
use crate::codes::{self, Tone};
use crate::copying::Phase;
use crate::family;
use crate::font::{font, label, write, Font, Side};
use crate::fonts::BODY;
use crate::keycaps::{self, Cap};
use crate::memory::Memory;
use crate::paint::{self, Canvas, Color, H, W};
use crate::kept::STEPS;
use crate::rules::{self, Power, Shift};
use crate::start;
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

    pub(super) fn new(&mut self, part: usize, value: u32) -> bool {
        core::mem::replace(&mut self.parts[part], !value) != !value
    }
}

// The parts of the channel screen; the talking screen has some of them. Lists have a part for each line.
pub(super) const TITLE: usize = 0;
const BATTERY: usize = 1;
const EDGE: usize = 2;
const LAYOUT: usize = 3;
const NUMBER: usize = 4;
const CODE: usize = 5;
const DETAIL: usize = 6;
const STATE: usize = 7;
const HEARD: usize = 8;
const KEYS: usize = 9;
const METER: usize = 10;

/// A colour, as its number in the palette. A number of four bits fits beside a text's place, a colour doesn't.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Tint(pub(super) u8);

pub(super) const PAPER: Tint = Tint(0);
const BAR: Tint = Tint(1);
pub(super) const LINE: Tint = Tint(2);
const DIM: Tint = Tint(3);
const SOFT: Tint = Tint(4);
const INK: Tint = Tint(5);
pub(super) const MARK: Tint = Tint(6);
pub(super) const GREEN: Tint = Tint(7);
const RED: Tint = Tint(8);
const ORANGE: Tint = Tint(9);
/// Behind everything while the radio is sending, and a dark step of the meter on it.
const GLOW: Tint = Tint(10);
const UNLIT: Tint = Tint(11);
/// Small text on the marking colour, once in options and once in lists.
const SOFT_ON_MARK: Tint = Tint(12);
const DIM_ON_MARK: Tint = Tint(13);
/// A marked bar with nobody there, and the mark of somebody heard a while ago.
pub(super) const MARK_DARK: Tint = Tint(14);
const GREEN_DARK: Tint = Tint(15);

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
struct Put(u32);

/// Standing on `y`, from `x` on, in the text font, light on dark.
#[inline(always)]
const fn at(x: i16, y: i16) -> Put {
    Put(x as u32 & 255 | (y as u32 & 255) << 8 | (INK.0 as u32) << 21)
}

#[inline(always)]
const fn set(p: Put, to: u32, bits: u32, shift: u32) -> Put {
    Put(p.0 & !(((1 << bits) - 1) << shift) | to << shift)
}

impl Put {
    #[inline(always)]
    const fn font(self, n: u8) -> Put {
        set(self, n as u32, 2, 16)
    }
    #[inline(always)]
    const fn head(self) -> Put {
        self.font(1)
    }
    #[inline(always)]
    const fn name(self) -> Put {
        self.font(2)
    }
    #[inline(always)]
    const fn big(self) -> Put {
        self.font(3)
    }
    #[inline(always)]
    const fn mid(self) -> Put {
        set(self, 1, 2, 18)
    }
    #[inline(always)]
    const fn right(self) -> Put {
        set(self, 2, 2, 18)
    }
    #[inline(always)]
    const fn double(self) -> Put {
        set(self, 1, 1, 20)
    }
    #[inline(always)]
    const fn ink(self, t: Tint) -> Put {
        set(self, t.0 as u32, 4, 21)
    }
    #[inline(always)]
    const fn on(self, t: Tint) -> Put {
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
fn put<C: Canvas>(c: &mut C, s: &str, p: Put) -> i16 {
    write(c, p.the_font(), s, (p.0 & 255) as i16, (p.0 >> 8 & 255) as i16, p.side(), 1 + (p.0 >> 20 & 1) as i16, p.tint(21), p.tint(25))
}

/// Writes a text between the place's x and `to`, and wipes the rest of that.
#[inline(never)]
fn put_in<C: Canvas>(c: &mut C, s: &str, p: Put, to: i16) {
    label(c, p.the_font(), s, (p.0 & 255) as i16, to, (p.0 >> 8 & 255) as i16, p.side(), p.tint(21), p.tint(25));
}

/// A number that stands for a text.
fn sum(s: &str) -> u32 {
    s.bytes().fold(0x811C_9DC5, |h: u32, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// The larger one of the two fonts for names, if the text fits.
fn fitting(s: &str, room: i16) -> u8 {
    if font(2).width(s) <= room {
        2
    } else {
        1
    }
}

impl Ui {
    /// Lists read their channels from the memory chip while they're drawn.
    pub fn draw<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M) {
        // The meter would come and go with the receiver, or show the other channel's noise. So it waits until somebody is there.
        let mut seen = if st.audio { *st } else { self.heard_here(st) };
        if self.music() == 0 && (self.other || self.outlook != 0 || !st.signal && (self.both() || self.saves())) {
            (seen.audio, seen.signal, seen.dbm) = (false, false, -125);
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
            Screen::Start => {
                let ms = self.now.wrapping_sub(self.since).min(start::RUN);
                if self.shown.start != ms + 1 {
                    start::draw(c, self.shown.start.checked_sub(1), ms);
                    self.shown.start = ms + 1;
                }
            }
            Screen::Channel | Screen::Scan => self.draw_channel(c, st, fresh),
            Screen::Busy => self.draw_busy(c, m, fresh),
            Screen::Band => self.draw_band(c, m, fresh),
            Screen::Match => self.draw_match(c, fresh),
            Screen::Cable => self.draw_cable(c, fresh),
            Screen::About => {
                if fresh {
                    self.draw_about(c);
                }
            }
            Screen::Talking => self.draw_talking(c, st, fresh),
            Screen::Groups => self.draw_groups(c, fresh),
            Screen::List => self.draw_list(c, st, m, fresh),
            Screen::Uses => self.draw_uses(c, fresh),
            Screen::Zip => self.draw_zip(c, fresh),
            Screen::Found => {
                if fresh {
                    self.draw_found(c, m);
                }
            }
            Screen::Places => self.draw_places(c, fresh),
            Screen::Options | Screen::Settings => self.draw_options(c, m, fresh),
            Screen::Code | Screen::Squelch | Screen::Tone => self.draw_number(c, st, fresh),
            Screen::Licenses => self.draw_licenses(c, fresh),
            Screen::FamilyTalk => {
                if fresh {
                    self.draw_family_talk(c);
                }
            }
            Screen::Notice => {
                self.draw_top(c, st);
                if fresh {
                    self.draw_notice(c, self.notice);
                }
            }
        }
        *c.wiped() = None;
    }

    #[inline(never)]
    fn text(&self, w: Word) -> &'static str {
        self.lang.text(w)
    }

    /// The bottom line: one or two keys and what they do here.
    #[inline(never)]
    pub(super) fn keys<C: Canvas>(&self, c: &mut C, one: Cap, does: Word, two: Cap, does_too: Word) {
        keycaps::line(c, &[(one, self.text(does)), (two, self.text(does_too))]);
    }

    #[inline(never)]
    fn say<C: Canvas>(&self, c: &mut C, w: Word, p: Put) {
        put(c, self.text(w), p);
    }

    /// The group, a repeater's call sign, and the battery.
    fn draw_top<C: Canvas>(&mut self, c: &mut C, st: &Status) {
        let mut call = Line::new();
        call.own(&self.here.call);
        let help = self.kept.owner.anywhere || self.notice() == Some(Notice::Emergency);
        let title = match self.screen {
            _ if help => Word::Emergency,
            _ if self.wanders() => Word::Looking,
            Screen::Scan if !self.stopped => Word::Scanning,
            _ => self.on().group.word(),
        };
        if self.shown.new(TITLE, title as u32 ^ sum(call.as_str())) {
            bar(c, "", "");
            self.say(c, title, at(5, 10).ink(if help { ORANGE } else { INK }).on(BAR));
            put(c, call.as_str(), at(132, 10).right().ink(SOFT).on(BAR));
            // Which has wiped it.
            self.shown.parts[BATTERY] = 0;
        }
        if self.shown.new(BATTERY, st.battery as u32) {
            battery(c, 139, 3, st.battery);
        }
    }

    // --- the channel ---

    fn draw_channel<C: Canvas>(&mut self, c: &mut C, st: &Status, fresh: bool) {
        let scan = self.screen == Screen::Scan;
        if fresh {
            fill(c, 5, 72, 150, 1, LINE);
        }
        let both = self.both() || self.guards();
        if self.shown.new(KEYS, if both { self.kept.last.key() as u32 } else { 0 }) {
            if scan {
                self.keys(c, Cap::Menu, Word::KeyStay, Cap::Exit, Word::KeyStop);
            } else if both {
                // The other channel it watches. The blue key goes there.
                let mut t = Line::new();
                if self.kept.last.group == Group::Vfo {
                    t.frequency(self.there.hears);
                } else {
                    self.name_of(&mut t, self.kept.last, &self.there);
                }
                keycaps::line(c, &[(Cap::Ab, t.as_str())]);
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
            g if g == Group::Vfo || self.wanders() => self.draw_dial(c),
            _ => self.draw_name(c),
        }
        self.draw_signal(c, st, 88);
        // When somebody was last heard here, and how far away the station is.
        let ago = match self.heard.at(self.on().key()) {
            None => u32::MAX - 1,
            Some(at) => self.minute().saturating_sub(at) as u32,
        };
        let near = self.here.near;
        if self.shown.new(HEARD, ago ^ (self.on().key() as u32) << 13) {
            // With music it says nothing here: somebody always plays.
            let words = if near.is_some() { [Word::Now, Word::Minutes, Word::Hours, Word::NotYet] } else { [Word::HeardNow, Word::HeardMinutes, Word::HeardHours, Word::NothingYet] };
            let mut t = Line::new();
            match ago {
                _ if self.here.is_music() => &mut t,
                0 => t.word(words[0], self.lang, 0),
                1..=59 => t.word(words[1], self.lang, ago),
                60..=5_999 => t.word(words[2], self.lang, ago / 60),
                _ => t.word(words[3], self.lang, 0),
            };
            let mut far = Line::new();
            if let Some(n) = near {
                far.distance(&n, self.lang);
            }
            let from = 156 - BODY.width(far.as_str());
            put_in(c, t.as_str(), at(6, 106).ink(DIM), from);
            put(c, far.as_str(), at(from, 106).ink(SOFT));
        }
    }

    /// Family radio: the number twice as large as everything else, the code beside it.
    fn draw_family<C: Canvas>(&mut self, c: &mut C) {
        let n = self.on().n as u8;
        let typed = self.typing.so_far();
        let repeater = typed.is_none() && n > family::CHANNELS;
        let mut number = Line::new();
        match typed {
            Some(d) => number.number(d as u32, 1).add("_"),
            None => number.number(if repeater { n - 8 } else { n } as u32, 1),
        };
        let wide = font(3).width(number.as_str()) * 2;
        let beside = if number.as_str().len() > 1 { 80 } else { 48 };
        self.lay_out(c, beside as u32);
        if self.shown.new(NUMBER, n as u32 | (typed.map_or(0, |t| t as u32 + 1)) << 8) {
            put(c, number.as_str(), at(8, 62).big().double());
            fill(c, 8 + wide, 16, beside - 8 - wide, 55, PAPER);
            if repeater {
                put(c, "R", at(8 + wide, 35).head().ink(SOFT));
            }
        }
        let code = self.kept.codes[(n as usize - 1) % self.kept.codes.len()];
        if self.shown.new(CODE, code as u32) {
            let mut t = Line::new();
            self.code_text(&mut t, code);
            fill(c, beside, 16, W - beside, 27, PAPER);
            // Large if there's room, which two-digit channels and long words don't leave.
            put(c, t.as_str(), at(beside, 38).font(fitting(t.as_str(), W - 2 - beside)).ink(if code == 0 { DIM } else { MARK }));
        }
        if self.shown.new(DETAIL, n as u32) {
            let mut t = Line::new();
            t.frequency(self.here.hears);
            if n > family::CHANNELS {
                t.add(" ").shift(self.here.hears, self.here.talks);
            }
            put_in(c, t.as_str(), at(beside, 54).ink(DIM), W);
        }
    }

    /// Code 12, or the tone itself if it has no number on family radios.
    fn code_text(&self, t: &mut Line, code: u8) {
        match code {
            0 => t.word(Word::NoCode, self.lang, 0),
            1..=codes::CODES => t.word(Word::Code, self.lang, code as u32),
            _ => t.tone(codes::numbered(code)),
        };
    }

    /// Frequency mode: the frequency large, with what's typed so far, and what is known about it.
    fn draw_dial<C: Canvas>(&mut self, c: &mut C) {
        self.lay_out(c, 1);
        let hz = self.here.hears;
        if self.shown.new(NUMBER, if self.digits > 0 { self.code << 3 | self.digits as u32 } else { hz }) {
            let mut t = Line::new();
            if self.digits > 0 {
                let (d, k) = (self.digits as u32, self.code);
                if d > 3 {
                    let after = 10u32.pow(d - 3);
                    t.number(k / after, 3).add(".").number(k % after, d as usize - 3);
                } else {
                    t.number(k, d as usize);
                }
                t.add("_");
            } else {
                t.frequency(hz);
            }
            let end = put(c, t.as_str(), at(8, 42).big());
            fill(c, end, 22, W - end, 24, PAPER);
        }
        // The repeater the lists know there, or who uses it, and how to talk.
        let mut left = Line::new();
        if self.here.name != Name::Number {
            self.name(&mut left);
        }
        let mut right = Line::new();
        self.detail(&mut right, &self.here);
        if self.shown.new(DETAIL, sum(left.as_str()) ^ sum(right.as_str()).rotate_left(9)) {
            left.fit(&BODY, 140 - BODY.width(right.as_str()));
            fill(c, 4, 46, W - 4, 24, PAPER);
            put(c, left.as_str(), at(8, 62).ink(SOFT));
            put(c, right.as_str(), at(154, 62).right().ink(DIM));
        }
    }

    /// Every other channel: its name, and small under it what an old hat wants to know.
    fn draw_name<C: Canvas>(&mut self, c: &mut C) {
        self.lay_out(c, 0);
        let typed = self.typing.so_far();
        // A find of radio sense can give its number to another one.
        let here = (self.on().key() as u32) << 16 ^ self.here.hears;
        if self.shown.new(NUMBER, here.rotate_left(5) ^ typed.map_or(0, |t| t as u32 + 1)) {
            let mut t = Line::new();
            match typed {
                Some(n) => {
                    t.word(Word::ChannelNo, self.lang, n as u32).add("_");
                }
                None => self.name(&mut t),
            }
            fill(c, 4, 16, W - 4, 27, PAPER);
            put(c, t.as_str(), at(8, 37).font(fitting(t.as_str(), 146)));
        }
        if self.shown.new(DETAIL, here) {
            let h = &self.here;
            let mut t = Line::new();
            t.frequency(h.hears);
            fill(c, 4, 45, W - 4, 24, PAPER);
            put(c, t.as_str(), at(8, 60).head().ink(SOFT));
            let mut t = Line::new();
            self.detail(&mut t, h);
            put(c, t.as_str(), at(154, 59).right().ink(DIM));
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
    fn detail(&self, t: &mut Line, h: &Channel) {
        if let Some(w) = h.what {
            t.add(self.text(w));
            return;
        }
        if h.am {
            t.add("AM");
        }
        t.shift(h.hears, h.talks);
        // The tone it takes to talk here, or else the one it takes to be heard.
        let tone = if h.talks != 0 && h.sends != Tone::None { h.sends } else { h.wants };
        if tone != Tone::None {
            t.add(if t.as_str().is_empty() { "" } else { " " }).short_tone(tone);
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
                    t.add("R");
                }
            }
        }
    }

    /// The meter and one word about what's going on, standing on `y`.
    fn draw_signal<C: Canvas>(&mut self, c: &mut C, st: &Status, y: i16) {
        // 24 steps of 3 dB from -122 dBm. Noise has a strength, too, a lot of it in some places. But nobody's there, so then they're gray.
        let ink = if st.audio || st.signal || st.music { GREEN } else { DIM };
        if self.shown.new(METER, ink.0 as u32) {
            self.shown.meter = 0;
        }
        self.draw_meter(c, y - 8, ((st.dbm + 122) / 3).clamp(0, 24) as u8, ink, LINE);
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
    fn draw_meter<C: Canvas>(&mut self, c: &mut C, y: i16, lit: u8, ink: Tint, dark: Tint) {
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
            put(c, t.as_str(), at(9, 58).font(fitting(t.as_str(), 146)).on(GLOW));
            let mut t = Line::new();
            t.frequency(self.here.talks);
            if self.kept.group == Group::Family {
                t.add("  ");
                self.code_text(&mut t, self.privacy_code());
            } else {
                t.add("  ").tone(self.here.sends);
            }
            put(c, t.as_str(), at(9, 75).ink(SOFT).on(GLOW));
        }
        if self.shown.new(KEYS, self.by_voice as u32) {
            fill(c, 0, 113, W, 15, BAR);
            self.say(c, if self.by_voice { Word::Pause } else { Word::LetGo }, at(W / 2, 124).mid().ink(RED).on(BAR));
        }
        let ms = self.now.wrapping_sub(self.since);
        let (s, left) = (ms / 1_000, (self.limit().saturating_sub(ms)).div_ceil(1_000));
        if self.shown.new(NUMBER, s) {
            let mut t = Line::new();
            t.number(s / 60, 1).add(":").number(s % 60, 2);
            put_in(c, t.as_str(), at(118, 33).head().right().on(GLOW), 154);
        }
        // The end is near, or else the touch tones so far.
        let ends = left <= LAST;
        if self.shown.new(HEARD, if ends { left } else { self.code.wrapping_mul(31) + self.digits as u32 + LAST }) {
            let mut t = Line::new();
            if ends {
                t.word(Word::SecondsLeft, self.lang, left);
            }
            for i in (0..if ends { 0 } else { self.digits }).rev() {
                t.ascii(codes::TOUCH[(self.code >> (4 * i) & 15) as usize]);
            }
            put_in(c, t.as_str(), at(9, 106).ink(if ends { ORANGE } else { INK }).on(GLOW), 156);
        }
        self.draw_meter(c, 83, st.voice.min(24), RED, UNLIT);
    }

    // --- lists ---

    fn draw_groups<C: Canvas>(&mut self, c: &mut C, fresh: bool) {
        if fresh {
            self.keys(c, Cap::Menu, Word::KeyOpen, Cap::UpDown, Word::KeyChoose);
        }
        let (groups, count) = self.groups();
        let page = self.row as usize / 5;
        if self.shown.new(TITLE, page as u32) {
            bar(c, self.text(Word::Groups), pages(page as u32, count.div_ceil(5) as u32).as_str());
        }
        for i in 0..5 {
            let (k, y) = (page * 5 + i, 16 + i as i16 * 19);
            let chosen = self.row as usize == k;
            if !self.shown.new(1 + i, (k * 2 + chosen as usize) as u32) {
                continue;
            }
            let Some(&g) = groups[..count].get(k) else {
                fill(c, 0, y, W, 18, PAPER);
                continue;
            };
            let mut n = Line::new();
            match self.book.count(g, self.kept.owner.gmrs) {
                0 => n.add(self.text(Word::Nothing)),
                k => n.number(k as u32, 1),
            };
            line(c, y, 18, chosen, 1, self.text(g.word()), n.as_str());
        }
    }

    /// Four channels at a time, two lines each: name and distance, frequency and what it's for.
    fn draw_list<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        if fresh {
            self.keys(c, Cap::Menu, Word::KeyGo, Cap::Exit, Word::KeyBack);
        }
        let (group, gmrs) = (self.pick.group, self.kept.owner.gmrs);
        // Which page of how many, in place of the battery.
        let (page, of) = (self.rank / 4, self.book.count(group, gmrs).div_ceil(4));
        if self.shown.new(TITLE, (page as u32) << 16 | of as u32) {
            bar(c, self.text(group.word()), pages(page as u32, of as u32).as_str());
        }
        for i in 0..4 {
            let y = 15 + i * 24;
            let rank = page + page * 3 + i;
            let part = 1 + i as usize;
            let Some(p) = self.book.nth(group, rank, gmrs) else {
                if self.shown.new(part, 0) {
                    fill(c, 0, y as i16, W, 24, PAPER);
                }
                continue;
            };
            let chosen = rank == self.rank;
            // A green mark: somebody was heard there in the last hour, or right now.
            let ago = self.heard.at(p.key()).map(|at| self.minute().saturating_sub(at));
            let mark = if chosen && st.audio { 2 } else { ago.is_some_and(|a| a < 60) as u32 };
            if !self.shown.new(part, (p.key() as u32) << 3 | mark << 1 | chosen as u32) {
                continue;
            }
            let Some(h) = self.book.at(m, p, &self.kept) else { continue };
            let (paper, ink, soft) = if chosen { (MARK, PAPER, DIM_ON_MARK) } else { (PAPER, INK, DIM) };
            let y = y as i16;
            fill(c, 0, y, W, 24, paper);
            if mark > 0 {
                fill(c, 0, y, 3, 24, if mark == 2 { GREEN } else { GREEN_DARK });
            }
            let mut right = Line::new();
            match h.near {
                Some(n) => {
                    right.distance(&n, self.lang);
                }
                None if group == Group::Family => {
                    let code = self.kept.codes[p.n as usize - 1];
                    if code > 0 {
                        self.code_text(&mut right, code);
                    }
                }
                None => {}
            }
            let mut t = Line::new();
            self.name_of(&mut t, p, &h);
            // The name gives way to the distance.
            t.fit(&BODY, 146 - BODY.width(right.as_str()));
            put(c, t.as_str(), at(6, y + 10).ink(ink).on(paper));
            put(c, right.as_str(), at(156, y + 10).right().ink(if chosen { PAPER } else { SOFT }).on(paper));
            let mut t = Line::new();
            t.frequency(h.hears).add(" ");
            self.detail(&mut t, &h);
            put(c, t.as_str(), at(6, y + 21).ink(soft).on(paper));
        }
    }

    // --- the first questions, and places ---

    fn draw_uses<C: Canvas>(&mut self, c: &mut C, fresh: bool) {
        if fresh {
            bar(c, self.text(Word::SetUp), "");
            self.say(c, Word::WhatFor, at(W / 2, 31).head().mid());
            self.keys(c, Cap::Menu, Word::KeyTick, Cap::Band, Word::KeyNext);
        }
        let u = self.kept.uses;
        for (i, (what, on)) in [(Word::UseFamily, u.family), (Word::UseHam, u.ham), (Word::UseListen, u.listen)].into_iter().enumerate() {
            let chosen = self.row == i as u8;
            if self.shown.new(i, on as u32 * 2 + chosen as u32) {
                ticked(c, 39 + i as i16 * 24, chosen, on, 0, self.text(what));
            }
        }
    }

    fn draw_zip<C: Canvas>(&mut self, c: &mut C, fresh: bool) {
        if fresh {
            bar(c, self.text(if self.asking { Word::SetUp } else { PLACES[self.slot as usize % 5] }), "");
            self.say(c, Word::WhereAre, at(W / 2, 31).head().mid());
        }
        // The digits from the left, as they were typed.
        let mut rest = self.code;
        for i in (0..5u8).rev() {
            let d = if i < self.digits { rest % 10 } else { 10 };
            if i < self.digits {
                rest /= 10;
            }
            let next = i == self.digits;
            if self.shown.new(i as usize, d * 2 + next as u32) {
                let x = 13 + i as i16 * 27;
                fill(c, x, 40, 25, 32, if next { MARK } else { LINE });
                fill(c, x + 1, 41, 23, 30, BAR);
                let mut t = Line::new();
                if d < 10 {
                    t.number(d, 1);
                }
                put(c, t.as_str(), at(x + 13, 66).big().mid().on(BAR));
            }
        }
        // What the lists say: the code itself, or the nearest one they know, or nothing.
        let (word, ink) = match (self.digits, self.zip) {
            (5, None) => (Word::NoZip, ORANGE),
            (5, Some(z)) if z.code == self.code => (Word::FoundZip, GREEN),
            (5, Some(_)) => (Word::NearZip, GREEN),
            _ => (Word::TypeZip, SOFT),
        };
        let code = self.zip.map_or(0, |z| z.code);
        if self.shown.new(5, word as u32 ^ code << 8) {
            put_in(c, self.text(word), at(2, 88).mid().ink(ink), 158);
            let mut t = Line::new();
            if let Some(z) = self.zip {
                t.number(z.code, 5).add(" ").own(&z.state);
            }
            put_in(c, t.as_str(), at(2, 105).head().mid(), 158);
        }
        // Green goes on, skips the question, or has nothing to do yet. Red deletes, then leads back.
        let green = match self.digits {
            0 if self.asking => Some(Word::KeySkip),
            _ => self.zip.map(|_| Word::KeyNext),
        };
        let red = if self.digits > 0 { Word::KeyDelete } else { Word::KeyBack };
        if self.shown.new(6, green.map_or(0, |w| w as u32) << 8 | red as u32) {
            match green {
                Some(w) => self.keys(c, Cap::Menu, w, Cap::Exit, red),
                None => self.keys(c, Cap::Exit, red, Cap::None, Word::Blank),
            }
        }
    }

    fn draw_found<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M) {
        let mut t = Line::new();
        t.add(self.text(Word::NearBy)).add(" ").number(self.kept.zip().unwrap_or(0), 5);
        let state = self.kept.zip().and_then(|code| self.book.zip(m, code)).map_or([b' '; 2], |z| z.state);
        let mut right = Line::new();
        right.own(&state);
        bar(c, t.as_str(), right.as_str());
        for i in 0..3 {
            let (n, near, name) = self.book.found(m, i);
            let what = [Word::Repeaters, Word::Airports, Word::Stations][i];
            let y = 28 + i as i16 * 32;
            let mut t = Line::new();
            t.number(n as u32, 1);
            put(c, t.as_str(), at(26, y).head().right().ink(if n > 0 { MARK } else { DIM }));
            self.say(c, what, at(33, y - 1));
            // The nearest one: does that look like the right place?
            if n > 0 {
                let (mut t, mut far) = (Line::new(), Line::new());
                t.own(&name);
                far.distance(&near, self.lang);
                t.fit(&BODY, 116 - BODY.width(far.as_str()));
                put(c, t.as_str(), at(33, y + 12).ink(DIM));
                put(c, far.as_str(), at(156, y + 12).right().ink(SOFT));
            }
            if i < 2 {
                fill(c, 33, y + 17, 122, 1, LINE);
            }
        }
        let last = !self.kept.uses.family && !self.kept.uses.ham;
        let green = if self.asking && !last { Word::KeyNext } else { Word::KeyStart };
        self.keys(c, Cap::Menu, green, Cap::Exit, Word::KeyNewZip);
    }

    fn draw_places<C: Canvas>(&mut self, c: &mut C, fresh: bool) {
        if fresh {
            bar(c, self.text(Word::Places), "");
            self.keys(c, Cap::Menu, Word::KeyGo, Cap::Exit, Word::KeyBack);
        }
        for (i, w) in PLACES.into_iter().enumerate() {
            let chosen = self.row == i as u8;
            let code = self.kept.zips[i];
            let here = code != 0 && self.kept.place == i as u8;
            if self.shown.new(i, code << 2 | (here as u32) << 1 | chosen as u32) {
                let mut t = Line::new();
                match code {
                    0 => t.add("-----"),
                    n => t.number(n, 5),
                };
                let y = 16 + i as i16 * 19;
                line(c, y, 18, chosen, 0, "", t.as_str());
                let (paper, ink) = if chosen { (MARK, PAPER) } else { (PAPER, INK) };
                self.say(c, w, at(24, y + 14).ink(ink).on(paper));
                if here {
                    check(c, 9, y + 4, if chosen { PAPER } else { GREEN });
                }
            }
        }
    }

    /// The options of a channel, or the settings, five lines a page.
    /// What the options or settings are of, and which page of how many.
    fn title_of_options(&self, n: u8) -> (Line, Line) {
        let (mut t, right) = (Line::new(), pages(self.row as u32 / 5, (n as u32).div_ceil(5)));
        if self.screen == Screen::Settings {
            t.add(self.text(Word::Settings));
        } else {
            self.name(&mut t);
        }
        t.fit(&BODY, 145 - BODY.width(right.as_str()));
        (t, right)
    }

    fn draw_options<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        if fresh {
            self.keys(c, Cap::Menu, Word::KeyChange, Cap::Exit, Word::KeyBack);
        }
        let (rows, n) = self.rows();
        let page = self.row / 5;
        if self.shown.new(TITLE, page as u32 | (n as u32) << 8) {
            let (t, right) = self.title_of_options(n);
            bar(c, t.as_str(), right.as_str());
        }
        for i in 0..5 {
            let y = 16 + i as i16 * 19;
            let k = page * 5 + i;
            if k >= n {
                // A switch above can take a line away.
                if self.shown.new(1 + i as usize, 0) {
                    fill(c, 0, y, W, 18, PAPER);
                }
                continue;
            }
            let chosen = self.row == k;
            let (kept, vfo) = (&self.kept, &self.kept.vfo);
            let mut value = Line::new();
            let switch = |on| if on { Word::On } else { Word::Off };
            // What the line is about, and its value if that's a word. Numbers go straight into `value`.
            let (what, word) = match rows[k as usize] {
                Row::Code => {
                    let n = self.privacy_code();
                    if n > codes::CODES {
                        value.short_tone(codes::numbered(n));
                    } else if n > 0 {
                        value.number(n as u32, 1);
                    }
                    (Word::OptCode, if n == 0 { Word::Nothing } else { Word::Blank })
                }
                Row::Power => {
                    let p = self.here.power.within(rules::most(self.here.talks, &kept.owner).unwrap_or(Power::Low));
                    (Word::OptPower, [Word::Low, Word::Mid, Word::High][p as usize])
                }
                Row::Talking => (Word::OptTalking, switch(kept.owner.family_talk)),
                Row::License => (Word::OptLicense, [Word::NoLicense, Word::Gmrs, Word::Ham, Word::Both][kept.owner.gmrs as usize + 2 * kept.owner.ham as usize]),
                Row::Squelch => {
                    value.number(kept.squelch as u32, 1);
                    (Word::OptSquelch, Word::Blank)
                }
                Row::Shift => {
                    value.shift(vfo.hz, vfo.talks());
                    (Word::OptShift, if vfo.shift == Shift::None { Word::Nothing } else { Word::Blank })
                }
                Row::Tone => {
                    value.tone(codes::sorted(vfo.tone));
                    (Word::OptTone, if vfo.tone == 0 { Word::Nothing } else { Word::Blank })
                }
                Row::Width => (Word::OptWidth, if vfo.wide { Word::Wide } else { Word::Narrow }),
                Row::Step => {
                    let step = STEPS[vfo.step as usize % STEPS.len()];
                    value.number(step / 1_000, 1);
                    if step % 1_000 > 0 {
                        value.add(".").number(step / 10 % 100, 2).trim(b'0');
                    }
                    value.add(" kHz");
                    (Word::OptStep, Word::Blank)
                }
                Row::Match => (Word::OptMatch, Word::Blank),
                Row::Band => (Word::OptBand, Word::Blank),
                Row::Keep => (Word::OptKeep, Word::Blank),
                Row::Edit => (Word::OptEdit, Word::Blank),
                Row::Both => (Word::OptBoth, switch(kept.both)),
                Row::Direct => (Word::OptDirect, Word::Blank),
                Row::Places => (Word::Places, if kept.zip().is_some() { PLACES[kept.place as usize % 5] } else { Word::Nothing }),
                Row::Light => {
                    let s = self.light();
                    if s > 0 {
                        value.number(s as u32, 1).add(" s");
                    }
                    (Word::SetLight, if s == 0 { Word::Always } else { Word::Blank })
                }
                Row::Beep => (Word::SetBeep, switch(kept.beep)),
                Row::Limit => {
                    value.number(kept.limit as u32, 1).add(" min");
                    (Word::SetLimit, Word::Blank)
                }
                Row::Saver => (Word::SetSaver, switch(kept.saver)),
                Row::Storm => (Word::SetStorm, switch(kept.storm)),
                Row::Voice => (Word::SetVoice, [Word::Off, Word::Low, Word::Mid, Word::High][kept.hands_free as usize & 3]),
                Row::Language => {
                    words::name_of(m, kept.lang, &mut value);
                    (Word::SetLanguage, Word::Blank)
                }
                Row::Questions => (Word::SetQuestions, Word::Blank),
                Row::About => (Word::SetAbout, Word::Blank),
            };
            value.add(self.text(word));
            if self.shown.new(1 + i as usize, sum(value.as_str()) ^ (what as u32) << 8 ^ chosen as u32 ^ (k as u32) << 20) {
                line(c, y, 18, chosen, 0, self.text(what), value.as_str());
            }
        }
    }

    // --- looking for somebody ---

    /// A bar for each channel, all of them refreshed several times a second, and a word about the marked one.
    fn draw_busy<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        const FLOOR: i16 = 76;
        const TALL: i16 = 57;
        if fresh {
            bar(c, self.text(self.kept.group.word()), "");
            fill(c, 4, FLOOR, 152, 1, LINE);
            self.keys(c, Cap::Menu, Word::KeyGo, Cap::Exit, Word::KeyBack);
        }
        let n = self.bars() as i16;
        let wide = (152 / n).min(9);
        let left = (W - n * wide) / 2;
        for i in 0..n {
            let dbm = self.levels[i as usize];
            // From -122 to -50 dBm.
            let high = ((dbm + 122) * TALL / 72).clamp(1, TALL);
            let marked = self.rank == i as u16;
            let somebody = dbm > SOMEBODY;
            if self.shown.new(3 + i as usize, high as u32 | (marked as u32) << 8 | (somebody as u32) << 9) {
                let x = left + i * wide;
                let ink = match (marked, somebody) {
                    (true, true) => MARK,
                    (true, false) => MARK_DARK,
                    (_, true) => GREEN,
                    _ => LINE,
                };
                fill(c, x, FLOOR - TALL, wide - 1, TALL - high, PAPER);
                fill(c, x, FLOOR - high, wide - 1, high, ink);
                fill(c, x, FLOOR + 2, wide - 1, 2, if marked { MARK } else { PAPER });
            }
        }
        let somebody = self.levels[self.rank as usize % self.levels.len()] > SOMEBODY;
        if self.shown.new(1, self.rank as u32 | (somebody as u32) << 16) {
            if let Some(h) = self.bar(self.rank, m) {
                // The name has a line for itself. In frequency mode that's the frequency.
                let (mut t, mut hz) = (Line::new(), Line::new());
                hz.frequency(h.hears);
                match self.behind(self.rank).filter(|_| self.kept.group != Group::Vfo) {
                    Some(p) => self.name_of(&mut t, p, &h),
                    None => core::mem::swap(&mut t, &mut hz),
                }
                self.draw_who(c, &mut t, hz.as_str(), somebody);
            }
        }
    }

    /// Under the bars: a name, or the frequency if there's none. Below it whether somebody is there, and the frequency if there's a name.
    #[inline(never)]
    pub(super) fn draw_who<C: Canvas>(&self, c: &mut C, name: &mut Line, hz: &str, somebody: bool) {
        name.fit(font(1), NAME_ROOM);
        fill(c, 0, 83, W, 30, PAPER);
        put(c, name.as_str(), at(6, 96).head());
        self.say(c, if somebody { Word::TalkingNow } else { Word::Quiet }, at(6, 109).ink(if somebody { GREEN } else { DIM }));
        put(c, hz, at(155, 109).right().ink(DIM));
    }

    /// Hold down talk on the other radio, and this one works out the rest.
    fn draw_match<C: Canvas>(&mut self, c: &mut C, fresh: bool) {
        let done = self.copying.phase == Phase::Done;
        if fresh {
            bar(c, self.text(Word::MatchTitle), "");
        }
        if !self.shown.new(1, self.copying.phase as u32) {
            return;
        }
        fill(c, 0, 14, W, 99, PAPER);
        let [one, two] = if self.copying.phase == Phase::Hunt { [Word::Match1, Word::Match2] } else { [Word::Match3, Word::Match4] };
        if done {
            let mut t = Line::new();
            // Its name on family radio, or its frequency.
            match family::on(self.copying.hz) {
                Some(n) => t.word(Word::ChannelNo, self.lang, if n > family::CHANNELS { n - 8 } else { n } as u32),
                None => t.frequency(self.copying.hz),
            };
            if family::on(self.copying.hz).is_some_and(|n| self.copying.hz != family::hears(n)) {
                t.add("R");
            }
            put(c, t.as_str(), at(W / 2, 48).name().mid());
            let tone = self.copying.ear.tone;
            let mut t = Line::new();
            self.code_text(&mut t, codes::number(tone).unwrap_or(0));
            put(c, t.as_str(), at(W / 2, 72).head().mid().ink(MARK));
            let mut t = Line::new();
            t.tone(tone);
            put(c, t.as_str(), at(W / 2, 90).mid().ink(SOFT));
        } else {
            // Its frequency as soon as that's known.
            let mut t = Line::new();
            if self.copying.phase == Phase::Tone {
                t.frequency(self.copying.hz);
            }
            put(c, t.as_str(), at(W / 2, 48).big().mid());
            let y = if self.copying.phase == Phase::Hunt { 58 } else { 76 };
            self.say(c, one, at(W / 2, y).mid());
            self.say(c, two, at(W / 2, y + 16).mid());
        }
        if done {
            self.keys(c, Cap::Menu, Word::KeyUse, Cap::Exit, Word::KeyBack);
        } else {
            self.keys(c, Cap::Exit, Word::KeyBack, Cap::None, Word::Blank);
        }
    }

    fn draw_cable<C: Canvas>(&mut self, c: &mut C, fresh: bool) {
        if fresh {
            bar(c, self.text(Word::Computer), "");
            self.say(c, Word::Connected, at(W / 2, 50).head().mid());
            self.say(c, Word::LeaveOn, at(W / 2, 104).mid().ink(SOFT));
        }
        if self.shown.new(1, self.value as u32) {
            let done = self.value as i16 * 14 / 10;
            fill(c, 10, 68, done, 8, MARK);
            fill(c, 10 + done, 68, 140 - done, 8, LINE);
        }
    }

    fn draw_about<C: Canvas>(&self, c: &mut C) {
        bar(c, self.text(Word::SetAbout), "");
        put(c, start::NAME, at(W / 2, 46).head().double().mid());
        put(c, env!("CARGO_PKG_VERSION"), at(W / 2, 64).head().mid().ink(MARK));
        if let Some(date) = self.book.date() {
            let mut t = Line::new();
            t.add(self.text(Word::Lists)).add(" ").number(date / 10_000, 4).add("-").number(date / 100 % 100, 2).add("-").number(date % 100, 2);
            put(c, t.as_str(), at(W / 2, 86).mid().ink(SOFT));
        }
        self.say(c, Word::Free, at(W / 2, 101).mid().ink(SOFT));
        self.keys(c, Cap::Exit, Word::KeyBack, Cap::None, Word::Blank);
    }

    fn draw_licenses<C: Canvas>(&mut self, c: &mut C, fresh: bool) {
        if fresh {
            bar(c, self.text(Word::Licenses), "");
            self.say(c, Word::WhichHave, at(W / 2, 34).head().mid());
            self.say(c, Word::NoneEmpty, at(W / 2, 104).mid().ink(DIM));
            let (key, word) = if self.asking { (Cap::Band, Word::KeyStart) } else { (Cap::Exit, Word::KeyDone) };
            self.keys(c, Cap::Menu, Word::KeyTick, key, word);
        }
        let o = self.kept.owner;
        for (i, (what, on)) in [(Word::Gmrs, o.gmrs), (Word::Ham, o.ham)].into_iter().enumerate() {
            let chosen = self.row == i as u8;
            if self.shown.new(i, on as u32 * 2 + chosen as u32) {
                ticked(c, 45 + i as i16 * 23, chosen, on, 1, self.text(what));
            }
        }
    }

    // --- one number ---

    fn draw_number<C: Canvas>(&mut self, c: &mut C, st: &Status, fresh: bool) {
        let s = self.screen;
        if fresh {
            let mut t = Line::new();
            if s == Screen::Code {
                self.name(&mut t);
            }
            bar(c, self.text(match s {
                Screen::Code => Word::OptCode,
                Screen::Squelch => Word::OptSquelch,
                _ => Word::OptTone,
            }), t.as_str());
            self.keys(c, Cap::Menu, Word::KeyKeep, Cap::Exit, Word::KeyBack);
        }
        let mut t = Line::new();
        match (self.typing.so_far(), s) {
            (Some(n), _) => t.number(n as u32, 1).add("_"),
            // Tones as hams write them: 77.0, 023.
            (_, Screen::Tone) => match codes::sorted(self.value) {
                Tone::None => t.add("--"),
                tone => t.short_tone(tone).skip(1),
            },
            _ => t.number(self.value as u32, 1),
        };
        if self.shown.new(NUMBER, sum(t.as_str())) {
            let half = font(3).width(t.as_str());
            fill(c, 4, 20, W / 2 - half - 4, 48, PAPER);
            put(c, t.as_str(), at(W / 2, 60).big().mid().double());
            fill(c, W / 2 + half, 20, W / 2 - half, 48, PAPER);
        }
        // What the number means. While typing it still says what is heard now.
        if self.shown.new(DETAIL, self.value as u32) {
            let v = self.value;
            let (mut tone, mut says) = (Line::new(), Line::new());
            match s {
                Screen::Code => {
                    tone.tone(codes::numbered(v as u8));
                    says.add(self.text(match v {
                        0 => Word::HearsAll,
                        1..=38 => Word::SameNumber,
                        _ => Word::OtherNumber,
                    }))
                }
                Screen::Squelch => says.add(self.text(match v {
                    0 => Word::SquelchOpen,
                    1..=3 => Word::SquelchLow,
                    4..=6 => Word::SquelchMid,
                    _ => Word::SquelchHigh,
                })),
                _ => {
                    let t = codes::sorted(v);
                    tone.tone(t);
                    // The same tone on a family radio.
                    match codes::number(t) {
                        Some(n @ 1..=codes::CODES) => says.word(Word::Code, self.lang, n as u32),
                        _ => &mut says,
                    }
                }
            };
            put_in(c, tone.as_str(), at(20, 81).head().mid().ink(MARK), 140);
            put_in(c, says.as_str(), at(2, 93).mid().ink(SOFT), 158);
        }
        self.draw_signal(c, st, 106);
    }

    // --- pages with something to read ---

    fn draw_family_talk<C: Canvas>(&self, c: &mut C) {
        bar(c, self.text(Word::TalkTitle), "");
        for (i, w) in [Word::TalkLine1, Word::TalkLine2, Word::TalkLine3, Word::TalkLine4].into_iter().enumerate() {
            self.say(c, w, at(6, 35 + i as i16 * 18));
        }
        self.keys(c, Cap::Menu, Word::KeySwitchOn, Cap::Exit, Word::KeyBack);
    }

    fn draw_notice<C: Canvas>(&self, c: &mut C, n: Notice) {
        if let Notice::NoTalking(_) | Notice::Locked = n {
            // A padlock.
            fill(c, 73, 22, 14, 2, SOFT);
            fill(c, 71, 24, 3, 8, SOFT);
            fill(c, 86, 24, 3, 8, SOFT);
            fill(c, 68, 31, 24, 17, ORANGE);
            fill(c, 79, 36, 2, 7, PAPER);
        } else if let Notice::Kept(_) = n {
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
        let mut t = Line::new();
        t.word(title, self.lang, if let Notice::Kept(n) = n { n as u32 } else { 0 });
        put(c, t.as_str(), at(W / 2, 67).head().mid());
        self.say(c, one, at(W / 2, 86).mid().ink(SOFT));
        self.say(c, two, at(W / 2, 100).mid().ink(SOFT));
        match n.green() {
            Some(does) => self.keys(c, Cap::Menu, does, Cap::Exit, Word::KeyBack),
            None => self.keys(c, Cap::Exit, Word::KeyBack, Cap::None, Word::Blank),
        }
    }
}

/// The bar at the top.
pub(super) fn bar<C: Canvas>(c: &mut C, title: &str, right: &str) {
    fill(c, 0, 0, W, 14, BAR);
    put(c, title, at(5, 10).on(BAR));
    put(c, right, at(155, 10).right().ink(DIM).on(BAR));
}

/// Which page of how many, for the right end of the top bar. Nothing if there's only one.
fn pages(page: u32, of: u32) -> Line {
    let mut t = Line::new();
    if of > 1 {
        t.number(page + 1, 1).add("/").number(of, 1);
    }
    t
}

/// One line of a list; the chosen one is on the marking colour.
fn line<C: Canvas>(c: &mut C, y: i16, h: i16, chosen: bool, f: u8, what: &str, value: &str) {
    let (paper, ink, soft) = if chosen { (MARK, PAPER, SOFT_ON_MARK) } else { (PAPER, INK, SOFT) };
    fill(c, 0, y, W, h, paper);
    let base = y + h - 4;
    put(c, what, at(8, base).font(f).ink(ink).on(paper));
    put(c, value, at(152, base).right().ink(soft).on(paper));
}

/// A line of a list with a box, ticked or empty.
fn ticked<C: Canvas>(c: &mut C, y: i16, chosen: bool, on: bool, f: u8, what: &str) {
    line(c, y, 21, chosen, f, "", "");
    let (paper, ink) = if chosen { (MARK, PAPER) } else { (PAPER, INK) };
    put(c, what, at(32, y + (21 + font(f as usize).ascent as i16 - 1) / 2 + 1).font(f).ink(ink).on(paper));
    fill(c, 12, y + 4, 13, 13, ink);
    if on {
        check(c, 14, y + 4, paper);
    } else {
        fill(c, 13, y + 5, 11, 11, paper);
    }
}

fn check<C: Canvas>(c: &mut C, x: i16, y: i16, ink: Tint) {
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
    use crate::words::Lang;

    /// Names are shortened by whole words, and a number is the last word: it must never come to that.
    #[test]
    fn every_channel_keeps_its_number() {
        let mut m = Chip::blank();
        let mut kept = Kept::NEW;
        kept.owner.gmrs = true;
        let mut ui = Ui::start(kept, &mut m);
        for lang in [Lang::ENGLISH, Lang::SPANISH] {
            ui.speak(lang);
            for g in Group::ALL {
                for p in (1..=ui.book.last(g, true).min(100)).map(|n| Place { group: g, n }).filter(|&p| ui.book.exists(p, true)).collect::<Vec<_>>() {
                    let c = ui.book.at(&mut m, p, &kept).unwrap();
                    let mut t = Line::new();
                    ui.name_of(&mut t, p, &c);
                    assert!(font(1).width(t.as_str()) <= NAME_ROOM, "{} is too wide", t.as_str());
                    // In the title of its options, too.
                    ui.tune(p, &mut m);
                    ui.screen = Screen::Options;
                    for rows in [5, ui.rows().1] {
                        assert_eq!(ui.title_of_options(rows).0.as_str(), t.as_str());
                    }
                    ui.screen = Screen::Channel;
                }
            }
        }
    }
}
