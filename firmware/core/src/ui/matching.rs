//! Matching another radio: hold down talk on it, close by, and this one works out its channel and its code. How that's found is in `copying.rs`; this is what one sees of it, and
//! what becomes of it. All of it lies in the memory chip (`extra.rs`).

use super::draw::{at, bar, fill, put, MARK, PAPER, SOFT};
use super::extras::{room, Rooms};
use super::*;
use crate::copying::{Copying, Phase};
use crate::extra_words::Say;
use crate::keycaps::Cap;
use crate::paint::{Canvas, W};

room!(copying, Copying, ".extra2.room");

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub(super) fn match_open<M: Memory>(&mut self, _: &mut M) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub(super) fn match_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        match go {
            Go::Ok if self.rooms.copying().phase == Phase::Done => self.copied(m),
            Go::Back => self.home(m),
            _ => {}
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub(super) fn match_probe<M: Memory>(&mut self, _: &mut M) -> Option<Probe> {
        self.rooms.copying().probe()
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub(super) fn match_answer(&mut self, a: Answer, ms: u32) {
        self.rooms.copying().found(a, ms);
    }

    /// The other radio's channel and code become this one's.
    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    fn copied<M: Memory>(&mut self, m: &mut M) {
        let (hz, tone) = (self.rooms.copying().hz, self.rooms.copying().ear.tone);
        // A family channel, or through a repeater if the owner has those.
        let n = family::on(hz).map(|n| if hz == family::hears(n) || !self.kept.owner.gmrs { n } else { n.max(23) });
        self.go(Screen::Channel);
        match n.filter(|&n| family::talks(n) == hz && codes::number(tone).is_some()) {
            Some(n) => {
                self.kept.codes[n as usize - 1] = codes::number(tone).unwrap_or(0);
                self.tune(Place { group: Group::Family, n: n as u16 }, m);
                self.look_again(m);
            }
            None => {
                self.to_frequency(hz, m);
                self.kept.vfo.shift = Shift::None;
                self.kept.vfo.tone = codes::place(tone);
                self.look_again(m);
            }
        }
        self.meant();
    }

    /// Hold down talk on the other radio, and this one works out the rest.
    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    pub(super) fn draw_match<C: Canvas, M: Memory>(&mut self, c: &mut C, _: &Status, m: &mut M, fresh: bool) {
        let (lang, copying) = (self.kept.lang, *self.rooms.copying());
        let done = copying.phase == Phase::Done;
        if fresh {
            bar(c, Line::new().say(Say::MatchTitle, lang, m).as_str(), "");
        }
        if !self.shown.new(1, copying.phase as u32) {
            return;
        }
        fill(c, 0, 14, W, 99, PAPER);
        let [one, two] = if copying.phase == Phase::Hunt { [Say::Match1, Say::Match2] } else { [Say::Match3, Say::Match4] };
        if done {
            let mut t = Line::new();
            // Its name on family radio, or its frequency.
            match family::on(copying.hz) {
                Some(n) => t.word(Word::ChannelNo, self.lang, if n > family::CHANNELS { n - 8 } else { n } as u32),
                None => t.frequency(copying.hz),
            };
            if family::on(copying.hz).is_some_and(|n| copying.hz != family::hears(n)) {
                t.add("R");
            }
            put(c, t.as_str(), at(W / 2, 48).name().mid());
            let tone = copying.ear.tone;
            let mut t = Line::new();
            self.code_text(&mut t, codes::number(tone).unwrap_or(0));
            put(c, t.as_str(), at(W / 2, 72).head().mid().ink(MARK));
            let mut t = Line::new();
            t.tone(tone);
            put(c, t.as_str(), at(W / 2, 90).mid().ink(SOFT));
        } else {
            // Its frequency as soon as that's known.
            let mut t = Line::new();
            if copying.phase == Phase::Tone {
                t.frequency(copying.hz);
            }
            put(c, t.as_str(), at(W / 2, 48).big().mid());
            let y = if copying.phase == Phase::Hunt { 58 } else { 76 };
            put(c, Line::new().say(one, lang, m).as_str(), at(W / 2, y).mid());
            put(c, Line::new().say(two, lang, m).as_str(), at(W / 2, y + 16).mid());
        }
        if done {
            self.more_keys(c, m, Cap::Menu, Say::KeyUse, Cap::Exit, Say::KeyBack);
        } else {
            self.keys(c, Cap::Exit, Word::KeyBack, Cap::None, Word::Blank);
        }
    }
}
