//! What do I say? The words for the first call, an answer, a test and so on, with the owner's call sign or name in them, and large enough to be read aloud. Whoever holds the talk button here has them on the screen
//! while they talk, and comes back here afterwards. That's for real, and somebody with their first radio could take it for a practice (Kara, 2026-12-31). So where one may talk, the app begins with a page that
//! says so, and there and under all the words stands the name of the channel where the button sends. In the spelling alphabet it stands under the words, too.
//!
//! What's said is in English, whatever the radio speaks: that's what whoever answers will understand, and call signs have to be said that way (47 CFR 97.119 and 95.1751). A call for help is as ships have to make it (47 CFR 80.314). The headings and the hints are in the owner's language.
//! `phrases.txt` has the words, a line for each, and in it what one says on family channels, to hams directly, and through a repeater; without the last ones the one before them counts. `/` begins a new line, as every sentence does. `%` is the owner, `*` is whoever has called,
//! and `&` is the owner spelled out.
//!
//! The spelling alphabet (`spell.rs`) is in the same part.

use super::draw::{at, bar, fill, line, pages, put, put_in, Tint, BAR, GLOW, INK, MARK, NUMBER, ORANGE, PAPER, RED, SOFT, TITLE};
use super::extras::{room, Rooms};
use super::spell::Spell;
use super::texts::{NAME, OWNER, SIGN};
use super::*;
use crate::extra_words::Say;
use crate::font::font;
use crate::keycaps::Cap;
use crate::paint::{Canvas, W};

const TEXT: &[u8] = include_bytes!("phrases.txt");
#[cfg_attr(target_arch = "arm", link_section = ".extra15")]
static WORDS: [u8; TEXT.len()] = *include_bytes!("phrases.txt");
/// So many there are.
pub(super) const MANY: u8 = 10;
/// The spelling alphabet, one word behind the other: each begins with a capital letter.
#[cfg_attr(target_arch = "arm", link_section = ".extra15")]
static ALFA: [u8; 139] = *b"AlfaBravoCharlieDeltaEchoFoxtrotGolfHotelIndiaJuliettKiloLimaMikeNovemberOscarPapaQuebecRomeoSierraTangoUniformVictorWhiskeyX-rayYankeeZulu";
/// What a page can hold: four lines of large letters, and where the first one stands. Then there's room for two lines of any script below them, and for the channel.
const LINES: i16 = 4;
const TOP: i16 = 28;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    /// Where one may talk, that comes first: others will hear it, and where.
    Real,
    List,
    One,
}

#[derive(Clone)]
pub struct Phrases {
    view: View,
    /// The owner's call sign or name, if the radio knows one. In the spelling alphabet it's what they've typed.
    pub(super) name: [u8; NAME],
    pub(super) spell: Spell,
}

impl Phrases {
    pub const NEW: Phrases = Phrases { view: View::List, name: [0; NAME], spell: Spell::NEW };

    #[cfg(test)]
    pub fn view(&self) -> View {
        self.view
    }
}

room!(phrases, Phrases, ".extra15.room");

#[cfg_attr(target_arch = "arm", link_section = ".extra15")]
static TITLES: [Say; MANY as usize] = [Say::SayFirst, Say::SayAnswer, Say::SayTest, Say::SayLoud, Say::SayAgain, Say::SayChat, Say::SayBye, Say::SayJoin, Say::SaySpell, Say::SayHelp];

/// Two lines under each. The last ones are for the goodbye on family channels.
#[cfg_attr(target_arch = "arm", link_section = ".extra15")]
static HINTS: [[Say; 2]; MANY as usize + 1] = [
    [Say::First1, Say::First2],
    [Say::Answer1, Say::Answer2],
    [Say::Test1, Say::Test2],
    [Say::Loud1, Say::Loud2],
    [Say::Again1, Say::Again2],
    [Say::Chat1, Say::Chat2],
    [Say::Bye1, Say::Bye2],
    [Say::Join1, Say::Join2],
    [Say::Spell1, Say::Spell2],
    [Say::Danger1, Say::Danger2],
    [Say::Bye3, Say::Bye4],
];
const BYE: u8 = 6;

