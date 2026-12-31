//! Morse from this radio, in two extras that share one part in the memory chip (`extra.rs`).
//!
//! **Hiding a radio:** it sends its owner's call sign again and again, and others look for it ("Find a transmitter", `finder.rs`). A fox hunt, as hams call it. Only on ham channels where radios talk
//! directly, with the license and a call sign, never into somebody else's words, for an hour at most, and any key ends it: whoever hides it stays in charge of it (47 CFR 97.7).
//!
//! **Learning Morse:** the radio plays a letter in its speaker, and one picks it from up to four. It begins with two, and whoever knows them well gets the next one. The order is Koch's, who found in
//! 1936 that people learn it fastest that way: at full speed from the first day, and only the number of letters grows.
//!
//! `probe` says in every round whether the key is down, and `Radio::key` in the firmware makes the tone, on the air or in the speaker.

use super::asks;
use super::draw::{at, bar, fill, put, sum, BAR, GREEN, INK, LINE, MARK, PAPER, RED, SOFT, TITLE};
use super::extras::{room, Rooms};
use super::texts::{NAME, OWNER};
use super::*;
use crate::extra_words::Say;
use crate::keycaps::Cap;
use crate::memory::{checksum, SECTOR};
use crate::paint::{Canvas, W};

/// What `Probe::Morse` says: the key is down, and it's for the transmitter.
pub const DOWN: u32 = 1;
pub const AIR: u32 = 2;

/// The letters by their signs, as in `morse.rs`: a 1, and then a bit for each sign, 1 for a dash. An underscore: nothing means this.
#[cfg_attr(target_arch = "arm", link_section = ".extra6")]
static LETTERS: [u8; 64] = *b"__ETIANMSURWDKGOHVF_L_PJBXCYZQ__54_3___2__+____16=/_____7___8_90";

/// The signs of a letter, or 1: none.
#[cfg_attr(target_arch = "arm", link_section = ".extra6")]
fn signs(c: u8) -> u8 {
    let mut i = LETTERS.len() - 1;
    while i > 1 && LETTERS[i] != c {
        i -= 1;
    }
    i as u8
}

/// Turns letters into dots and dashes.
#[derive(Clone)]
pub struct Keyer {
    text: [u8; TEXT],
    n: u8,
    /// The letter that comes next, and what's left of this one: its signs, and how many of them.
    at: u8,
    code: u8,
    left: u8,
    down: bool,
    /// Milliseconds until something changes, and how long a dot is.
    until: i32,
    dot: u8,
}
const TEXT: usize = 7 + NAME;

impl Keyer {
    const NEW: Keyer = Keyer { text: [0; TEXT], n: 0, at: 0, code: 1, left: 0, down: false, until: 0, dot: 80 };

    /// Another letter for the text.
    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    fn add(&mut self, c: u8) {
        if (self.n as usize) < TEXT {
            self.text[self.n as usize] = c;
            self.n += 1;
        }
    }

