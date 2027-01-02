//! The apps: what lies in the memory chip and is fetched when somebody opens it. This file has the way from the program into them, and the first one, the list of the others.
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
    pub(super) finder: finder::Finder,
    #[cfg(not(target_arch = "arm"))]
    pub(super) quiet: quiet::Quiet,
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
    #[cfg(not(target_arch = "arm"))]
    pub(super) share: share::Share,
    #[cfg(not(target_arch = "arm"))]
    pub(super) keying: keying::Keying,
    #[cfg(not(target_arch = "arm"))]
    pub(super) quiz: quiz::Quiz,
    #[cfg(not(target_arch = "arm"))]
    pub(super) steps: steps::Steps,
    #[cfg(not(target_arch = "arm"))]
    pub(super) phrases: phrases::Phrases,
    #[cfg(not(target_arch = "arm"))]
    pub(super) lingo: lingo::Lingo,
    #[cfg(not(target_arch = "arm"))]
    pub(super) position: position::Position,
    #[cfg(not(target_arch = "arm"))]
    pub(super) menu: Menu,
}

impl Rooms {
    pub const NEW: Rooms = Rooms {
        #[cfg(not(target_arch = "arm"))]
        band: band::Band::NEW,
        #[cfg(not(target_arch = "arm"))]
        copying: crate::copying::Copying::NEW,
        #[cfg(not(target_arch = "arm"))]
        finder: finder::Finder::NEW,
        #[cfg(not(target_arch = "arm"))]
        quiet: quiet::Quiet::NEW,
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
        #[cfg(not(target_arch = "arm"))]
        share: share::Share::NEW,
        #[cfg(not(target_arch = "arm"))]
        keying: keying::Keying::NEW,
        #[cfg(not(target_arch = "arm"))]
        quiz: quiz::Quiz::NEW,
        #[cfg(not(target_arch = "arm"))]
        steps: steps::Steps::NEW,
        #[cfg(not(target_arch = "arm"))]
        phrases: phrases::Phrases::NEW,
        #[cfg(not(target_arch = "arm"))]
        lingo: lingo::Lingo::NEW,
        #[cfg(not(target_arch = "arm"))]
        position: position::Position::NEW,
        #[cfg(not(target_arch = "arm"))]
        menu: Menu::NEW,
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
            1 => doors!(ears_open ears_key ears_probe ears_answer draw_ears),
            2 => doors!(two_open two_key two_probe two_answer draw_two),
            3 => doors!(edit_open edit_key edit_probe edit_answer draw_edit),
            4 => doors!(texts_open texts_key texts_probe texts_answer draw_texts),
            5 => doors!(five_open five_key five_probe five_answer draw_five),
            6 => doors!(keying_open keying_key keying_probe keying_answer draw_keying),
            7 => doors!(quiz_open quiz_key quiz_probe quiz_answer draw_quiz),
            8 => doors!(settings_open settings_key settings_probe settings_answer draw_settings),
            9 => doors!(lists_open lists_key lists_probe lists_answer draw_lists),
            11 => doors!(area_open area_key area_probe area_answer draw_area),
            14 => doors!(steps_open steps_key steps_probe steps_answer draw_steps),
            15 => doors!(phrases_open phrases_key phrases_probe phrases_answer draw_phrases),
            16 => doors!(lingo_open lingo_key lingo_probe lingo_answer draw_lingo),
            19 => doors!(position_open position_key position_probe position_answer position_draw),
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
            1 => self.ears_open(m),
            2 => self.two_open(m),
            3 => self.edit_open(m),
            4 => self.texts_open(m),
            5 => self.five_open(m),
            6 => self.keying_open(m),
            7 => self.quiz_open(m),
            8 => self.settings_open(m),
            9 => self.lists_open(m),
            14 => self.steps_open(m),
            15 => self.phrases_open(m),
            16 => self.lingo_open(m),
            19 => self.position_open(m),
            _ => self.area_open(m),
        }
    }
    pub(super) fn extra_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        match self.part.number() {
            0 => self.small_key(go, m),
            1 => self.ears_key(go, m),
            2 => self.two_key(go, m),
            3 => self.edit_key(go, m),
            4 => self.texts_key(go, m),
            5 => self.five_key(go, m),
            6 => self.keying_key(go, m),
            7 => self.quiz_key(go, m),
            8 => self.settings_key(go, m),
            9 => self.lists_key(go, m),
            14 => self.steps_key(go, m),
            15 => self.phrases_key(go, m),
            16 => self.lingo_key(go, m),
            19 => self.position_key(go, m),
            _ => self.area_key(go, m),
        }
    }
    pub(super) fn extra_probe<M: Memory>(&mut self, m: &mut M) -> Option<Probe> {
        match self.part.number() {
            0 => self.small_probe(m),
            1 => self.ears_probe(m),
            2 => self.two_probe(m),
            3 => self.edit_probe(m),
            4 => self.texts_probe(m),
            5 => self.five_probe(m),
            6 => self.keying_probe(m),
            7 => self.quiz_probe(m),
            8 => self.settings_probe(m),
            9 => self.lists_probe(m),
            14 => self.steps_probe(m),
            15 => self.phrases_probe(m),
            16 => self.lingo_probe(m),
            19 => self.position_probe(m),
            _ => self.area_probe(m),
        }
    }
    pub(super) fn extra_answer(&mut self, a: Answer, ms: u32) {
        match self.part.number() {
            0 => self.small_answer(a, ms),
            1 => self.ears_answer(a, ms),
            2 => self.two_answer(a, ms),
            3 => self.edit_answer(a, ms),
            4 => self.texts_answer(a, ms),
            5 => self.five_answer(a, ms),
            6 => self.keying_answer(a, ms),
            7 => self.quiz_answer(a, ms),
            8 => self.settings_answer(a, ms),
            9 => self.lists_answer(a, ms),
            14 => self.steps_answer(a, ms),
            15 => self.phrases_answer(a, ms),
            16 => self.lingo_answer(a, ms),
            19 => self.position_answer(a, ms),
            _ => self.area_answer(a, ms),
        }
    }
    pub(super) fn draw_extra<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        match self.part.number() {
            0 => self.draw_small(c, st, m, fresh),
            1 => self.draw_ears(c, st, m, fresh),
            2 => self.draw_two(c, st, m, fresh),
            3 => self.draw_edit(c, st, m, fresh),
            4 => self.draw_texts(c, st, m, fresh),
            5 => self.draw_five(c, st, m, fresh),
            6 => self.draw_keying(c, st, m, fresh),
            7 => self.draw_quiz(c, st, m, fresh),
            8 => self.draw_settings(c, st, m, fresh),
            9 => self.draw_lists(c, st, m, fresh),
            14 => self.draw_steps(c, st, m, fresh),
            15 => self.draw_phrases(c, st, m, fresh),
            16 => self.draw_lingo(c, st, m, fresh),
            19 => self.position_draw(c, st, m, fresh),
            _ => self.draw_area(c, st, m, fresh),
        }
    }
}

