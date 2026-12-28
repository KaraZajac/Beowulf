//! The extras: what lies in the memory chip and is fetched when somebody opens it. This file has the way from the program into them, and the first one, the list of the others.
//!
//! The program calls a part by its doors, five functions in this order: `open`, `key`, `probe`, `answer` and `draw`. `probe` is called in every round, some 200 times a second, so
//! it's also where a part sees time pass.

use super::draw::{at, bar, line, pages, put, INK, MARK, PAPER, SOFT, TITLE};
use super::*;
use crate::extra_words::Say;
use crate::keycaps::Cap;
use crate::paint::{Canvas, W};

/// What the parts remember. On the radio that's with the part itself in the working memory, and as new whenever it's fetched. Everywhere else it's in here.
#[derive(Clone)]
pub struct Rooms {
    #[cfg(not(target_arch = "arm"))]
    pub(super) band: band::Band,
    #[cfg(not(target_arch = "arm"))]
    pub(super) copying: crate::copying::Copying,
    #[cfg(not(target_arch = "arm"))]
    pub(super) calls: calls::Calls,
    #[cfg(not(target_arch = "arm"))]
    pub(super) editor: edit::Editor,
    #[cfg(not(target_arch = "arm"))]
    pub(super) texts: texts::Texts,
    #[cfg(not(target_arch = "arm"))]
    pub(super) caller: asks::Caller,
    #[cfg(not(target_arch = "arm"))]
    pub(super) sideband: sideband::Sideband,
}

impl Rooms {
    pub const NEW: Rooms = Rooms {
        #[cfg(not(target_arch = "arm"))]
        band: band::Band::NEW,
        #[cfg(not(target_arch = "arm"))]
        copying: crate::copying::Copying::NEW,
        #[cfg(not(target_arch = "arm"))]
        calls: calls::Calls::NEW,
        #[cfg(not(target_arch = "arm"))]
        editor: edit::Editor::NEW,
        #[cfg(not(target_arch = "arm"))]
        texts: texts::Texts::NEW,
        #[cfg(not(target_arch = "arm"))]
        caller: asks::Caller::NEW,
        #[cfg(not(target_arch = "arm"))]
        sideband: sideband::Sideband::NEW,
    };
}

/// Where a part keeps what it remembers: `room!(self, band, Band, ".extra1.room")`.
macro_rules! room {
    ($name:ident, $kind:ty, $section:literal) => {
        impl Rooms {
            #[cfg(target_arch = "arm")]
            #[inline(always)]
            pub(super) fn $name(&mut self) -> &mut $kind {
                #[link_section = $section]
                static mut ROOM: $kind = <$kind>::NEW;
                // Only the part itself calls this, so it's there. Whoever has it has borrowed the only `Rooms` there is.
                unsafe { &mut *core::ptr::addr_of_mut!(ROOM) }
            }

            #[cfg(not(target_arch = "arm"))]
            pub(super) fn $name(&mut self) -> &mut $kind {
                &mut self.$name
            }
        }
    };
}
pub(super) use room;

/// What the firmware puts at the beginning of each part.
#[repr(transparent)]
pub struct Doors(#[allow(dead_code)] [*const (); 5]);
// Nobody writes them.
unsafe impl Sync for Doors {}

impl Doors {
    /// Those of the part with this number.
    pub const fn of<C: Canvas, M: Memory>(part: usize) -> Doors {
        macro_rules! doors {
            ($open:ident $key:ident $probe:ident $answer:ident $draw:ident) => {
                Doors([
                    Ui::$open::<M> as fn(&mut Ui, &mut M) as *const (),
                    Ui::$key::<M> as fn(&mut Ui, Go, &mut M) as *const (),
                    Ui::$probe::<M> as fn(&mut Ui, &mut M) -> Option<Probe> as *const (),
                    Ui::$answer as fn(&mut Ui, Answer, u32) as *const (),
                    Ui::$draw::<C, M> as fn(&mut Ui, &mut C, &Status, &mut M, bool) as *const (),
                ])
            };
        }
        match part {
            0 => doors!(small_open small_key small_probe small_answer draw_small),
            1 => doors!(band_open band_key band_probe band_answer draw_band),
            2 => doors!(match_open match_key match_probe match_answer draw_match),
            3 => doors!(edit_open edit_key edit_probe edit_answer draw_edit),
            4 => doors!(texts_open texts_key texts_probe texts_answer draw_texts),
            5 => doors!(sideband_open sideband_key sideband_probe sideband_answer draw_sideband),
            _ => panic!(),
        }
    }
}

/// From the program into the part that's there.
#[cfg(target_arch = "arm")]
mod way {
    use super::*;

    /// The n-th door. `F` has to be what `Doors::of` says.
    #[inline(always)]
    fn door<F: Copy>(n: usize) -> F {
        // `open` has fetched the part, and it's been there ever since: nothing else writes to its place while `Screen::Extra` is on.
        unsafe { core::mem::transmute_copy(&core::ptr::read_volatile((crate::extra::RUNS_AT as *const usize).add(n))) }
    }

    impl Ui {
        pub(in crate::ui) fn extra_open<M: Memory>(&mut self, m: &mut M) {
            door::<fn(&mut Ui, &mut M)>(0)(self, m)
        }
        pub(in crate::ui) fn extra_key<M: Memory>(&mut self, go: Go, m: &mut M) {
            door::<fn(&mut Ui, Go, &mut M)>(1)(self, go, m)
        }
        pub(in crate::ui) fn extra_probe<M: Memory>(&mut self, m: &mut M) -> Option<Probe> {
            door::<fn(&mut Ui, &mut M) -> Option<Probe>>(2)(self, m)
        }
        pub(in crate::ui) fn extra_answer(&mut self, a: Answer, ms: u32) {
            door::<fn(&mut Ui, Answer, u32)>(3)(self, a, ms)
        }
        pub(in crate::ui) fn draw_extra<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
            door::<fn(&mut Ui, &mut C, &Status, &mut M, bool)>(4)(self, c, st, m, fresh)
        }
    }
}