    /// From the beginning. `words` a minute, as everybody counts them: PARIS and a space are fifty dots.
    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    fn begin(&mut self, words: u8) {
        (self.at, self.left, self.down, self.until, self.dot) = (0, 0, false, 0, (1_200 / words.max(5) as u32) as u8);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    fn over(&self) -> bool {
        self.at >= self.n && self.left == 0 && !self.down
    }

    /// So many milliseconds later: is the key down? A dash is three dots long, and so is the pause between two letters; that between two words is seven.
    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    fn tick(&mut self, ms: u32) -> bool {
        let dot = self.dot as i32;
        self.until -= ms as i32;
        if self.at == 0 {
            // The first sign begins now, however long the screen took before it: otherwise it would be shorter by that.
            self.until = self.until.max(0);
        }
        while self.until <= 0 && !self.over() {
            if self.down {
                self.down = false;
                self.until += dot;
            } else if self.left > 0 {
                self.left -= 1;
                self.down = true;
                self.until += if self.code >> self.left & 1 != 0 { 3 * dot } else { dot };
            } else {
                let c = self.text[self.at as usize % TEXT];
                self.code = signs(c);
                self.left = 7 - self.code.leading_zeros() as u8;
                self.until += if c == b' ' { 4 * dot } else if self.at > 0 { 2 * dot } else { 0 };
                self.at += 1;
            }
        }
        if self.over() {
            self.until = 0;
        }
        self.down
    }
}

/// How fast the call sign is sent, in words a minute: slowly enough for beginners. In front of it is what this is, and the wave is there so many milliseconds before the first dot: it takes other
/// radios a moment until they open their speakers.
const CALLS: u8 = 15;
#[cfg_attr(target_arch = "arm", link_section = ".extra6")]
static FOX: [u8; 7] = *b"FOX DE ";
const LEAD: i32 = 400;
/// The memory chip may need so long to write down how far one has got. Meanwhile no letter is played.
const WRITES: i32 = 600;
/// How long the pauses are, in seconds. And after so many milliseconds it ends by itself.
#[cfg_attr(target_arch = "arm", link_section = ".extra6")]
static PAUSES: [u16; 5] = [15, 30, 60, 120, 300];
const LASTS: u32 = 3_600_000;

/// The lesson. The letters in Koch's order, without the signs hams hardly need.
const MANY: u8 = 37;
#[cfg_attr(target_arch = "arm", link_section = ".extra6")]
static KOCH: [u8; MANY as usize] = *b"KMURESNAPTLWIJZFOYVG5/Q92H38B47C1D60X";
/// So many right answers, and the next letter comes. A wrong one takes half of them away.
const ENOUGH: u8 = 8;
/// Words a minute: from, to, and the usual ones. A single letter at less than fifteen sounds like dots and dashes and not like a letter.
const SLOWEST: u8 = 10;
const FASTEST: u8 = 30;
const USUAL: u8 = 18;
/// Where it's written down how far one has got: a sign, how many letters, how fast, and a checksum.
pub const LEARNED: u32 = 0x1A_5000;
pub(super) const SIGN: u8 = 0xB5;
/// How long it waits before the next letter, in milliseconds.
const SOON: u32 = 800;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    /// A letter nobody has heard here yet, so often still.
    New(u8),
    Asks,
    Right,
    Wrong,
}

/// What the part remembers. Only one of the two is open.
#[derive(Clone)]
pub struct Keying {
    keyer: Keyer,
    /// When the last round was, in milliseconds since the radio was turned on.
    last: u32,
    /// The hidden radio: it runs, how long its pauses are, when it goes on the air next, when it ends, and whether the channel is free.
    runs: bool,
    pause: u8,
    next: u32,
    ends: u32,
    free: bool,
    /// There's next to nothing left in the battery.
    flat: bool,
    /// The lesson: how many letters there are so far, how fast, and how many answers were right.
    known: u8,
    speed: u8,
    right: u8,
    step: Step,
    /// The letter it plays, by its place in the order, what can be picked, and what was, from 1 on.
    letter: u8,
    offers: [u8; 4],
    picked: u8,
    /// Since when it has been silent.
    silent: u32,
    dice: u32,
}

impl Keying {
    pub const NEW: Keying = Keying {
        keyer: Keyer::NEW,
        last: 0,
        runs: false,
        pause: 1,
        next: 0,
        ends: 0,
        free: false,
        flat: false,
        known: 1,
        speed: USUAL,
        right: 0,
        step: Step::New(3),
        letter: 0,
        offers: [0; 4],
        picked: 0,
        silent: 0,
        dice: 1,
    };