impl Ui {
    /// Opens one of them, or says that it isn't there. Never from inside a part: that asks for it with `wants`, because this puts another one in its place.
    pub(super) fn open_extra<M: Memory>(&mut self, part: Part, m: &mut M) {
        (self.wants, self.fetched) = (None, extra::NOBODY);
        if !extra::fetch(m, part) {
            return self.tell(Notice::NoLists);
        }
        (self.part, self.fetched) = (part, part.number() as u8);
        self.go(Screen::Extra);
        self.repaint();
        self.extra_open(m);
    }
}

// --- the picture of the band (`band.rs`), and who was on the air (`calls.rs`) ---

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra1")]
    fn ears_open<M: Memory>(&mut self, m: &mut M) {
        if self.part == Part::Calls {
            self.row = 0;
        } else {
            self.band_open(m);
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra1")]
    fn ears_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        if self.part == Part::Calls {
            self.calls_key(go, m);
        } else {
            self.band_key(go, m);
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra1")]
    fn ears_probe<M: Memory>(&mut self, m: &mut M) -> Option<Probe> {
        if self.part == Part::Calls {
            // The radio goes on hearing its channel.
            self.calls_follow();
            None
        } else {
            self.band_probe(m)
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra1")]
    fn ears_answer(&mut self, a: Answer, ms: u32) {
        self.band_answer(a, ms);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra1")]
    fn draw_ears<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        if self.part == Part::Calls {
            self.draw_calls(c, st, m, fresh);
        } else {
            self.draw_band(c, st, m, fresh);
        }
    }
}

// --- the three that look for transmitters: what's it set to (`matching.rs`), where is it (`finder.rs`), and where is none (`quiet.rs`)? ---

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    fn two_open<M: Memory>(&mut self, _: &mut M) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    fn two_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        match self.part {
            Part::Finder => self.finder_key(go, m),
            Part::Quiet => self.quiet_key(go, m),
            _ => self.match_key(go, m),
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    fn two_probe<M: Memory>(&mut self, _: &mut M) -> Option<Probe> {
        match self.part {
            Part::Finder => self.finder_probe(),
            Part::Quiet => self.quiet_probe(),
            _ => self.rooms.copying().probe(),
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    fn two_answer(&mut self, a: Answer, ms: u32) {
        match self.part {
            Part::Finder => self.finder_answer(a, ms),
            Part::Quiet => self.quiet_answer(a, ms),
            _ => self.rooms.copying().found(a, ms),
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra2")]
    fn draw_two<C: Canvas, M: Memory>(&mut self, c: &mut C, _: &Status, m: &mut M, fresh: bool) {
        match self.part {
            Part::Finder => self.draw_finder(c, m, fresh),
            Part::Quiet => self.draw_quiet(c, m, fresh),
            _ => self.draw_match(c, m, fresh),
        }
    }
}

// --- SSB and Morse (`sideband.rs`), and a channel as a QR code (`share.rs`) ---

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    fn five_open<M: Memory>(&mut self, _: &mut M) {
        if self.part == Part::Share {
            self.share_open();
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    fn five_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        if self.part == Part::Share {
            self.share_key(go, m);
        } else {
            self.sideband_key(go, m);
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    fn five_probe<M: Memory>(&mut self, _: &mut M) -> Option<Probe> {
        if self.part == Part::Share {
            None
        } else {
            Some(Probe::Sideband(self.rooms.sideband().hz()))
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    fn five_answer(&mut self, a: Answer, ms: u32) {
        self.sideband_answer(a, ms);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    fn draw_five<C: Canvas, M: Memory>(&mut self, c: &mut C, _: &Status, m: &mut M, fresh: bool) {
        if self.part == Part::Share {
            self.draw_share(c, fresh);
        } else {
            self.draw_sideband(c, m, fresh);
        }
    }
}

// --- the small ones: the animation, the list of the apps, what there is to say about the radio, the languages, and what short texts ask (`asks.rs`) ---

/// The list: what stands in each line, and what it opens. The first ones are for whoever has their first radio, and for whoever wants to become a ham. `icons.txt` has their pictures, in the same order.
/// `APPS` in `page/player.js` and in `emu/test_firmware.py` counts from the top.
#[cfg_attr(target_arch = "arm", link_section = ".extra0")]
static LIST: [(Say, Part); super::icons::MANY] = [
    (Say::Steps, Part::Steps),
    (Say::What, Part::Phrases),
    (Say::Lingo, Part::Lingo),
    (Say::Spelling, Part::Spell),
    (Say::Learn, Part::Learn),
    (Say::Exam, Part::Exam),
    (Say::Position, Part::Position),
    (Say::SeeBand, Part::Band),
    (Say::WhoWas, Part::Calls),
    (Say::MyChannels, Part::Edit),
    (Say::Messages, Part::Texts),
    (Say::Sideband, Part::Sideband),
    (Say::Finder, Part::Finder),
    (Say::Hide, Part::Hide),
    (Say::QuietOne, Part::Quiet),
    (Say::Share, Part::Share),
];
/// So many fit on the screen.
const PAGE: u8 = 5;

/// What the list remembers: which parts are in the memory chip, and how many lines that makes.
#[derive(Clone, Copy)]
pub struct Menu {
    there: u32,
    many: u8,
}

impl Menu {
    pub const NEW: Menu = Menu { there: 0, many: 0 };
}
room!(menu, Menu, ".extra0.room");

impl Ui {
    /// The n-th one that's in the memory chip: its place in the list. `there` has a bit for each part.
    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    pub(super) fn other(n: u8, there: u32) -> Option<usize> {
        let (mut left, mut i) = (n, 0);
        while i < LIST.len() {
            if there >> LIST[i].1.number() & 1 != 0 {
                if left == 0 {
                    return Some(i);
                }
                left -= 1;
            }
            i += 1;
        }
        None
    }

    /// The part behind the n-th line, for tests and pictures.
    #[cfg(any(test, feature = "picture"))]
    pub fn app(n: u8, there: u32) -> Option<Part> {
        Ui::other(n, there).map(|i| LIST[i].1)
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    fn small_open<M: Memory>(&mut self, m: &mut M) {
        if self.part == Part::Start {
            // A change of the owner's channels that a power cut broke off.
            Ui::finish_at_start(m);
            if self.kept.set_up && self.kept.owner.ham && asks::owner(m)[0] == 0 {
                self.wants = Some(Part::Asks);
            }
        }
        // Back from one of them: the mark is still at its line.
        self.row = if self.part == Part::List { self.extra_row } else { 0 };
        if self.part == Part::List {
            if self.goal & steps::LEADS != 0 {
                // What's opened from here has nothing to do with the first steps any more.
                self.goal = 0;
            }
            let (there, mut many) = (extra::there(m), 0);
            while Ui::other(many, there).is_some() {
                many += 1;
            }
            *self.rooms.menu() = Menu { there, many };
        }
        if self.part == Part::Asks {
            self.asks_open(m);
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
            (Part::Tongues, _) => self.tongues_key(go, m),
            (Part::Asks, _) => self.asks_key(go, m),
            (_, Go::Back) => self.back(),
            (Part::List, Go::Up | Go::Down) => {
                let many = self.rooms.menu().many.max(1);
                self.row = (self.row + if go == Go::Up { many - 1 } else { 1 }) % many;
            }
            (Part::List, Go::Ok) => {
                self.extra_row = self.row;
                self.value = asks::WHO;
                let Some(i) = Ui::other(self.row, self.rooms.menu().there) else { return };
                let part = LIST[i].1;
                if part == Part::Edit {
                    // Only "Keep in Mine" puts a channel back that's in frequency mode right now. Whoever comes this way wants to see the list.
                    self.mends = 0;
                }
                // Nobody writes without a name. And what there is to say has it in it, so that asks for it, too, but only once.
                let mut asks = part == Part::Texts && !asks::known(m);
                if part == Part::Phrases && asks::owner(m)[0] == 0 {
                    (self.value, asks) = (asks::WORDS, true);
                }
                self.wants = Some(if asks { Part::Asks } else { part });
            }
            // The orange key has opened it, and closes it again.
            (Part::List, Go::Other) => self.home(m),
            (Part::List, _) => {}
            _ => self.back(),
        }
    }

    /// The radio goes on hearing its channel.
    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    fn small_probe<M: Memory>(&mut self, _: &mut M) -> Option<Probe> {
        None
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    fn small_answer(&mut self, _: Answer, _: u32) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    fn draw_small<C: Canvas, M: Memory>(&mut self, c: &mut C, _: &Status, m: &mut M, fresh: bool) {
        if self.part == Part::Tongues {
            return self.draw_tongues(c, m, fresh);
        }
        if self.part == Part::Asks {
            return self.draw_asks(c, m, fresh);
        }
        if self.part == Part::Start {
            let ms = self.now.wrapping_sub(self.since).min(start::RUN);
            if let Some(before) = self.shown.start(ms) {
                if before.is_none() {
                    // Whose radio it is.
                    let b = asks::owner(m);
                    let mut n = 0;
                    while n < texts::NAME && b[2 + n] != 0 {
                        n += 1;
                    }
                    put(c, &b[2..2 + n], at(W / 2, 108).head().mid().ink(SOFT));
                }
                start::draw(c, before, ms);
            }
            return;
        }
        if fresh {
            if self.part == Part::List {
                self.keys(c, Cap::Menu, Word::KeyOpen, Cap::Exit, Word::KeyBack);
            } else {
                bar(c, Line::new().say(Say::About, m).text(), b"");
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
        let Menu { there, many } = *self.rooms.menu();
        let page = self.row / PAGE;
        if self.shown.new(TITLE, page as u32) {
            bar(c, Line::new().say(Say::Apps, m).text(), pages(page as u32, many.div_ceil(PAGE) as u32).text());
        }
        for i in 0..PAGE {
            let (n, chosen) = (page * PAGE + i, self.row % PAGE == i);
            if self.shown.new(1 + i as usize, (n as u32) << 1 | chosen as u32) {
                let (y, paper) = (16 + i as i16 * 19, if chosen { MARK } else { PAPER });
                line(c, y, 18, chosen, 0, b"", b"");
                if let Some(i) = Ui::other(n, there) {
                    super::icons::draw(c, i, 5, y + 1, paper);
                    put(c, Line::new().say(LIST[i].0, m).text(), at(5 + super::icons::WIDE + 5, y + 14).ink(if chosen { PAPER } else { INK }).on(paper));
                }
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