#[cfg(not(target_arch = "arm"))]
impl Ui {
    pub(super) fn extra_open<M: Memory>(&mut self, m: &mut M) {
        self.rooms = Rooms::NEW;
        match self.part.number() {
            0 => self.small_open(m),
            1 => self.band_open(m),
            2 => self.match_open(m),
            3 => self.edit_open(m),
            4 => self.texts_open(m),
            _ => self.sideband_open(m),
        }
    }
    pub(super) fn extra_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        match self.part.number() {
            0 => self.small_key(go, m),
            1 => self.band_key(go, m),
            2 => self.match_key(go, m),
            3 => self.edit_key(go, m),
            4 => self.texts_key(go, m),
            _ => self.sideband_key(go, m),
        }
    }
    pub(super) fn extra_probe<M: Memory>(&mut self, m: &mut M) -> Option<Probe> {
        match self.part.number() {
            0 => self.small_probe(m),
            1 => self.band_probe(m),
            2 => self.match_probe(m),
            3 => self.edit_probe(m),
            4 => self.texts_probe(m),
            _ => self.sideband_probe(m),
        }
    }
    pub(super) fn extra_answer(&mut self, a: Answer, ms: u32) {
        match self.part.number() {
            0 => self.small_answer(a, ms),
            1 => self.band_answer(a, ms),
            2 => self.match_answer(a, ms),
            3 => self.edit_answer(a, ms),
            4 => self.texts_answer(a, ms),
            _ => self.sideband_answer(a, ms),
        }
    }
    pub(super) fn draw_extra<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        match self.part.number() {
            0 => self.draw_small(c, st, m, fresh),
            1 => self.draw_band(c, st, m, fresh),
            2 => self.draw_match(c, st, m, fresh),
            3 => self.draw_edit(c, st, m, fresh),
            4 => self.draw_texts(c, st, m, fresh),
            _ => self.draw_sideband(c, st, m, fresh),
        }
    }
}

impl Ui {
    /// Opens one of them, or says that it isn't there. Never from inside a part: that asks for it with `wants`, because this puts another one in its place.
    pub(super) fn open_extra<M: Memory>(&mut self, part: Part, m: &mut M) {
        self.wants = None;
        if !extra::fetch(m, part) {
            return self.tell(Notice::NoLists);
        }
        self.part = part;
        self.go(Screen::Extra);
        self.repaint();
        self.extra_open(m);
    }
}

// --- the small ones: the animation, the list of the extras, what there is to say about the radio, who was on the air (`calls.rs`), the languages, and what short texts ask (`asks.rs`) ---

/// How many lines the list has.
const OTHERS: u8 = 5;