    #[cfg(test)]
    pub fn lesson(&self) -> (Step, u8, u8, u8, [u8; 4]) {
        (self.step, self.known, self.right, self.letter, self.offers)
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    fn random(&mut self, n: u8) -> u8 {
        self.dice = self.dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.dice >> 16) % n.max(1) as u32) as u8
    }

    /// Plays the letter, from the beginning.
    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    fn play(&mut self) {
        self.keyer.n = 0;
        self.keyer.add(KOCH[self.letter as usize % KOCH.len()]);
        self.keyer.begin(self.speed);
        self.silent = 0;
    }

    /// How many there are to pick from.
    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    fn many(&self) -> u8 {
        self.known.min(4)
    }

    /// The next question. The newest letter comes up a little more often than the others.
    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    fn ask(&mut self) {
        let known = self.known;
        self.letter = if self.random(4) == 0 { known - 1 } else { self.random(known) };
        let many = self.many();
        let place = self.random(many);
        let mut i = 0;
        while i < many {
            let mut other = if i == place { self.letter } else { self.random(known) };
            // Every one only once, and the right one at its place.
            let mut k = 0;
            while i != place && k < many {
                if other == self.letter || k < i && other == self.offers[k as usize & 3] {
                    other = (other + 1) % known;
                    k = 0;
                } else {
                    k += 1;
                }
            }
            self.offers[i as usize & 3] = other;
            i += 1;
        }
        (self.step, self.picked) = (Step::Asks, 0);
        self.play();
    }

    /// The letter after the ones that are known.
    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    fn meet(&mut self) {
        (self.letter, self.step, self.right) = (self.known - 1, Step::New(3), 0);
        self.play();
    }
}

room!(keying, Keying, ".extra6.room");

/// The owner's call sign, as `asks.rs` has written it down.
#[cfg_attr(target_arch = "arm", link_section = ".extra6")]
fn name<M: Memory>(m: &mut M) -> [u8; NAME] {
    let mut b = [0; NAME];
    m.read(OWNER + 2, &mut b);
    b
}