/// Where the words for a page begin, on a kind of channel.
#[cfg_attr(target_arch = "arm", link_section = ".extra15")]
fn find(page: u8, kind: u8) -> usize {
    let (mut at, mut n) = (0, 0);
    while n < page && at < WORDS.len() {
        n += (WORDS[at] == b'\n') as u8;
        at += 1;
    }
    let (mut i, mut k) = (at, 0);
    while k < kind && i < WORDS.len() && WORDS[i] != b'\n' {
        i += 1;
        if WORDS[i - 1] == b'|' {
            (k, at) = (k + 1, i);
        }
    }
    at
}

#[cfg(test)]
pub(super) fn phrase(page: u8, kind: u8) -> String {
    let b = &WORDS[find(page, kind)..];
    String::from_utf8(b.iter().copied().take_while(|&c| c != b'|' && c != b'\n').collect()).unwrap()
}

/// Large words, one after the other, on as many lines as they need.
pub(super) struct Flow {
    x: i16,
    y: i16,
    paper: Tint,
}

impl Flow {
    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    pub(super) fn new(y: i16, paper: Tint) -> Flow {
        Flow { x: LEFT, y, paper }
    }

    /// A name or a call sign, letter by letter.
    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    pub(super) fn spell<C: Canvas>(&mut self, c: &mut C, name: &[u8; NAME]) {
        let mut i = 0;
        while i < NAME && name[i] != 0 {
            if name[i] != b' ' {
                let mut t = Line::new();
                spelled(name[i], &mut t);
                self.word(c, t.text(), MARK);
            }
            i += 1;
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    fn word<C: Canvas>(&mut self, c: &mut C, t: &[u8], ink: Tint) {
        let wide = font(1).width(t);
        if self.x > LEFT && self.x + wide > W - 4 {
            (self.x, self.y) = (LEFT, self.y + DOWN);
        }
        put(c, t, at(self.x, self.y).head().ink(ink).on(self.paper));
        self.x += wide + SPACE;
    }
}
const LEFT: i16 = 8;
const DOWN: i16 = 15;
/// Waves to both sides of a dot, for what's on the air: how far each one is to the right, and how tall.
#[cfg_attr(target_arch = "arm", link_section = ".extra15")]
static WAVES: [(i8, i8); 5] = [(0, 9), (3, 5), (6, 2), (9, 5), (12, 9)];
const SPACE: i16 = 7;

/// How a letter is spelled.
#[cfg_attr(target_arch = "arm", link_section = ".extra15")]
pub(super) fn spelled(b: u8, t: &mut Line) {
    let n = b.to_ascii_uppercase().wrapping_sub(b'A');
    if n >= 26 {
        t.ascii(b);
        return;
    }
    let (mut i, mut k) = (0, 0);
    while i < ALFA.len() {
        k += ALFA[i].is_ascii_uppercase() as u8;
        if k == n + 1 {
            t.ascii(ALFA[i]);
        }
        i += 1;
    }
}

impl Ui {
    /// The channel where the talk button sends. While music plays, that's the one from before.
    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    pub(super) fn airs(&self) -> (Place, &Channel) {
        if self.music() != 0 && self.has_other() {
            (self.kept.last, &self.there)
        } else {
            (self.on(), &self.here)
        }
    }

    /// 0: a family channel. 1: hams, directly. 2: hams, through a repeater.
    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    pub(super) fn kind(&self) -> u8 {
        let (_, c) = self.airs();
        let (talks, hears) = (c.talks, c.hears);
        let of = rules::used_for(talks);
        if of == Use::Ham {
            1 + (talks != hears) as u8
        } else {
            // Where nobody may talk, it's for whoever the owner is.
            (of != Use::Family && of != Use::GmrsRepeater && self.kept.owner.ham) as u8
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    pub(super) fn phrases_open<M: Memory>(&mut self, m: &mut M) {
        let mut b = [0; 2 + NAME];
        m.read(OWNER, &mut b);
        let p = self.rooms.phrases();
        *p = Phrases::NEW;
        if b[0] == SIGN {
            let mut i = 0;
            while i < NAME {
                p.name[i] = b[2 + i];
                i += 1;
            }
        }
        self.row = 0;
        if self.part == Part::Spell {
            self.spell_open();
        } else if self.is_real() {
            self.rooms.phrases().view = View::Real;
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    pub(super) fn phrases_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        if go == Go::Side {
            return self.home(m);
        }
        if self.part == Part::Spell {
            return self.spell_key(go);
        }
        let view = self.rooms.phrases().view;
        if go == Go::Back && view != View::One {
            self.wants = Some(Part::List);
            return;
        }
        if view == View::Real {
            if go != Go::Ok {
                return;
            }
            self.rooms.phrases().view = View::List;
        } else if go == Go::Up || go == Go::Down || go == Go::Ok && view == View::One {
            self.row = (self.row + if go == Go::Up { MANY - 1 } else { 1 }) % MANY;
            if view == View::List {
                return;
            }
        } else if go == Go::Ok || go == Go::Back {
            self.rooms.phrases().view = if go == Go::Ok { View::One } else { View::List };
        } else {
            return;
        }
        self.repaint();
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    pub(super) fn phrases_probe<M: Memory>(&mut self, _: &mut M) -> Option<Probe> {
        None
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    pub(super) fn phrases_answer(&mut self, _: Answer, _: u32) {}

    /// The talk button would send.
    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    pub(super) fn is_real(&self) -> bool {
        let (_, c) = self.airs();
        c.talks != 0 && rules::permit(c.talks, c.wide, c.power, c.sends, &self.kept.owner).is_ok()
    }

    /// If the talk button sends, the name of the channel at the lower edge, under what there is to read aloud.
    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    pub(super) fn draw_where<C: Canvas>(&self, c: &mut C) {
        if self.is_real() {
            self.draw_air(c, 101, 12, false);
        }
    }

    /// A band with that name, in large letters or small ones.
    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    fn draw_air<C: Canvas>(&self, c: &mut C, y: i16, tall: i16, large: bool) {
        fill(c, 0, y, W, tall, GLOW);
        let (mut t, (place, channel)) = (Line::new(), self.airs());
        self.name_of(&mut t, place, channel);
        t.fit(font(large as usize), W - 32);
        let left = if large { (W - 20 - font(1).width(t.text())) / 2 } else { LEFT };
        let mut i = 0;
        while i < WAVES.len() {
            let (x, h) = (WAVES[i].0 as i16, WAVES[i].1 as i16);
            fill(c, left + x, y + (tall - h) / 2, 2, h, ORANGE);
            i += 1;
        }
        let p = at(left + 20, y + (tall + if large { 10 } else { 7 }) / 2).on(GLOW);
        put(c, t.text(), if large { p.head() } else { p });
    }

    /// The words themselves.
    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    fn draw_words<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, paper: Tint) {
        let mut i = find(self.row, self.kind());
        let name = self.rooms.phrases().name;
        let mut flow = Flow::new(TOP, paper);
        while i < WORDS.len() && WORDS[i] != b'|' && WORDS[i] != b'\n' {
            let (mut t, mut ink) = (Line::new(), INK);
            while i < WORDS.len() && WORDS[i] > b' ' && WORDS[i] != b'|' && WORDS[i] != b'/' {
                let b = WORDS[i];
                i += 1;
                if b != b'%' && b != b'*' && b != b'&' {
                    t.ascii(b);
                } else if b == b'*' || name[0] == 0 {
                    ink = SOFT;
                    t.say(if b == b'*' { Say::TheirCall } else { Say::YourName }, m);
                } else if b == b'&' {
                    flow.spell(c, &name);
                } else {
                    ink = MARK;
                    let mut k = 0;
                    while k < NAME && name[k] != 0 {
                        t.ascii(name[k]);
                        k += 1;
                    }
                }
            }
            if !t.text().is_empty() {
                flow.word(c, t.text(), ink);
            }
            if i < WORDS.len() && WORDS[i] == b'/' {
                (flow.x, flow.y) = (LEFT, flow.y + DOWN);
                i += 1;
            }
            i += (i < WORDS.len() && WORDS[i] == b' ') as usize;
        }
        debug_assert!(flow.y < TOP + LINES * DOWN, "page {} takes too many lines", self.row);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra15")]
    pub(super) fn draw_phrases<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        let row = self.row;
        if self.screen == Screen::Talking {
            // To read them aloud. What else is there while one talks is as ever: the red edge, how long already, and how long yet when the end is near.
            self.draw_top(c, st);
            if fresh {
                fill(c, 0, 14, 3, 99, RED);
                if self.part == Part::Spell {
                    Flow::new(TOP, GLOW).spell(c, &self.rooms.phrases().name);
                } else {
                    self.draw_words(c, m, GLOW);
                }
                fill(c, 0, 113, W, 15, BAR);
                self.say(c, Word::LetGo, at(W / 2, 124).mid().ink(RED).on(BAR));
            }
            let ms = self.now.wrapping_sub(self.since);
            let (s, left) = (ms / 1_000, (self.limit().saturating_sub(ms) + 999) / 1_000);
            let ends = left <= LAST;
            if self.shown.new(NUMBER, s) {
                let mut t = Line::new();
                t.number(s / 60, 1).add(b":").number(s % 60, 2);
                put_in(c, t.text(), at(126, 108).right().on(GLOW), 154);
                // On which channel. When the end is near, how near.
                let mut t = Line::new();
                if ends {
                    t.word(Word::SecondsLeft, self.lang, left);
                } else {
                    self.name(&mut t);
                    t.fit(font(0), 114);
                }
                put_in(c, t.text(), at(9, 108).ink(if ends { ORANGE } else { SOFT }).on(GLOW), 124);
            }
            return;
        }
        if self.part == Part::Spell {
            return self.draw_spell(c, m, fresh);
        }
        let view = self.rooms.phrases().view;
        if view == View::Real {
            if fresh {
                bar(c, Line::new().say(Say::What, m).text(), b"");
                put(c, Line::new().say(Say::Real, m).text(), at(W / 2, 37).head().mid().ink(ORANGE));
                put(c, Line::new().say(Say::Real1, m).text(), at(W / 2, 56).mid());
                put(c, Line::new().say(Say::Real2, m).text(), at(W / 2, 70).mid());
                self.draw_air(c, 82, 22, true);
                self.more_keys(c, m, Cap::Menu, Say::KeyGotIt, Cap::Exit, Say::KeyBack);
            }
            return;
        }
        if view == View::List {
            if fresh {
                self.keys(c, Cap::Menu, Word::KeyOpen, Cap::Exit, Word::KeyBack);
            }
            if self.shown.new(TITLE, 1 + row as u32 / 5) {
                bar(c, Line::new().say(Say::What, m).text(), pages(row as u32 / 5, MANY as u32 / 5).text());
            }
            let mut i = 0;
            while i < 5 {
                let n = row / 5 * 5 + i;
                if self.shown.new(1 + i as usize, (n as u32) << 1 | (n == row) as u32) {
                    line(c, 16 + i as i16 * 19, 18, n == row, 0, Line::new().say(TITLES[n as usize % TITLES.len()], m).text(), b"");
                }
                i += 1;
            }
            return;
        }
        if !fresh {
            return;
        }
        bar(c, Line::new().say(TITLES[row as usize % TITLES.len()], m).text(), pages(row as u32, MANY as u32).text());
        self.draw_words(c, m, PAPER);
        let hint = &HINTS[if row == BYE && self.kind() == 0 { MANY } else { row } as usize % HINTS.len()];
        put(c, Line::new().say(hint[0], m).text(), at(LEFT, 85).ink(SOFT));
        put(c, Line::new().say(hint[1], m).text(), at(LEFT, 97).ink(SOFT));
        self.draw_where(c);
        self.keys(c, Cap::Menu, Word::KeyNext, Cap::Exit, Word::KeyBack);
    }
}