impl Ui {
    /// What stands in a line of the list, and what it opens.
    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    pub(super) fn other(row: u8) -> (Say, Part) {
        match row {
            0 => (Say::SeeBand, Part::Band),
            1 => (Say::WhoWas, Part::Calls),
            2 => (Say::MyChannels, Part::Edit),
            3 => (Say::Messages, Part::Texts),
            _ => (Say::Sideband, Part::Sideband),
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    fn small_open<M: Memory>(&mut self, m: &mut M) {
        if self.part == Part::Start {
            // A change of the owner's channels that a power cut broke off.
            Ui::finish_at_start(m);
        }
        // Back from one of them: the mark is still at its line.
        self.row = if self.part == Part::List { self.extra_row } else { 0 };
        if self.part == Part::Asks {
            self.asks_open();
        }
        if self.part == Part::Tongues {
            // The mark is at the one that's spoken.
            for i in 0..self.languages {
                if words::language(m, i).0 == self.kept.lang {
                    self.row = i + 1;
                }
            }
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    fn small_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        match (self.part, go) {
            (Part::Calls, _) => self.calls_key(go, m),
            (Part::Tongues, _) => self.tongues_key(go, m),
            (Part::Asks, _) => self.asks_key(go, m),
            (_, Go::Back) => self.back(),
            (Part::List, Go::Up) => self.row = (self.row + OTHERS - 1) % OTHERS,
            (Part::List, Go::Down) => self.row = (self.row + 1) % OTHERS,
            (Part::List, Go::Ok) => {
                self.extra_row = self.row;
                self.value = asks::WHO;
                let part = Ui::other(self.row).1;
                // Nobody writes without a name.
                self.wants = Some(if part == Part::Texts && asks::owner(m)[0] == 0 { Part::Asks } else { part });
            }
            (Part::List, _) => {}
            _ => self.back(),
        }
    }

    /// The radio goes on hearing its channel.
    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    fn small_probe<M: Memory>(&mut self, _: &mut M) -> Option<Probe> {
        if self.part == Part::Calls {
            self.calls_follow();
        }
        None
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    fn small_answer(&mut self, _: Answer, _: u32) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    fn draw_small<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        if self.part == Part::Calls {
            return self.draw_calls(c, st, m, fresh);
        }
        if self.part == Part::Tongues {
            return self.draw_tongues(c, m, fresh);
        }
        if self.part == Part::Asks {
            return self.draw_asks(c, m, fresh);
        }
        if self.part == Part::Start {
            let ms = self.now.wrapping_sub(self.since).min(start::RUN);
            if let Some(before) = self.shown.start(ms) {
                start::draw(c, before, ms);
            }
            return;
        }
        if fresh {
            let list = self.part == Part::List;
            bar(c, Line::new().say(if list { Say::Extras } else { Say::About }, m).text(), b"");
            if list {
                self.keys(c, Cap::Menu, Word::KeyOpen, Cap::Exit, Word::KeyBack);
            } else {
                self.keys(c, Cap::Exit, Word::KeyBack, Cap::None, Word::Blank);
                put(c, start::NAME, at(W / 2, 46).head().double().mid());
                put(c, env!("CARGO_PKG_VERSION").as_bytes(), at(W / 2, 64).head().mid().ink(MARK));
                let mut t = Line::new();
                if let Some(date) = self.book.date() {
                    t.say(Say::Lists, m).add(b" ").number(date / 10_000, 4).add(b"-").number(date / 100 % 100, 2).add(b"-").number(date % 100, 2);
                }
                put(c, t.text(), at(W / 2, 86).mid().ink(SOFT));
                put(c, Line::new().say(Say::Free, m).text(), at(W / 2, 101).mid().ink(SOFT));
            }
        }
        if self.part != Part::List {
            return;
        }
        for i in 0..OTHERS {
            let chosen = self.row == i;
            if self.shown.new(1 + i as usize, chosen as u32) {
                line(c, 16 + i as i16 * 19, 18, chosen, 0, Line::new().say(Ui::other(i).0, m).text(), b"");
            }
        }
    }

    /// A language is chosen, and the radio speaks it at once.
    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    fn tongues_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        let last = self.languages;
        match go {
            Go::Up => self.row = if self.row == 0 { last } else { self.row - 1 },
            Go::Down => self.row = if self.row >= last { 0 } else { self.row + 1 },
            Go::Ok => {
                let number = if self.row == 0 { 0 } else { words::language(m, self.row - 1).0 };
                self.relearn = number != self.kept.lang;
                self.kept.lang = number;
                if self.asking {
                    self.row = 0;
                    self.go(Screen::Uses);
                } else {
                    self.back();
                }
            }
            Go::Back if !self.asking => self.back(),
            _ => {}
        }
    }

    /// Every language by the name it has for itself, in its own letters. Those are pictures, because the radio only knows the letters of the one it speaks.
    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    fn draw_tongues<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        if fresh {
            let (two, back) = if self.asking { (Cap::None, Word::Blank) } else { (Cap::Exit, Word::KeyBack) };
            self.keys(c, Cap::Menu, Word::KeyChoose, two, back);
        }
        let (many, page) = (self.languages + 1, self.row / 5);
        if self.shown.new(TITLE, page as u32) {
            bar(c, self.lang.text(Word::SetLanguage), pages(page as u32, (many as u32 + 4) / 5).text());
        }
        for i in 0..5 {
            let (n, y) = (page * 5 + i, 16 + i as i16 * 19);
            let chosen = n == self.row;
            if !self.shown.new(1 + i as usize, if n < many { (n as u32 + 1) << 1 | chosen as u32 } else { 0 }) {
                continue;
            }
            line(c, y, 18, chosen, 0, if n == 0 { b"English" } else { b"" }, b"");
            if n == 0 || n >= many {
                continue;
            }
            let mut b = [0; words::PICTURE];
            let at = words::language(m, n - 1).1;
            m.read(at + words::HEAD as u32, &mut b);
            let (ink, paper) = if chosen { (PAPER, MARK) } else { (INK, PAPER) };
            let wide = b[0].min(96) as usize;
            c.open(8, y + 5, wide as i16, 11);
            for row in 0..11 {
                for x in 0..wide {
                    let dot = b[1 + row * 12 + x / 8] >> (7 - x % 8) & 1 != 0;
                    c.dot(if dot { ink } else { paper }.color());
                }
            }
            c.close();
        }
    }
}