impl Ui {
    /// The radio is hidden, or about to be: then it's dark and silent, and decides by itself when it's on the air.
    pub fn hides(&self) -> bool {
        self.screen == Screen::Extra && self.part == Part::Hide
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    pub(super) fn keying_open<M: Memory>(&mut self, m: &mut M) {
        let (now, hides) = (self.now, self.part == Part::Hide);
        let k = self.rooms.keying();
        (k.last, k.dice) = (now, now | 1);
        if hides {
            return;
        }
        let mut b = [0; 4];
        m.read(LEARNED, &mut b);
        if b[0] == SIGN && checksum(&b[..3]) as u8 == b[3] {
            (k.known, k.speed) = (b[1].clamp(1, MANY), b[2].clamp(SLOWEST, FASTEST));
        }
        if k.known > 1 {
            k.ask();
        } else {
            k.meet();
        }
    }

    /// Hams only, where radios talk directly, and with a call sign: which of these is missing, or 0.
    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    fn cannot_hide<M: Memory>(&self, m: &mut M) -> u8 {
        if rules::used_for(self.here.talks) != Use::Ham || self.leave().is_err() {
            1
        } else if self.here.talks != self.here.hears {
            2
        } else if !asks::known(m) {
            3
        } else {
            0
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    pub(super) fn keying_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        let now = self.now;
        if self.part != Part::Hide {
            return self.lesson_key(go, m);
        }
        let can = self.cannot_hide(m) == 0;
        let k = self.rooms.keying();
        if k.runs {
            // Any key ends it.
            k.runs = false;
            self.texting = false;
            return;
        }
        match go {
            Go::Side => self.home(m),
            Go::Back => self.wants = Some(Part::List),
            Go::Up => k.pause = (k.pause + 1).min(PAUSES.len() as u8 - 1),
            Go::Down => k.pause = k.pause.saturating_sub(1),
            Go::Ok if can && k.flat => self.tell(Notice::Flat),
            Go::Ok if can => {
                (k.runs, k.free, k.next, k.ends) = (true, false, now, now.wrapping_add(LASTS));
                let name = name(m);
                k.keyer.n = 0;
                let mut i = 0;
                while i < FOX.len() + NAME {
                    let c = if i < FOX.len() { FOX[i] } else { name[i - FOX.len()] };
                    if c != 0 {
                        k.keyer.add(c.to_ascii_uppercase());
                    }
                    i += 1;
                }
            }
            _ => {}
        }
    }

    /// The hidden radio: it waits, listens whether somebody talks, and sends. While it's only being set up the receiver goes on as usual.
    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    pub(super) fn keying_probe<M: Memory>(&mut self, m: &mut M) -> Option<Probe> {
        let now = self.now;
        let hears = self.here.hears;
        let k = self.rooms.keying();
        let ms = now.wrapping_sub(core::mem::replace(&mut k.last, now));
        if self.part != Part::Hide {
            return self.lesson(ms, m);
        }
        if !k.runs {
            // Whatever has ended it, the transmitter goes off with it.
            self.texting = false;
            return None;
        }
        if self.texting {
            let down = k.keyer.tick(ms);
            if k.keyer.over() {
                k.next = now.wrapping_add(PAUSES[k.pause as usize % PAUSES.len()] as u32 * 1_000);
                k.free = false;
                self.texting = false;
            }
            return Some(Probe::Morse(AIR | down as u32 * DOWN));
        }
        if now.wrapping_sub(k.ends) < 1 << 31 {
            k.runs = false;
        } else if k.free && now.wrapping_sub(k.next) < 1 << 31 {
            k.keyer.begin(CALLS);
            k.keyer.until = LEAD;
            self.texting = true;
        }
        Some(Probe::Level(Tuning { hears, wide: true, am: false, tone: Tone::None, squelch: 1 }))
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    pub(super) fn keying_answer(&mut self, a: Answer, _: u32) {
        if let Answer::Level(dbm) = a {
            self.rooms.keying().free = dbm <= SOMEBODY;
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    fn lesson_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        let now = self.now;
        let k = self.rooms.keying();
        k.dice ^= now << 8;
        match go {
            Go::Back | Go::Side => {
                self.write_down(m);
                if go == Go::Side {
                    self.home(m);
                } else {
                    self.wants = Some(Part::List);
                }
            }
            Go::Up => k.speed = (k.speed + 1).min(FASTEST),
            Go::Down => k.speed = (k.speed - 1).max(SLOWEST),
            Go::Ok | Go::Hash => k.play(),
            Go::Digit(d) if k.step == Step::Asks && d > 0 && d <= k.many() => {
                k.picked = d;
                if k.offers[d as usize - 1] == k.letter {
                    (k.step, k.right) = (Step::Right, k.right + 1);
                    k.keyer.n = 0;
                    k.silent = 0;
                } else {
                    (k.step, k.right) = (Step::Wrong, k.right / 2);
                    k.play();
                }
            }
            _ => {}
        }
    }

    /// One round of the lesson.
    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    fn lesson<M: Memory>(&mut self, ms: u32, m: &mut M) -> Option<Probe> {
        let k = self.rooms.keying();
        let down = k.keyer.tick(ms);
        if !k.keyer.over() {
            return Some(Probe::Morse(down as u32 * DOWN));
        }
        k.silent += ms;
        if k.silent >= if k.step == Step::Wrong { 2 * SOON } else { SOON } {
            match k.step {
                // It waits for an answer.
                Step::Asks => {}
                Step::New(1) if k.known == 1 => {
                    // Two of them, or there's nothing to choose.
                    k.known = 2;
                    k.meet();
                }
                Step::New(1) => k.ask(),
                Step::New(n) => {
                    k.play();
                    k.step = Step::New(n - 1);
                }
                Step::Right if k.right >= ENOUGH && k.known < MANY => {
                    k.known += 1;
                    k.meet();
                    k.keyer.until = WRITES;
                    self.write_down(m);
                }
                _ => k.ask(),
            }
        }
        Some(Probe::Morse(0))
    }

    /// How far one has got, if that's new.
    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    fn write_down<M: Memory>(&mut self, m: &mut M) {
        let k = self.rooms.keying();
        let mut b = [SIGN, k.known, k.speed, 0];
        b[3] = checksum(&b[..3]) as u8;
        let mut was = [0; 4];
        m.read(LEARNED, &mut was);
        let same = was[0] == b[0] && was[1] == b[1] && was[2] == b[2] && was[3] == b[3];
        if !same {
            m.erase(LEARNED / SECTOR * SECTOR);
            m.write(LEARNED, &b);
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    pub(super) fn draw_keying<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        if self.part != Part::Hide {
            return self.draw_lesson(c, m, fresh);
        }
        if st.flat {
            // The last of the battery is for its owner. It ends here and now, before the main loop looks for a permit again.
            self.texting = false;
        }
        let (now, sends, hz) = (self.now, self.texting, self.here.talks);
        let cannot = self.cannot_hide(m);
        let k = self.rooms.keying();
        k.flat = st.flat;
        k.runs &= !st.flat;
        let (runs, pause) = (k.runs, PAUSES[k.pause as usize % PAUSES.len()] as u32);
        let (next, ends) = (k.next.wrapping_sub(now), k.ends.wrapping_sub(now));
        if fresh {
            bar(c, Line::new().say(Say::Hide, m).text(), b"");
        }
        if cannot > 0 {
            if !fresh {
                return;
            }
            let (mut one, mut two, mut three) = (Line::new(), Line::new(), Line::new());
            if cannot == 1 {
                one.add(self.lang.text(Word::Ham));
                two.add(self.lang.text(Word::HamNeeds));
                three.add(self.lang.text(Word::HamLicense));
            } else if cannot == 2 {
                one.say(Say::Direct1, m);
                two.say(Say::Direct2, m);
                three.say(Say::Direct3, m);
            } else {
                one.say(Say::CallFirst1, m);
                two.say(Say::CallFirst2, m);
                three.say(Say::CallFirst3, m);
            }
            put(c, one.text(), at(W / 2, 48).head().mid());
            put(c, two.text(), at(W / 2, 70).mid().ink(SOFT));
            put(c, three.text(), at(W / 2, 84).mid().ink(SOFT));
            return self.keys(c, Cap::Exit, Word::KeyBack, Cap::None, Word::Blank);
        }
        if fresh {
            let b = name(m);
            let mut n = 0;
            while n < NAME && b[n] != 0 {
                n += 1;
            }
            put(c, &b[..n], at(W / 2, 42).name().mid());
            let mut t = Line::new();
            t.frequency(hz);
            put(c, t.text(), at(W / 2, 57).mid().ink(SOFT));
        }
        if self.shown.new(1, runs as u32) {
            fill(c, 0, 62, W, 51, PAPER);
            if runs {
                fill(c, 0, 113, W, 15, BAR);
                put(c, Line::new().say(Say::AnyKey, m).text(), at(W / 2, 124).mid().on(BAR));
            } else {
                self.keys(c, Cap::Menu, Word::KeyStart, Cap::Exit, Word::KeyBack);
                put(c, Line::new().say(Say::HideHow1, m).text(), at(W / 2, 94).mid().ink(SOFT));
                put(c, Line::new().say(Say::HideHow2, m).text(), at(W / 2, 107).mid().ink(SOFT));
            }
        }
        let mut t = Line::new();
        // Which pauses, or what it does right now.
        if !runs {
            if pause < 120 {
                t.with(Line::new().say(Say::EverySecs, m).text(), pause);
            } else {
                t.with(Line::new().say(Say::EveryMins, m).text(), pause / 60);
            }
        } else if sends {
            t.say(Say::OnAir, m);
        } else if next < 1 << 31 {
            t.with(Line::new().say(Say::NextIn, m).text(), next / 1_000 + 1);
        } else {
            t.say(Say::Waits, m);
        }
        if self.shown.new(2, sum(t.text()) ^ (sends as u32) << 31) {
            fill(c, 0, 64, W, 17, PAPER);
            put(c, t.text(), at(W / 2, 77).head().mid().ink(if sends { RED } else if runs { INK } else { MARK }));
        }
        if runs && self.shown.new(3, ends / 60_000) {
            let mut t = Line::new();
            t.with(Line::new().say(Say::EndsIn, m).text(), ends / 60_000 + 1);
            fill(c, 0, 90, W, 14, PAPER);
            put(c, t.text(), at(W / 2, 100).mid().ink(SOFT));
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra6")]
    fn draw_lesson<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        let k = self.rooms.keying();
        let (step, known, speed, right, picked, offers, many) = (k.step, k.known, k.speed, k.right, k.picked, k.offers, k.many());
        let letter = KOCH[k.letter as usize % KOCH.len()];
        let (new, asks) = (matches!(step, Step::New(_)), step == Step::Asks);
        if fresh {
            self.more_keys(c, m, Cap::Menu, Say::KeyAgain, Cap::Exit, Say::KeyBack);
        }
        if self.shown.new(TITLE, known as u32) {
            let mut t = Line::new();
            t.number(known as u32, 1).add(b"/").number(MANY as u32, 1);
            bar(c, Line::new().say(Say::Learn, m).text(), t.text());
        }
        // How many more until the next letter, and how fast.
        let mut i = 0;
        while i < ENOUGH {
            let done = i < right;
            if self.shown.new(10 + i as usize, done as u32) {
                fill(c, 8 + 9 * i as i16, 20, 7, 5, if done { GREEN } else { LINE });
            }
            i += 1;
        }
        if self.shown.new(1, speed as u32) {
            let mut t = Line::new();
            t.number(speed as u32, 1).add(b" wpm");
            fill(c, 90, 17, W - 90, 11, PAPER);
            put(c, t.text(), at(152, 26).right().ink(SOFT));
        }
        // The letter itself, once it's said: large, and its signs beside it.
        if self.shown.new(2, if asks { 0 } else { letter as u32 | (new as u32) << 8 }) {
            fill(c, 0, 30, W, 32, PAPER);
            if asks {
                put(c, b"?", at(W / 2, 56).name().mid().ink(SOFT));
            } else {
                put(c, &[letter], at(40, 56).name().mid().ink(if step == Step::Wrong { INK } else { GREEN }));
                let code = signs(letter);
                let mut left = 7 - code.leading_zeros() as u8;
                let mut x = 66;
                while left > 0 {
                    left -= 1;
                    let wide = if code >> left & 1 != 0 { 14 } else { 5 };
                    fill(c, x, 45, wide, 5, MARK);
                    x += wide + 5;
                }
            }
        }
        if self.shown.new(3, new as u32 | (many as u32) << 1) {
            fill(c, 0, 64, W, 48, PAPER);
            let mut i = 0;
            while i < 4 {
                // None of the boxes is there any more.
                self.shown.new(4 + i, u32::MAX);
                i += 1;
            }
            if new {
                put(c, Line::new().say(Say::NewLetter, m).text(), at(W / 2, 92).head().mid().ink(MARK));
            }
        }
        if new {
            return;
        }
        let wide = W / many as i16;
        let mut i = 0;
        while i < many {
            let what = KOCH[offers[i as usize & 3] as usize % KOCH.len()];
            // The right one is green after the answer, and a wrong one that was picked is red.
            let look = if asks { 0 } else if what == letter { 1 } else if picked == i + 1 { 2 } else { 0 };
            if self.shown.new(4 + i as usize, what as u32 | (look as u32) << 8) {
                let x = i as i16 * wide;
                let paper = if look == 0 { BAR } else if look == 1 { GREEN } else { RED };
                fill(c, x + 3, 66, wide - 6, 44, paper);
                let mut t = Line::new();
                t.number(i as u32 + 1, 1);
                put(c, t.text(), at(x + 7, 78).on(paper).ink(if look == 0 { SOFT } else { PAPER }));
                put(c, &[what], at(x + wide / 2, 102).name().mid().on(paper).ink(if look == 0 { INK } else { PAPER }));
            }
            i += 1;
        }
    }
}
