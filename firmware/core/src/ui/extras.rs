//! The extras: what lies in the memory chip and is fetched when somebody opens it. This file has the way from the program into them, and the first one, the list of the others.
//!
//! The program calls a part by its doors, five functions in this order: `open`, `key`, `probe`, `answer` and `draw`. `probe` is called in every round, some 200 times a second, so
//! it's also where a part sees time pass.

use super::draw::{at, bar, line, put, MARK, SOFT};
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
}

impl Rooms {
    pub const NEW: Rooms = Rooms {
        #[cfg(not(target_arch = "arm"))]
        band: band::Band::NEW,
        #[cfg(not(target_arch = "arm"))]
        copying: crate::copying::Copying::NEW,
        #[cfg(not(target_arch = "arm"))]
        calls: calls::Calls::NEW,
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
    /// Those of the part in this sector.
    pub const fn of<C: Canvas, M: Memory>(sector: usize) -> Doors {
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
        match sector {
            0 => doors!(small_open small_key small_probe small_answer draw_small),
            1 => doors!(band_open band_key band_probe band_answer draw_band),
            2 => doors!(match_open match_key match_probe match_answer draw_match),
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
    fn extra_open<M: Memory>(&mut self, m: &mut M) {
        self.rooms = Rooms::NEW;
        match self.part.sector() {
            0 => self.small_open(m),
            1 => self.band_open(m),
            _ => self.match_open(m),
        }
    }
    pub(super) fn extra_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        match self.part.sector() {
            0 => self.small_key(go, m),
            1 => self.band_key(go, m),
            _ => self.match_key(go, m),
        }
    }
    pub(super) fn extra_probe<M: Memory>(&mut self, m: &mut M) -> Option<Probe> {
        match self.part.sector() {
            0 => self.small_probe(m),
            1 => self.band_probe(m),
            _ => self.match_probe(m),
        }
    }
    pub(super) fn extra_answer(&mut self, a: Answer, ms: u32) {
        match self.part.sector() {
            0 => self.small_answer(a, ms),
            1 => self.band_answer(a, ms),
            _ => self.match_answer(a, ms),
        }
    }
    pub(super) fn draw_extra<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        match self.part.sector() {
            0 => self.draw_small(c, st, m, fresh),
            1 => self.draw_band(c, st, m, fresh),
            _ => self.draw_match(c, st, m, fresh),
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

// --- the small ones: the animation, the list of the extras, what there is to say about the radio, and who was on the air (`calls.rs`) ---

/// How many lines the list has.
const OTHERS: u8 = 2;

impl Ui {
    /// What stands in a line of the list, and what it opens.
    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    pub(super) fn other(row: u8) -> (Say, Part) {
        match row {
            0 => (Say::SeeBand, Part::Band),
            _ => (Say::WhoWas, Part::Calls),
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    fn small_open<M: Memory>(&mut self, _: &mut M) {
        // Back from one of them: the mark is still at its line.
        self.row = if self.part == Part::List { self.extra_row } else { 0 };
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    fn small_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        match (self.part, go) {
            (Part::Calls, _) => self.calls_key(go, m),
            (_, Go::Back) => self.back(),
            (Part::List, Go::Up) => self.row = (self.row + OTHERS - 1) % OTHERS,
            (Part::List, Go::Down) => self.row = (self.row + 1) % OTHERS,
            (Part::List, Go::Ok) => {
                self.extra_row = self.row;
                self.wants = Some(Ui::other(self.row).1);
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
        let lang = self.kept.lang;
        if self.part == Part::Start {
            let ms = self.now.wrapping_sub(self.since).min(start::RUN);
            if let Some(before) = self.shown.start(ms) {
                start::draw(c, before, ms);
            }
            return;
        }
        if fresh {
            let list = self.part == Part::List;
            bar(c, Line::new().say(if list { Say::Extras } else { Say::About }, lang, m).as_str(), "");
            if list {
                self.keys(c, Cap::Menu, Word::KeyOpen, Cap::Exit, Word::KeyBack);
            } else {
                self.keys(c, Cap::Exit, Word::KeyBack, Cap::None, Word::Blank);
                put(c, start::NAME, at(W / 2, 46).head().double().mid());
                put(c, env!("CARGO_PKG_VERSION"), at(W / 2, 64).head().mid().ink(MARK));
                let mut t = Line::new();
                if let Some(date) = self.book.date() {
                    t.say(Say::Lists, lang, m).add(" ").number(date / 10_000, 4).add("-").number(date / 100 % 100, 2).add("-").number(date % 100, 2);
                }
                put(c, t.as_str(), at(W / 2, 86).mid().ink(SOFT));
                put(c, Line::new().say(Say::Free, lang, m).as_str(), at(W / 2, 101).mid().ink(SOFT));
            }
        }
        if self.part != Part::List {
            return;
        }
        for i in 0..OTHERS {
            let chosen = self.row == i;
            if self.shown.new(1 + i as usize, chosen as u32) {
                line(c, 16 + i as i16 * 19, 18, chosen, 0, Line::new().say(Ui::other(i).0, lang, m).as_str(), "");
            }
        }
    }
}
