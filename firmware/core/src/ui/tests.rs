use super::*;
use crate::beeps;
use crate::channels::{write_mine, Name, MARKS};
use crate::family;
use crate::font;
use crate::kept::Uses;
use crate::lists::Air;
use crate::memory::{self, Chip};
use crate::paint::{H, W};
use crate::picture::Picture;
use crate::rules::Owner;
use crate::tongues;
use crate::typing::WAIT;

mod finder;
mod found;
mod keying;
mod position;
mod quiet;
mod quiz;
mod share;
mod sideband;
mod texts;

const SILENCE: Status = Status { audio: false, signal: false, dbm: -125, battery: 3, flat: false, voice: 0, music: false, digital: Digital::None, group: 0, network: 0 };
const SPEECH: Status = Status { audio: true, signal: true, dbm: -80, voice: 9, ..SILENCE };
const EVERYTHING: Owner = Owner { gmrs: true, ham: true, family_talk: true, anywhere: false };

/// A radio on the table.
struct Bench {
    ui: Ui,
    chip: Chip,
    p: Picture,
    /// So much stronger is everything on the air, noise included.
    shift: i16,
}

/// The same in every language, all at the same time.
fn in_every_language(f: impl Fn(Lang) + Sync) {
    std::thread::scope(|s| {
        for id in tongues::ids() {
            let f = &f;
            s.spawn(move || f(tongues::lang(id)));
        }
    });
}

/// A radio whose first questions were answered some time ago.
const USED: Kept = Kept { set_up: true, uses: Uses::ALL, ..Kept::NEW };

fn bench(kept: Kept) -> Bench {
    let mut chip = Chip::blank();
    chip.load_lists();
    write_mine(&mut chip.bytes, 1, "Long Lake", 448_375_000, Some(443_375_000), (0, 770), 0, 4);
    write_mine(&mut chip.bytes, 7, "WWWWWWWWWWWW", 155_700_000, None, (0, 0), 0, 4);
    write_mine(&mut chip.bytes, 12, "", 446_006_250, Some(446_006_250), (106, 106), 1, 4);
    write_mine(&mut chip.bytes, 1_000, "@@@@ mmmmmmm", 224_100_000, Some(222_500_000), (2503, 2503), 2, 4);
    let mut ui = Ui::start(kept, &mut chip);
    ui.settle(&mut chip);
    ui.key(Key::Exit, Press::Tap, &mut chip);
    if ui.screen == Screen::Extra {
        // A ham, and a radio that doesn't know the call sign yet. It isn't told.
        ui.key(Key::Exit, Press::Tap, &mut chip);
    }
    Bench { ui, chip, p: Picture::new(), shift: 0 }
}

impl Bench {
    /// On the radio a part of the program that isn't in the working memory can't be run, and what's there instead must not be. So while one is on the screen it has to be the one that was fetched last.
    fn there(&self) {
        let own = self.ui.screen == Screen::Extra || self.ui.screen == Screen::Talking && self.ui.reads;
        assert!(!own || self.ui.fetched == self.ui.part.number() as u8, "{:?} is on {:?}, but number {} is there", self.ui.part, self.ui.screen, self.ui.fetched);
    }
    fn tap(&mut self, k: Key) {
        self.ui.key(k, Press::Tap, &mut self.chip);
        self.there();
    }
    fn keys(&mut self, s: &str) {
        for ch in s.chars() {
            if ch == 'o' {
                // Frequency mode, and back.
                self.hold(Key::Vfo);
                continue;
            }
            self.tap(match ch {
                '0'..='9' => Key::Digit(ch as u8 - b'0'),
                'm' => Key::Menu,
                'x' => Key::Exit,
                'u' => Key::Up,
                'd' => Key::Down,
                'b' => Key::Band,
                'a' => Key::Ab,
                '#' => Key::Hash,
                '*' => Key::Star,
                'e' => Key::Vfo,
                's' => Key::Side1,
                _ => panic!(),
            });
        }
    }
    fn hold(&mut self, k: Key) {
        self.ui.key(k, Press::Hold, &mut self.chip);
        self.there();
    }
    /// Whose radio it is, as it's written down.
    fn call(&mut self) -> Option<String> {
        let b = asks::owner(&mut self.chip);
        let name: Vec<u8> = b[2..2 + super::texts::NAME].iter().copied().take_while(|&c| c != 0).collect();
        assert_eq!(asks::known(&mut self.chip), !name.is_empty());
        (!name.is_empty()).then(|| String::from_utf8(name).unwrap())
    }
    /// Tells it a call sign, in the settings.
    fn sign(&mut self, call: &str) {
        self.hold(Key::Menu);
        let (rows, n) = self.ui.rows();
        self.keys(&"d".repeat(rows[..n as usize].iter().position(|&r| r == Row::Call).unwrap()));
        self.keys("m");
        self.write(call);
        self.keys("mx");
        assert_eq!((self.ui.screen, self.call()), (Screen::Channel, Some(call.into())));
    }
    /// Five quick taps on the light's key.
    fn call_for_help(&mut self) {
        for _ in 0..TAPS {
            self.wait(150, &SILENCE);
            self.tap(Key::Side2);
        }
    }
    fn wait(&mut self, ms: u32, st: &Status) {
        self.ui.tick(ms, st, &mut self.chip);
        self.there();
    }
    fn talk(&mut self, down: bool) {
        self.ui.talk(down, &SILENCE, &mut self.chip);
        self.there();
    }
    fn at(&self) -> (Group, u16) {
        let p = self.ui.kept.here();
        (p.group, p.n)
    }
    /// When somebody was last heard there.
    fn heard(&self, p: Place) -> Option<u32> {
        self.ui.heard.list.iter().find(|e| e.0 == p.key() as u32).map(|e| e.1)
    }
    /// Somebody talks for so many seconds.
    fn speech(&mut self, seconds: u32) {
        for _ in 0..seconds * 10 {
            self.wait(100, &SPEECH);
        }
    }
    /// The green key on a line of the options.
    fn option(&mut self, row: Row) {
        self.keys("m");
        let (rows, n) = self.ui.rows();
        let at = rows[..n as usize].iter().position(|&r| r == row).expect("no such line");
        self.keys(&"d".repeat(at));
        self.keys("m");
    }
    /// Opens an app from the options of the channel.
    fn open(&mut self, part: Part) {
        self.keys("m");
        let (rows, n) = self.ui.rows();
        let at = rows[..n as usize].iter().position(|&r| r == Row::Apps).expect("no line for them");
        self.keys(&"d".repeat(at));
        self.check(&SILENCE);
        self.keys("m");
        assert_eq!((self.ui.screen, self.ui.part), (Screen::Extra, Part::List));
        self.check(&SILENCE);
        let at = (0..).position(|n| Ui::app(n, !0).unwrap() == part).unwrap();
        self.keys(&"d".repeat(at));
        self.check(&SILENCE);
        let asks = part == Part::Phrases && asks::owner(&mut self.chip)[0] == 0;
        self.keys("m");
        if asks {
            // What there is to say has the owner's name in it. Whoever doesn't want to say that is never asked again.
            assert_eq!((self.ui.screen, self.ui.part), (Screen::Extra, Part::Asks));
            self.check(&SILENCE);
            self.keys("x");
        }
        assert_eq!((self.ui.screen, self.ui.part), (Screen::Extra, part));
    }

    /// What there is to say, behind the page that says that it's for real.
    fn words(&mut self) {
        self.open(Part::Phrases);
        assert_eq!(self.ui.rooms.phrases().view(), phrases::View::Real);
        self.check(&SILENCE);
        self.keys("m");
    }

    /// Painting part by part must give the same picture as painting everything new.
    fn check(&mut self, st: &Status) {
        self.ui.draw(&mut self.p, st, &mut self.chip);
        let mut fresh = Picture::new();
        self.ui.draw_fresh(&mut fresh, st, &mut self.chip);
        for y in 0..H {
            for x in 0..W {
                assert_eq!(self.p.at(x, y), fresh.at(x, y), "old paint at {x}, {y} on {:?}, {:?}", self.ui.screen, self.ui.kept);
                assert_ne!(fresh.at(x, y), Picture::NOTHING, "nothing painted at {x}, {y} on {:?}", self.ui.screen);
            }
        }
    }
}

// --- the picture ---

/// While a computer works on the radio, whatever was on the screen before.
/// Not every radio has every app in its memory chip. The list has a line for each one that's there, in the usual order, and no other. The pictures are in that order, too.
#[test]
fn the_list_has_what_is_there() {
    let all: Vec<Part> = (0..).map_while(|n| Ui::app(n, !0)).collect();
    assert_eq!((all.len(), all[0]), (16, Part::Steps));
    assert_eq!(icons::names(), all.iter().map(|p| format!("{p:?}").to_lowercase()).collect::<Vec<_>>());
    for gone in (0..10).chain([14, 15, 16, 19]) {
        let some: Vec<Part> = (0..).map_while(|n| Ui::app(n, !(1 << gone))).collect();
        assert_eq!(some, all.iter().copied().filter(|p| p.number() != gone).collect::<Vec<_>>());
    }
    assert!(Ui::app(0, 0).is_none());
}

#[test]
fn a_computer_at_the_cable() {
    for before in [Key::Exit, Key::Menu, Key::Band, Key::Hash] {
        let mut b = bench(USED);
        b.tap(before);
        b.check(&SILENCE);
        for done in [0, 1, 50, 99, 100] {
            b.ui.cable(done);
            b.check(&SILENCE);
        }
    }
}

#[test]
fn every_family_channel_and_code() {
    in_every_language(|lang| {
        let mut b = bench(Kept { owner: EVERYTHING, ..USED });
        b.ui.speak(lang);
        for n in 1..=30u8 {
            for code in [0, 1, 12, 38, 100, 121] {
                b.ui.kept.codes[n as usize - 1] = code;
                b.ui.tune(Place { group: Group::Family, n: n as u16 }, &mut b.chip);
                for st in [SILENCE, SPEECH, Status { audio: false, ..SPEECH }, Status { dbm: 0, battery: 0, ..SPEECH }, Status { dbm: -200, battery: 1, ..SILENCE }] {
                    b.wait(10, &st);
                    b.check(&st);
                }
                b.talk(true);
                b.check(&SPEECH);
                b.talk(false);
            }
        }
    });
}

#[test]
fn every_other_channel() {
    in_every_language(|lang| {
        let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], ..USED });
        b.ui.speak(lang);
        for g in [Group::Ham, Group::Weather, Group::Aircraft, Group::Boats, Group::Trains, Group::Emergency, Group::Mine] {
            b.ui.enter(g, &mut b.chip);
            assert_eq!(b.at().0, g);
            for _ in 0..b.ui.book.last(g, true).min(80) {
                b.check(&SPEECH);
                b.keys("m");
                b.check(&SPEECH);
                b.keys("x");
                b.talk(true);
                b.check(&SPEECH);
                b.talk(false);
                b.keys("xu");
            }
        }
    });
}

#[test]
fn every_number_of_a_setting() {
    in_every_language(|lang| {
        // The squelch is the last line but one.
        for (keys, most) in [("mm", 121), ("muum", 9), ("omdm", 260)] {
            let mut b = bench(Kept { ..USED });
            b.ui.speak(lang);
            b.keys(keys);
            for _ in 0..=most + 1 {
                b.check(&SILENCE);
                b.keys("u");
            }
            b.keys("1");
            b.check(&SPEECH);
            b.keys("x");
            b.check(&SPEECH);
        }
    });
}

#[test]
fn every_notice() {
    use Use::*;
    let all = [Family, GmrsRepeater, Ham, Aircraft, Weather, Boats, Trains, Music, Other].map(|u| Notice::NoTalking(Why::OnlyListening(u)));
    let some = [Notice::NoTalking(Why::FamilyOff), Notice::NoTalking(Why::NeedsGmrs), Notice::NoTalking(Why::NeedsHam), Notice::TimesUp, Notice::Flat, Notice::NoPowerTable, Notice::Empty, Notice::NoLists, Notice::Locked, Notice::Kept(1_000), Notice::Full,
        Notice::Elsewhere, Notice::BackAgain(0), Notice::BackAgain(4), Notice::Watched(8), Notice::Storm, Notice::Loud, Notice::Emergency];
    in_every_language(|lang| {
        let mut b = bench(Kept { ..USED });
        b.ui.speak(lang);
        for n in all.into_iter().chain(some) {
            b.ui.refuse(n);
            b.check(&SILENCE);
        }
    });
}

#[test]
fn the_animation_ends_by_itself_or_with_a_voice() {
    let mut chip = Chip::blank();
    let mut b = Bench { ui: Ui::start(USED, &mut chip), chip, p: Picture::new(), shift: 0 };
    let mut pictures = 0;
    while b.ui.screen == Screen::Start {
        b.check(&SILENCE);
        b.wait(33, &SILENCE);
        pictures += 1;
    }
    assert!((30..60).contains(&pictures), "{pictures} pictures");
    b.check(&SILENCE);
    let mut ui = Ui::start(USED, &mut b.chip);
    ui.tick(100, &SPEECH, &mut b.chip);
    assert_eq!(ui.screen, Screen::Channel);
}

/// The red key skips the name, and that's all it does there. Whoever had the music on, or the weather, still has it: on the channel, red would lead back from both.
#[test]
fn the_red_key_skips_the_name() {
    for (keys, group) in [("*", Group::Weather), ("b5", Group::Music)] {
        let mut b = beginner();
        b.keys("b15");
        b.wait(STAYED, &SILENCE);
        b.keys(keys);
        b.wait(STAYED, &SILENCE);
        b.ui = Ui::start(b.ui.kept, &mut b.chip);
        b.ui.settle(&mut b.chip);
        b.wait(300, &SILENCE);
        assert_eq!((b.ui.screen, b.at().0), (Screen::Start, group));
        for there in [group, Group::Family] {
            b.keys("x");
            assert_eq!((b.ui.screen, b.at().0), (Screen::Channel, there), "{group:?}");
            b.check(&SILENCE);
        }
    }
}

/// A quiet radio leaves its display alone.
#[test]
fn nothing_changes_nothing_is_sent() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    for keys in ["", "b", "xm", "m", "xddm", "xxb2", "m", "xb3", "xb9", "#", "x*#", "xo", "m", "ddddddm"] {
        b.keys(keys);
        b.wait(33, &SPEECH);
        b.ui.draw(&mut b.p, &SPEECH, &mut b.chip);
        b.p.sent = 0;
        for _ in 0..100 {
            b.wait(33, &SPEECH);
            b.ui.draw(&mut b.p, &SPEECH, &mut b.chip);
        }
        assert_eq!(b.p.sent, 0, "after {keys:?} on {:?}", b.ui.screen);
    }
    b.keys("x");
    b.ui.draw(&mut b.p, &SPEECH, &mut b.chip);
    b.p.sent = 0;
    b.ui.draw(&mut b.p, &Status { dbm: SPEECH.dbm + 3, ..SPEECH }, &mut b.chip);
    assert_eq!(b.p.sent, 27, "one step of the meter is 27 dots");
}

// --- the keys ---

#[test]
fn typing_a_channel() {
    let mut b = bench(USED);
    b.keys("5");
    assert_eq!(b.at().1, 5);
    b.keys("1");
    assert_eq!(b.at().1, 5, "waits for a second digit");
    b.keys("4");
    assert_eq!(b.at().1, 14);
    b.keys("2");
    b.wait(WAIT, &SILENCE);
    assert_eq!(b.at().1, 2, "or takes the one");
    b.keys("29");
    assert_eq!(b.at().1, 2, "there is no channel 29");
    b.keys("0");
    assert_eq!(b.at().1, 2);
    b.keys("1x");
    b.wait(WAIT * 2, &SILENCE);
    assert_eq!(b.at().1, 2, "red takes the digit back");
    // Among the owner's own channels, which have gaps.
    b.keys("b9m");
    assert_eq!(b.at(), (Group::Mine, 1));
    b.keys("1000");
    assert_eq!(b.at(), (Group::Mine, 1_000));
    b.keys("13");
    b.wait(WAIT, &SILENCE);
    assert_eq!(b.at(), (Group::Mine, 1_000), "13 is empty");
}

#[test]
fn the_arrows_go_round() {
    let mut b = bench(USED);
    b.keys("d");
    assert_eq!(b.at().1, 22);
    for n in 1..=22 {
        b.keys("u");
        assert_eq!((b.at().1, b.ui.tuning().hears), (n, family::hears(n as u8)));
    }
    b.keys("b9md");
    assert_eq!((b.at().1, b.ui.tuning().hears), (1_000, 224_100_000));
}

#[test]
fn groups_remember_their_channel() {
    let mut b = bench(USED);
    b.keys("7b3uub1");
    assert_eq!(b.at(), (Group::Family, 7));
    b.keys("b3");
    assert_eq!((b.at(), b.ui.tuning().hears, b.ui.tuning().am), ((Group::Weather, 3), 162_475_000, false));
    b.keys("b4");
    assert!(b.ui.tuning().am && b.ui.tuning().hears == 121_500_000);
    // The lime key again and again goes down the list, over the end of the page. Boats begin at 16, where everybody calls, trains with their lowest number.
    b.keys("bb");
    b.check(&SILENCE);
    b.keys("b");
    b.check(&SILENCE);
    b.keys("m");
    assert_eq!((b.at(), b.ui.tuning().hears), ((Group::Boats, 16), 156_800_000));
    b.keys("68");
    assert_eq!((b.at().1, b.ui.tuning().hears), (68, 156_425_000));
    b.keys("b7");
    assert_eq!((b.at(), b.ui.tuning().hears), ((Group::Trains, 7), 160_215_000));
    b.keys("46");
    assert_eq!((b.at().1, b.ui.tuning().hears), (46, 160_800_000));
    b.keys("b9m");
    assert_eq!(b.at(), (Group::Mine, 1));
    // From the first line up to the last, which the 0 is as well.
    b.keys("b1bu");
    b.check(&SILENCE);
    assert_eq!((b.ui.row, b.ui.groups().0[9]), (9, Group::Caught));
    // Without channels of its own the group says so.
    let mut chip = Chip::blank();
    let mut ui = Ui::start(USED, &mut chip);
    ui.settle(&mut chip);
    for k in [Key::Band, Key::Digit(9)] {
        ui.key(k, Press::Tap, &mut chip);
    }
    assert_eq!((ui.notice(), ui.kept.group), (Some(Notice::Empty), Group::Family));
}

/// What the owner likes, behind one key. Held on a channel, it puts that on the small list. Pressed, it shows the list, and pressed again it scans just that.
#[test]
fn the_blue_key() {
    let mut b = beginner();
    let far = family::hears(5);
    // Go to a channel, hold blue, and it's on the list. Go to another one, hold blue, and that's on it, too. Nothing has to be closed in between.
    b.keys("b15");
    b.wait(WAIT, &SILENCE);
    b.hold(Key::Ab);
    assert_eq!((b.ui.notice(), b.at()), (Some(Notice::Watched(1)), (Group::Family, 5)));
    b.check(&SILENCE);
    b.keys("uu");
    assert_eq!(b.at(), (Group::Family, 7));
    b.hold(Key::Ab);
    assert_eq!(b.ui.notice(), Some(Notice::Watched(2)));
    // A repeater from the lists, a frequency, the weather, an FM station.
    let mut wants = vec![far, family::hears(7)];
    for (n, keys) in ["b24", "b1o145230", "*", "b5"].into_iter().enumerate() {
        b.keys(keys);
        b.wait(WAIT, &SILENCE);
        let (at, hears) = (b.at(), b.ui.here.hears);
        b.hold(Key::Ab);
        assert_eq!((b.ui.notice(), b.at()), (Some(Notice::Watched(n as u8 + 3)), at), "{keys}");
        wants.push(hears);
        b.wait(EXPLAIN, &SILENCE);
        assert_eq!((b.ui.screen, b.at(), b.ui.here.hears), (Screen::Channel, at, hears), "{keys}");
    }
    let on = |b: &mut Bench| -> Vec<u32> {
        let all = listed(b);
        all.into_iter().map(|n| b.ui.book.at(&mut b.chip, Place { group: Group::Mine, n }, &b.ui.kept).unwrap().hears).collect()
    };
    // Which line is marked, from 1.
    let line = |b: &mut Bench| b.ui.few_line(&mut b.chip);
    assert_eq!(on(&mut b), wants);
    // One press shows them, all at once. The radio stays where it is, and that one is marked.
    b.keys("b17");
    b.wait(WAIT, &SILENCE);
    b.keys("a");
    b.check(&SILENCE);
    assert!(b.ui.is_small() && line(&mut b) == 2 && b.ui.here.hears == wants[1]);
    // The arrows choose, round and round, and each one is heard. Red leads back to where the radio was.
    for (key, now) in [("d", 3), ("d", 4), ("d", 5), ("d", 6), ("d", 1), ("d", 2), ("u", 1), ("u", 6)] {
        b.keys(key);
        b.check(&SPEECH);
        assert_eq!((line(&mut b), b.ui.here.hears), (now, wants[now as usize - 1]));
    }
    b.keys("x");
    assert_eq!((b.ui.screen, b.at(), b.ui.here.hears), (Screen::Channel, (Group::Family, 7), wants[1]));
    // Green goes there, a number goes there at once, and so does the talk button.
    b.keys("addm");
    assert_eq!((b.ui.screen, b.at().0, b.ui.here.hears), (Screen::Channel, Group::Mine, wants[3]));
    b.keys("a1");
    assert_eq!((b.ui.screen, b.ui.here.hears), (Screen::Channel, far));
    b.keys("a7");
    assert!(b.ui.is_small(), "nobody has that number");
    b.keys("ddd");
    let talks = b.ui.here.talks;
    b.talk(true);
    assert_eq!((b.ui.permit().map(|p| p.hz()), b.ui.here.hears), (Some(talks), wants[3]), "on the one in the speaker");
    b.talk(false);
    // Held in the list, it takes the marked one off. The channel itself stays among the owner's own.
    let mine = b.ui.book.mine();
    b.keys("a5");
    b.keys("a");
    b.hold(Key::Ab);
    b.check(&SILENCE);
    wants.remove(4);
    assert!(b.ui.is_small() && line(&mut b) == 0, "the one that was marked is gone, and the radio is still there");
    assert_eq!((on(&mut b), b.ui.book.mine()), (wants.clone(), mine));
    // With none marked it's the channel the radio is on, and that goes on the list.
    b.hold(Key::Ab);
    assert_eq!((b.ui.notice(), on(&mut b).len()), (Some(Notice::Watched(6)), 6));
    // Whoever is on it already stays on it. The list says so.
    b.keys("b15");
    b.wait(WAIT, &SILENCE);
    b.hold(Key::Ab);
    assert!(b.ui.is_small() && line(&mut b) == 1 && on(&mut b).len() == 6);
    // Another list has the same key: the marked one there, whatever it is.
    b.keys("xb2#dddd");
    let hears = b.ui.here.hears;
    b.hold(Key::Ab);
    assert_eq!((b.ui.notice(), b.ui.here.hears, on(&mut b).contains(&hears)), (Some(Notice::Watched(7)), hears, true));
    // The eighth, and there's no room for a ninth. The list is still right.
    b.keys("b11");
    b.wait(WAIT, &SILENCE);
    b.hold(Key::Ab);
    assert_eq!(b.ui.notice(), Some(Notice::Watched(8)));
    b.keys("3");
    b.wait(WAIT, &SILENCE);
    b.hold(Key::Ab);
    b.check(&SILENCE);
    let all = on(&mut b);
    assert_eq!((b.ui.is_small(), line(&mut b), all.len(), all.contains(&family::hears(3))), (true, 0, 8, false), "{:?} {:?} {all:?}", b.ui.screen, b.at());
    b.keys("d");
    b.check(&SILENCE);
    b.keys("8");
    assert_eq!(b.ui.screen, Screen::Channel);
    // And while the radio was off nobody is lost.
    let before = on(&mut b);
    b.again();
    assert_eq!(on(&mut b), before);
}

/// A scan that knows only the small list. Whoever is never quiet is on it as a favorite, and nobody waits for them. Somebody who's left out of the big scans has a turn here: the owner has put them on this list.
#[test]
fn the_scan_of_the_watch_list() {
    let mhz = |n: u32| 146_000_000 + n * 100_000;
    let mut b = listener(9, &[2, 5, 7]);
    // These are for listening only, but for 7.
    write_mine(&mut b.chip.bytes, 7, "Number 7", mhz(7), Some(mhz(7)), (0, 0), 0, 4);
    b.chip.bytes[6 * 32 + 16] = 0xFE;
    write_mine(&mut b.chip.bytes, 12, "Weather", 162_550_000, None, (0, 0), 0, 4);
    write_mine(&mut b.chip.bytes, 13, "Left out", 147_300_000, None, (0, 0), 0, 0);
    for n in [12, 13] {
        b.chip.bytes[(n - 1) * 32 + 16] = 0xFE;
    }
    b.ui.settle(&mut b.chip);
    assert_eq!(listed(&b), [2, 5, 7, 12, 13]);
    b.keys("aa");
    assert_eq!(b.ui.screen, Screen::Scan);
    b.check(&SILENCE);
    let t = turns(&rounds(&mut b, 3_000, &SILENCE));
    let round = [mhz(2), mhz(5), mhz(7), 147_300_000];
    let from = round.iter().position(|&hz| hz == t[0]).unwrap();
    assert!(t.len() > 20 && t.iter().enumerate().all(|(i, &hz)| hz == round[(from + i) % 4]), "{t:?}");
    // Somebody talks: it stays there and says who that is, and the talk button answers them.
    while b.ui.tuning().hears != mhz(5) {
        b.wait(10, &SILENCE);
    }
    assert!(rounds(&mut b, 4_000, &SPEECH).iter().all(|&hz| hz == mhz(5)));
    b.check(&SPEECH);
    assert_eq!((b.ui.on(), b.at()), (Place { group: Group::Mine, n: 5 }, (Group::Mine, 1)));
    assert!(b.heard(Place { group: Group::Mine, n: 5 }).is_some());
    // Two seconds later it goes on, and red leads back to the channel from before.
    b.wait(2_100, &SILENCE);
    assert!(turns(&rounds(&mut b, 1_000, &SILENCE)).len() > 6);
    b.keys("x");
    assert_eq!((b.ui.screen, b.at(), b.ui.here.hears), (Screen::Channel, (Group::Mine, 1), mhz(1)));
    // The star leaves one out, until the list changes. Then the lines have other numbers.
    b.keys("aa");
    while b.ui.tuning().hears != mhz(2) {
        b.wait(10, &SILENCE);
    }
    b.keys("*");
    assert!(!turns(&rounds(&mut b, 2_000, &SILENCE)).contains(&mhz(2)));
    // Blue again leads to the list, and once more to the scan.
    b.keys("a");
    assert!(b.ui.is_small() && b.ui.here.hears == mhz(1));
    b.check(&SILENCE);
    b.keys("a");
    assert!(!turns(&rounds(&mut b, 2_000, &SILENCE)).contains(&mhz(2)));
    b.keys("a");
    b.hold(Key::Ab);
    b.keys("aa");
    let t = turns(&rounds(&mut b, 3_000, &SILENCE));
    assert!([1, 2, 5, 7].iter().all(|&n| t.contains(&mhz(n))) && listed(&b).len() == 6, "{t:?}");
    // The button while somebody talks there.
    while b.ui.tuning().hears != mhz(7) {
        b.wait(10, &SILENCE);
    }
    b.wait(500, &SPEECH);
    b.ui.kept.owner = EVERYTHING;
    b.talk(true);
    assert_eq!((b.ui.permit().map(|p| p.hz()), b.at()), (Some(mhz(7)), (Group::Mine, 7)), "{:?}", b.ui.notice());
    b.talk(false);
    // The button while it's on its way: nobody means whoever that is just now, so nothing is sent. It leads back to the channel from before, and works there the next time.
    b.wait(3_000, &SILENCE);
    for keys in ["aa", "o"] {
        b.keys(keys);
        if keys == "o" {
            b.hold(Key::Up);
        }
        b.wait(330, &SILENCE);
        assert_eq!(b.ui.screen, Screen::Scan);
        let at = b.at();
        b.talk(true);
        assert_eq!((b.ui.permit().is_none(), b.ui.screen, b.at()), (true, Screen::Channel, at));
        b.talk(false);
        b.check(&SILENCE);
        b.talk(true);
        assert!(b.ui.permit().is_some());
        b.talk(false);
    }
    // In any scan that has stopped on somebody, holding blue puts them on the list. On its way it does nothing: that would be anybody.
    let mut b = listener(9, &[]);
    b.hold(Key::Up);
    b.wait(30, &SILENCE);
    b.hold(Key::Ab);
    assert!(b.ui.screen == Screen::Scan && listed(&b).is_empty());
    while b.ui.tuning().hears != mhz(6) {
        b.wait(10, &SILENCE);
    }
    b.wait(500, &SPEECH);
    b.hold(Key::Ab);
    assert_eq!((b.ui.notice(), listed(&b), b.at()), (Some(Notice::Watched(1)), vec![6], (Group::Mine, 6)));
    // With nobody on the list there's nothing to scan.
    b.keys("xa");
    b.hold(Key::Ab);
    assert!(listed(&b).is_empty() && b.ui.is_small());
    b.check(&SILENCE);
    b.keys("a");
    assert!(b.ui.is_small());
}

/// "Mine" opens as a list: those of the watch list first, with a star, and then all the others. In "My channels", where one sorts them, they stand by their numbers.
#[test]
fn mine_begins_with_the_watch_list() {
    let mut b = listener(9, &[3, 8]);
    b.keys("b15");
    b.wait(WAIT, &SILENCE);
    // It opens at the top, with the first one of the watch list, and that's heard at once. The list of the channel one is on opens there, as everywhere.
    b.keys("b9");
    assert_eq!((b.ui.screen, b.at(), b.ui.pick.n), (Screen::List, (Group::Mine, 3), 3));
    b.check(&SPEECH);
    b.keys("m001");
    b.wait(WAIT, &SILENCE);
    b.keys("#");
    assert_eq!((b.ui.screen, b.at(), b.ui.pick.n), (Screen::List, (Group::Mine, 1), 1));
    b.check(&SPEECH);
    let (many, mut all) = (b.ui.book.mine(), vec![]);
    for _ in 0..many {
        b.check(&SILENCE);
        let n = b.ui.pick.n;
        assert!(n > 9 || b.ui.here.hears == 146_000_000 + n as u32 * 100_000, "it's in the speaker");
        all.push(n);
        b.keys("d");
    }
    // Round and round, and the marked ones are the first two lines.
    let rest = all.len() - 2;
    assert_eq!((&all[..7], &all[rest..]), (&[1, 2, 4, 5, 6, 7, 9][..], &[3, 8][..]));
    assert!(all[..rest].windows(2).all(|w| w[0] < w[1]) && all.len() as u16 == many, "{all:?}");
    b.keys("uuu");
    assert_eq!((b.ui.pick.n, b.ui.line_of()), (all[rest - 1], many - 1));
    // Page by page, and back to the top.
    let mut tops = vec![];
    for _ in 0..3 {
        b.keys("#");
        b.check(&SILENCE);
        tops.push((b.ui.line_of(), b.ui.pick.n));
    }
    assert_eq!(tops, [(0, 3), (4, 4), (8, 9)]);
    // Every channel has one line, and every line one channel.
    for line in 0..many {
        b.ui.pick = b.ui.in_line(line).unwrap();
        assert_eq!(b.ui.line_of(), line);
    }
    assert!(b.ui.in_line(many).is_none());
    // Green stays with this one, red goes back to the one from before, and numbers are still those of the channels.
    b.keys("x#dm");
    assert_eq!((b.ui.screen, b.at()), (Screen::Channel, (Group::Mine, 2)));
    // With nobody on the watch list "Mine" opens where it was left, like every other group.
    let mut b = listener(9, &[]);
    b.keys("uuub1b9");
    assert_eq!((b.ui.screen, b.at()), (Screen::List, (Group::Mine, 4)));
    b.keys("b9");
    b.keys("007");
    b.wait(WAIT, &SILENCE);
    assert_eq!((b.ui.screen, b.at()), (Screen::Channel, (Group::Mine, 7)));
}

/// The orange key opens the apps, and closes them again. Held, it's frequency mode and back.
#[test]
fn the_orange_key() {
    let mut b = beginner();
    b.keys("b15");
    for close in ["e", "x"] {
        b.keys("e");
        assert_eq!((b.ui.screen, b.ui.part, b.ui.row), (Screen::Extra, Part::List, 0));
        b.check(&SILENCE);
        b.keys("dd");
        b.keys(close);
        assert_eq!((b.ui.screen, b.at()), (Screen::Channel, (Group::Family, 5)));
        b.check(&SILENCE);
    }
    // From one of them back to its line in the list. Whatever the first steps had opened before has nothing to do with that.
    b.step(steps::MATCHED);
    b.hold(Key::Exit);
    let calls = (0..).position(|n| Ui::app(n, !0) == Some(Part::Calls)).unwrap();
    b.keys(&format!("e{}m", "d".repeat(calls)));
    assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::Calls));
    b.keys("x");
    assert_eq!((b.ui.screen, b.ui.part, b.ui.row as usize), (Screen::Extra, Part::List, calls));
    b.keys("e");
    // Frequency mode, and back to the channel. In there the key opens the same apps.
    b.hold(Key::Vfo);
    assert_eq!((b.ui.screen, b.at().0), (Screen::Channel, Group::Vfo));
    b.keys("146940");
    assert_eq!(b.ui.here.hears, 146_940_000);
    b.keys("e");
    assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::List));
    b.keys("e");
    b.hold(Key::Vfo);
    assert_eq!(b.at(), (Group::Family, 5));
    // From a list both work as on the channel, and held number keys do, too.
    b.keys("#e");
    assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::List));
    b.keys("e#");
    b.hold(Key::Vfo);
    assert_eq!((b.ui.screen, b.at().0), (Screen::Channel, Group::Vfo));
    b.hold(Key::Vfo);
    b.keys("#");
    b.hold(Key::Digit(6));
    assert_eq!(b.ui.screen, Screen::Settings);
}

/// Red leads back from the weather and from music, and says where to. Nowhere else: whoever presses it once too often to leave a menu must not land on another channel.
#[test]
fn the_red_key_leads_back() {
    let mut b = beginner();
    b.keys("b15");
    b.wait(STAYED, &SILENCE);
    for keys in ["*", "b5", "**"] {
        b.keys(keys);
        b.wait(STAYED, &SILENCE);
        b.check(&SPEECH);
        assert!(b.ui.here.never_quiet());
        b.keys("x");
        assert_eq!((b.ui.screen, b.at()), (Screen::Channel, (Group::Family, 5)), "{keys}");
        b.check(&SILENCE);
        for _ in 0..3 {
            b.keys("x");
            assert_eq!(b.at(), (Group::Family, 5));
        }
        b.wait(STAYED, &SILENCE);
    }
}

/// The small list, full and empty, in every language, with the longest names there are.
#[test]
fn the_small_list_in_every_language() {
    in_every_language(|lang| {
        for marks in [&[][..], &[1], &[1, 2, 3, 4, 5, 6], &[1, 2, 3, 4, 5, 6, 7], &[1, 2, 3, 4, 5, 6, 7, 8]] {
            let mut b = bench(USED);
            for i in 1..=9 {
                write_mine(&mut b.chip.bytes, i, ["WWWWMMMMWWWW", "Number", ""][i as usize % 3], 146_000_000 + i as u32 * 100_000, None, (0, 0), 0, 4);
                if marks.contains(&i) {
                    b.chip.bytes[(i as usize - 1) * 32 + 16] = 0xFE;
                }
            }
            b.ui.settle(&mut b.chip);
            b.ui.speak(lang);
            b.keys("a");
            for _ in 0..=marks.len() {
                b.check(&SILENCE);
                b.check(&SPEECH);
                b.keys("d");
            }
            b.keys("xb9");
            for _ in 0..9 {
                b.check(&SILENCE);
                b.keys("d");
            }
            b.keys("xb14");
            b.wait(WAIT, &SILENCE);
            b.hold(Key::Ab);
            b.check(&SILENCE);
        }
    });
}

#[test]
fn choosing_a_code() {
    let mut b = bench(USED);
    b.keys("5mm");
    assert_eq!(b.ui.screen, Screen::Code);
    // Heard while choosing, kept only with the green key.
    b.keys("12");
    b.wait(WAIT, &SILENCE);
    assert_eq!(b.ui.tuning().tone, codes::tone(12));
    b.keys("u");
    assert_eq!(b.ui.tuning().tone, codes::tone(13));
    b.keys("x");
    assert_eq!((b.ui.screen, b.ui.tuning().tone, b.ui.kept.codes[4]), (Screen::Options, Tone::None, 0));
    // A digit on the line opens it, green keeps what is typed so far.
    b.keys("12m");
    assert_eq!((b.ui.screen, b.ui.tuning().tone, b.ui.kept.codes[4]), (Screen::Channel, codes::tone(12), 12));
    b.keys("u");
    assert_eq!(b.ui.tuning().tone, Tone::None, "the other channels have their own code");
    b.keys("mmd");
    assert_eq!(b.ui.tuning().tone, codes::tone(121), "down from none");
    // The talk button takes it as chosen.
    b.ui.kept.owner.family_talk = true;
    b.talk(true);
    assert_eq!((b.ui.permit().unwrap().tone(), b.ui.kept.codes[5]), (codes::tone(121), 121));
}

/// Digits typed on the channel screen mustn't turn up in a setting.
#[test]
fn half_a_number_is_forgotten() {
    let mut b = bench(USED);
    b.keys("b9m33mmm");
    assert_eq!((b.ui.kept.squelch, b.ui.screen), (3, Screen::Channel));
    b.wait(WAIT, &SILENCE);
    assert_eq!(b.at(), (Group::Mine, 1));
}

#[test]
fn choosing_the_squelch() {
    let mut b = bench(USED);
    b.option(Row::Squelch);
    b.keys("0");
    assert_eq!((b.ui.tuning().squelch, b.ui.kept.squelch), (0, 3));
    b.keys("x");
    assert_eq!(b.ui.tuning().squelch, 3);
    b.keys("m7m");
    assert_eq!((b.ui.tuning().squelch, b.ui.kept.squelch, b.ui.screen), (7, 7, Screen::Channel));
}

/// Every channel is as strong as the rules leave it, until the owner wants more (Kara, 2026-12-27).
#[test]
fn power_as_the_rules_say_or_as_the_owner_does() {
    let mut b = bench(USED);
    // The second line of the options. Where talking is off it says why.
    b.keys("mdm");
    assert_eq!(b.ui.notice(), Some(Notice::NoTalking(Why::FamilyOff)));
    b.keys("xxb2mm");
    assert_eq!(b.ui.notice(), Some(Notice::NoTalking(Why::NeedsHam)));
    b.keys("xxb1");
    b.ui.kept.owner.family_talk = true;
    let power = |b: &mut Bench| {
        b.talk(true);
        let p = b.ui.permit().unwrap().power();
        b.talk(false);
        p
    };
    let to = |b: &mut Bench, n: u16| {
        b.ui.tune(Place { group: Group::Family, n }, &mut b.chip);
        power(b)
    };
    // Without a license everything is low, with one it's as 47 CFR 95.1767 has it.
    assert!((1..=22).all(|n| to(&mut b, n) == Power::Low));
    b.ui.kept.owner.gmrs = true;
    for n in 1..=30 {
        assert_eq!(to(&mut b, n), match n { 1..=7 => Power::Mid, 8..=14 => Power::Low, _ => Power::High }, "{n}");
    }
    // Over that to high, on this channel only, and the radio says once that it's more than the rules allow. Then lower again.
    let press = |b: &mut Bench| {
        b.keys("mdm");
        b.check(&SILENCE);
        let said = b.ui.notice();
        b.keys("xx");
        (power(b), said)
    };
    to(&mut b, 8);
    assert_eq!(press(&mut b), (Power::High, Some(Notice::Loud)));
    b.keys("m");
    b.check(&SILENCE);
    b.keys("x");
    assert_eq!((to(&mut b, 9), to(&mut b, 7), to(&mut b, 8)), (Power::Low, Power::Mid, Power::High));
    // It's still like that when the radio is turned on again.
    let again = Ui::start(Kept::read(&b.ui.kept.write()), &mut b.chip);
    assert_eq!((again.kept, again.here.power), (b.ui.kept, Power::Full));
    assert_eq!(press(&mut b), (Power::Low, None));
    to(&mut b, 5);
    let round = [(Power::High, Some(Notice::Loud)), (Power::Low, None), (Power::Mid, None), (Power::High, Some(Notice::Loud)), (Power::Low, None)];
    assert_eq!(round.map(|_| press(&mut b)), round);
    // Where the rules leave everything there's nothing to say about it. Through a repeater it's the same channel.
    b.ui.kept.power[0] = Power::High;
    to(&mut b, 16);
    let round = [(Power::Low, None), (Power::Mid, None), (Power::High, None)];
    assert_eq!(round.map(|_| press(&mut b)), round);
    b.ui.kept.owner.gmrs = false;
    assert_eq!((to(&mut b, 16), press(&mut b)), (Power::Low, (Power::High, Some(Notice::Loud))));
    b.ui.kept.owner.gmrs = true;
    assert_eq!((b.ui.kept.loud, to(&mut b, 24), b.ui.here.power), (1 << 15, Power::High, Power::Full));
    // The same by hand, for this frequency.
    b.keys("o462562");
    assert_eq!(power(&mut b), Power::Mid);
    b.ui.change(Row::Power, &mut b.chip);
    assert_eq!((b.ui.notice(), b.ui.kept.vfo.power), (Some(Notice::Loud), Power::Full));
    b.keys("x");
    assert_eq!(power(&mut b), Power::High);
    b.keys("467562");
    assert_eq!((power(&mut b), b.ui.kept.vfo.power), (Power::Low, Power::High));
}

/// The old way of asking, still true.
#[test]
fn power_goes_round() {
    let mut b = bench(Kept { power: [Power::Low, Power::High], ..USED });
    b.ui.kept.owner.family_talk = true;
    b.ui.kept.owner.gmrs = true;
    let power = |b: &mut Bench| {
        b.talk(true);
        let p = b.ui.permit().unwrap().power();
        b.talk(false);
        p
    };
    // Channel 1: up to medium. Channel 15: up to high. Channel 8: always low.
    b.keys("mdm");
    assert_eq!(power(&mut b), Power::Mid);
    b.ui.kept.power[0] = Power::Low;
    b.keys("15");
    for p in [Power::Mid, Power::High, Power::Low, Power::Mid, Power::High] {
        b.keys("mdm");
        assert_eq!(power(&mut b), p);
    }
    b.keys("8");
    assert_eq!(power(&mut b), Power::Low);
    b.keys("1");
    b.wait(WAIT, &SILENCE);
    assert_eq!(power(&mut b), Power::Mid);
}

// --- talking ---

#[test]
fn talking_is_off_until_the_owner_says_so() {
    for k in 0..4 {
        for n in 1..=22 {
            let mut b = bench(Kept { owner: Owner { gmrs: k & 1 != 0, ham: k & 2 != 0, ..Owner::NEW }, ..USED });
            b.ui.tune(Place { group: Group::Family, n }, &mut b.chip);
            b.talk(true);
            assert_eq!((b.ui.permit(), b.ui.notice()), (None, Some(Notice::NoTalking(Why::FamilyOff))));
            b.talk(false);
            // Green opens the question, red leads back without a change.
            b.keys("m");
            assert_eq!(b.ui.screen, Screen::FamilyTalk);
            b.keys("x");
            assert!(!b.ui.kept.owner.family_talk && b.ui.screen == Screen::Channel);
            b.talk(true);
            b.talk(false);
            b.keys("mm");
            b.talk(true);
            assert_eq!(b.ui.permit().map(|p| p.hz()), Some(family::talks(n as u8)));
            b.talk(false);
            assert_eq!((b.ui.permit(), b.ui.screen), (None, Screen::Channel));
        }
    }
}

#[test]
fn a_ham_ticks_the_license_once() {
    let mut b = bench(USED);
    b.keys("b2");
    b.talk(true);
    assert_eq!(b.ui.notice(), Some(Notice::NoTalking(Why::NeedsHam)));
    b.talk(false);
    b.keys("mdmx");
    b.talk(true);
    let p = b.ui.permit().unwrap();
    assert_eq!((p.hz(), p.wide(), p.power(), p.tone()), (146_520_000, true, Power::High, Tone::None));
    b.talk(false);
    // Through a repeater of their own: 5 MHz lower, with its tone.
    b.keys("b9m");
    b.talk(true);
    let p = b.ui.permit().unwrap();
    assert_eq!((p.hz(), p.tone()), (443_375_000, Tone::Ctcss(770)));
    b.talk(false);
    b.keys("7");
    b.wait(WAIT, &SILENCE);
    b.talk(true);
    assert_eq!((b.ui.permit(), b.ui.notice()), (None, Some(Notice::NoTalking(Why::OnlyListening(Use::Other)))));
}

#[test]
fn losing_the_license_leaves_the_repeater() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    b.keys("25");
    assert_eq!((b.at().1, b.ui.tuning().hears), (25, 462_600_000));
    b.keys("mdddmmx");
    assert_eq!((b.at(), b.ui.kept.owner.gmrs, b.ui.tuning().hears), ((Group::Family, 1), false, family::hears(1)));
}

#[test]
fn a_transmission_ends_after_two_minutes() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    b.talk(true);
    b.wait(b.ui.limit() - 1, &SILENCE);
    assert!(b.ui.permit().is_some());
    b.wait(1, &SILENCE);
    assert_eq!((b.ui.permit(), b.ui.notice()), (None, Some(Notice::TimesUp)));
    // Holding on doesn't help, nor does a key.
    b.wait(600_000, &SILENCE);
    assert_eq!((b.ui.permit(), b.ui.notice()), (None, Some(Notice::TimesUp)));
    b.keys("5");
    assert_eq!(b.ui.permit(), None);
    b.talk(false);
    b.talk(true);
    assert!(b.ui.permit().is_some());
}

#[test]
fn not_with_an_empty_battery() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    b.ui.talk(true, &Status { flat: true, ..SILENCE }, &mut b.chip);
    assert_eq!((b.ui.permit(), b.ui.notice()), (None, Some(Notice::Flat)));
}

#[test]
fn keys_do_nothing_while_talking() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    b.talk(true);
    let (was, before) = (b.ui.permit(), b.ui.kept);
    b.keys("u5mbxa12");
    b.hold(Key::Exit);
    assert!(b.ui.permit() == was && b.ui.kept == before);
}

#[test]
fn it_explains_and_goes_back() {
    let mut b = bench(USED);
    b.talk(true);
    b.wait(60_000, &SILENCE);
    assert!(b.ui.notice().is_some(), "stays while the button is down");
    b.talk(false);
    b.wait(OFFER, &SILENCE);
    assert_eq!(b.ui.screen, Screen::Channel);
}

// --- memory ---

/// Waiting for a second digit ends in the middle of a voice: it was on the old channel.
#[test]
fn heard_belongs_to_the_channel_it_was_heard_on() {
    let mut b = bench(USED);
    b.keys("71");
    b.wait(WAIT, &SPEECH);
    assert_eq!(b.at().1, 1);
    assert!(b.heard(Place { group: Group::Family, n: 7 }).is_some() && b.heard(Place { group: Group::Family, n: 1 }).is_none());
    // Counts up, and the picture with it.
    for _ in 0..130 {
        b.wait(60_000, &SILENCE);
        b.check(&SILENCE);
    }
}

#[test]
fn the_latest_calls_are_remembered() {
    let new = || Heard { list: [(0, 0); 32], spent: 0 };
    let long = |h: &Heard| h.list[0].1 & LONG;
    // Sixty channels, a minute each: the last ones are left, the newest first.
    let mut h = new();
    for i in 1..=60 {
        for s in 0..10 {
            h.mark(i, i * 60_000 + 5_000 + s * 1_000, 1_000);
        }
        assert_eq!((h.list[0].0, long(&h)), (i, 10));
    }
    let now = 61 * 60_000 + 30_000;
    for i in 1..=60 {
        assert_eq!(h.ago(i, now), (i > 28).then_some(61 - i), "{i}");
    }
    // A pause doesn't end a call, not even if somebody talks on another channel meanwhile. After half a minute it's a new one.
    let mut h = new();
    let mut now = 100_000;
    for what in [5, 5, 7, 5, 7, 7, 5] {
        for _ in 0..40 {
            now += 100;
            h.mark(what, now, 100);
        }
        now += 6_000;
    }
    assert_eq!((h.list[0].0, long(&h), h.list[1].0, h.list[1].1 & LONG, h.list[2].0), (5, 16, 7, 12, 0));
    now += BREAK;
    h.mark(5, now, 10);
    assert_eq!((h.list[0].0, long(&h), h.list[1].0, h.list[1].1 & LONG, h.list[2].0), (5, 0, 5, 16, 7));
    // One channel that talks all day doesn't push the others out.
    let mut h = new();
    for i in 1..=20 {
        h.mark(i, i * 100_000, 10);
    }
    for i in 0..100 {
        h.mark(99, 3_000_000 + i * 100_000, 10);
    }
    let there: Vec<u32> = h.list.iter().map(|e| e.0).collect();
    assert!(there.starts_with(&[99; 11]) && there[11..] == (0..=20).rev().collect::<Vec<u32>>(), "{there:?}");
    // Somebody who never stops: the length ends at an hour and some, and the time stays right.
    let mut h = new();
    for i in 1..=9_000 {
        h.mark(8, i * 1_000, 1_000);
    }
    assert_eq!((long(&h), h.ago(8, 9_000_000 + 120_000), h.list[1].0), (LONG, Some(2), 0));
}

#[test]
fn it_starts_where_it_stopped() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    for keys in ["17", "b2u", "b3uuu", "b9mu", "b125"] {
        b.keys(keys);
        b.wait(WAIT, &SILENCE);
        let again = Ui::start(Kept::read(&b.ui.kept.write()), &mut b.chip);
        assert_eq!((again.kept, again.tuning()), (b.ui.kept, b.ui.tuning()), "{keys}");
    }
    // The channel isn't there any more: family channel 1, which always is.
    b.keys("b9m");
    let kept = b.ui.kept;
    let mut blank = Chip::blank();
    assert_eq!((Ui::start(kept, &mut blank).kept.here(), Ui::start(kept, &mut blank).tuning().hears), (Place::FIRST, family::hears(1)));
    let gone = Kept { owner: Owner::NEW, group: Group::Family, at: [30, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1], ..kept };
    assert_eq!(Ui::start(gone, &mut blank).kept.here(), Place::FIRST);
}

// --- where you are ---

/// The first start: a family radio is two questions away from use.
#[test]
fn the_first_questions_for_a_family() {
    let mut b = bench(Kept::NEW);
    assert_eq!((b.ui.screen, b.ui.asking), (Screen::Uses, true), "a key ends the animation, then it asks");
    b.check(&SILENCE);
    b.keys("b");
    assert_eq!(b.ui.screen, Screen::Zip, "the weather and FM stations need a place, and those are for everybody");
    b.keys("m");
    assert_eq!(b.ui.screen, Screen::Licenses);
    b.keys("b");
    assert_eq!((b.ui.screen, b.at(), b.ui.asking, b.ui.kept.set_up), (Screen::Channel, (Group::Family, 1), false, true));
    assert_eq!(b.ui.kept.owner, Owner::NEW);
    // What a ham does is out of sight. Listening is for everybody.
    b.keys("b");
    let (groups, n) = b.ui.groups();
    use Group::*;
    assert_eq!(groups[..n], [Family, Weather, Aircraft, Music, Boats, Trains, Emergency, Mine, Caught]);
    // The FM stations come with a ZIP code: choosing them leads there.
    b.keys("ddm");
    assert_eq!(b.at().0, Aircraft);
    b.keys("bdm");
    assert_eq!((b.ui.screen, b.at().0), (Screen::Places, Aircraft));
    b.keys("x");
    // It asks only once.
    let mut again = Ui::start(Kept::read(&b.ui.kept.write()), &mut b.chip);
    again.key(Key::Exit, Press::Tap, &mut b.chip);
    assert_eq!(again.screen, Screen::Channel);
}

#[test]
fn the_first_questions_for_a_ham() {
    let mut b = bench(Kept::NEW);
    // Not family, but ham radio and listening.
    b.keys("mdmdmb");
    assert_eq!(b.ui.screen, Screen::Zip);
    for d in "98101".chars() {
        assert_eq!(b.ui.zip, None);
        b.keys(&d.to_string());
        b.check(&SILENCE);
    }
    assert_eq!(b.ui.zip.map(|z| (z.code, z.state)), Some((98101, *b"WA")));
    b.keys("m");
    assert_eq!(b.ui.screen, Screen::Found);
    b.check(&SILENCE);
    // Not there? Red goes back to the code, which can be changed.
    b.keys("xx");
    assert_eq!((b.ui.screen, b.ui.digits, b.ui.code), (Screen::Zip, 4, 9810));
    b.keys("1mm");
    assert_eq!((b.ui.screen, b.ui.row), (Screen::Licenses, 1), "ham is the line that matters");
    b.keys("mb");
    // A ham has a call sign. Red goes back to the licenses, as everywhere here.
    assert_eq!((b.ui.screen, b.ui.part, b.ui.value), (Screen::Extra, Part::Asks, asks::CALL));
    b.check(&SILENCE);
    b.keys("x");
    assert_eq!((b.ui.screen, b.ui.row, b.ui.kept.set_up), (Screen::Licenses, 1, false));
    b.check(&SILENCE);
    b.keys("b");
    b.write("KJ7XQZ");
    b.check(&SILENCE);
    b.keys("m");
    assert_eq!((b.ui.screen, b.at(), b.ui.kept.owner), (Screen::Channel, (Group::Ham, 4), Owner { ham: true, ..Owner::NEW }), "the nearest repeater");
    assert_eq!(b.call(), Some("KJ7XQZ".into()));
    assert!(b.ui.here.near.is_some() && b.ui.here.call[0] != b' ');
    // And it can talk to it right away.
    b.talk(true);
    let p = b.ui.permit().unwrap();
    assert!(p.hz() != b.ui.here.hears && p.tone() == b.ui.here.sends);
}

/// The call sign in the settings: put in, changed, corrected, taken out, and left as it is.
#[test]
fn my_call_sign() {
    let mut b = bench(Kept { owner: EVERYTHING, group: Group::Ham, ..USED });
    assert_eq!(b.call(), None);
    let ask = |b: &mut Bench| {
        b.hold(Key::Exit);
        b.hold(Key::Menu);
        let (rows, n) = b.ui.rows();
        b.keys(&"d".repeat(rows[..n as usize].iter().position(|&r| r == Row::Call).expect("no line for it")));
        b.keys("m");
        assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::Asks));
        b.check(&SILENCE);
    };
    ask(&mut b);
    b.write("KJ7XQZ");
    b.check(&SILENCE);
    b.keys("m");
    // Back at its line in the settings.
    assert_eq!((b.ui.screen, b.ui.rows().0[b.ui.row as usize], b.call()), (Screen::Settings, Row::Call, Some("KJ7XQZ".into())));
    b.check(&SILENCE);
    // It stands there the next time, and red leaves it alone.
    ask(&mut b);
    b.keys("x");
    assert_eq!((b.ui.screen, b.call()), (Screen::Settings, Some("KJ7XQZ".into())));
    // Lime takes the last letter away, and whoever just begins to type means another one.
    ask(&mut b);
    b.keys("b");
    b.write("X");
    b.keys("m");
    assert_eq!(b.call(), Some("KJ7XQX".into()));
    ask(&mut b);
    b.write("N7XYZ");
    b.check(&SILENCE);
    b.keys("m");
    assert_eq!(b.call(), Some("N7XYZ".into()));
    // Whether texts on family channels are all right stays as it was.
    let flag = b.chip.bytes[super::texts::OWNER as usize + 1];
    ask(&mut b);
    b.keys("bbbbbm");
    assert_eq!((b.call(), b.chip.bytes[super::texts::OWNER as usize + 1]), (None, flag), "none any more");
    assert!(!asks::known(&mut b.chip));
}

/// The settings are older than this version, and somebody has the license: it asks once, when the radio is turned on, whatever the answer is.
#[test]
fn a_ham_is_asked_once() {
    for (kept, asks_) in [(Kept { owner: EVERYTHING, group: Group::Ham, ..USED }, true), (USED, false)] {
        for answer in ["m", "x"] {
            let mut b = bench(USED);
            b.ui.kept = kept;
            for start in 0..3 {
                let mut again = Ui::start(b.ui.kept, &mut b.chip);
                again.settle(&mut b.chip);
                assert_eq!(again.screen, Screen::Start);
                again.tick(start::RUN + start::STAY, &SILENCE, &mut b.chip);
                b.ui = again;
                b.p = Picture::new();
                assert_eq!(b.ui.screen == Screen::Extra && b.ui.part == Part::Asks && b.ui.value == asks::CALL, asks_ && start == 0, "start {start}");
                if b.ui.screen == Screen::Extra {
                    b.check(&SILENCE);
                    b.keys(answer);
                }
                assert_eq!(b.ui.screen, Screen::Channel);
                b.check(&SILENCE);
            }
        }
    }
}

/// Whose radio it is stands under its name when it's turned on.
#[test]
fn the_call_sign_when_it_starts() {
    let rows = |call: &str| {
        let mut b = bench(Kept { owner: EVERYTHING, group: Group::Ham, ..USED });
        if !call.is_empty() {
            b.sign(call);
        }
        let mut ui = Ui::start(b.ui.kept, &mut b.chip);
        for _ in 0..30 {
            ui.draw(&mut b.p, &SILENCE, &mut b.chip);
            ui.tick(33, &SILENCE, &mut b.chip);
        }
        assert_eq!(ui.screen, Screen::Start);
        (90..H).filter(|&y| (0..W).any(|x| b.p.at(x, y) != crate::paint::PAPER)).count()
    };
    assert_eq!(rows(""), 0);
    assert!((9..16).contains(&rows("KJ7XQZ")));
}

/// The first start of a version that asks hams for their call sign. Whoever presses a key while the name is still on the screen hasn't seen the question yet, so that's no answer to it.
#[test]
fn a_key_before_the_question() {
    for key in [Key::Exit, Key::Menu, Key::Digit(5), Key::Band, Key::Hash, Key::Side1, Key::Star] {
        let mut b = bench(Kept { owner: EVERYTHING, group: Group::Ham, ..USED });
        // As it comes from an older version.
        b.chip.bytes[super::texts::OWNER as usize..][..4096].fill(0xFF);
        b.ui = Ui::start(b.ui.kept, &mut b.chip);
        b.wait(300, &SILENCE);
        assert_eq!(b.ui.screen, Screen::Start);
        b.tap(key);
        assert_eq!((b.ui.screen, b.ui.part, b.ui.value), (Screen::Extra, Part::Asks, asks::CALL), "{key:?}");
        assert!(b.chip.bytes[super::texts::OWNER as usize..][..64].iter().all(|&x| x == 0xFF), "{key:?} was an answer");
        b.check(&SILENCE);
        // And then it's asked properly: a call sign, or none.
        if key == Key::Exit {
            b.keys("x");
            assert_eq!(b.call(), None);
        } else {
            b.write("KJ7XQZ");
            b.keys("m");
            assert_eq!(b.call(), Some("KJ7XQZ".into()), "{key:?} got into it");
        }
        assert_eq!(b.ui.screen, Screen::Channel);
        // Once.
        b.ui = Ui::start(b.ui.kept, &mut b.chip);
        b.wait(300, &SILENCE);
        b.tap(key);
        assert!(b.ui.screen != Screen::Extra, "it asks again");
    }
}

/// Hams say their call sign every ten minutes. Whoever has told the radio theirs hears that in time, and only while they talk to somebody.
#[test]
fn ten_minutes_of_talking() {
    let mut b = bench(Kept { owner: EVERYTHING, group: Group::Ham, ..USED });
    b.ui.settle(&mut b.chip);
    let over = |b: &mut Bench, seconds: u32| {
        b.talk(true);
        assert_eq!(b.ui.screen, Screen::Talking);
        for _ in 0..seconds {
            b.wait(1_000, &SILENCE);
        }
        b.talk(false);
        let said = b.ui.notice() == Some(Notice::CallSign);
        b.check(&SILENCE);
        said
    };
    // Nobody has told it any call sign.
    for _ in 0..30 {
        assert!(!over(&mut b, 30));
        b.wait(30_000, &SPEECH);
    }
    b.sign("KJ7XQZ");
    b.wait(TEN, &SILENCE);
    for round in 0..3 {
        // A minute for each turn: after nine and a half of them it says so.
        for n in 1.. {
            if over(&mut b, 30) {
                assert_eq!(n, if round == 0 { 11 } else { 10 }, "round {round}");
                break;
            }
            assert!(n < 12, "it forgot");
            b.wait(30_000, &SPEECH);
        }
        assert_eq!(b.ui.screen, Screen::Notice);
        b.wait(OFFER - 1, &SILENCE);
        assert_eq!(b.ui.screen, Screen::Notice);
        b.wait(1, &SILENCE);
        assert_eq!(b.ui.screen, Screen::Channel);
        b.wait(24_000, &SPEECH);
    }
    // A word now and then isn't a conversation.
    for _ in 0..5 {
        b.wait(TEN + 1_000, &SILENCE);
        assert!(!over(&mut b, 5));
    }
    // On family channels nobody has a ham call sign.
    b.ui.tune(Place { group: Group::Family, n: 3 }, &mut b.chip);
    for _ in 0..15 {
        assert!(!over(&mut b, 30));
        b.wait(30_000, &SPEECH);
    }
}

#[test]
fn the_first_questions_can_be_skipped() {
    // All of them, by holding the red key.
    let mut b = bench(Kept::NEW);
    b.keys("dmb9m8");
    b.hold(Key::Exit);
    assert_eq!((b.ui.screen, b.at(), b.ui.kept.set_up), (Screen::Channel, (Group::Family, 1), true));
    // Or only the place.
    let mut b = bench(Kept::NEW);
    b.keys("mddmbm");
    assert_eq!((b.ui.screen, b.at(), b.ui.kept.zip()), (Screen::Channel, (Group::Weather, 1), None));
    assert_eq!(b.ui.here.name, Name::Word(Word::Weather, 1));
    // The talk button works in the middle of it, and the questions come back at the next start.
    let mut b = bench(Kept::NEW);
    b.talk(true);
    assert_eq!(b.ui.notice(), Some(Notice::NoTalking(Why::FamilyOff)));
    b.talk(false);
    b.wait(OFFER, &SILENCE);
    assert_eq!((b.ui.screen, b.ui.kept.set_up), (Screen::Channel, false));
}

/// Without lists it doesn't ask for a ZIP code it can't look up.
#[test]
fn the_first_questions_without_lists() {
    let mut chip = Chip::blank();
    let mut ui = Ui::start(Kept::NEW, &mut chip);
    ui.settle(&mut chip);
    for k in [Key::Exit, Key::Down, Key::Menu, Key::Band] {
        ui.key(k, Press::Tap, &mut chip);
    }
    assert_eq!(ui.screen, Screen::Licenses);
    ui.key(Key::Band, Press::Tap, &mut chip);
    ui.key(Key::Band, Press::Hold, &mut chip);
    assert_eq!(ui.notice(), Some(Notice::NoLists));
}

#[test]
fn typing_a_zip_code() {
    let mut b = bench(Kept { set_up: false, uses: Uses::ALL, ..USED });
    b.keys("b60601");
    assert_eq!((b.ui.zip, b.ui.screen), (None, Screen::Zip), "not on this small list");
    b.keys("m");
    assert_eq!(b.ui.screen, Screen::Zip, "green does nothing with it");
    b.check(&SILENCE);
    // A sixth digit begins anew. 98399 isn't a place: the nearest number is.
    b.keys("98399");
    b.check(&SILENCE);
    assert!(b.ui.zip.is_some_and(|z| z.code != 98399 && z.code / 100 == 983));
    b.keys("m");
    assert_eq!((b.ui.screen, b.ui.kept.zip()), (Screen::Found, Some(98399)));
    b.keys("xxxxxxx");
    assert_eq!(b.ui.screen, Screen::Uses, "red deletes, then leads back");
}

#[test]
fn places() {
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], ..USED });
    b.keys("b2#dddddm");
    let far = b.at();
    b.hold(Key::Band);
    assert_eq!((b.ui.screen, b.ui.row), (Screen::Places, 0));
    b.check(&SILENCE);
    // Work has no ZIP code yet: green asks for it.
    b.keys("dm");
    assert_eq!((b.ui.screen, b.ui.slot, b.ui.digits), (Screen::Zip, 1, 0));
    b.keys("98040m");
    b.check(&SILENCE);
    assert_eq!((b.ui.screen, b.ui.kept.place, b.ui.kept.zips[1]), (Screen::Found, 1, 98040));
    b.keys("m");
    assert_eq!((b.at(), b.ui.screen), ((Group::Ham, 4), Screen::Channel), "the numbers mean other stations now, so it opens at the nearest");
    let there = b.ui.here;
    // Back home.
    b.hold(Key::Band);
    b.keys("umm");
    assert_eq!((b.ui.kept.place, b.at()), (0, (Group::Ham, 4)));
    assert!(b.ui.here != there && far.1 > 4);
    // Typing over a place changes it.
    b.hold(Key::Band);
    b.keys("dddd9");
    assert_eq!((b.ui.screen, b.ui.slot, b.ui.code), (Screen::Zip, 4, 9));
}

#[test]
fn the_list_lets_you_hear_what_you_choose() {
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], owner: EVERYTHING, ..USED });
    b.keys("b2#");
    assert_eq!((b.ui.screen, b.ui.rank), (Screen::List, 0));
    let count = b.ui.book.last(Group::Ham, true);
    for i in 0..count {
        b.check(&SILENCE);
        let p = Place { group: Group::Ham, n: i + 1 };
        assert_eq!(b.ui.tuning().hears, b.ui.book.at(&mut b.chip, p, &b.ui.kept).unwrap().hears);
        assert_eq!(b.at().1, 1, "still only looking");
        b.keys("d");
    }
    assert_eq!(b.ui.rank, 0, "round and round");
    // What's heard counts for the station it's heard on.
    b.keys("ddd");
    b.wait(10, &SPEECH);
    b.check(&SPEECH);
    assert!(b.heard(Place { group: Group::Ham, n: 4 }).is_some() && b.heard(Place { group: Group::Ham, n: 1 }).is_none());
    // Red forgets the choice, green takes it, and so does the talk button.
    b.keys("x");
    assert_eq!((b.at().1, b.ui.tuning().hears), (1, 146_520_000));
    b.keys("#uum");
    assert_eq!(b.at().1, count - 1);
    b.keys("#u");
    b.talk(true);
    assert_eq!((b.at().1, b.ui.permit().map(|p| p.hz())), (count - 2, Some(b.ui.here.talks).filter(|&t| t != 0)));
    b.talk(false);
    // # again turns a page, and from the last one goes to the top.
    b.keys("b1#");
    let mut pages = Vec::new();
    for _ in 0..9 {
        pages.push(b.ui.rank);
        b.keys("#");
    }
    assert_eq!(pages, [0, 4, 8, 12, 16, 20, 24, 28, 0]);
    // The owner's own channels, with their gaps.
    b.keys("xb9m#ddd");
    b.check(&SILENCE);
    assert_eq!((b.ui.pick.n, b.ui.rank), (1_000, 3));
    // A number goes straight to a channel, as everywhere.
    b.keys("b19");
    assert_eq!((b.ui.screen, b.at()), (Screen::Channel, (Group::Family, 9)));
}

#[test]
fn the_star_finds_the_weather() {
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], ..USED });
    let mut heard = Vec::new();
    for _ in 0..b.ui.book.weather() {
        b.keys("*");
        assert!(b.ui.here.what == Some(Word::Forecast) && b.at().0 == Group::Weather);
        heard.push(b.ui.tuning().hears);
    }
    b.keys("*");
    assert_eq!(b.ui.tuning().hears, heard[0], "round and round");
    b.keys("a");
    assert_eq!(b.at().0, Group::Weather);
    // Without a place: the seven weather channels.
    let mut b = bench(USED);
    b.keys("**");
    assert_eq!((b.ui.tuning().hears, b.ui.book.weather()), (162_400_000, 7));
}

#[test]
fn aircraft_say_what_they_are() {
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], ..USED });
    b.keys("b4");
    let mut kinds = Vec::new();
    for _ in 0..b.ui.book.last(Group::Aircraft, false) {
        if b.ui.here.am && b.ui.here.near.is_some() {
            kinds.push(b.ui.here.what.unwrap());
        }
        b.keys("u");
    }
    assert!([Word::Tower, Word::Traffic, Word::Approach, Word::AirWeather].iter().all(|k| kinds.contains(k)), "{kinds:?}, {:?}", Air::Tower);
}

// --- every day ---

#[test]
fn dialing_a_frequency() {
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], owner: EVERYTHING, ..USED });
    b.keys("7o");
    assert_eq!((b.at().0, b.ui.tuning().hears), (Group::Vfo, 146_520_000));
    for d in "1469".chars() {
        b.keys(&d.to_string());
        b.check(&SILENCE);
    }
    assert_eq!(b.ui.tuning().hears, 146_520_000, "not before it's finished");
    b.keys("60");
    b.check(&SPEECH);
    // The lists know that repeater: shift, tone and name are there.
    let v = b.ui.kept.vfo;
    assert_eq!((v.hz, v.shift, codes::sorted(v.tone), b.ui.here.name), (146_960_000, Shift::Down, Tone::Ctcss(1035), Name::Own(*b"Seattle         ")));
    b.talk(true);
    let p = b.ui.permit().unwrap();
    assert_eq!((p.hz(), p.tone(), p.wide(), p.power()), (146_360_000, Tone::Ctcss(1035), true, Power::High));
    b.talk(false);
    // One it doesn't know gets the usual shift of the band, and no tone.
    b.keys("147330");
    assert_eq!((b.ui.kept.vfo.shift, b.ui.kept.vfo.tone, b.ui.here.talks), (Shift::Up, 0, 147_930_000));
    // A family channel has half a kilohertz at its end, is narrow, and keeps the rules of family radio.
    b.keys("462562");
    assert_eq!((b.ui.tuning().hears, b.ui.tuning().wide), (462_562_500, false));
    b.talk(true);
    assert_eq!(b.ui.permit().map(|p| (p.hz(), p.wide(), p.power())), Some((462_562_500, false, Power::Mid)));
    b.talk(false);
    b.keys("120100");
    assert!(b.ui.tuning().am);
    b.talk(true);
    assert_eq!(b.ui.notice(), Some(Notice::NoTalking(Why::OnlyListening(Use::Aircraft))));
    b.talk(false);
    // Breaking off: zeros after the megahertz, or nothing at all.
    b.keys("x1465");
    b.wait(2_000, &SILENCE);
    assert_eq!(b.ui.tuning().hears, 146_500_000);
    b.keys("15");
    b.wait(2_000, &SILENCE);
    b.keys("999999000001");
    assert_eq!(b.ui.tuning().hears, 146_500_000, "out of reach");
    // The arrows go along the grid of the step, and around the ends.
    b.keys("u");
    assert_eq!(b.ui.tuning().hears, 146_505_000);
    b.ui.kept.vfo.step = 7;
    b.keys("ud");
    assert_eq!(b.ui.tuning().hears, 146_500_000);
    b.ui.kept.vfo.hz = LOWEST;
    b.keys("d");
    assert_eq!(b.ui.tuning().hears, HIGHEST);
    b.keys("u");
    assert_eq!(b.ui.tuning().hears, LOWEST);
    // Orange again: back where it was.
    b.keys("o");
    assert_eq!(b.at(), (Group::Family, 7));
}

/// 800 and 900 megahertz, where the radio only listens. What belongs to cell phones isn't there, nor what the chip can't hear, whichever way one tries to get to it.
#[test]
fn above_620_megahertz() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    b.keys("7o");
    for (typed, hz) in [("851012", 851_012_500), ("851025", 851_025_000), ("868987", 868_987_500), ("935012", 935_012_500), ("960000", 960_000_000)] {
        b.keys(typed);
        let t = b.ui.tuning();
        assert_eq!((t.hears, t.am, t.tone), (hz, false, Tone::None), "{typed}");
        b.check(&SILENCE);
        b.talk(true);
        assert_eq!((b.ui.permit(), b.ui.notice()), (None, Some(Notice::NoTalking(Why::OnlyListening(Use::Other)))), "{typed}");
        b.talk(false);
        b.wait(6_000, &SILENCE);
    }
    for typed in ["620001", "769000", "836500", "850900", "869012", "880000", "895987", "960001"] {
        b.keys(typed);
        assert_eq!(b.ui.tuning().hears, 960_000_000, "{typed}");
    }
    // The arrows jump over it, and a scan stays in its own band.
    b.ui.kept.vfo.step = 4;
    for (from, up, to) in [("620000", "u", 851_000_000), ("851000", "d", 620_000_000), ("868987", "u", 896_000_000), ("896000", "d", 868_987_500)] {
        b.keys(from);
        b.keys(up);
        assert_eq!(b.ui.tuning().hears, to, "{from} {up}");
    }
    b.keys("868975");
    let mut seen = vec![];
    b.hold(Key::Up);
    for _ in 0..40 {
        b.wait(60, &SILENCE);
        seen.push(b.ui.tuning().hears);
    }
    assert!(seen.iter().all(|h| (851_000_000..869_000_000).contains(h)) && seen.contains(&851_000_000), "{seen:?}");
}

/// Every number has its setting printed on it. Where a channel hasn't got that one, holding the key says so: step and width are for frequency mode, and where nobody can talk there's no power. Until 0.8.0 nothing happened.
#[test]
fn a_number_held_where_it_has_nothing_to_set() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    b.ui.kept.owner.family_talk = true;
    b.keys("b15");
    for (key, says) in [(1, Some(Notice::NotHere)), (5, Some(Notice::NotHere)), (2, None)] {
        b.hold(Key::Digit(key));
        b.check(&SILENCE);
        assert_eq!((b.ui.notice(), b.ui.screen), (says, if says.is_some() { Screen::Notice } else { Screen::Options }), "{key}");
        b.keys("x");
        b.hold(Key::Exit);
        assert_eq!(b.ui.screen, Screen::Channel, "red leads back");
    }
    // On the weather channel there's no power, because there's only listening. And in frequency mode there are all three.
    b.keys("*");
    b.hold(Key::Digit(2));
    assert_eq!(b.ui.notice(), Some(Notice::NoTalking(Why::OnlyListening(Use::Weather))));
    b.keys("x");
    b.hold(Key::Vfo);
    b.keys("446000");
    for (key, row) in [(1, Row::Step), (2, Row::Power), (5, Row::Width)] {
        b.hold(Key::Digit(key));
        assert_eq!((b.ui.screen, b.ui.rows().0[b.ui.row as usize]), (Screen::Options, row));
        b.keys("x");
    }
}

/// Among the FM stations an arrow and a scan go by tenths of a megahertz, and the scan from one end of the band straight to the other: below 87.5 there's nobody. Until 0.8.0 it crept through there in steps of 5 kHz, for 20 seconds.
#[test]
fn a_scan_through_the_fm_stations() {
    for (typed, way, next) in [("1078", Key::Up, [107_900_000, 87_500_000, 87_600_000]), ("876", Key::Down, [87_500_000, 107_900_000, 107_800_000])] {
        let mut b = bench(Kept { owner: EVERYTHING, ..USED });
        b.keys("7o");
        b.keys(typed);
        b.wait(2_000, &SILENCE);
        b.hold(way);
        let mut seen = vec![];
        for _ in 0..210 {
            seen.push(b.ui.kept.vfo.hz);
            b.wait(200, &SILENCE);
            b.ui.finds(-95, &mut b.chip);
        }
        assert_eq!(seen[..3], next, "{typed}");
        assert!(seen.len() > 205 && seen[..205].iter().collect::<std::collections::BTreeSet<_>>().len() == 205, "{typed}: every one of them once in a round, {}", seen.len());
    }
}

/// The step of an arrow: what the owner has chosen, but from 851 MHz on the channels are 12.5 kHz apart, and the usual step would miss every other one. What the options say is what the arrows do.
#[test]
fn the_step_above_851_megahertz() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    b.keys("7o");
    for (typed, up, says) in [("856037", 856_050_000, "12.5 kHz"), ("935012", 935_025_000, "12.5 kHz"), ("446000", 446_005_000, "5 kHz"), ("925000", 925_012_500, "12.5 kHz")] {
        b.keys(typed);
        b.keys("u");
        assert_eq!(b.ui.tuning().hears, up, "{typed}");
        b.keys("m");
        let (rows, n) = b.ui.rows();
        assert!(rows[..n as usize].contains(&Row::Step));
        b.check(&SILENCE);
        b.keys("x");
        assert_eq!(b.ui.kept.vfo.by(), if says == "5 kHz" { 5_000 } else { 12_500 }, "{says}");
    }
    // Another step is another step, there too.
    b.keys("856037");
    b.ui.kept.vfo.step = 2;
    b.keys("u");
    assert_eq!(b.ui.tuning().hears, 856_043_750);
}

/// Typed in frequency mode, an FM station takes away the line that says when somebody was last heard.
#[test]
fn from_a_frequency_to_music() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    b.keys("o146520");
    b.wait(100, &SILENCE);
    b.check(&SILENCE);
    b.keys("920");
    b.wait(2_100, &SILENCE);
    assert!(b.ui.here.is_music());
    b.check(&SILENCE);
    b.keys("146");
    b.wait(2_100, &SILENCE);
    assert!(!b.ui.here.is_music());
    b.check(&SILENCE);
}

#[test]
fn setting_up_a_frequency() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    b.keys("o146520");
    b.keys("m");
    assert_eq!(b.ui.rows().0[..5], [Row::Shift, Row::Tone, Row::Width, Row::Step, Row::Power]);
    // Shift round and round; tone typed as 88.5; narrow; 6.25 kHz steps; medium power.
    b.keys("mmm");
    assert_eq!(b.ui.here.talks, 146_520_000);
    b.keys("md885m");
    assert_eq!((b.ui.screen, b.ui.here.talks, b.ui.here.sends), (Screen::Channel, 145_920_000, Tone::Ctcss(885)));
    b.keys("mddmdmdmm");
    let v = b.ui.kept.vfo;
    assert_eq!((v.wide, STEPS[v.step as usize], v.power), (false, 6_250, Power::Mid));
    // Outside the ham bands there's no shift to choose, and no power without leave to talk.
    b.keys("x155700m");
    let (rows, n) = b.ui.rows();
    assert!(!rows[..n as usize].contains(&Row::Shift) && !rows[..n as usize].contains(&Row::Power));
}

#[test]
fn keeping_a_channel() {
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], owner: EVERYTHING, ..USED });
    b.keys("b2");
    let here = b.ui.here;
    b.keys("muum");
    assert_eq!(b.ui.notice(), Some(Notice::Kept(2)), "the first place that was never used");
    b.check(&SILENCE);
    b.keys("xb9mu");
    assert_eq!((b.at(), b.ui.here.hears, b.ui.here.talks, b.ui.here.sends), ((Group::Mine, 2), here.hears, here.talks, here.sends));
    // Change it: the same channel in frequency mode, where everything can be set.
    b.keys("mum");
    assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::Edit));
    b.keys("dm");
    assert_eq!((b.at().0, b.ui.here.hears, b.ui.here.talks, b.ui.here.sends), (Group::Vfo, here.hears, here.talks, here.sends));
    assert_eq!(b.ui.mends, 2);
    b.keys("o");
    assert_eq!((b.at(), b.ui.mends), ((Group::Mine, 2), 0), "orange leads back, and it's no longer about that channel");
    // An aircraft channel keeps its name and stays silent.
    b.keys("b4");
    let air = b.ui.here;
    b.option(Row::Keep);
    let Some(Notice::Kept(n)) = b.ui.notice() else { panic!("{:?}", b.ui.screen) };
    b.keys("xb9m");
    b.keys(&format!("{n:03}"));
    b.wait(WAIT, &SILENCE);
    assert_eq!((b.at().1, b.ui.here.hears, b.ui.here.am, b.ui.here.talks), (n, air.hears, true, 0));
}

// --- the owner's channels, changed on the radio ---

const ALL_MINE: usize = memory::CHANNELS_END as usize;

/// The owner's channels as they lie in the chip: their numbers, and what's in those places.
fn mine_in(chip: &Chip) -> Vec<(u16, [u8; 32])> {
    (1..=1_000u16).map(|n| (n, chip.bytes[(n as usize - 1) * 32..][..32].try_into().unwrap())).filter(|(_, b): &(u16, [u8; 32])| b[..4] != [0xFF; 4]).collect()
}

fn called(b: &[u8; 32]) -> String {
    b[20..].iter().take_while(|&&c| c != 0xFF).map(|&c| c as char).collect()
}

impl Bench {
    /// The display says that it's saving, then it does.
    fn work(&mut self) {
        assert_eq!(self.ui.rooms.editor().view(), edit::View::Work);
        assert!(self.ui.probe(&mut self.chip).is_none());
        assert_eq!(self.ui.rooms.editor().view(), edit::View::Work, "it says so first");
        self.check(&SILENCE);
        assert!(self.ui.probe(&mut self.chip).is_none());
        self.check(&SILENCE);
    }
    /// Types on the number keys: a letter's key as often as it takes, and waits in between if it's the same key again.
    fn write(&mut self, s: &str) {
        for c in s.chars() {
            let (key, times) = match c.to_ascii_lowercase() {
                ' ' => (0, 1),
                '0' => (0, 2),
                '1' => (1, 1),
                '.' => (1, 2),
                '-' => (1, 3),
                l @ 'a'..='z' => {
                    let sets = ["abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"];
                    let k = sets.iter().position(|s| s.contains(l)).unwrap();
                    (k as u8 + 2, sets[k].find(l).unwrap() + 1)
                }
                d => (d as u8 - b'0', if d == '7' || d == '9' { 5 } else { 4 }),
            };
            for _ in 0..times {
                self.tap(Key::Digit(key));
                self.wait(100, &SILENCE);
                self.check(&SILENCE);
            }
            self.wait(1_000, &SILENCE);
            self.check(&SILENCE);
        }
    }
}

#[test]
fn a_channel_gets_another_name() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    let before = mine_in(&b.chip);
    b.open(Part::Edit);
    b.check(&SILENCE);
    // The second one. Its name goes away letter by letter, and more than all of it is still nothing.
    b.keys("dmm");
    b.check(&SILENCE);
    for _ in 0..14 {
        b.keys("b");
        b.check(&SILENCE);
    }
    b.write("cabin 2");
    // The hash key makes the last letter a capital, and those after it. The same key right after it is another letter.
    b.write(" k");
    b.keys("3#3");
    b.wait(1_200, &SILENCE);
    b.write("n");
    b.check(&SILENCE);
    b.keys("m");
    b.work();
    let after = mine_in(&b.chip);
    assert_eq!(called(&after[1].1), "Cabin 2 KDDN", "capitals from the hash key on");
    assert_eq!((after[1].0, &after[1].1[..20]), (before[1].0, &before[1].1[..20]), "only the name");
    assert!(after[0] == before[0] && after[2..] == before[2..]);
    // Back in its menu. Red leads to the list, to the list of the apps, to the options.
    assert_eq!(b.ui.rooms.editor().view(), edit::View::Menu);
    b.keys("x");
    assert_eq!((b.ui.rooms.editor().view(), b.ui.rank), (edit::View::List, 1));
    b.keys("x");
    assert_eq!((b.ui.part, Ui::app(b.ui.row, !0).unwrap()), (Part::List, Part::Edit));
    b.keys("xx");
    // From the channel itself: "Change it". Without a name it's a number again, and it's back on the channel.
    b.keys("b9mu");
    assert_eq!(b.at(), (Group::Mine, 7));
    b.keys("mumm");
    for _ in 0..12 {
        b.keys("b");
    }
    b.keys("m");
    b.work();
    assert_eq!((b.ui.screen, b.ui.here.name), (Screen::Channel, Name::Number));
    // Twelve letters fit, however wide they are, and a thirteenth doesn't.
    let widest = (b' '..=b'~').map(|c| font::font(1).width(&[c; 12])).max().unwrap();
    assert!(5 + widest + 2 <= W, "{widest} dots");
    b.keys("mumm");
    b.write("mwmwmwmwmwmwm");
    b.check(&SILENCE);
    b.keys("m");
    b.work();
    assert_eq!(called(&mine_in(&b.chip)[1].1), "Mwmwmwmwmwmw");
    // Red forgets what was typed.
    b.keys("mumm");
    b.write("no");
    b.keys("xxx");
    assert_eq!((b.ui.screen, called(&mine_in(&b.chip)[1].1)), (Screen::Channel, "Mwmwmwmwmwmw".into()));
}

#[test]
fn a_channel_gets_another_frequency() {
    // CHIRP keeps things in there that Beowulf doesn't know: they stay. So does Kestrel's "never talk here".
    retuned(0x34, 146_340_000);
    retuned(0x84, 0);
}

fn retuned(flags: u8, talks: u32) {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    (b.chip.bytes[12], b.chip.bytes[13], b.chip.bytes[15]) = (3, 2, flags);
    b.keys("b9m");
    let (before, was) = (mine_in(&b.chip), b.ui.here);
    b.keys("mumdm");
    assert_eq!((b.at().0, b.ui.here.hears, b.ui.mends), (Group::Vfo, was.hears, 1));
    // Another frequency, and it still belongs to the same channel.
    b.keys("146940");
    b.wait(2_100, &SILENCE);
    assert_eq!((b.ui.here.hears, b.ui.mends), (146_940_000, 1));
    b.keys("m");
    let (rows, n) = b.ui.rows();
    let at = rows[..n as usize].iter().position(|&r| r == Row::Keep).unwrap();
    b.keys(&"d".repeat(at));
    b.check(&SILENCE);
    b.keys("m");
    b.work();
    assert_eq!((b.ui.screen, b.at(), b.ui.here.hears, b.ui.here.talks, b.ui.mends), (Screen::Channel, (Group::Mine, 1), 146_940_000, talks, 0));
    let after = mine_in(&b.chip);
    assert_eq!((called(&after[0].1), &after[0].1[12..14], after[0].1[15], &after[1..]), (called(&before[0].1), &before[0].1[12..14], before[0].1[15], &before[1..]), "the name stays, and all others");
}

/// Frequency mode doesn't know everything about a channel: what's not usual about it stays as it was, also when nothing or only one thing is changed there.
#[test]
fn what_frequency_mode_does_not_know() {
    // Hears, talks, wanted and sent tone, as CHIRP writes them; what's typed in frequency mode, or which tone is chosen; and what has to be there afterwards. No tones: those that belong to
    // the new frequency, as the screen shows them.
    let t885 = Some(Tone::Ctcss(885));
    for (was, keys, sends, want) in [
        // A GMRS repeater, untouched, on another channel, and with another tone, for both ways if both were the same.
        ((462_550_000, Some(467_550_000), (770, 770)), "", None, (462_550_000, Some(467_550_000), Some((770, 770)))),
        ((462_550_000, Some(467_550_000), (770, 770)), "462575", None, (462_575_000, Some(467_575_000), None)),
        ((462_550_000, Some(467_550_000), (770, 770)), "", t885, (462_550_000, Some(467_550_000), Some((885, 885)))),
        ((462_550_000, Some(467_550_000), (0, 770)), "", t885, (462_550_000, Some(467_550_000), Some((0, 885)))),
        ((462_550_000, Some(467_550_000), (885, 770)), "", None, (462_550_000, Some(467_550_000), Some((885, 770)))),
        ((462_562_500, Some(462_562_500), (5, 5)), "", None, (462_562_500, Some(462_562_500), Some((5, 5)))),
        // Without any tone the new one is only sent: a repeater that sends none could never be heard again.
        ((462_550_000, Some(467_550_000), (0, 0)), "", t885, (462_550_000, Some(467_550_000), Some((0, 885)))),
        // From a repeater to a family channel: 5 MHz above that one isn't where a repeater listens, but another family channel.
        ((462_550_000, Some(467_550_000), (770, 770)), "462562", None, (462_562_500, Some(462_562_500), None)),
        ((462_550_000, Some(467_550_000), (770, 770)), "462712", None, (462_712_500, Some(462_712_500), None)),
        // A satellite, and a split that nobody else has.
        ((436_795_000, Some(145_850_000), (0, 770)), "", None, (436_795_000, Some(145_850_000), Some((0, 770)))),
        ((146_900_000, Some(146_000_000), (0, 0)), "146620", None, (146_620_000, Some(145_720_000), None)),
        // A satellite's channel becomes a repeater's: then its distance has nothing to say there.
        ((145_960_000, Some(435_250_000), (0, 770)), "147300", None, (147_300_000, Some(147_900_000), None)),
        // With the arrows, for the Doppler shift: distance and tone go along. And there and back again is nothing.
        ((436_795_000, Some(145_850_000), (0, 770)), "u", None, (436_800_000, Some(145_855_000), Some((0, 770)))),
        ((436_795_000, Some(145_850_000), (0, 770)), "uudd", None, (436_795_000, Some(145_850_000), Some((0, 770)))),
        ((462_550_000, Some(467_550_000), (0, 770)), "ud", None, (462_550_000, Some(467_550_000), Some((0, 770)))),
        ((146_940_000, Some(146_340_000), (770, 770)), "uddu", None, (146_940_000, Some(146_340_000), Some((770, 770)))),
        // The usual ones, in the same band and in another one.
        ((146_940_000, Some(146_340_000), (0, 770)), "146960", None, (146_960_000, Some(146_360_000), None)),
        ((443_375_000, Some(448_375_000), (0, 770)), "147120", None, (147_120_000, Some(147_720_000), None)),
        ((146_520_000, Some(146_520_000), (0, 0)), "446000", None, (446_000_000, Some(446_000_000), None)),
        ((462_550_000, Some(467_550_000), (770, 770)), "146520", None, (146_520_000, Some(146_520_000), None)),
        // Only for listening: that's what it stays.
        ((462_550_000, None, (0, 0)), "", None, (462_550_000, None, Some((0, 0)))),
        ((155_700_000, None, (0, 0)), "155720", None, (155_720_000, None, Some((0, 0)))),
        ((146_520_000, None, (0, 0)), "146940", None, (146_940_000, None, None)),
    ] {
        let mut b = bench(Kept { owner: EVERYTHING, ..USED });
        write_mine(&mut b.chip.bytes, 1, "Mine", was.0, was.1, was.2, 0, 4);
        b.ui = Ui::start(b.ui.kept, &mut b.chip);
        b.ui.settle(&mut b.chip);
        b.keys("xb9m");
        assert_eq!((b.at(), b.ui.here.hears), ((Group::Mine, 1), was.0));
        let other = b.chip.bytes[32..32_000].to_vec();
        b.keys("mumdm");
        assert_eq!((b.at().0, b.ui.mends), (Group::Vfo, 1));
        b.keys(keys);
        b.wait(2_100, &SILENCE);
        if let Some(t) = sends {
            b.ui.kept.vfo.tone = codes::place(t);
            b.ui.look_again(&mut b.chip);
        }
        b.keys("m");
        let (rows, n) = b.ui.rows();
        b.keys(&"d".repeat(rows[..n as usize].iter().position(|&r| r == Row::Keep).unwrap()));
        let tones = want.2.unwrap_or((0, codes::to_factory(b.ui.here.sends)));
        b.keys("m");
        b.work();
        let mut plain = vec![0xFF; 64];
        write_mine(&mut plain, 1, "Mine", want.0, want.1, tones, 0, 4);
        assert_eq!(b.chip.bytes[..12], plain[..12], "{was:?}, {keys:?}, {sends:?}: should be {want:?}");
        assert_eq!(called(b.chip.bytes[..32].try_into().unwrap()), "Mine");
        assert_eq!(b.chip.bytes[32..32_000], other, "another channel has changed");
        assert_eq!(b.ui.permit().is_some() || b.ui.leave().is_ok(), want.1.is_some(), "{was:?}, {keys:?}: may it talk?");
    }
}

/// "Frequency and tone", another frequency, and then not "Keep in Mine", but a look at the list of one's channels. That changes nothing.
#[test]
fn the_list_of_channels_changes_none() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    b.keys("b9m");
    let before = b.chip.bytes.clone();
    b.keys("mumdm");
    assert_eq!((b.at().0, b.ui.mends), (Group::Vfo, 1));
    b.keys("146940");
    b.wait(2_100, &SILENCE);
    b.open(Part::Edit);
    assert_eq!(b.ui.rooms.editor().view(), edit::View::List, "it does something by itself");
    for _ in 0..10 {
        assert!(b.ui.probe(&mut b.chip).is_none());
        b.check(&SILENCE);
    }
    assert!(b.chip.bytes[..memory::OURS as usize] == before[..memory::OURS as usize], "a channel has changed");
    // And back in frequency mode it's a new channel that "Keep in Mine" would make.
    b.keys("xx");
    assert_eq!((b.at().0, b.ui.here.hears, b.ui.mends), (Group::Vfo, 146_940_000, 0));
}

/// Moving, deleting and leaving out, in every order, against a plain list. What lies behind the channels never changes, nor does anything else of the factory's.
#[test]
fn the_owners_channels_in_any_order() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    for (i, n) in [2, 5, 126, 127, 128, 129, 130, 255, 256, 257, 640, 998, 999].into_iter().enumerate() {
        write_mine(&mut b.chip.bytes, n, &format!("No. {n}"), 146_000_000 + 10_000 * i as u32, None, (0, 0), 1, 4);
    }
    for (i, x) in b.chip.bytes[32_000..ALL_MINE].iter_mut().enumerate() {
        *x = (i * 37 % 256) as u8;
    }
    b.ui.settle(&mut b.chip);
    let factory = b.chip.bytes[ALL_MINE - 768..memory::OURS as usize].to_vec();
    let mut want = mine_in(&b.chip);
    let mut x = 5u32;
    let mut random = |n: usize| {
        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (x >> 8) as usize % n
    };
    b.keys("b9m");
    b.open(Part::Edit);
    while !want.is_empty() {
        // Where the radio is, and where the blue key goes, by what's in there.
        let on = |b: &Bench, p: Place| (p.group == Group::Mine).then(|| b.chip.bytes[(p.n as usize - 1) * 32..][..32].to_vec());
        let (here, last) = (on(&b, b.ui.kept.here()), on(&b, b.ui.kept.last));
        let i = random(want.len());
        while b.ui.rank as usize != i {
            b.keys("d");
        }
        b.check(&SILENCE);
        b.keys("m");
        let gone = match random(9) {
            0..=1 => {
                b.keys("ddm");
                b.work();
                want[i].1[15] ^= 4;
                b.keys("x");
                None
            }
            2..=6 => {
                let to = random(want.len());
                b.keys("dddm");
                while b.ui.rooms.editor().to() as usize != to {
                    b.keys(if random(2) == 0 { "d" } else { "u" });
                }
                b.check(&SILENCE);
                b.keys("m");
                if to != i {
                    b.work();
                    let one = want[i].1;
                    let mut what: Vec<_> = want.iter().map(|w| w.1).collect();
                    what.remove(i);
                    what.insert(to, one);
                    want.iter_mut().zip(what).for_each(|(w, x)| w.1 = x);
                    assert_eq!(b.ui.rank as usize, to, "the mark goes with it");
                } else {
                    b.keys("x");
                }
                None
            }
            _ => {
                b.keys("uum");
                b.check(&SILENCE);
                assert_eq!(b.ui.rooms.editor().view(), edit::View::Move, "one line too far is a line above");
                b.keys("xdm");
                b.check(&SILENCE);
                assert_eq!(b.ui.rooms.editor().view(), edit::View::Delete);
                b.keys("m");
                b.work();
                Some(want.remove(i).1.to_vec())
            }
        };
        assert_eq!(b.ui.rooms.editor().view(), edit::View::List);
        assert!(mine_in(&b.chip) == want, "not what it should be");
        assert!(b.chip.bytes[ALL_MINE - 768..memory::OURS as usize] == factory[..], "something else has changed");
        // The radio is still on the same channel, wherever that's now, or on the next one.
        let (now, then) = (on(&b, b.ui.kept.here()), on(&b, b.ui.kept.last));
        let flags = |v: &Option<Vec<u8>>| v.as_ref().map(|v| (v[..15].to_vec(), v[16..].to_vec()));
        if here.is_some() && here != gone {
            assert_eq!(flags(&now), flags(&here));
        }
        if last.is_some() {
            assert_eq!(flags(&then), if last == gone { None } else { flags(&last) });
        }
        let p = b.ui.kept.here();
        assert_eq!(b.ui.here.hears, b.ui.book.at(&mut b.chip, p, &b.ui.kept).expect("the radio is on a channel that isn't there").hears);
    }
    // None left: the list says how to get one, and the radio is on a family channel.
    b.check(&SILENCE);
    b.keys("mdu");
    assert_eq!((b.ui.rooms.editor().view(), b.at().0), (edit::View::List, Group::Family));
}

/// The power goes at any moment of a change. Turned on again, the radio has either all of it or nothing of it, and it can go on changing.
#[test]
fn a_power_cut_while_changing_channels() {
    let mut whole = bench(Kept { owner: EVERYTHING, ..USED });
    for n in [100, 127, 128, 129, 200] {
        write_mine(&mut whole.chip.bytes, n, &format!("No. {n}"), 146_000_000 + 10_000 * n as u32, None, (0, 0), 1, 4);
    }
    for x in &mut whole.chip.bytes[32_000..ALL_MINE] {
        *x = 0x5A;
    }
    whole.ui.settle(&mut whole.chip);
    // A name; to the end, over the border of two sectors; deleting.
    for keys in ["m1m", "dddmuum", "um"] {
        let run = |steps: Option<u32>| {
            let mut b = Bench { ui: Ui::start(whole.ui.kept, &mut whole.chip.clone()), chip: whole.chip.clone(), p: Picture::new(), shift: 0 };
            b.ui.settle(&mut b.chip);
            b.keys("x");
            b.open(Part::Edit);
            b.keys("ddmm");
            b.keys("x");
            b.keys(keys);
            if keys == "um" {
                b.keys("m");
            }
            assert_eq!(b.ui.rooms.editor().view(), edit::View::Work, "{keys}");
            b.ui.draw(&mut b.p, &SILENCE, &mut b.chip);
            b.chip.steps = steps;
            b.ui.probe(&mut b.chip);
            b
        };
        let (old, done) = (whole.chip.bytes[..ALL_MINE].to_vec(), run(None));
        let new = done.chip.bytes[..ALL_MINE].to_vec();
        assert!(old != new);
        let (mut olds, mut news, mut cut) = (0, 0, 0);
        loop {
            let mut b = run(Some(cut));
            let all = !b.chip.dead;
            (b.chip.steps, b.chip.dead) = (None, false);
            // Once more, in the middle of making it good.
            let mut again = b.chip.clone();
            again.steps = Some(cut % 700);
            Ui::start(whole.ui.kept, &mut again);
            (again.steps, again.dead) = (None, false);
            for mut chip in [b.chip, again] {
                Ui::start(whole.ui.kept, &mut chip);
                let there = &chip.bytes[..ALL_MINE];
                assert!(*there == old[..] || *there == new[..], "{keys}, cut at {cut}: neither the old channels nor the new ones");
                if *there == old[..] {
                    olds += 1;
                    assert!(news == 0, "{keys}, cut at {cut}: the old ones again");
                } else {
                    news += 1;
                }
            }
            if all {
                break;
            }
            cut += if cut % 200 < 12 { 1 } else { 9 };
        }
        assert!(olds > 20 && news > 20, "{keys}: {olds} times the old ones, {news} times the new ones");
    }
}

#[test]
fn scanning() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    b.keys("5");
    b.hold(Key::Up);
    let mut seen = vec![b.ui.on().n];
    let mut steps = 0;
    while seen.len() < 24 {
        b.wait(10, &SILENCE);
        b.check(&SILENCE);
        steps += 1;
        if *seen.last().unwrap() != b.ui.on().n {
            seen.push(b.ui.on().n);
            assert_eq!(b.ui.tuning().hears, family::hears(b.ui.on().n as u8));
        }
    }
    assert!(seen[..22] == [&(6..=22).collect::<Vec<_>>()[..], &[1, 2, 3, 4, 5]].concat(), "{seen:?}");
    assert!((223..=243).contains(&steps), "{} ms a channel", steps * 10 / 23);
    assert_eq!(b.at(), (Group::Family, 5), "only looking");
    // It stays while somebody talks and two seconds after.
    let n = b.ui.on().n;
    for _ in 0..500 {
        b.wait(10, &SPEECH);
    }
    b.check(&SPEECH);
    b.wait(GRACE - 10, &SILENCE);
    assert_eq!(b.ui.on().n, n);
    b.wait(10, &SILENCE);
    assert_eq!(b.ui.on().n, n + 1);
    // Somebody with another code: it waits a moment for the code, then goes on.
    let others = Status { audio: false, ..SPEECH };
    b.wait(TONE_WAIT - 10, &others);
    assert_eq!(b.ui.on().n, n + 1);
    b.wait(10, &others);
    assert_eq!(b.ui.on().n, n + 2);
    // Red: back to 5. Green: stay here.
    b.keys("x");
    assert_eq!((b.ui.screen, b.at().1, b.ui.tuning().hears), (Screen::Channel, 5, family::hears(5)));
    b.hold(Key::Down);
    assert_eq!(b.ui.on().n, 4);
    b.wait(10, &SPEECH);
    b.keys("m");
    assert_eq!((b.ui.screen, b.at().1), (Screen::Channel, 4));
    // The star leaves one out, and talking answers on the channel it stopped on.
    b.hold(Key::Down);
    b.keys("*x5");
    b.hold(Key::Down);
    b.wait(HOP, &SILENCE);
    assert_eq!(b.ui.on().n, 2, "3 was left out");
    b.wait(10, &SPEECH);
    b.talk(true);
    assert_eq!((b.ui.permit().map(|p| p.hz()), b.at().1), (Some(family::talks(2)), 2));
}

#[test]
fn a_scan_passes_what_never_goes_quiet() {
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], ..USED });
    b.keys("b4");
    b.hold(Key::Hash);
    for _ in 0..80 {
        assert!(!b.ui.here.never_quiet(), "{:?}", b.ui.here);
        b.wait(HOP, &SILENCE);
    }
    // Among weather stations there's nothing else, so it goes on to the next one that can be heard, and stays there.
    b.keys("xb3");
    b.hold(Key::Up);
    b.wait(HOP, &SILENCE);
    b.wait(HOP, &SILENCE);
    let n = b.ui.on().n;
    b.wait(10, &SPEECH);
    assert_eq!((b.ui.screen, b.at()), (Screen::Channel, (Group::Weather, n)));
    assert!(n == 4 || b.ui.book.weather() < 4, "{n}");
    // Channels CHIRP marked with a skip are left out.
    write_mine(&mut b.chip.bytes, 5, "Skip me", 155_000_000, None, (0, 0), 0, 0);
    b.ui.settle(&mut b.chip);
    b.keys("xb9m");
    b.hold(Key::Hash);
    for _ in 0..10 {
        assert_ne!(b.ui.on().n, 5);
        b.wait(HOP, &SILENCE);
    }
    // In frequency mode it stays in the band.
    b.keys("xo147990");
    b.hold(Key::Up);
    for _ in 0..200 {
        b.wait(HOP, &SILENCE);
    }
    assert_eq!(b.ui.tuning().hears, 147_990_000 + 201 * 5_000);
    b.ui.kept.vfo.hz = 173_995_000;
    b.wait(HOP, &SILENCE);
    assert_eq!(b.ui.tuning().hears, 137_000_000);
    b.keys("x");
    assert_eq!(b.ui.tuning().hears, 147_990_000, "red leads back to where it began");
}

/// Answers the busy view as if these were on the air.
fn sweep(b: &mut Bench, rounds: usize, air: &[(u32, i16)]) {
    for _ in 0..rounds * b.ui.bars() as usize {
        let Some(Probe::Level(t)) = b.ui.probe(&mut b.chip) else { panic!("no question on {:?}", b.ui.screen) };
        let dbm = air.iter().find(|a| a.0 == t.hears).map_or(-126, |a| a.1);
        b.ui.answer(Answer::Level(dbm), 12, &mut b.chip);
    }
}

#[test]
fn the_busy_view() {
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], ..USED });
    b.keys("3s");
    b.check(&SILENCE);
    sweep(&mut b, 1, &[(family::hears(7), -70), (family::hears(15), -50), (family::hears(20), -120)]);
    b.check(&SILENCE);
    assert_eq!(b.ui.rank, 14, "the mark is on the strongest");
    b.keys("u");
    sweep(&mut b, 2, &[(family::hears(7), -70)]);
    b.check(&SILENCE);
    assert_eq!((b.ui.rank, b.ui.levels[6], b.ui.levels[14]), (15, -70, -126), "the owner has moved it");
    b.keys("m");
    assert_eq!((b.ui.screen, b.at()), (Screen::Channel, (Group::Family, 16)));
    // Red and the side key lead back, and nothing else changes.
    b.keys("s");
    sweep(&mut b, 1, &[(family::hears(2), -60)]);
    b.keys("s");
    assert_eq!((b.at().1, b.ui.probe(&mut b.chip)), (16, None));
    // A long group has several screens full of bars. It's the one with this channel, and the mark stands on it.
    b.keys("b7");
    b.keys("80s");
    assert_eq!((b.ui.bars(), b.ui.rank, b.ui.behind(b.ui.rank)), (41, 23, Some(Place { group: Group::Trains, n: 80 })));
    b.check(&SILENCE);
    b.keys("um");
    assert_eq!(b.at(), (Group::Trains, 81));
    b.keys("7");
    b.wait(WAIT, &SILENCE);
    b.keys("s");
    assert_eq!((b.ui.bars(), b.ui.rank), (50, 0));
    b.keys("x");
    // The other groups, and in frequency mode what's around.
    for keys in ["b2s", "b3s", "b9s"] {
        b.keys(keys);
        sweep(&mut b, 2, &[]);
        b.check(&SILENCE);
        b.keys("x");
    }
    b.keys("o146520s");
    sweep(&mut b, 1, &[(146_580_000, -66)]);
    b.check(&SILENCE);
    b.keys("m");
    assert_eq!((b.at().0, b.ui.tuning().hears), (Group::Vfo, 146_580_000));
    b.ui.kept.vfo.hz = LOWEST;
    b.keys("s");
    assert!(b.ui.probe(&mut b.chip).is_some());
}

#[test]
fn matching_a_radio() {
    let answer = |b: &mut Bench, hz: u32, tone: Tone| {
        while let Some(Probe::Count { high }) = b.ui.probe(&mut b.chip) {
            b.ui.answer(Answer::Count(Some(hz).filter(|&hz| high == (hz > 300_000_000))), 200, &mut b.chip);
        }
        b.check(&SILENCE);
        for _ in 0..if tone == Tone::None { 300 } else { 3 } {
            b.ui.answer(Answer::Tone(Some(tone).filter(|&t| t != Tone::None)), if tone == Tone::None { 10 } else { 100 }, &mut b.chip);
        }
        b.check(&SILENCE);
    };
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    // The last line of the family options.
    b.keys("5mum");
    assert_eq!((b.ui.screen, b.ui.part, b.ui.probe(&mut b.chip)), (Screen::Extra, Part::Match, Some(Probe::Count { high: true })));
    b.check(&SILENCE);
    b.keys("m");
    assert_eq!(b.ui.screen, Screen::Extra, "nothing to use yet");
    answer(&mut b, 462_712_400, Tone::Ctcss(1000));
    b.keys("m");
    assert_eq!((b.at(), b.ui.kept.codes[6], b.ui.tuning().tone, b.ui.kept.codes[4]), ((Group::Family, 7), 12, Tone::Ctcss(1000), 0));
    // A friend without a code.
    b.keys("mum");
    answer(&mut b, 462_662_500, Tone::None);
    b.keys("m");
    assert_eq!((b.at().1, b.ui.kept.codes[4]), (5, 0));
    // One on a repeater channel: 467.550 is where the repeater listens.
    b.keys("mum");
    answer(&mut b, 467_600_000, Tone::Ctcss(1413));
    b.keys("m");
    assert_eq!((b.at().1, b.ui.kept.codes[24]), (25, 22));
    // A tone that no family radio has a number for still works, and shows itself.
    b.keys("mum");
    answer(&mut b, 462_562_500, Tone::Ctcss(693));
    b.keys("m");
    b.check(&SILENCE);
    assert_eq!((b.at().1, b.ui.tuning().tone), (1, Tone::Ctcss(693)));
    // Any other radio ends up in frequency mode.
    b.keys("mum");
    answer(&mut b, 146_550_300, Tone::Ctcss(670));
    b.keys("m");
    assert_eq!((b.at().0, b.ui.here.hears, b.ui.here.talks, b.ui.here.sends), (Group::Vfo, 146_550_000, 146_550_000, Tone::Ctcss(670)));
}

#[test]
fn radio_sense() {
    let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], ..USED });
    b.keys("7b");
    b.check(&SILENCE);
    // Nothing found yet: it goes and looks at once.
    b.keys("0");
    b.check(&SILENCE);
    assert_eq!((b.ui.screen, b.ui.wanders()), (Screen::Scan, true));
    somebody_on_the_air(&mut b, 146_595_000);
    b.wait(10, &SILENCE);
    b.wait(10, &SPEECH);
    b.check(&SPEECH);
    assert_eq!((b.ui.wanders(), b.ui.tuning().hears, b.ui.tuning().tone), (false, 146_595_000, Tone::None));
    // It stays while they talk, but not for ever, and doesn't stop there again.
    b.wait(ENOUGH - 100, &SPEECH);
    assert!(!b.ui.wanders());
    b.wait(100, &SPEECH);
    assert!(b.ui.wanders());
    somebody_on_the_air(&mut b, 146_595_000);
    assert!(b.ui.wanders(), "the same again");
    // Something the squelch doesn't open for is nobody.
    somebody_on_the_air(&mut b, 155_700_000);
    b.wait(10, &SILENCE);
    assert_eq!((b.ui.wanders(), b.ui.book.count(Group::Caught, false)), (false, 2));
    b.wait(SURE, &SILENCE);
    assert_eq!((b.ui.wanders(), b.ui.book.count(Group::Caught, false)), (true, 1));
    // A repeater of the lists, by name, with the shift it takes to talk there.
    let r = b.ui.book.at(&mut b.chip, Place { group: Group::Ham, n: 4 }, &b.ui.kept).unwrap();
    somebody_on_the_air(&mut b, r.hears);
    b.wait(10, &SPEECH);
    assert_eq!((b.ui.here.hears, b.ui.here.talks, b.ui.here.name), (r.hears, r.talks, r.name));
    b.check(&SPEECH);
    // Green stays, and it's a channel like any other. Its options can keep it for good.
    b.keys("m");
    assert_eq!((b.ui.screen, b.at()), (Screen::Channel, (Group::Caught, 2)));
    b.keys("1");
    assert_eq!(b.ui.tuning().hears, 146_595_000);
    b.check(&SILENCE);
    b.option(Row::Keep);
    assert_eq!(b.ui.notice(), Some(Notice::Kept(2)));
    // One that no list knows: the shift is the band's, the tone is the one that was heard.
    b.keys("xb0");
    b.hold(Key::Up);
    somebody_on_the_air(&mut b, 442_962_500);
    b.wait(10, &SPEECH);
    b.wait(10, &SPEECH);
    b.talk(true);
    let p = b.ui.permit().unwrap();
    assert_eq!((p.hz(), p.tone()), (447_962_500, Tone::Ctcss(1148)));
    b.talk(false);
    // The talk button while it's looking: back to the last channel, and nothing is sent.
    b.hold(Key::Up);
    assert!(b.ui.wanders());
    b.talk(true);
    assert_eq!((b.ui.permit().is_none(), b.ui.screen, b.at()), (true, Screen::Channel, (Group::Caught, 3)));
    b.talk(false);
    b.talk(true);
    assert!(b.ui.permit().is_some());
}

#[test]
fn somewhere_else() {
    // How the seven weather channels read in three areas.
    const HOME: [i16; 7] = [-70, -84, -118, -118, -95, -118, -118];
    const TOWN: [i16; 7] = [-118, -110, -118, -72, -118, -90, -118];
    const COAST: [i16; 7] = [-118, -118, -75, -118, -118, -118, -83];
    let mut b = bench(Kept { zips: [98101, 98040, 0, 0, 0], ..USED });
    /// Some time goes by, with whatever the radio wants to know.
    fn pass(b: &mut Bench, seconds: u32, area: &[i16; 7]) -> u32 {
        let mut reads = 0;
        for _ in 0..seconds * 10 {
            b.wait(100, &SILENCE);
            while let Some(Probe::Level(t)) = b.ui.probe(&mut b.chip) {
                let i = (0..7).find(|&i| channels::weather(i) == t.hears).unwrap();
                b.ui.answer(Answer::Level(area[i as usize]), 6, &mut b.chip);
                reads += 1;
            }
        }
        reads
    }
    // Turned on at home for the first time: it learns what that's like, and looks again every four minutes.
    assert_eq!((pass(&mut b, 60, &HOME), b.ui.screen), (7, Screen::Channel));
    assert_eq!(b.ui.kept.areas, [0x3008F, UNKNOWN, UNKNOWN, UNKNOWN, UNKNOWN]);
    assert_eq!(pass(&mut b, 3_600, &HOME), 15 * 7);
    // While somebody talks it doesn't look at all.
    b.ui.check = b.ui.now;
    b.wait(100, &SPEECH);
    assert_eq!(b.ui.probe(&mut b.chip), None);
    pass(&mut b, 1, &HOME);
    // A long drive later. The light is out: it waits until somebody presses a key, and that key does nothing else.
    pass(&mut b, 300, &TOWN);
    assert_eq!(b.ui.screen, Screen::Channel);
    b.keys("7");
    b.check(&SILENCE);
    assert_eq!((b.ui.notice(), b.at().1), (Some(Notice::Elsewhere), 1));
    // Green: which ZIP code? It's for the place called "on the way".
    b.keys("m");
    assert_eq!((b.ui.screen, b.ui.slot), (Screen::Zip, 4));
    b.keys("98104m");
    assert_eq!((b.ui.screen, b.ui.kept.place, b.ui.kept.zips[4]), (Screen::Found, 4, 98104));
    b.keys("m");
    pass(&mut b, 400, &TOWN);
    assert_eq!((b.ui.kept.areas[4], b.ui.notice()), (sense::area(&TOWN).unwrap(), None));
    // Home again: that one it knows. With the light on it says so by itself.
    pass(&mut b, 240, &HOME);
    b.keys("5");
    assert_eq!((b.ui.notice(), b.at().1), (Some(Notice::BackAgain(0)), 1));
    b.check(&SILENCE);
    b.keys("m");
    assert_eq!((b.ui.screen, b.ui.kept.place), (Screen::Found, 0));
    b.keys("m");
    // Red: it's the same place, only something about it has changed. It learns that, and doesn't ask again.
    pass(&mut b, 10, &HOME);
    pass(&mut b, 260, &COAST);
    b.keys("5");
    assert_eq!(b.ui.notice(), Some(Notice::Elsewhere));
    b.keys("x");
    assert_eq!(b.ui.screen, Screen::Channel);
    pass(&mut b, 900, &COAST);
    assert_eq!((b.ui.kept.areas[0], b.ui.news, b.ui.screen), (sense::area(&COAST).unwrap(), None, Screen::Channel));
    // Nobody answers: it has asked, and that's it.
    pass(&mut b, 260, &TOWN);
    b.keys("5");
    pass(&mut b, 900, &TOWN);
    assert_eq!((b.ui.news, b.ui.screen, b.at().1), (None, Screen::Channel, 1));
    // The owner looks at another place from home: no questions about that.
    b.hold(Key::Band);
    b.keys("dmm");
    assert_eq!(b.ui.kept.place, 1);
    b.ui.kept.areas[1] = sense::area(&COAST).unwrap();
    pass(&mut b, 900, &TOWN);
    assert_eq!((b.ui.news, b.ui.screen), (None, Screen::Channel));
    // Without a ZIP code there's nothing to compare.
    let mut b = bench(USED);
    assert_eq!(pass(&mut b, 600, &HOME), 0);
}

#[test]
fn settings() {
    let mut b = bench(USED);
    b.hold(Key::Menu);
    assert_eq!(b.ui.screen, Screen::Settings);
    b.check(&SILENCE);
    b.keys("dmdmdddm");
    b.check(&SILENCE);
    assert_eq!((b.ui.light(), b.ui.kept.beep, b.ui.limit()), (30, true, 180_000));
    // No other language in this chip, so there's no line for it.
    let (rows, n) = b.ui.rows();
    assert_eq!(rows[..n as usize], [Row::Places, Row::Light, Row::Beep, Row::Start, Row::End, Row::Limit, Row::Saver, Row::Voice, Row::Storm, Row::Call, Row::Questions, Row::About]);
    b.keys("uuum");
    assert!(!b.ui.kept.beep);
    b.keys("uuum");
    b.check(&SILENCE);
    assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::About));
    b.keys("xum");
    assert_eq!((b.ui.screen, b.ui.asking), (Screen::Uses, true));
    // With other languages in it there's a list of them, each by its own name. The mark is at the one it speaks, and choosing one changes the words at once.
    b.chip.bytes[letters::LANGUAGES as usize..][..tongues::PACK.len()].copy_from_slice(&tongues::PACK);
    b.hold(Key::Exit);
    b.ui.settle(&mut b.chip);
    let many = tongues::ALL.len();
    for (i, t) in tongues::ALL.iter().enumerate().map(|(i, t)| (i + 1, t.number)).chain([(0, 0)]) {
        b.hold(Key::Menu);
        let (rows, n) = b.ui.rows();
        b.keys(&"d".repeat(rows[..n as usize].iter().position(|&r| r == Row::Language).unwrap()));
        b.check(&SILENCE);
        b.keys("m");
        assert_eq!((b.ui.screen, b.ui.part, b.ui.row as usize), (Screen::Extra, Part::Tongues, if i == 0 { many } else { i - 1 }), "the one it speaks");
        for _ in 0..=many {
            b.check(&SILENCE);
            b.keys("u");
        }
        // Red changes nothing.
        b.keys("x");
        assert!(b.ui.screen == Screen::Settings && !b.ui.wants_words());
        b.keys("mdm");
        assert_eq!((b.ui.screen, b.ui.kept.lang, b.ui.wants_words()), (Screen::Settings, t, true));
        let l = Lang::read(&mut b.chip, t, Box::leak(Box::new([0; words::ROOM])));
        b.ui.speak(l);
        b.check(&SILENCE);
        assert!(!b.ui.wants_words());
        b.keys("x");
    }
}

/// The first line of the settings, for whoever doesn't know that the lime key does it, too. Red leads back to wherever one came from.
#[test]
fn places_in_the_settings() {
    let mut b = bench(USED);
    b.hold(Key::Menu);
    assert_eq!((b.ui.rows().0[0], b.ui.row), (Row::Places, 0));
    b.check(&SILENCE);
    b.keys("m");
    assert_eq!(b.ui.screen, Screen::Places);
    // Still without a place. The first digit of a ZIP code begins the question for it, and red leads back step by step.
    b.keys("9");
    assert_eq!((b.ui.screen, b.ui.digits), (Screen::Zip, 1));
    b.keys("xx");
    assert_eq!(b.ui.screen, Screen::Places);
    b.keys("x");
    assert_eq!((b.ui.screen, b.ui.row), (Screen::Settings, 0));
    b.keys("m98101m");
    assert_eq!((b.ui.screen, b.ui.kept.zip()), (Screen::Found, Some(98101)));
    b.check(&SILENCE);
    b.keys("m");
    b.hold(Key::Menu);
    b.check(&SILENCE);
    // Another one of them.
    b.keys("mddm98105mm");
    b.hold(Key::Menu);
    b.check(&SILENCE);
    assert_eq!((b.ui.kept.zip(), b.ui.kept.place), (Some(98105), 2));
    b.keys("mx");
    assert_eq!(b.ui.screen, Screen::Settings);
    b.keys("x");
    b.hold(Key::Band);
    assert_eq!(b.ui.screen, Screen::Places);
    b.keys("x");
    assert_eq!(b.ui.screen, Screen::Channel);
    // After the radio has asked where it is, there's no way into the settings either.
    b.ui.tell(Notice::Elsewhere);
    b.keys("m");
    assert_eq!((b.ui.screen, b.ui.slot), (Screen::Zip, 4));
    b.keys("xx");
    assert_eq!(b.ui.screen, Screen::Channel);
}

#[test]
fn the_blue_labels() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    for (d, screen, row) in [(2, Screen::Options, Row::Power), (6, Screen::Settings, Row::Light), (8, Screen::Settings, Row::Beep), (9, Screen::Settings, Row::Limit),
        (3, Screen::Settings, Row::Saver), (4, Screen::Settings, Row::Voice)] {
        b.hold(Key::Digit(d));
        assert_eq!((b.ui.screen, b.ui.rows().0[b.ui.row as usize]), (screen, row), "{d}");
        b.keys("x");
    }
    b.hold(Key::Digit(0));
    assert_eq!(b.ui.screen, Screen::Squelch);
    b.keys("5m");
    assert_eq!(b.ui.kept.squelch, 5);
    // Step and width belong to frequency mode, and the radio says so.
    b.hold(Key::Digit(1));
    assert_eq!(b.ui.notice(), Some(Notice::NotHere));
    b.keys("xo");
    b.hold(Key::Digit(1));
    assert_eq!(b.ui.rows().0[b.ui.row as usize], Row::Step);
}

/// So many milliseconds of this, ten at a time as the radio does it, and in which of them the receiver slept.
fn nap(b: &mut Bench, ms: u32, st: &Status) -> Vec<bool> {
    (0..ms / 10)
        .map(|_| {
            b.wait(10, st);
            b.ui.naps()
        })
        .collect()
}

#[test]
fn the_battery_saver() {
    let mut b = bench(USED);
    b.keys("5");
    assert!(!nap(&mut b, 9_900, &SILENCE).contains(&true), "not in the first ten seconds");
    // Three tenths of a second asleep, a little more than one awake, again and again.
    let n = nap(&mut b, 8_000, &SILENCE);
    let asleep = n.iter().filter(|&&n| n).count();
    assert!((570..=580).contains(&asleep), "{asleep} of 800");
    let longest = n.split(|&n| !n).map(|s| s.len()).max();
    assert_eq!((longest, n.split(|&n| n).skip(1).map(|s| s.len()).max()), (Some(30), Some(12)));
    b.check(&SILENCE);
    // Somebody is there: it stays awake, and for ten seconds after.
    assert!(!nap(&mut b, 3_000, &Status { audio: false, ..SPEECH }).contains(&true));
    assert!(!nap(&mut b, 9_900, &SILENCE).contains(&true) && nap(&mut b, 500, &SILENCE).contains(&true));
    // So does a key, and the talk button.
    b.keys("u");
    assert!(!nap(&mut b, 9_900, &SILENCE).contains(&true) && nap(&mut b, 500, &SILENCE).contains(&true));
    b.talk(true);
    b.talk(false);
    assert!(!nap(&mut b, 9_900, &SILENCE).contains(&true));
    // Not while it scans or shows who's there.
    for keys in ["s", "m"] {
        b.keys(keys);
        assert_eq!(nap(&mut b, 12_000, &SILENCE).contains(&true), keys == "m");
        b.keys("x");
    }
    b.hold(Key::Up);
    assert!(!nap(&mut b, 12_000, &SILENCE).contains(&true));
    b.keys("x");
    // Switched off, with the key that says SAVE.
    b.hold(Key::Digit(3));
    b.keys("m");
    b.check(&SILENCE);
    b.keys("x");
    assert!(!b.ui.kept.saver && !nap(&mut b, 12_000, &SILENCE).contains(&true));
}

/// Which of the owner's channels are on the watch list.
fn listed(b: &Bench) -> Vec<u16> {
    (0..b.ui.book.marks()).map(|i| b.ui.book.mark(i)).collect()
}

/// The owner's channels 1 to `n`, every 100 kHz from 146 MHz on, with these on the watch list. The radio is on the first one.
fn listener(n: u16, marks: &[u16]) -> Bench {
    let mut b = bench(USED);
    for i in 1..=n {
        write_mine(&mut b.chip.bytes, i, &format!("Number {i}"), 146_000_000 + i as u32 * 100_000, None, (0, 0), 0, 4);
        if marks.contains(&i) {
            b.chip.bytes[(i as usize - 1) * 32 + 16] = 0xFE;
        }
    }
    b.ui.settle(&mut b.chip);
    b.keys("b9m");
    b.keys("001");
    b.wait(WAIT, &SILENCE);
    assert_eq!(b.at(), (Group::Mine, 1));
    b
}

/// What it listens to, a hundred times a second.
fn rounds(b: &mut Bench, ms: u32, st: &Status) -> Vec<u32> {
    (0..ms / 10)
        .map(|_| {
            b.wait(10, st);
            b.check(st);
            b.ui.tuning().hears
        })
        .collect()
}

/// One after the other, without the time each one takes.
fn turns(all: &[u32]) -> Vec<u32> {
    let mut t = all.to_vec();
    t.dedup();
    t
}

/// Who's called in a digital voice stands on the left, and the number of the network (NAC) on the right, where the distance is otherwise.
#[test]
fn a_digital_voice_on_the_screen() {
    let mut b = bench(USED);
    b.hold(Key::Band);
    b.keys("98101m");
    b.wait(WAIT, &SILENCE);
    b.hold(Key::Exit);
    b.keys("b24");
    b.wait(WAIT, &SILENCE);
    assert!(b.ui.here.near.is_some());
    let call = Status { digital: Digital::Clear, group: 65_535, network: 0xF7E, ..SPEECH };
    let mut seen = vec![];
    for st in [SPEECH, Status { network: 0, ..call }, call, Status { network: 0x293, ..call }, Status { group: 1, ..call }, Status { digital: Digital::Secret, audio: false, group: 0, ..call }, SPEECH] {
        b.wait(20, &st);
        b.check(&st);
        seen.push(b.p.dots.clone());
    }
    // Each one says something else, and afterwards it's as it was.
    assert!((1..6).all(|i| (0..i).all(|k| seen[i] != seen[k])) && seen[6] == seen[0]);
}

/// The scan of the watch list may go on all day. After ten quiet seconds the receiver sleeps 0.3 seconds, and then everybody on the list has a turn. Every other scan stays awake.
#[test]
fn the_watch_list_and_the_battery_saver() {
    let mhz = |n: u32| 146_000_000 + n * 100_000;
    for marks in [&[2u16, 3, 4, 5, 6, 7][..], &[1, 3, 4], &[4], &[2, 3, 4, 5, 6, 7, 8, 9]] {
        let mut b = listener(9, marks);
        b.keys("aa");
        assert!(!nap(&mut b, CALM - 500, &SILENCE).contains(&true));
        b.wait(3_500, &SILENCE);
        // When each one was listened to, in steps of ten milliseconds: at least 90 of them in a row.
        let mut last: std::collections::HashMap<u32, i32> = Default::default();
        let (mut now, mut run, mut longest, mut asleep) = (0u32, 0, 0, 0);
        let everybody: std::collections::HashSet<u32> = marks.iter().map(|&n| mhz(n as u32)).collect();
        for t in 0..3_000 {
            b.wait(10, &SILENCE);
            let hz = if b.ui.naps() { 0 } else { b.ui.tuning().hears };
            asleep += (hz == 0) as i32;
            run = if hz == now { run + 1 } else { 1 };
            now = hz;
            if hz != 0 && run == 9 {
                assert!(everybody.contains(&hz), "{hz}");
                longest = longest.max(last.insert(hz, t).map_or(0, |was| t - was));
            }
        }
        let round = NAP as i32 / 10 + 10 * marks.len() as i32 + 2;
        assert!(last.len() == everybody.len() && longest <= round + 12, "{marks:?}: {} of {}, {longest} of {round}", last.len(), everybody.len());
        assert!((asleep - 3_000 * 30 / round).abs() < 60, "{marks:?}: asleep {asleep} of 3000");
        // A voice wakes it for good, and it stays there. The next round begins two seconds after that.
        let who = mhz(marks[0] as u32);
        while b.ui.naps() || b.ui.tuning().hears != who {
            b.wait(10, &SILENCE);
        }
        assert!(rounds(&mut b, 3_000, &SPEECH).iter().all(|&hz| hz == who) && !b.ui.naps());
        assert!(rounds(&mut b, 1_900, &SILENCE).iter().all(|&hz| hz == who));
        b.check(&SILENCE);
    }
    let mut b = listener(9, &[]);
    b.hold(Key::Up);
    assert!(!nap(&mut b, 20_000, &SILENCE).contains(&true));
}

/// Nor does the scan of the watch list miss a storm: now and then it looks in on the weather station, and then goes on where it was.
#[test]
fn the_watch_list_and_the_storm_alert() {
    let mut b = beginner();
    b.ui.kept.storm = true;
    for keys in ["b13", "b16"] {
        b.keys(keys);
        b.wait(WAIT, &SILENCE);
        b.hold(Key::Ab);
    }
    b.keys("xaa");
    let own = [family::hears(3), family::hears(6)];
    let (mut looks, mut longest, mut last) = (0, 0, [0u32; 2]);
    for i in 0..12_000u32 {
        b.wait(10, &SILENCE);
        if b.ui.naps() {
            continue;
        }
        let hz = b.ui.tuning().hears;
        match own.iter().position(|&o| o == hz) {
            Some(n) => (longest, last[n]) = (longest.max(i - last[n]), i),
            None => {
                assert_eq!(rules::used_for(hz), Use::Weather);
                looks += 1;
            }
        }
        assert_eq!(b.ui.screen, Screen::Scan);
    }
    assert!(looks > 50 && longest < 250, "{looks} looks, and somebody was without a turn for {longest}0 ms");
    // And when the station sends its alarm it's told, and red leads back.
    while b.ui.outlook == 0 {
        b.wait(10, &SILENCE);
    }
    b.wait(ALARM + 20, &SPEECH);
    assert_eq!((b.ui.notice(), b.at().0), (Some(Notice::Storm), Group::Weather));
    b.check(&SPEECH);
    b.keys("xx");
    assert_eq!((b.ui.screen, b.at()), (Screen::Channel, (Group::Family, 6)));
}

#[test]
fn putting_channels_on_the_watch_list() {
    let mut b = bench(USED);
    // Nobody is on it yet. Whoever wants to scan it sees the empty list, and that says what to do.
    b.hold(Key::Digit(7));
    assert!(b.ui.is_small());
    b.check(&SILENCE);
    b.keys("x");
    // One of the owner's own: only its mark changes, and nothing is erased.
    b.keys("b9m");
    b.keys("x007");
    b.wait(WAIT, &SILENCE);
    assert_eq!(b.at(), (Group::Mine, 7));
    let (before, erased) = (b.chip.bytes.clone(), b.chip.erased);
    b.option(Row::Watch);
    b.check(&SILENCE);
    assert_eq!((listed(&b), b.ui.screen, b.ui.value), (vec![7], Screen::Options, 7));
    let changed: Vec<usize> = (0..before.len()).filter(|&i| before[i] != b.chip.bytes[i]).collect();
    assert_eq!((changed, b.chip.erased), (vec![6 * 32 + 16], erased));
    // The same line takes it off again.
    b.keys("m");
    assert_eq!(listed(&b), []);
    b.keys("mx");
    assert_eq!((listed(&b), b.ui.screen), (vec![7], Screen::Channel));
    // The radio is turned off and on.
    let kept = Kept::read(&b.ui.kept.write());
    b.ui = Ui::start(kept, &mut b.chip);
    b.ui.settle(&mut b.chip);
    b.keys("x");
    assert_eq!(listed(&b), [7]);
    // A repeater from the lists is kept as one of the owner's own, because in the next town the lists have others. The radio stays where it is.
    b.hold(Key::Band);
    b.keys("98101m");
    b.wait(WAIT, &SILENCE);
    b.hold(Key::Exit);
    b.keys("b24");
    b.wait(WAIT, &SILENCE);
    let (at, h) = (b.at(), b.ui.here);
    assert!(at == (Group::Ham, 4) && h.near.is_some(), "{at:?}");
    let many = b.ui.book.mine();
    b.option(Row::Watch);
    b.check(&SILENCE);
    let n = listed(&b)[0];
    let c = b.ui.book.at(&mut b.chip, Place { group: Group::Mine, n }, &b.ui.kept).unwrap();
    assert_eq!((listed(&b), b.at(), b.ui.book.mine()), (vec![2, 7], at, many + 1));
    assert_eq!((c.hears, c.talks, c.wants, c.sends), (h.hears, h.talks, h.wants, h.sends));
    // It knows that this is the one, takes it off, and puts it on again without a second copy.
    assert_eq!(b.ui.value, 2);
    b.keys("m");
    b.check(&SILENCE);
    assert_eq!((listed(&b), b.ui.value), (vec![7], 0));
    b.keys("mx");
    assert_eq!((listed(&b), b.ui.book.mine()), (vec![2, 7], many + 1));
    // The key that says TDR scans it at once.
    b.hold(Key::Digit(7));
    assert_eq!(b.ui.screen, Screen::Scan);
    let t = turns(&rounds(&mut b, 2_000, &SILENCE));
    assert!(t.windows(2).all(|w| w[0] != w[1]) && t.iter().all(|&hz| hz == h.hears || hz == 155_700_000), "{t:?}");
    b.keys("x");
    assert_eq!(b.at(), at);
    // A family channel has no name of its own. As one of the owner's it gets one, which says the same in every language.
    b.keys("b1");
    b.keys("x15");
    b.wait(WAIT, &SILENCE);
    b.option(Row::Watch);
    let c = b.ui.book.at(&mut b.chip, Place { group: Group::Mine, n: 3 }, &b.ui.kept).unwrap();
    assert_eq!((listed(&b), c.hears, c.name), (vec![2, 3, 7], family::hears(15), Name::Own(*b"FRS 15          ")));
    // Somebody who never stops talking may be on it, too: it's also the list of one's favorites. But nobody waits for them (`the_scan_of_the_watch_list`).
    b.keys("x*");
    b.wait(WAIT, &SILENCE);
    let weather = b.ui.here.hears;
    b.option(Row::Watch);
    b.keys("xaa");
    let t = turns(&rounds(&mut b, 5_000, &SILENCE));
    assert!(listed(&b).len() == 4 && t.contains(&155_700_000) && !t.contains(&weather), "{t:?}");
}

#[test]
fn a_full_watch_list() {
    let mut b = listener(12, &[2, 3, 4, 5, 6, 7, 8, 9]);
    assert_eq!(listed(&b).len(), MARKS as usize);
    // There's no room, the line says so, and the green key does nothing.
    let before = b.chip.bytes.clone();
    b.option(Row::Watch);
    b.check(&SILENCE);
    assert!(b.ui.screen == Screen::Options && b.chip.bytes == before && listed(&b).len() == 8);
    b.keys("x");
    // One of them can still be taken off, and then there's room for this one.
    b.keys("u");
    b.option(Row::Watch);
    b.keys("x");
    assert_eq!((b.at().1, listed(&b)), (2, vec![3, 4, 5, 6, 7, 8, 9]));
    b.keys("d");
    b.option(Row::Watch);
    b.check(&SILENCE);
    assert_eq!(listed(&b), [1, 3, 4, 5, 6, 7, 8, 9]);
    // More marks than there's room for, from a computer: the first eight count.
    let b = listener(12, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    assert_eq!(listed(&b), [1, 2, 3, 4, 5, 6, 7, 8]);
}

/// The mark has 32 changes. After those the channel is written anew, and it goes on.
#[test]
fn a_mark_that_has_changed_often() {
    let mut b = listener(3, &[]);
    b.keys("m");
    let (rows, n) = b.ui.rows();
    let at = rows[..n as usize].iter().position(|&r| r == Row::Watch).unwrap();
    b.keys(&"d".repeat(at));
    let others = b.chip.bytes[32..32_768].to_vec();
    for k in 1..=100u32 {
        let erased = b.chip.erased;
        b.keys("m");
        // Once in a while the display says that it's saving, and comes back to this line by itself.
        for _ in 0..20 {
            b.check(&SILENCE);
            b.wait(20, &SILENCE);
            b.ui.probe(&mut b.chip);
        }
        assert_eq!((listed(&b) == [1], b.ui.screen, b.ui.row as usize), (k % 2 == 1, Screen::Options, at), "change {k}");
        assert_eq!(b.chip.erased > erased, k > 32 && (k - 33) % 32 == 0, "change {k}");
    }
    assert_eq!(b.chip.bytes[32..32_768], others[..]);
}

/// What else happens to the owner's channels: the marks go along.
#[test]
fn the_watch_list_follows_its_channels() {
    let work = |b: &mut Bench| {
        for _ in 0..30 {
            b.check(&SILENCE);
            b.wait(20, &SILENCE);
            b.ui.probe(&mut b.chip);
        }
    };
    let mut b = listener(6, &[2, 5]);
    b.open(Part::Edit);
    b.check(&SILENCE);
    // The second one goes down two lines.
    b.keys("dmdddmddm");
    work(&mut b);
    assert_eq!(listed(&b), [4, 5]);
    let c = b.ui.book.at(&mut b.chip, Place { group: Group::Mine, n: 4 }, &b.ui.kept).unwrap();
    assert_eq!(c.hears, 146_200_000);
    // The one before them is deleted: numbers stay with their channels.
    b.keys("uuumddddmm");
    work(&mut b);
    assert_eq!(listed(&b), [4, 5]);
    // And one on the list. Behind these six there are three more.
    b.keys("ddmddddmm");
    work(&mut b);
    assert_eq!((listed(&b), b.ui.book.mine()), (vec![5], 9 - 2));
    b.hold(Key::Exit);
    b.check(&SILENCE);
}

#[test]
fn hands_free() {
    let mut b = bench(Kept { hands_free: 2, ..USED });
    // Ten milliseconds each, as the radio does it.
    let say = |b: &mut Bench, ms: u32, loud: u8, st: &Status| {
        for _ in 0..ms / 10 {
            b.wait(10, st);
            b.ui.voice(loud, st, &mut b.chip);
        }
        b.check(st);
        b.ui.permit().is_some()
    };
    // Where talking is off, a voice does nothing, and there's no notice either.
    assert!(!say(&mut b, 2_000, 200, &SILENCE));
    assert_eq!((b.ui.screen, b.ui.invites()), (Screen::Channel, false));
    b.ui.kept.owner.family_talk = true;
    assert!(b.ui.invites() && !say(&mut b, 1_000, 60, &SILENCE), "too soft");
    // A click is no voice.
    assert!(!say(&mut b, 20, 200, &SILENCE) && !say(&mut b, 500, 5, &SILENCE));
    assert!(say(&mut b, 30, 100, &SILENCE), "a voice is");
    // It goes on through short pauses and over softer words, and ends after a long one.
    assert!(say(&mut b, 1_000, 5, &SILENCE) && say(&mut b, 2_000, 78, &SILENCE) && say(&mut b, 1_100, 5, &SILENCE));
    assert!(!say(&mut b, 200, 5, &SILENCE));
    assert_eq!(b.ui.screen, Screen::Channel);
    // Right after that, after a key and after somebody else it's deaf for a moment.
    assert!(!say(&mut b, 300, 200, &SILENCE) && say(&mut b, 300, 200, &SILENCE));
    say(&mut b, 2_000, 5, &SILENCE);
    b.keys("u");
    assert!(!say(&mut b, 400, 200, &SILENCE));
    say(&mut b, 2_000, 5, &SILENCE);
    assert!(!say(&mut b, 3_000, 200, &Status { audio: false, ..SPEECH }), "not into somebody's words");
    assert!(!say(&mut b, 400, 200, &SILENCE) && say(&mut b, 300, 200, &SILENCE));
    // A noise that never ends: after two minutes that's it, until it has been quiet once.
    say(&mut b, 119_000, 200, &SILENCE);
    assert!(b.ui.permit().is_some());
    assert!(!say(&mut b, 60_000, 200, &SILENCE));
    assert_eq!(b.ui.notice(), Some(Notice::TimesUp));
    say(&mut b, 5_000, 5, &SILENCE);
    assert_eq!(b.ui.screen, Screen::Channel);
    // The button takes over, and then only the button ends it.
    assert!(say(&mut b, 100, 200, &SILENCE));
    b.talk(true);
    assert!(say(&mut b, 5_000, 5, &SILENCE));
    b.talk(false);
    assert!(b.ui.permit().is_none());
    // Not with an empty battery, not in a menu, not when it's off. Three steps, from loud to soft.
    say(&mut b, 1_000, 5, &SILENCE);
    assert!(!say(&mut b, 500, 200, &Status { flat: true, ..SILENCE }));
    b.keys("m");
    assert!(!say(&mut b, 1_000, 200, &SILENCE));
    b.keys("x");
    for (step, soft, loud) in [(1, 110, 120), (2, 80, 90), (3, 55, 65), (0, 255, 255)] {
        b.ui.kept.hands_free = step;
        say(&mut b, 2_000, 5, &SILENCE);
        assert!(!say(&mut b, 500, soft, &SILENCE), "{step}");
        assert_eq!(say(&mut b, 500, loud, &SILENCE), step > 0, "{step}");
        say(&mut b, 3_000, 5, &SILENCE);
    }
    // An ear on the microphone, so no sleep for the receiver.
    b.ui.kept.hands_free = 1;
    assert!(!nap(&mut b, 12_000, &SILENCE).contains(&true));
    // Nobody's finger is on the talk button, so any key ends the transmission, and does its job.
    b.ui.kept.hands_free = 2;
    say(&mut b, 2_000, 5, &SILENCE);
    for (k, to) in [("m", Screen::Options), ("7", Screen::Channel), ("b", Screen::Groups)] {
        assert!(say(&mut b, 300, 200, &SILENCE), "{k}");
        b.keys(k);
        assert_eq!((b.ui.permit(), b.ui.screen), (None, to), "{k}");
        assert!(!say(&mut b, 400, 200, &SILENCE), "deaf for a moment");
        b.keys(if to == Screen::Channel { "" } else { "x" });
        say(&mut b, 2_000, 5, &SILENCE);
    }
    // But fingers land on keys while they hold the button, even if it began with a voice.
    assert!(say(&mut b, 300, 200, &SILENCE));
    b.talk(true);
    b.keys("mb7");
    b.hold(Key::Exit);
    assert!(say(&mut b, 300, 5, &SILENCE));
    b.talk(false);
    say(&mut b, 2_000, 5, &SILENCE);
    // The red key ends everything the radio does by itself: in the middle of talking, and from wherever it is.
    assert!(say(&mut b, 300, 200, &SILENCE));
    b.hold(Key::Exit);
    assert_eq!((b.ui.permit(), b.ui.kept.hands_free), (None, 0));
    assert!(!say(&mut b, 3_000, 255, &SILENCE));
    b.ui.kept.hands_free = 1;
    b.keys("m");
    b.hold(Key::Exit);
    assert_eq!(b.ui.kept.hands_free, 0);
    assert!(!say(&mut b, 3_000, 255, &SILENCE));
}

#[test]
fn locked_keys_and_an_open_squelch() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    b.keys("5");
    b.hold(Key::Star);
    b.check(&SILENCE);
    for k in ["7", "u", "m", "b", "x", "#"] {
        b.keys(k);
        assert_eq!((b.at().1, b.ui.notice()), (5, Some(Notice::Locked)));
    }
    b.hold(Key::Exit);
    b.wait(EXPLAIN, &SILENCE);
    assert_eq!((b.ui.screen, b.ui.locked), (Screen::Channel, true));
    b.talk(true);
    assert!(b.ui.permit().is_some(), "talking works");
    b.talk(false);
    b.hold(Key::Star);
    b.keys("7");
    assert_eq!(b.at().1, 7);
    // Side key 1 held: everything is heard until it's held again, or the red key is.
    b.ui.kept.codes[6] = 12;
    b.keys("d7");
    b.hold(Key::Side1);
    assert_eq!((b.ui.tuning().squelch, b.ui.tuning().tone), (0, Tone::None));
    b.check(&SPEECH);
    // Nothing but noise is nobody.
    let noise = Status { signal: false, ..SPEECH };
    b.wait(60_000, &noise);
    b.check(&noise);
    assert_eq!(b.heard(b.ui.on()), None);
    b.hold(Key::Exit);
    assert_eq!((b.ui.tuning().squelch, b.ui.tuning().tone), (3, codes::tone(12)));
    // Squelch 0 does the same for good. A scan needs one that closes.
    b.ui.kept.squelch = 0;
    b.check(&noise);
    b.hold(Key::Up);
    assert_eq!(b.ui.tuning().squelch, 1);
}

// --- everything at once ---

/// Radio sense goes on until it stops at this station.
fn somebody_on_the_air(b: &mut Bench, hz: u32) {
    for _ in 0..8_000 {
        let Some(p) = b.ui.probe(&mut b.chip) else { break };
        let a = match p {
            Probe::Level(t) => Answer::Level(-60 - (t.hears.abs_diff(hz) / 300).min(62) as i16),
            Probe::Tone { .. } => Answer::Tone(Some(Tone::Ctcss(1148))),
            _ => panic!(),
        };
        b.ui.answer(a, 6, &mut b.chip);
        b.wait(6, &SILENCE);
    }
}

/// What somebody did last. If the test fails it tells.
struct Steps(u32, Vec<String>);

impl Drop for Steps {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("seed {}: {}", self.0, self.1[self.1.len().saturating_sub(14)..].join(" / "));
        }
    }
}

/// Somebody who presses anything at any time. Whatever they do: the picture is right, the radio transmits only with the rules' leave, on
/// the channel it shows, while the button is down, and the red key held always leads home.
fn anything(seed: u32) -> (Vec<Screen>, u32) {
    let mut x = seed;
    let mut random = |n: u32| {
        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (x >> 8) % n
    };
    let mut b = bench(Kept { zips: [98101, 0, 98040, 0, 0], set_up: seed % 2 == 0, owner: if seed > 2 { EVERYTHING } else { Owner::NEW }, ..USED });
    let ids = tongues::ids();
    b.ui.speak(tongues::lang(ids[seed as usize % ids.len()]));
    b.ui.kept.hands_free = seed as u8 % 4;
    b.ui.kept.storm = seed % 2 == 0;
    let mut keys = vec![Key::Up, Key::Down, Key::Menu, Key::Menu, Key::Menu, Key::Exit, Key::Band, Key::Band, Key::Ab, Key::Vfo, Key::Vfo, Key::Star, Key::Hash, Key::Hash, Key::Side1];
    if seed % 3 == 2 {
        // The light. Now and then this one calls for help, too, and that lasts.
        keys.extend([Key::Side2; 3]);
    }
    let (mut seen, mut talks, mut caught, mut texted) = (Vec::new(), 0, 0, 0);
    let mut steps = Steps(seed, vec![]);
    for _ in 0..8_000 {
        let st = [SILENCE, SILENCE, SPEECH, Status { audio: false, ..SPEECH }, Status { flat: random(4) == 0, battery: 0, ..SILENCE }][random(5) as usize];
        let what = random(12);
        steps.1.push(format!("{:?} {what} {}", b.ui.screen, if st.somebody() { "voice" } else if st.signal { "signal" } else { "" }));
        match what {
            0..=6 => {
                let i = random(keys.len() as u32 + 8) as usize;
                let k = keys.get(i).copied().unwrap_or(Key::Digit(random(10) as u8));
                let press = [Press::Tap, Press::Tap, Press::Tap, Press::Hold, Press::Repeat][random(5) as usize];
                steps.1.push(format!("{k:?} {press:?}"));
                b.ui.key(k, press, &mut b.chip);
                if k == Key::Side2 {
                    // The light wakes nobody.
                    b.wait(5, &st);
                }
            }
            7 | 8 => b.ui.talk(random(2) == 0, &st, &mut b.chip),
            9 => b.wait([10, 300, 1_100, 7_000, 61_000][random(5) as usize], &st),
            _ => b.wait(33, &st),
        }
        if !st.audio {
            // Whatever goes on, there may be a noise.
            for _ in 0..random(5) {
                let loud = random(256) as u8;
                b.ui.voice(loud, &st, &mut b.chip);
            }
        }
        // With music, and nobody to wait for, the receiver sleeps all the time.
        if b.ui.naps() && (b.ui.music() == 0 || b.ui.guards()) {
            // An app that has the receiver for itself asks for it, and then it doesn't sleep (`src/main.rs`).
            let asks = b.ui.probe(&mut b.chip).is_some() && b.ui.screen != Screen::Extra;
            assert!(b.ui.permit().is_none() && !st.signal && b.ui.kept.saver && b.ui.kept.hands_free == 0 && !asks,
                "seed {seed}: asks {asks}, {st:?}, on {:?} for {}, {:?}", b.ui.screen, b.ui.calm(), b.ui.kept);
        }
        if b.ui.wanders() && random(2) == 0 {
            let hz = b.ui.rover.hz + random(9) * 1_000_000 + 7_500;
            somebody_on_the_air(&mut b, hz);
            if b.ui.screen == Screen::Scan && random(3) > 0 {
                b.wait(33, &SPEECH);
            }
        }
        // The modem, with some texts from others, and what goes out by itself.
        if b.ui.texts() {
            if b.ui.texting && random(2) == 0 {
                b.ui.text_sent(&mut b.chip);
            }
            if !b.ui.texting {
                if random(6) == 0 {
                    texts::somebody_writes(&mut b, random(3) as u16);
                }
                b.ui.text_round(st.signal, st.flat, &mut b.chip);
            }
            texted += b.ui.texting as u32;
        }
        // Whoever asks gets an answer.
        if let Some(p) = b.ui.probe(&mut b.chip) {
            let a = match p {
                Probe::Level(_) => Answer::Level(-130 + random(90) as i16),
                Probe::Count { .. } => Answer::Count(Some(462_550_000 + random(2) * 12_500).filter(|_| random(3) > 0)),
                Probe::Tone { .. } => Answer::Tone(Some(codes::sorted(random(3) as u16 * 90)).filter(|&t| t != Tone::None)),
                Probe::Sideband(hz) => {
                    assert!(b.ui.screen == Screen::Extra && (LOWEST..=HIGHEST).contains(&hz) && hz % 10 == 0);
                    Answer::Level(-130 + random(90) as i16)
                }
                Probe::Trace(what) => {
                    let off = ((what & (super::finder::VOICE - 1)) * 50).wrapping_sub(b.ui.here.hears / 50 * 50);
                    let silent = what & super::finder::VOICE == 0 || what >> super::finder::BEEP == 0;
                    assert!(b.ui.screen == Screen::Extra && matches!(off, 0 | 10_000 | 25_000) && silent, "{off}");
                    Answer::Level(-130 + random(120) as i16)
                }
                Probe::Morse(what) => {
                    assert!(b.ui.screen == Screen::Extra && (what & super::keying::AIR != 0) == b.ui.hides());
                    Answer::Level(0)
                }
                Probe::Dial(hz) => {
                    assert!(b.ui.screen == Screen::Extra && (87_800_000..=108_000_000).contains(&hz) && hz % 100_000 == 0);
                    if random(3) > 0 { Answer::Level(-80 + random(40) as i16) } else { Answer::Gone }
                }
            };
            b.ui.answer(a, 200, &mut b.chip);
        }
        b.check(&st);
        if !seen.contains(&b.ui.screen) {
            seen.push(b.ui.screen);
        }
        // A finger on a key while talking, or not: that's a touch tone, or not.
        if b.ui.dials() {
            let finger = b.ui.now / 7 % 20;
            let tone = b.ui.touch(finger as u8);
            assert!(tone <= 16 && b.ui.permit().is_some() && !b.ui.locked);
            b.check(&st);
        }
        assert!(!b.ui.kept.owner.anywhere || seed % 3 == 2);
        assert!(!b.ui.alarm || b.ui.kept.owner.anywhere && b.ui.screen == Screen::Channel && b.ui.music() == 0 && b.ui.permit().is_none() && !b.ui.naps());
        if let Some(p) = b.ui.permit() {
            talks += 1;
            let here = b.ui.book.at(&mut b.chip, b.ui.on(), &b.ui.kept).unwrap();
            assert!(b.ui.held && b.ui.screen == Screen::Talking || (b.ui.texts() || b.ui.hides() && here.talks > 144_000_000 && b.ui.kept.owner.ham) && b.ui.texting && here.talks == here.hears);
            assert!(p.hz() == here.talks && p.tone() == here.sends);
            assert_eq!(Ok(p), rules::permit(here.talks, here.wide, here.power, here.sends, &b.ui.kept.owner));
            assert!(b.ui.texting || b.ui.now.wrapping_sub(b.ui.since) < b.ui.limit());
        }
        // Some screens are far from the beginning: somebody goes there now and then.
        if b.ui.screen == Screen::Channel && !b.ui.locked && random(20) == 0 {
            match random(9) {
                6 => b.keys("b5"),
                8 => {
                    // The messages, and one of the phrases.
                    texts::introduced(&mut b, seed);
                    b.open(Part::Texts);
                    b.keys("mdm");
                }
                4 | 7 => {
                    // What it has found so far, and then on with it. Its number depends on the groups that are out of sight.
                    let n = b.ui.groups().0.iter().position(|&g| g == Group::Caught).unwrap() + 1;
                    b.keys(&format!("b{}", n % 10));
                    if b.ui.screen == Screen::Channel {
                        b.hold(Key::Up);
                    }
                }
                5 => b.hold(Key::Band),
                0 if seed % 3 == 2 && random(8) == 0 => {
                    b.call_for_help();
                    b.keys("m");
                }
                0 => b.keys("mum"),
                1 => b.hold(Key::Menu),
                2 => {
                    b.hold(Key::Menu);
                    b.keys("um");
                }
                _ => b.keys("s"),
            }
        }
        // Locked keys stay locked for good if nobody knows the trick.
        if b.ui.locked && random(8) == 0 {
            b.hold(Key::Star);
        }
        if !b.ui.wanders() {
            let p = b.ui.on();
            // Or at the weather station.
            if b.ui.outlook != 0 {
                assert!(b.ui.kept.storm && b.ui.permit().is_none() && rules::used_for(b.ui.tuning().hears) == Use::Weather);
                b.ui.stay();
            }
            // Among the bars it goes from one of the station's channels to the next, and it's still on the one from before.
            let sub = b.ui.book.sub;
            if b.ui.screen == Screen::Busy {
                b.ui.book.sub = b.ui.value;
            }
            let c = b.ui.book.at(&mut b.chip, p, &b.ui.kept).unwrap_or_else(|| panic!("nobody at {p:?}, on {:?}, {} caught, the last one was {:?}", b.ui.screen, b.ui.book.last(Group::Caught, true), b.ui.kept.last));
            b.ui.book.sub = sub;
            let direct = b.ui.direct;
            assert!(!direct || c.talks != 0 && c.talks != c.hears, "directly, but there's no repeater");
            let hears = if direct { c.talks } else { c.hears };
            if rules::is_music(hears) && b.ui.screen != Screen::Talking {
                assert_eq!(b.ui.music(), hears, "the music is what the screen says");
                assert_eq!(b.ui.tuning().hears, b.ui.there.hears, "calls come in where the red key goes");
            } else {
                assert_eq!((b.ui.tuning().hears, b.ui.music()), (hears, 0), "the radio is where the screen says: {:?}, {:?} chosen, {:?} is its own, on the list {:?}", b.ui.screen, b.ui.pick, b.at(), listed(&b));
            }
        }
        // What radio sense has found is gone when the radio is turned off, and so is the leave to talk anywhere.
        let mut kept = b.ui.kept;
        kept.owner.anywhere = false;
        kept.at[Group::Caught as usize] = 1;
        for g in [&mut kept.group, &mut kept.last.group, &mut kept.left] {
            if *g == Group::Caught {
                *g = Group::Family;
            }
        }
        if b.ui.kept.last.group == Group::Caught {
            kept.last = Place::FIRST;
        }
        assert_eq!(Kept::read(&kept.write()), kept);
        caught = caught.max(b.ui.book.count(Group::Caught, false));
        if b.ui.screen == Screen::Zip && random(2) == 0 {
            // Somebody who knows where they are.
            b.keys(["98101", "98040", "98399", "60601"][random(4) as usize]);
        }
        if random(40) == 0 && b.ui.screen != Screen::Talking && !b.ui.locked {
            b.hold(Key::Exit);
            assert_eq!(b.ui.screen, Screen::Channel);
        }
    }
    assert!(seed < 3 || talks > 30, "talked only {talks} times");
    assert!(caught >= 3, "radio sense found only {caught}");
    (seen, texted)
}

/// The storm alert: a look at the nearest weather station every four seconds. Its alarm, and only that, takes the radio there.
#[test]
fn storm_alert() {
    let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], storm: true, saver: false, ..USED });
    b.keys("b15");
    (b.ui.reading, b.ui.check) = (READ, b.ui.now.wrapping_add(10_000_000));
    let (five, station) = (family::hears(5), b.ui.book.at(&mut b.chip, Place { group: Group::Weather, n: 1 }, &b.ui.kept).unwrap().hears);
    // What it hears where, in steps of 10 ms. Returns how often it looked, the longest look, and after how long it said something.
    let run = |b: &mut Bench, ms: u32, there: &Status, here: &Status| {
        let (mut looks, mut longest, mut now, mut said) = (0, 0, 0, None);
        for i in 0..ms / 10 {
            let t = b.ui.tuning();
            assert!(t.hears == b.ui.here.hears && t.tone != Tone::Ctcss(codes::ALARM) || (t.hears, t.tone) == (station, Tone::Ctcss(codes::ALARM)));
            let looking = b.ui.outlook != 0;
            // The chip needs a moment to know: 60 ms for a signal, 200 for a tone.
            now = if looking { now + 10 } else { 0 };
            (looks, longest) = (looks + (now == 10) as u32, longest.max(now));
            let st = if !looking { *here } else { Status { signal: there.signal && now > 60, audio: there.audio && now > 200, ..SILENCE } };
            b.wait(10, &st);
            if b.ui.notice() == Some(Notice::Storm) && said.is_none() {
                said = Some(i * 10);
            }
        }
        (looks, longest, said)
    };
    let talks = Status { signal: true, ..SILENCE };
    let alarm = Status { signal: true, audio: true, ..SILENCE };
    // The forecast goes on day and night: a short look every four seconds, and the channel stays.
    let (looks, longest, _) = run(&mut b, 60_000, &talks, &SILENCE);
    assert!((14..=16).contains(&looks) && longest <= LOOK + 20 && b.at() == (Group::Family, 5), "{looks} {longest}");
    b.check(&SILENCE);
    // No station in reach: a very short one.
    assert!(run(&mut b, 20_000, &SILENCE, &SILENCE).1 <= NOBODY + 20);
    // Nobody is cut off for it.
    run(&mut b, 200, &SILENCE, &SILENCE);
    assert_eq!(run(&mut b, 20_000, &talks, &SPEECH).0, 0);
    // The alarm lasts ten seconds, and begins whenever it likes.
    for begins in [0, 1_000, 2_500, 3_990] {
        b.keys("b15");
        run(&mut b, 5_000 + begins, &talks, &SILENCE);
        // Five seconds at most, and there are five more for the owner's ears.
        let said = run(&mut b, 5_100, &alarm, &SILENCE).2;
        assert_eq!((b.at(), b.ui.tuning().hears, b.ui.tuning().tone), ((Group::Weather, 1), station, Tone::None));
        assert!(said.is_some(), "nobody was told");
        b.check(&alarm);
        // Then it stays there: no more looks, and the station is heard.
        b.wait(EXPLAIN, &alarm);
        assert_eq!((b.at(), run(&mut b, 20_000, &talks, &alarm).0), ((Group::Weather, 1), 0));
        // The blue key leads back, and right after a key there's no look.
        b.keys("x");
        assert_eq!(run(&mut b, GRACE - 100, &talks, &SILENCE).0, 0);
        assert_eq!(b.at(), (Group::Family, 5));
    }
    // A bit of a tone, in music or in a voice, isn't an alarm.
    for _ in 0..200 {
        run(&mut b, 600, &alarm, &SILENCE);
        run(&mut b, 700, &talks, &SILENCE);
        assert_eq!(b.ui.notice(), None);
    }
    // A key or the talk button in the middle of a look: the radio is back on its channel at once.
    for what in 0..2 {
        while b.ui.outlook == 0 {
            b.wait(10, &SILENCE);
        }
        if what == 0 {
            b.keys("m");
        } else {
            b.talk(true);
            assert_eq!(b.ui.permit().map(|p| p.hz()), Some(five));
        }
        assert_eq!((b.ui.outlook, b.ui.tuning().hears), (0, five));
        b.talk(false);
        b.keys("x");
    }
    // Music goes on meanwhile, and gives way to the alarm.
    b.keys("b5");
    let music = b.ui.music();
    assert!(music != 0 && b.ui.guards());
    for _ in 0..800 {
        let st = if b.ui.outlook != 0 { talks } else { SILENCE };
        b.wait(10, &st);
        assert_eq!(b.ui.music(), music);
    }
    for _ in 0..600 {
        let st = if b.ui.outlook != 0 { alarm } else { SILENCE };
        b.wait(10, &st);
    }
    assert_eq!((b.at(), b.ui.music()), ((Group::Weather, 1), 0));
    // Switched off, it never looks.
    b.keys("b15");
    b.ui.kept.storm = false;
    assert_eq!(run(&mut b, 30_000, &alarm, &SILENCE).0, 0);
}

/// Music plays on the radio's other chip. Meanwhile the radio chip waits for calls on the last channel, and a call goes first.
#[test]
fn music_and_calls() {
    const PLAYING: Status = Status { music: true, dbm: -60, ..SILENCE };
    const CALL: Status = Status { audio: true, signal: true, ..PLAYING };
    let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], ..USED });
    b.keys("b15");
    b.wait(4_000, &SILENCE);
    // The fifth group, with the green key: the first four are above it.
    b.keys("bddddm");
    let five = family::hears(5);
    assert_eq!((b.at(), b.ui.tuning().hears, b.ui.naps()), ((Group::Music, 1), five, false));
    let first = b.ui.music();
    assert!(rules::is_music(first));
    b.check(&PLAYING);
    b.check(&SILENCE);
    // From station to station, for as long as they like: calls still come in on channel 5.
    for _ in 0..4 {
        b.keys("u");
        b.wait(5_000, &PLAYING);
        b.check(&PLAYING);
        assert!(b.ui.music() > first && b.ui.tuning().hears == five);
    }
    let station = b.ui.music();
    // With nobody around the receiver sleeps most of the time, and the music doesn't notice.
    (b.ui.reading, b.ui.check) = (READ, b.ui.now.wrapping_add(60_000));
    let naps = nap(&mut b, 12_000, &PLAYING);
    assert!(naps.contains(&true) && naps.contains(&false) && b.ui.music() == station);
    // A call while fingers are at the keys: the next press is still for the music. Then the call comes through.
    b.keys("d");
    b.wait(GRACE - 100, &CALL);
    b.keys("u");
    b.wait(GRACE - 100, &CALL);
    assert_eq!((b.at().0, b.ui.music()), (Group::Music, station));
    b.wait(200, &CALL);
    assert_eq!((b.at(), b.ui.music()), ((Group::Family, 5), 0));
    b.wait(BACK + 100, &SILENCE);
    assert_eq!(b.ui.music(), station);
    // A crackle isn't one.
    for _ in 0..20 {
        b.wait(CRACKLE - 50, &CALL);
        b.wait(10, &PLAYING);
    }
    assert_eq!(b.ui.music(), station);
    // A call: channel 5, and no music. It comes back when it has been quiet for a while.
    b.wait(CRACKLE, &CALL);
    assert_eq!((b.at(), b.ui.music(), b.ui.tuning().hears), ((Group::Family, 5), 0, five));
    b.check(&SPEECH);
    b.wait(2_000, &SPEECH);
    b.talk(true);
    assert_eq!(b.ui.permit().map(|p| p.hz()), Some(five));
    b.wait(3_000, &SILENCE);
    b.talk(false);
    b.wait(BACK - 100, &SILENCE);
    assert_eq!(b.ui.music(), 0);
    b.wait(200, &SILENCE);
    assert_eq!((b.ui.music(), b.ui.tuning().hears), (station, five));
    // The talk button calls channel 5, too. Nobody talks to a music station.
    b.talk(true);
    assert_eq!((b.ui.permit().map(|p| p.hz()), b.ui.music()), (Some(five), 0));
    b.talk(false);
    b.wait(BACK + 100, &SILENCE);
    assert_eq!(b.ui.music(), station);
    // Somebody who goes elsewhere after a call stays there.
    b.wait(CRACKLE, &CALL);
    assert_eq!(b.at(), (Group::Family, 5));
    b.keys("9");
    b.wait(20_000, &SILENCE);
    assert_eq!((b.at(), b.ui.music()), ((Group::Family, 9), 0));
    // In a menu a call doesn't take the screen away.
    b.keys("b5");
    b.keys("m");
    let (here, there) = (b.ui.kept.here(), b.ui.kept.last);
    let before = b.heard(there);
    b.wait(120_000, &SILENCE);
    b.wait(GRACE + 1_000, &CALL);
    assert!(b.ui.screen == Screen::Options && b.ui.music() != 0);
    assert!(b.heard(there) > before && b.heard(here).is_none(), "whose voice it was");
    b.keys("x");
    // The weather in between changes nothing: it never stops talking, so nobody waits for it. It's still the same channel that's heard beside the music, and that's where the button talks.
    b.keys("*");
    b.wait(4_000, &SILENCE);
    b.keys("b5");
    b.wait(4_000, &SILENCE);
    assert_eq!((b.ui.music() != 0, b.ui.kept.last), (true, there));
    b.wait(GRACE + 1_000, &CALL);
    assert_eq!(b.at(), (there.group, there.n));
    b.talk(true);
    assert_eq!(b.ui.permit().map(|p| p.hz()), Some(family::hears(there.n as u8)));
    b.talk(false);
    // With nobody but such stations before there's nobody to wait for, and nobody to talk to.
    b.ui.kept.last = Place { group: Group::Weather, n: 1 };
    b.keys("b5");
    b.ui.kept.last = Place { group: Group::Weather, n: 1 };
    b.ui.look_again(&mut b.chip);
    assert!(b.ui.music() != 0 && b.ui.naps());
    b.wait(GRACE + 1_000, &CALL);
    assert_eq!(b.at().0, Group::Music);
    b.talk(true);
    assert_eq!(b.ui.permit(), None);
    b.talk(false);
}

/// On the channel that the radio guards beside the music, somebody talks in a digital voice that nobody may hear, or sends only data, without an end. That's nobody's business here: a scan goes on from station to
/// station as always, and the screen says nothing about it.
#[test]
fn a_digital_voice_on_the_other_channel() {
    let picture = |b: &mut Bench, st: &Status| {
        let mut p = Picture::new();
        b.ui.draw_fresh(&mut p, st, &mut b.chip);
        (0..H).flat_map(|y| (0..W).map(move |x| (x, y))).map(|(x, y)| p.at(x, y)).collect::<Vec<_>>()
    };
    for digital in [Digital::Begins, Digital::Secret, Digital::Data] {
        let there = Status { signal: true, digital, group: 1_234, ..SILENCE };
        let mut b = bench(USED);
        b.wait(4_000, &SILENCE);
        b.keys("o885");
        b.wait(2_100, &there);
        assert_eq!(b.ui.music(), 88_500_000);
        assert!(picture(&mut b, &Status { music: true, dbm: -60, ..there }) == picture(&mut b, &Status { music: true, dbm: -60, ..SILENCE }), "{digital:?} beside the music");
        // The search goes by what the music chip says, and a scan through the stations of the list by time.
        b.hold(Key::Up);
        b.wait(200, &there);
        b.ui.finds(-95, &mut b.chip);
        assert_eq!((b.ui.music(), b.ui.seeks()), (88_700_000, true), "beside {digital:?}");
        let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], ..USED });
        b.wait(4_000, &SILENCE);
        b.keys("bddddm");
        b.wait(1_000, &there);
        assert_eq!(b.at().0, Group::Music);
        b.hold(Key::Up);
        let (mut station, mut since) = (b.ui.music(), 0);
        for i in 0..100 {
            b.wait(10, &there);
            if b.ui.music() != station {
                assert!(i + 1 - since >= MUSIC_HOP as usize / 10, "{} ms for a station, beside {digital:?}", 10 * (i - since));
                (station, since) = (b.ui.music(), i);
            }
        }
        assert!(since > 0);
    }
}

#[test]
fn a_digital_voice_leaves_nothing_on_the_screen() {
    let mut b = bench(USED);
    let kinds = [Digital::Begins, Digital::Clear, Digital::Secret, Digital::Data, Digital::None];
    for one in kinds {
        for two in kinds {
            for digital in [one, two] {
                let there = digital != Digital::None;
                b.check(&Status { signal: there, audio: digital == Digital::Clear, digital, group: if there { 1_234 } else { 0 }, ..SILENCE });
            }
        }
    }
}

/// The dial of an FM radio: 885 is 88.5, the arrows go in steps of 0.1, and a search stops where there's a station.
#[test]
fn music_by_hand() {
    const PLAYING: Status = Status { music: true, dbm: -60, ..SILENCE };
    let mut b = bench(USED);
    b.keys("o885");
    b.wait(2_100, &SILENCE);
    assert_eq!(b.ui.music(), 88_500_000);
    b.check(&PLAYING);
    b.keys("u");
    assert_eq!(b.ui.music(), 88_600_000);
    b.keys("1013");
    b.wait(2_100, &SILENCE);
    assert_eq!(b.ui.music(), 101_300_000);
    // Up through the dial. Nobody's there, until 101.9. One step more, to see that it was the top, and back to it.
    b.ui.finds(-80, &mut b.chip);
    b.hold(Key::Up);
    let mut heard = vec![b.ui.music()];
    while b.ui.screen == Screen::Scan {
        // By itself nothing happens: the music chip has to say something first.
        let here = b.ui.music();
        assert!(b.ui.seeks());
        b.wait(1_000, &SILENCE);
        assert_eq!(b.ui.music(), here);
        b.check(&SILENCE);
        b.ui.finds(if here == 101_900_000 { -60 } else { -80 }, &mut b.chip);
        heard.push(b.ui.music());
    }
    assert_eq!(heard, [101_400_000, 101_500_000, 101_600_000, 101_700_000, 101_800_000, 101_900_000, 102_000_000, 101_900_000]);
    // It plays on there like any other, also when it fades for a while.
    b.wait(5_000, &SILENCE);
    assert_eq!((b.ui.screen, b.ui.music(), b.ui.seeks()), (Screen::Channel, 101_900_000, false));
    b.check(&PLAYING);
}

/// What the music chip says 200 ms after it was tuned, in dBm: the stations, each with how strong it is on its own frequency, and noise. Beside a station it falls as on a real radio: by 6 dB after 100 kHz, then 11, 15, and 4 for each step more.
fn dial(stations: &[(u32, i16)], noise: i16) -> impl Fn(u32) -> i16 + '_ {
    move |hz| {
        let ripple = (hz / 100_000 * 7 % 5) as i16 / 2;
        stations.iter().map(|&(at, dbm)| dbm - match at.abs_diff(hz) / 100_000 {
            0 => 0,
            1 => 6,
            2 => 11,
            n => 3 + 4 * n as i16,
        }).max().unwrap_or(-107).max(noise + ripple)
    }
}

/// Holds an arrow: where does the search stop, and after how many steps?
fn search(b: &mut Bench, arrow: Key, says: &impl Fn(u32) -> i16) -> (u32, u32) {
    b.ui.finds(says(b.ui.music()) + SETTLED, &mut b.chip);
    b.hold(arrow);
    for steps in 1..500 {
        assert!(b.ui.seeks());
        b.wait(200, &SILENCE);
        b.ui.finds(says(b.ui.music()), &mut b.chip);
        if b.ui.screen != Screen::Scan {
            return (b.ui.music() / 100_000, steps);
        }
    }
    panic!("it goes around and around");
}

/// From station to station, up and down and around the end of the dial, in a quiet place and in one where the noise alone is as strong as a station somewhere else.
#[test]
fn the_search_stops_on_top_of_the_hills() {
    let stations = [(88_500_000, -55), (94_900_000, -48), (95_700_000, -60), (107_900_000, -58)];
    for noise in [-84, -76, -68] {
        let says = dial(&stations, noise);
        // Without a ZIP code it takes every tenth of a megahertz, because most of the world does. In America only the odd ones.
        for (zip, around) in [(0, 205), (98101, 103)] {
            let mut b = bench(Kept { zips: [zip, 0, 0, 0, 0], ..USED });
            b.keys("o885");
            b.wait(2_100, &SILENCE);
            for (arrow, all) in [(Key::Up, [949, 957, 1_079, 885, 949]), (Key::Down, [885, 1_079, 957, 949, 885])] {
                let mut steps = 0;
                for want in all {
                    let (at, n) = search(&mut b, arrow, &says);
                    assert_eq!(at, want, "{arrow:?}, noise of {noise} dBm, ZIP code {zip}");
                    steps += n;
                }
                assert!(steps < around * 3 / 2, "{steps} steps");
            }
        }
    }
}

/// A strong one that the lists know is a station although something louder is right beside it, and it goes before that: two stations so close together nobody gets a license for, so the other one is a clock in the radio, for example.
/// A weak one without a hill of its own isn't worth a stop.
#[test]
fn a_strong_station_in_a_shadow() {
    for (dbm, all) in [(-60, [903, 949]), (-66, [901, 949])] {
        let stations = [(90_100_000, -45), (94_900_000, -50)];
        let says = dial(&stations, -70);
        // KEXP is on 90.3, and 90.1 is nobody's in Seattle.
        let says = |hz: u32| if hz == 90_300_000 { dbm } else { says(hz) };
        let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], ..USED });
        b.keys("o885");
        b.wait(2_100, &SILENCE);
        assert_eq!(all.map(|_| search(&mut b, Key::Up, &says).0), all, "{dbm} dBm");
    }
}

/// Where there's nobody at all it goes on and on, until somebody stops it: the green key stays there, and the red one goes back to where it began.
#[test]
fn the_search_can_be_stopped() {
    for (key, at) in [("m", 89_500_000), ("x", 88_500_000)] {
        let mut b = bench(USED);
        b.keys("o885");
        b.wait(2_100, &SILENCE);
        b.ui.finds(-80, &mut b.chip);
        b.hold(Key::Up);
        for _ in 0..9 + 2 * 205 {
            b.ui.finds(-80, &mut b.chip);
        }
        assert_eq!((b.ui.music(), b.ui.seeks()), (89_500_000, true));
        b.keys(key);
        assert_eq!((b.ui.screen, b.ui.seeks(), b.ui.music()), (Screen::Channel, false, at));
    }
}

/// Time goes by as in the main loop: the scan's questions are answered by who's on the air, and where the receiver stays with them for 60 ms, their voice is in the speaker. `each` sees every frequency it was on.
fn live(b: &mut Bench, ms: u32, air: &[u32], each: impl FnMut(&Bench, u32)) {
    live_in(b, ms, |_, talks| if talks { -80 } else { -124 }, air, each);
}

/// The same where it isn't quiet: how strong it is on a frequency, with and without somebody who talks there.
fn live_in(b: &mut Bench, ms: u32, strong: impl Fn(u32, bool) -> i16, air: &[u32], mut each: impl FnMut(&Bench, u32)) {
    let (mut on, mut since) = (0, 0);
    for t in (0..ms).step_by(10) {
        if on != b.ui.tuning().hears {
            (on, since) = (b.ui.tuning().hears, t);
        }
        b.wait(10, &if air.contains(&on) && t - since >= 60 { SPEECH } else { Status { dbm: strong(on, air.contains(&on)), ..SILENCE } });
        each(b, b.ui.tuning().hears);
        if let Some(Probe::Level(q)) = b.ui.probe(&mut b.chip) {
            b.ui.answer(Answer::Level(strong(q.hears, air.contains(&q.hears))), 10, &mut b.chip);
            (on, since) = (0, t);
            // On the channel it's only asking the weather stations where it is.
            if b.ui.screen == Screen::Scan {
                each(b, q.hears);
            }
        }
    }
}

/// Police, fire and towns: each is one line, however many frequencies it has, and the radio looks through them by itself. The nearest one comes first, and behind them all the channels that they share.
#[test]
fn police_and_fire() {
    let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], storm: false, ..USED });
    b.wait(4_000, &SILENCE);
    b.keys("b8");
    assert_eq!(b.at(), (Group::Emergency, 1));
    let (all, shared) = (b.ui.book.count(Group::Emergency, false), 47);
    assert!(all > shared + 20, "{all}");
    let name = |b: &Bench| match b.ui.here.name {
        Name::Own(n) => String::from_utf8(n.to_vec()).unwrap().trim_end().to_string(),
        _ => String::new(),
    };
    // To the first one that has several frequencies.
    while b.ui.here.many < 5 {
        b.keys("u");
    }
    let (here, who, many) = (b.at(), name(&b), b.ui.here.many);
    assert!(!who.is_empty() && b.ui.here.kind > 0 && b.ui.here.near.is_some() && b.ui.here.talks != b.ui.here.hears || b.ui.kept.owner.anywhere, "{who}");
    // Nobody talks: after a moment it looks through them, and only through them, one after the other. What's on the screen says who that is, and doesn't change all the time.
    let mut heard = std::collections::BTreeSet::new();
    b.wait(QUICK, &SILENCE);
    live(&mut b, 200 + many as u32 * 25, &[], |b, hz| {
        heard.insert(hz);
        assert!(b.ui.screen == Screen::Scan && matches!(b.ui.here.name, Name::Own(n) if n == *who.as_bytes().iter().chain(&[b' '; 16]).copied().take(16).collect::<Vec<_>>()));
    });
    assert_eq!(heard.len(), many as usize, "all of them, and soon");
    b.check(&SILENCE);
    // Somebody talks: it stays for as long as they do, and a little longer.
    let there = *heard.iter().nth(many as usize / 2).unwrap();
    live(&mut b, 1_000 + many as u32 * 25, &[there], |_, _| {});
    live(&mut b, 5_000, &[there], |b, hz| assert!(hz == there && b.ui.stopped));
    b.check(&SPEECH);
    live(&mut b, GRACE - 200, &[], |_, hz| assert_eq!(hz, there));
    assert_eq!(name(&b), who);
    let mut went = false;
    live(&mut b, 1_500, &[], |_, hz| went |= hz != there);
    assert!(went, "then it goes on");
    // The green key stays on the frequency where it is, for good.
    live(&mut b, 1_000 + many as u32 * 25, &[there], |_, _| {});
    b.keys("m");
    live(&mut b, 8_000, &[], |_, hz| assert_eq!(hz, there));
    assert_eq!((b.ui.screen, b.at()), (Screen::Channel, here));
    // The next one with an arrow, from the middle of looking, too.
    b.keys("u");
    b.keys("d");
    b.wait(1_500, &SILENCE);
    assert_eq!((b.ui.screen, b.ui.pick.n), (Screen::Scan, here.1));
    b.keys("u");
    assert_eq!((b.ui.screen, b.at().1), (Screen::Channel, here.1 + 1));
    // And the whole group with an arrow held: some hundred channels, and a few seconds for all of them.
    b.hold(Key::Up);
    let (mut seen, mut hz) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    live(&mut b, 12_000, &[], |b, at| {
        seen.insert(b.ui.pick.n);
        hz.insert(at);
    });
    assert_eq!(seen.len(), all as usize, "every one of them has its turn");
    assert!(hz.len() > 200, "{}", hz.len());
    // Somebody on one of the last ones.
    let far = *hz.iter().last().unwrap();
    live(&mut b, 12_000, &[far], |_, _| {});
    assert!(b.ui.stopped && b.ui.tuning().hears == far);
}

/// In Seattle, on the first station of the list that has at least so many channels.
fn on_a_station(many: u16, kept: Kept) -> Bench {
    let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], ..kept });
    b.wait(4_000, &SILENCE);
    b.keys("b8");
    b.ui.tune(Place { group: Group::Emergency, n: 1 }, &mut b.chip);
    while b.ui.here.many < many {
        b.keys("u");
    }
    b
}

/// That it looks through a station's channels began by itself, so nobody should have to end it first: every key does what it does on the channel. Only green and red, pressed, stay on the frequency where it is.
#[test]
fn every_key_while_it_looks() {
    let digits = (0..10).map(Key::Digit);
    for key in digits.chain([Key::Star, Key::Hash, Key::Up, Key::Down, Key::Vfo, Key::Ab, Key::Band, Key::Side1, Key::Side2, Key::Menu, Key::Exit]) {
        for press in [Press::Tap, Press::Hold] {
            let (mut still, mut looks) = (on_a_station(5, USED), on_a_station(5, USED));
            looks.wait(1_500, &SILENCE);
            assert_eq!((still.ui.screen, looks.ui.screen), (Screen::Channel, Screen::Scan));
            let (at, hears) = (looks.at(), looks.ui.tuning().hears);
            for b in [&mut still, &mut looks] {
                b.ui.key(key, press, &mut b.chip);
                b.there();
                b.check(&SILENCE);
            }
            if press == Press::Tap && matches!(key, Key::Menu | Key::Exit) {
                looks.wait(5_000, &SILENCE);
                assert_eq!((looks.ui.screen, looks.at(), looks.ui.tuning().hears), (Screen::Channel, at, hears), "{key:?}");
            } else if key == Key::Side2 {
                // The light goes on, and the radio looks on.
                assert_eq!((looks.ui.screen, looks.ui.torch), (Screen::Scan, still.ui.torch));
            } else {
                let is = |b: &Bench| (b.ui.screen, b.at(), b.ui.notice(), b.ui.torch, b.ui.part);
                assert_eq!(is(&looks), is(&still), "{key:?} {press:?}");
            }
        }
    }
}

/// Beside a computer, noise alone is as strong as somebody far away: on Kara's desk up to -66 dBm. It stays the same on each channel, but one in ten is much louder than those around it, as it is there. The radio learns what's usual in each part of the dial, and then it's nearly as quick as anywhere.
/// Whoever stands out is found.
#[test]
fn police_and_fire_in_a_noisy_place() {
    let noise = |hz: u32, talks| {
        let own = (hz / 12_500).wrapping_mul(2_654_435_761) >> 16;
        let usual = if hz < 200_000_000 { -81 } else if hz < 600_000_000 { -96 } else { -100 };
        usual + (own % 8) as i16 - 4 + if own / 8 % 10 == 0 { 12 } else { 0 } + 15 * talks as i16
    };
    for begins in [-128, 20_000, -30_000, -40] {
        let mut b = on_a_station(60, Kept { storm: false, saver: false, ..USED });
        b.ui.levels = [begins; BARS];
        let many = b.ui.here.many as u32;
        b.wait(QUICK, &SILENCE);
        // At first it stops at many of them, and sees that it's only noise.
        live_in(&mut b, 9_000, noise, &[], |b, _| assert!(!b.ui.stopped));
        let mut all = std::collections::BTreeSet::new();
        live_in(&mut b, many * 25, noise, &[], |_, hz| _ = all.insert(hz));
        assert_eq!(all.len(), many as usize, "all of them in {} ms, after {begins}", many * 25);
        for hz in [all.first(), all.last()] {
            let hz = *hz.unwrap();
            live_in(&mut b, many * 25 + 500, noise, &[hz], |_, _| {});
            assert!(b.ui.stopped && b.ui.tuning().hears == hz, "{hz} after {begins}");
            live_in(&mut b, 2_500, noise, &[], |_, _| {});
        }
    }
}

/// A strong signal that the radio can't open, such as a digital voice of another kind, isn't noise, and neither is a channel that it skips. Whoever comes right after it isn't missed, even if they're just strong enough to be heard.
#[test]
fn the_neighbors_of_a_strong_signal() {
    let mut b = on_a_station(60, Kept { storm: false, saver: false, ..USED });
    let (many, mut round) = (b.ui.here.many as usize, vec![]);
    b.wait(QUICK, &SILENCE);
    live(&mut b, 3_000, &[], |_, hz| {
        if !round.contains(&hz) {
            round.push(hz);
        }
    });
    assert_eq!(round.len(), many);
    let pairs: Vec<_> = (0..many).map(|i| (round[i], round[(i + 1) % many])).filter(|(a, b)| a / 20_000_000 == b / 20_000_000).collect();
    assert!(pairs.len() > 10);
    for (strong, weak) in pairs {
        for skips in [false, true] {
            let mut b = on_a_station(60, Kept { storm: false, saver: false, ..USED });
            b.ui.skips[0] = if skips { strong } else { 0 };
            b.wait(QUICK, &SILENCE);
            let level = |hz, talks| if hz == strong { -60 } else if talks { -108 } else { -124 };
            live_in(&mut b, 6_000, level, &[], |b, _| assert!(!b.ui.stopped));
            live_in(&mut b, 2_000, level, &[weak], |_, _| {});
            assert!(b.ui.stopped && b.ui.tuning().hears == weak, "{weak} after {strong}, {skips}");
        }
    }
}

/// The scan of a station wants to hear one step cleaner than the owner does, and 4 at least. On the channel itself, with the channels that all rescuers share, and in every other scan it's the owner's own level.
#[test]
fn a_cleaner_squelch_while_it_looks() {
    for level in 0..10 {
        let mut b = on_a_station(5, Kept { squelch: level, ..USED });
        assert_eq!(b.ui.tuning().squelch, level, "on the channel");
        b.wait(1_500, &SILENCE);
        assert_eq!((b.ui.screen, b.ui.tuning().squelch), (Screen::Scan, (level + 1).max(4)), "while it looks");
        b.keys("m");
        assert_eq!((b.ui.screen, b.ui.tuning().squelch), (Screen::Channel, level), "green stays there");
        b.ui.tune(Place { group: Group::Emergency, n: b.ui.book.shared() }, &mut b.chip);
        b.ui.key(Key::Up, Press::Hold, &mut b.chip);
        let shared = b.ui.here.many == 0;
        assert_eq!(b.ui.tuning().squelch, if shared { level.max(1) } else { (level + 1).max(4) }, "in the scan of everybody");
        b.keys("x1");
        b.ui.key(Key::Up, Press::Hold, &mut b.chip);
        assert_eq!((b.ui.screen, b.ui.tuning().squelch), (Screen::Scan, level.max(1)), "family radio");
    }
}

/// Some of a network's channels never stop: what it says to its own radios buzzes there day and night. The star key leaves out just that one, for this station and for the scan of all of them. And where it's known that there's
/// only data, nobody has to press anything.
#[test]
fn a_channel_that_never_stops() {
    let buzzes = Status { digital: Digital::Data, audio: false, ..SPEECH };
    let mut b = on_a_station(5, Kept { storm: false, ..USED });
    let (at, mut all) = (b.ui.pick, std::collections::BTreeSet::new());
    b.wait(QUICK, &SILENCE);
    live(&mut b, 1_000, &[], |_, hz| _ = all.insert(hz));
    let all: Vec<u32> = all.into_iter().collect();
    for n in 0..2 {
        live(&mut b, 2_000, &[all[n]], |_, _| {});
        assert!(b.ui.stopped && b.ui.tuning().hears == all[n], "{n}");
        if n == 0 {
            b.keys("*");
        } else {
            b.wait(10, &buzzes);
        }
        assert!(!b.ui.stopped && b.ui.screen == Screen::Scan, "it goes on");
        live(&mut b, 3_000, &[all[n]], |b, _| assert!(!b.ui.stopped));
    }
    // Somebody on another one of them is still found.
    live(&mut b, 2_000, &[all[0], all[1], all[3]], |_, _| {});
    assert!(b.ui.stopped && b.ui.tuning().hears == all[3]);
    b.keys("m");
    assert_eq!(b.ui.tuning().hears, all[3]);
    // And in the scan of all stations both are left out, too.
    b.hold(Key::Up);
    live(&mut b, 9_000, &[all[0], all[1]], |b, _| assert!(!b.ui.stopped));
    live(&mut b, 9_000, &[all[0], all[1], all[2]], |_, _| {});
    assert!(b.ui.stopped && b.ui.tuning().hears == all[2], "{at:?}");
}

/// From there straight into a scan of something else, such as the watch list: it's about that, and not about however many channels the last station had.
#[test]
fn from_a_station_to_another_scan() {
    let mut b = on_a_station(5, USED);
    for n in [3, 4] {
        write_mine(&mut b.chip.bytes, n, "Mine", 146_000_000 + n as u32 * 20_000, None, (0, 0), 0, 4);
        b.chip.bytes[(n as usize - 1) * 32 + 16] = 0xFE;
    }
    b.ui.settle(&mut b.chip);
    b.wait(1_500, &SILENCE);
    b.keys("aa");
    assert_eq!((b.ui.screen, b.ui.pick.group), (Screen::Scan, Group::Watch));
    for _ in 0..50 {
        assert!([146_060_000, 146_080_000].contains(&b.ui.tuning().hears), "{:?}: {}", b.ui.pick, b.ui.tuning().hears);
        b.wait(50, &SILENCE);
    }
}

/// A number that's being typed comes first: the radio waits for a second digit, and doesn't begin to look around meanwhile.
#[test]
fn a_number_is_typed_on_a_station() {
    for (typed, n) in [("4", 4), ("1", 1), ("12", 12)] {
        let mut b = on_a_station(5, USED);
        b.keys(typed);
        live(&mut b, 3_500, &[], |_, _| {});
        assert_eq!(b.at(), (Group::Emergency, n), "{typed}");
    }
}

/// With the battery saver, too, all of them get their turn. Until now a round was as long as that of the watch list, and that may be empty.
#[test]
fn it_looks_through_all_of_them_while_it_saves_the_battery() {
    let mut b = on_a_station(5, Kept { saver: true, ..USED });
    b.wait(CALM + 2_000, &SILENCE);
    let (many, mut seen, mut slept) = (b.ui.here.many as u32, std::collections::BTreeSet::new(), 0);
    live(&mut b, 3 * (many * GLANCE + NAP + AWAKE), &[], |b, hz| {
        slept += b.ui.naps() as u32;
        seen.insert(hz);
    });
    assert_eq!(seen.len(), many as usize);
    assert!(slept > 50, "it never slept");
}

/// All at once: the bars are the station's own channels then, and the mark is on the one where somebody talks. Green goes there and stays, red leads back to the one it was on.
#[test]
fn a_stations_channels_as_bars() {
    let mut b = on_a_station(5, USED);
    let at = b.at();
    b.wait(1_500, &SILENCE);
    b.keys("m");
    let (many, stays) = (b.ui.here.many, b.ui.tuning().hears);
    b.keys("s");
    assert_eq!((b.ui.screen, b.ui.bars()), (Screen::Busy, many.min(BARS as u16)));
    let all: Vec<u32> = (0..b.ui.bars()).map(|i| b.ui.bar(i, &mut b.chip).unwrap().hears).collect();
    assert!(all.windows(2).all(|w| w[0] < w[1]) && all.contains(&stays), "{all:?}");
    let busy = all[all.len() - 2];
    sweep(&mut b, 2, &[(busy, -70)]);
    b.check(&SILENCE);
    assert_eq!(b.ui.rank as usize, all.len() - 2);
    b.keys("x");
    assert_eq!((b.ui.screen, b.at(), b.ui.tuning().hears), (Screen::Channel, at, stays), "red: as before");
    b.keys("s");
    sweep(&mut b, 2, &[(busy, -70)]);
    b.keys("m");
    b.wait(5_000, &SILENCE);
    assert_eq!((b.ui.screen, b.at(), b.ui.tuning().hears), (Screen::Channel, at, busy), "green: there, and it stays");
    // On a station with only one, the bars are the group's as anywhere else.
    while b.ui.here.many != 1 {
        b.keys("d");
    }
    b.keys("s");
    assert!(b.ui.bars() > 20);
    sweep(&mut b, 1, &[]);
    b.check(&SILENCE);
}

/// Somebody calls for help where the list knows police and fire. The alarm is on the hams' calling channel all the same, and the arrows lead to the channels that rescuers share. On a station with several
/// frequencies it never goes on by itself then, and after a scan the talk button works where somebody was heard, not on the first of them: the answer comes there.
#[test]
fn an_emergency_among_police_and_fire() {
    let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], ..USED });
    b.wait(4_000, &SILENCE);
    b.call_for_help();
    b.keys("m");
    assert!(b.ui.alarm && b.at().1 > 20, "{:?}", b.at());
    assert_eq!(b.ui.tuning().hears, 146_520_000);
    b.keys("x");
    for hears in [155_160_000, 156_800_000] {
        b.keys("u");
        assert_eq!(b.ui.tuning().hears, hears);
    }
    // To a station with several of them.
    b.keys("b8");
    b.ui.tune(Place { group: Group::Emergency, n: 1 }, &mut b.chip);
    while b.ui.here.many < 5 {
        b.keys("u");
    }
    let (at, first) = (b.at(), b.ui.tuning().hears);
    b.wait(20_000, &SILENCE);
    assert_eq!((b.ui.screen, b.ui.tuning().hears), (Screen::Channel, first), "it stays");
    // The scan of the whole group stops at the same station, on another frequency.
    b.hold(Key::Up);
    let mut left = 2_000;
    while b.ui.pick.n != at.1 || b.ui.book.sub != 3 {
        live(&mut b, 10, &[], |_, _| {});
        left -= 1;
        assert!(left > 0, "it never got there");
    }
    let there = b.ui.tuning().hears;
    assert_ne!(there, first);
    b.wait(1_000, &SPEECH);
    b.talk(true);
    assert_eq!((b.at(), b.ui.screen, b.ui.permit().unwrap().hz()), (at, Screen::Talking, there));
    b.talk(false);
    b.wait(20_000, &SILENCE);
    assert_eq!((b.ui.screen, b.ui.tuning().hears), (Screen::Channel, there), "and there it waits for the answer");
}

/// Somebody is heard on a frequency that was typed: the list knows who that is, and what.
#[test]
fn it_says_who_has_a_frequency() {
    let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], ..USED });
    b.wait(4_000, &SILENCE);
    b.keys("o453125");
    b.wait(100, &SILENCE);
    assert!(matches!(b.ui.here.name, Name::Own(n) if n.starts_with(b"Swedish ")) && b.ui.here.kind == 4, "a hospital in Seattle");
    b.check(&SPEECH);
    // Ham radio stays ham radio, and where nobody is known it's as before.
    for typed in ["146520", "451000"] {
        b.keys(typed);
        b.wait(100, &SILENCE);
        assert_eq!(b.ui.here.kind, 0, "{typed}");
    }
    // Without a place nobody is around, and the shared channels are still there.
    let mut b = bench(USED);
    b.keys("b8");
    assert_eq!((b.at(), b.ui.book.count(Group::Emergency, false), b.ui.here.kind), ((Group::Emergency, 1), 47, 0));
}

/// Who opens the squelch wants the noise. But it mustn't take away what has to know when it's quiet: music, the storm alert, two channels in turn,
/// hands-free.
#[test]
fn noise_is_nobody() {
    const NOISE: Status = Status { audio: true, ..SILENCE };
    const PLAYING: Status = Status { music: true, dbm: -60, ..SILENCE };
    for held in [false, true] {
        // For good in the settings, or for a while with the button on the side.
        let squelch = if held { 3 } else { 0 };
        let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], storm: true, squelch, ..USED });
        b.keys("b15");
        b.wait(4_000, &SILENCE);
        if held {
            b.hold(Key::Side1);
        }
        (b.ui.reading, b.ui.check) = (READ, b.ui.now.wrapping_add(10_000_000));
        // The battery saver leaves it alone, and still it looks at the weather station.
        let mut looks = 0;
        for _ in 0..6_000 {
            let looking = b.ui.outlook != 0;
            b.wait(10, if looking { &SILENCE } else { &NOISE });
            looks += (!looking && b.ui.outlook != 0) as u32;
            assert!(!b.ui.naps() && b.at() == (Group::Family, 5));
            assert!(b.ui.tuning().squelch == 0 || b.ui.outlook != 0);
        }
        assert!((14..=16).contains(&looks), "{looks}");
        b.check(&NOISE);
        // Music plays, whatever that button does.
        b.keys("b5");
        b.hold(Key::Side1);
        b.hold(Key::Side1);
        for _ in 0..1_000 {
            b.wait(10, &PLAYING);
            assert!(b.ui.outlook != 0 || (b.ui.music() != 0 && b.ui.tuning().squelch == squelch.max(1)));
        }
        b.check(&PLAYING);
        // A call, and then the music again.
        b.wait(CRACKLE, &SPEECH);
        assert_eq!(b.at(), (Group::Family, 5));
        b.wait(BACK, &SILENCE);
        assert!(b.ui.music() != 0);
        // Whoever wants to hear more of that caller stays.
        b.wait(CRACKLE, &SPEECH);
        b.ui.open = false;
        b.hold(Key::Side1);
        assert_eq!(b.ui.tuning().squelch, 0);
        for _ in 0..1_000 {
            b.wait(10, if b.ui.outlook != 0 { &SILENCE } else { &NOISE });
        }
        assert_eq!(b.at(), (Group::Family, 5));
        b.hold(Key::Side1);
    }
    let mut b = bench(Kept { squelch: 0, ..USED });
    b.keys("7");
    assert_eq!(b.ui.tuning().squelch, 0);
    b.hold(Key::Up);
    assert_eq!(b.ui.tuning().squelch, 1);
    b.keys("x");
    b.ui.kept.hands_free = 2;
    assert_eq!(b.ui.tuning().squelch, 1);
}

/// With the talk button down the keys are those of a telephone: a tone for as long as a finger is on one, and never too short to be understood.
#[test]
fn touch_tones() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    // What goes out while the fingers do this: the number of a key, 255 for none, and for how many milliseconds.
    let out = |b: &mut Bench, fingers: &[(u8, u32)]| -> Vec<(char, u32)> {
        let mut out: Vec<(char, u32)> = vec![];
        for &(key, ms) in fingers {
            for _ in 0..ms / 10 {
                b.wait(10, &SILENCE);
                let tone = if b.ui.dials() { b.ui.touch(key) } else { 0 };
                let c = if tone == 0 { ' ' } else { codes::TOUCH[tone as usize - 1] as char };
                match out.last_mut() {
                    Some(l) if l.0 == c => l.1 += 10,
                    _ => out.push((c, 10)),
                }
            }
        }
        out
    };
    b.keys("5");
    b.wait(1_000, &SILENCE);
    assert_eq!(out(&mut b, &[(5, 300)]), [(' ', 300)], "nobody talks");
    b.talk(true);
    b.check(&SILENCE);
    // All sixteen, by the numbers the keys have on the wires and on the cable.
    for (n, c) in "0123456789*#ADBC".chars().enumerate() {
        assert_eq!(out(&mut b, &[(n as u8, 200), (255, 100)]), [(c, 200), (' ', 100)]);
        b.check(&SILENCE);
    }
    assert_eq!((b.ui.digits, b.ui.code), (8, 0x9ACE_3F7B), "the last eight");
    // Quick fingers: each tone lasts long enough, and so does the silence after it, but none of them is lost.
    assert_eq!(out(&mut b, &[(1, 40), (255, 50), (1, 40), (255, 50), (2, 40), (255, 300)]), [('1', 100), (' ', 60), ('1', 100), (' ', 60), ('2', 100), (' ', 100)]);
    // From one key right to the next. And a slow finger: three seconds of 0 are a call for help on some repeaters.
    assert_eq!(out(&mut b, &[(4, 200), (6, 200), (255, 100), (0, 3_000), (255, 100)]), [('4', 200), (' ', 60), ('6', 140), (' ', 100), ('0', 3_000), (' ', 100)]);
    // The other keys have none.
    assert_eq!(out(&mut b, &[(16, 200), (18, 200), (20, 200)]), [(' ', 600)]);
    // Near the end the time that's left is on the screen, and nothing else.
    b.wait(b.ui.limit() - (b.ui.now.wrapping_sub(b.ui.since)) - 5_000, &SILENCE);
    b.check(&SILENCE);
    out(&mut b, &[(7, 100)]);
    b.check(&SILENCE);
    // Let go with a finger still on a key. The next time it begins anew.
    b.talk(false);
    assert!(!b.ui.dials());
    b.talk(true);
    assert_eq!((b.ui.digits, out(&mut b, &[(255, 200)])), (0, vec![(' ', 200)]));
    b.talk(false);
    // Not with locked keys, though talking works. And hands-free a finger ends the transmission instead.
    b.hold(Key::Star);
    b.talk(true);
    assert!(b.ui.permit().is_some() && !b.ui.dials());
    b.talk(false);
    b.hold(Key::Star);
    b.ui.kept.hands_free = 2;
    b.wait(3_000, &SILENCE);
    for _ in 0..10 {
        b.ui.voice(200, &SILENCE, &mut b.chip);
    }
    assert!(b.ui.permit().is_some() && !b.ui.dials());
}

/// The frequencies of the standard, and the numbers for them in Baofeng's own source.
#[test]
fn touch_tones_are_right() {
    let word = |hz: u32| (hz * 1_032_444 / 100_000) as u16;
    assert_eq!(codes::ROWS, [697, 770, 852, 941].map(word));
    assert_eq!(codes::COLUMNS, [1_209, 1_336, 1_477, 1_633].map(word));
    let near = |a: u16, b: u16| a.abs_diff(b) <= 1;
    assert!(codes::ROWS.iter().zip([0x1C1C, 0x1F0E, 0x225C, 0x25F3]).all(|(&a, b)| near(a, b)));
    assert!(codes::COLUMNS.iter().zip([0x30C2, 0x35E1, 0x3B91, 0x41DC]).all(|(&a, b)| near(a, b)));
}

/// On a repeater's channel, the other person without the repeater: on the frequency they talk to it on.
#[test]
fn hearing_them_directly() {
    let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], ..USED });
    b.keys("b24");
    b.wait(1_500, &SILENCE);
    let c = b.ui.here;
    assert!(c.talks != 0 && c.talks != c.hears && c.sends != Tone::None);
    b.check(&SILENCE);
    b.option(Row::Direct);
    assert_eq!((b.at(), b.ui.tuning().hears, b.ui.tuning().tone), ((Group::Ham, 4), c.talks, Tone::None));
    b.check(&SILENCE);
    b.check(&SPEECH);
    // It stays like that, and the same line ends it.
    b.wait(30_000, &SILENCE);
    assert_eq!(b.ui.tuning().hears, c.talks);
    b.option(Row::Direct);
    assert_eq!((b.ui.tuning().hears, b.ui.tuning().tone), (c.hears, c.wants));
    b.check(&SILENCE);
    // Whoever talks does it through the repeater, and hears the answer there.
    b.option(Row::Direct);
    b.talk(true);
    assert_eq!(b.ui.permit().map(|p| (p.hz(), p.tone())), Some((c.talks, c.sends)));
    b.talk(false);
    assert_eq!((b.ui.tuning().hears, b.ui.direct), (c.hears, false));
    // Another channel, a scan, another setting and the red key end it, too.
    b.option(Row::Direct);
    b.keys("ud");
    assert_eq!((b.at(), b.ui.tuning().hears), ((Group::Ham, 4), c.hears));
    b.option(Row::Direct);
    b.hold(Key::Up);
    assert!(!b.ui.direct);
    b.keys("x");
    for ends in [Press::Tap, Press::Hold] {
        b.option(Row::Direct);
        assert_eq!(b.ui.tuning().hears, c.talks);
        b.ui.key(Key::Exit, ends, &mut b.chip);
        assert_eq!((b.ui.tuning().hears, b.at()), (c.hears, (Group::Ham, 4)));
    }
    // It's in the options where there is a repeater. What's kept from there is the repeater, not its other side.
    let has = |b: &mut Bench| {
        b.keys("m");
        let (rows, n) = b.ui.rows();
        let at = rows[..n as usize].iter().position(|&r| r == Row::Direct);
        b.keys("x");
        at
    };
    let at = has(&mut b).expect("not in the options");
    b.keys("m");
    b.keys(&"d".repeat(at));
    b.check(&SILENCE);
    b.keys("m");
    assert_eq!((b.ui.screen, b.ui.tuning().hears), (Screen::Channel, c.talks));
    // The line is still there, to end it. Looking through the options does that as well.
    assert!(b.ui.direct && has(&mut b).is_some() && !b.ui.direct);
    b.option(Row::Direct);
    b.ui.change(Row::Keep, &mut b.chip);
    let Some(Notice::Kept(n)) = b.ui.notice() else { panic!("{:?}", b.ui.notice()) };
    b.wait(3_000, &SILENCE);
    let kept = b.ui.book.at(&mut b.chip, Place { group: Group::Mine, n }, &b.ui.kept).unwrap();
    assert_eq!((kept.hears, kept.talks, b.ui.direct), (c.hears, c.talks, false));
    // Nothing of that where there's none: family radio, listening, FM radio, a frequency without a shift.
    for keys in ["b15", "*", "b5", "o146520"] {
        b.keys(keys);
        b.wait(2_100, &SILENCE);
        assert_eq!((b.ui.direct, has(&mut b)), (false, None), "{keys}");
        b.keys("b1");
    }
    // A repeater of family radio, and one that was typed.
    b.keys("b1");
    b.ui.tune(Place { group: Group::Family, n: 25 }, &mut b.chip);
    b.option(Row::Direct);
    assert_eq!(b.ui.tuning().hears, 467_600_000);
    b.check(&SPEECH);
    b.keys("o146940");
    b.ui.kept.vfo.shift = Shift::Down;
    b.ui.look_again(&mut b.chip);
    b.option(Row::Direct);
    assert_eq!((b.ui.tuning().hears, b.ui.kept.vfo.hz), (146_340_000, 146_940_000));
    b.check(&SPEECH);
}

/// The light and the alarm for so many seconds: how long they were on, and off, in eighths of a second. The receiver stays where it is meanwhile, and awake.
fn alarm(b: &mut Bench, seconds: u32) -> Vec<(bool, u32)> {
    let mut out = vec![(false, 0)];
    let place = b.at();
    for _ in 0..seconds * 125 {
        b.wait(8, &SILENCE);
        let on = b.ui.blinks();
        assert_eq!((b.ui.lamp(), b.at(), b.ui.tuning().hears), (on, place, b.ui.here.hears));
        assert!(!b.ui.naps() && b.ui.music() == 0 && b.ui.probe(&mut b.chip).is_none() && !b.ui.invites());
        if on != out.last().unwrap().0 {
            out.push((on, 0));
        }
        out.last_mut().unwrap().1 += 8;
    }
    b.check(&SILENCE);
    out.iter().map(|&(on, ms)| (on, (ms + 64) / 128)).collect()
}

/// Five quick taps on the light's key, and the green key: from then on the radio talks everywhere but to aircraft and among the FM stations, until it's turned off.
#[test]
fn emergency() {
    // Whoever it is, whatever the radio does by itself, even with locked keys.
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], storm: true, hands_free: 2, ..USED });
    b.keys("7");
    b.wait(3_000, &SILENCE);
    b.keys("b3");
    b.wait(3_000, &SILENCE);
    b.tap(Key::Side2);
    assert!(b.ui.lamp() && !b.ui.blinks());
    b.tap(Key::Side2);
    assert!(!b.ui.lamp());
    b.hold(Key::Star);
    b.wait(EXPLAIN, &SILENCE);
    // Nobody gets there by accident: not by holding the key, nor by playing with the light, nor when other keys come in between.
    b.hold(Key::Side2);
    assert_eq!((b.ui.notice(), b.ui.lamp()), (None, false));
    for (pause, taps) in [(QUICK, 20), (100, 4)] {
        b.wait(2_000, &SILENCE);
        for _ in 0..taps {
            b.tap(Key::Side2);
            b.wait(pause, &SILENCE);
        }
        assert_eq!((b.ui.notice(), b.ui.lamp()), (None, false));
    }
    b.wait(2_000, &SILENCE);
    for k in "ss7ss7ss7ss7ss".chars() {
        b.tap(if k == 's' { Key::Side2 } else { Key::Digit(7) });
        b.wait(100, &SILENCE);
        assert_ne!(b.ui.notice(), Some(Notice::Emergency));
    }
    b.wait(EXPLAIN, &SILENCE);
    // It asks first. Every other key, or none, leaves everything as it was.
    for no in ["", "x", "u", "5", "o"] {
        b.call_for_help();
        assert_eq!((b.ui.notice(), b.ui.lamp()), (Some(Notice::Emergency), false));
        b.check(&SILENCE);
        b.keys(no);
        b.wait(OFFER, &SILENCE);
        assert!(b.ui.locked && !b.ui.kept.owner.anywhere && !b.ui.lamp() && b.at() == (Group::Weather, 1));
    }
    // The light may be on already.
    b.tap(Key::Side2);
    b.wait(2_000, &SILENCE);
    b.call_for_help();
    b.keys("m");
    assert!(b.ui.kept.owner.anywhere && !b.ui.locked);
    // Behind whoever is around here come the channels that all rescuers share, and the first of those is where hams listen for calls.
    let calls = b.ui.book.shared();
    assert_eq!((b.at(), b.ui.screen, b.ui.tuning().hears), ((Group::Emergency, calls), Screen::Channel, 146_520_000));
    // SOS: three short, three long, three short, a pause, and again.
    let on: Vec<_> = alarm(&mut b, 20);
    let (s, o) = ([(true, 2), (false, 2), (true, 2), (false, 2), (true, 2)], [(true, 6), (false, 2), (true, 6), (false, 2), (true, 6)]);
    let sos = [&s[..], &[(false, 6)], &o, &[(false, 6)], &s, &[(false, 10)]].concat();
    assert_eq!(on[1..1 + 2 * sos.len()], sos.repeat(2));
    // Any key ends it, and does its job. Five more taps, and it begins again, wherever the radio is. The light's own key leaves it dark.
    for (key, to) in [("*", (Group::Weather, 1)), ("x", (Group::Emergency, calls)), ("u", (Group::Emergency, calls + 1)), ("b3", (Group::Weather, 1)), ("m", (Group::Emergency, calls))] {
        assert!(b.ui.alarm);
        b.keys(key);
        assert_eq!((b.ui.alarm, b.at()), (false, to), "{key}");
        b.call_for_help();
        // A weather station never lets anybody get a word in, nor the alarm.
        assert_eq!((b.ui.screen, b.at()), (Screen::Channel, if to.0 == Group::Weather { (Group::Emergency, calls) } else { to }));
        assert!(alarm(&mut b, 9).len() > 9, "{key}");
    }
    b.tap(Key::Side2);
    assert!(!b.ui.lamp() && !b.ui.alarm);
    // So does the talk button. The battery may be as good as empty.
    b.call_for_help();
    b.ui.talk(true, &Status { flat: true, ..SILENCE }, &mut b.chip);
    assert_eq!(b.ui.permit().map(|p| (p.hz(), p.power())), Some((b.ui.here.talks, Power::High)));
    b.check(&SILENCE);
    b.talk(false);
    b.wait(1_000, &SILENCE);
    assert!(!b.ui.alarm);
    // Every channel, with high power. Where a repeater is, to the repeater.
    for g in Group::ALL {
        for n in 1..=b.ui.book.last(g, true).min(60) {
            let Some(c) = b.ui.book.at(&mut b.chip, Place { group: g, n }, &b.ui.kept) else { continue };
            b.ui.tune(Place { group: g, n }, &mut b.chip);
            b.check(&SILENCE);
            b.talk(true);
            let may = !(87_500_000..137_000_000).contains(&c.talks);
            if g != Group::Music {
                assert_eq!(b.ui.permit().map(|p| (p.hz(), p.power(), p.tone())), may.then_some((c.talks, Power::High, c.sends)), "{g:?} {n}");
                assert!(may || b.ui.notice() == Some(Notice::NoTalking(Why::OnlyListening(Use::Aircraft))), "{g:?} {n}");
            }
            assert!(c.talks != 0);
            b.check(&SILENCE);
            b.talk(false);
        }
    }
    // Any frequency, too.
    for (hz, may) in [("155160", true), ("460500", true), ("243000", true), ("121500", false), ("098100", false)] {
        b.keys("b1o");
        b.keys(hz);
        b.talk(true);
        assert_eq!(b.ui.permit().map(|p| (p.hz() / 1_000, p.power())), may.then(|| (hz.parse().unwrap(), Power::High)), "{hz}");
        b.talk(false);
    }
    // A voice alone never switches the transmitter on: rescuers may be on this channel.
    b.keys("b8");
    for _ in 0..500 {
        b.wait(10, &SILENCE);
        b.ui.voice(255, &SILENCE, &mut b.chip);
    }
    assert!(b.ui.permit().is_none() && b.ui.kept.hands_free == 2);
    // Turned off and on, it's over.
    let after = Kept::read(&b.ui.kept.write());
    assert!(!after.owner.anywhere && Kept { owner: after.owner, ..b.ui.kept } == after);
    assert_eq!(after.owner, Owner::NEW);
}

/// Music would drown the alarm, and nobody hears a call there.
#[test]
fn no_music_in_an_emergency() {
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], ..USED });
    let station = (Group::Music, 1);
    b.keys("b5");
    assert!(b.at().0 == station.0 && b.ui.music() != 0);
    b.wait(3_000, &SILENCE);
    let was = b.at();
    b.call_for_help();
    b.keys("m");
    assert_eq!((b.at(), b.ui.tuning().hears), ((Group::Emergency, b.ui.book.shared()), 146_520_000));
    alarm(&mut b, 9);
    b.keys("b5");
    assert!(b.at() == was && b.ui.music() != 0);
    b.wait(3_000, &SILENCE);
    b.call_for_help();
    assert_eq!((b.at(), b.ui.tuning().hears), ((Group::Emergency, b.ui.book.shared()), 146_520_000));
    alarm(&mut b, 9);
    // A call has interrupted the music. It doesn't come back into the alarm.
    b.keys("b5");
    b.wait(3_000, &SILENCE);
    for _ in 0..40 {
        b.wait(100, &SPEECH);
    }
    assert!(b.ui.guest);
    b.call_for_help();
    alarm(&mut b, 20);
}

/// A radio without lists has no channels for help. The first family channel is where most people may listen.
#[test]
fn emergency_without_lists() {
    let mut chip = Chip::blank();
    let mut ui = Ui::start(USED, &mut chip);
    ui.settle(&mut chip);
    ui.key(Key::Exit, Press::Tap, &mut chip);
    let mut b = Bench { ui, chip, p: Picture::new(), shift: 0 };
    b.keys("9");
    b.call_for_help();
    b.keys("m");
    assert_eq!((b.at(), b.ui.screen), ((Group::Family, 1), Screen::Channel));
    assert!(alarm(&mut b, 9).len() > 9);
    b.talk(true);
    assert_eq!(b.ui.permit().map(|p| (p.hz(), p.power())), Some((462_562_500, Power::High)));
}

// --- the picture of the band ---

/// Answers what the picture of the band asks, for so many questions. `air` has frequencies and how strong they are, in dBm; the noise wavers around -120.
fn receive(b: &mut Bench, air: &[(u32, i16)], questions: usize) {
    for n in 0..questions {
        let Some(Probe::Level(t)) = b.ui.probe(&mut b.chip) else { panic!("no question on {:?}", b.ui.screen) };
        // (The last, narrow looks at a signal go a little to both sides of it.)
        assert!(!t.wide || tunes(t.hears), "{} is asked for", t.hears);
        let flat = if t.wide { 10_500 } else { 4_000 };
        let level = air.iter().map(|&(hz, dbm)| dbm - (t.hears.abs_diff(hz).saturating_sub(flat) / 280).min(200) as i16).max().unwrap_or(-200);
        let level = level.max(-120 + (n * 7 % 5) as i16) + b.shift;
        b.ui.answer(Answer::Level(level), 5, &mut b.chip);
        if n % 6 == 0 {
            b.wait(30, &SILENCE);
            b.check(&SILENCE);
        }
    }
}

fn see_the_band(b: &mut Bench) {
    b.open(Part::Band);
}

#[test]
fn who_was_on_the_air() {
    let mut b = bench(Kept { zips: [98101, 0, 98040, 0, 0], owner: EVERYTHING, ..USED });
    let there = |b: &Bench| -> Vec<(u32, u32)> { (0..32).map(|n| b.ui.call(n)).take_while(|c| c.0 != 0).map(|c| (c.0, c.1 & LONG)).collect() };
    // Nobody yet. The keys do nothing there, and red leads back to the list.
    b.open(Part::Calls);
    for k in ["d", "u", "m", ""] {
        b.keys(k);
        b.check(&SILENCE);
        assert_eq!((b.ui.screen, b.ui.part, there(&b).len()), (Screen::Extra, Part::Calls, 0), "{k}");
    }
    b.keys("x");
    assert_eq!((b.ui.screen, b.ui.part, Ui::app(b.ui.row, !0).unwrap()), (Screen::Extra, Part::List, Part::Calls));
    b.keys("xxx");
    // Five channels, one of them the weather, which isn't anybody, and a frequency.
    let family = |n: u32| n;
    for (keys, seconds) in [("5", 12), ("b2", 75), ("b3", 9), ("o146580", 3), ("b117", 20)] {
        b.keys(keys);
        b.wait(2_100, &SILENCE);
        b.speech(seconds);
        b.wait(60_000, &SILENCE);
    }
    let ham = Place { group: Group::Ham, n: 1 }.key() as u32;
    assert_eq!(there(&b), [(family(17), 20), (146_580_000, 3), (ham, 75), (family(5), 12)]);
    b.open(Part::Calls);
    b.check(&SILENCE);
    // The mark is at the third one. Somebody new comes in at the top, and it's still at that one, now on the next line.
    b.keys("dd");
    b.check(&SILENCE);
    assert_eq!(b.ui.call(b.ui.row).0, ham);
    b.wait(120_000, &SILENCE);
    for _ in 0..30 {
        b.wait(100, &SPEECH);
        assert!(b.ui.probe(&mut b.chip).is_none(), "the radio goes on hearing its channel");
        b.check(&SPEECH);
    }
    assert_eq!((there(&b)[0], there(&b).len(), b.ui.row, b.ui.call(b.ui.row).0), ((family(17), 3), 5, 3, ham));
    // The next page, the last line, and around to the top, where the mark stays when somebody comes.
    b.keys("d");
    b.check(&SILENCE);
    assert_eq!((b.ui.row, b.ui.call(4).0), (4, family(5)));
    b.keys("d");
    b.wait(60_000, &SILENCE);
    b.wait(1_500, &SPEECH);
    b.ui.probe(&mut b.chip);
    b.check(&SPEECH);
    assert_eq!((b.ui.row, there(&b).len()), (0, 6));
    b.keys("u");
    b.check(&SPEECH);
    assert_eq!(b.ui.row, 5);
    // Green goes there: to a channel, or to a frequency.
    b.keys("um");
    assert_eq!((b.ui.screen, b.at()), (Screen::Channel, (Group::Ham, 1)));
    b.open(Part::Calls);
    b.keys("dddm");
    assert_eq!((b.ui.screen, b.at().0, b.ui.tuning().hears), (Screen::Channel, Group::Vfo, 146_580_000));
    // At another place the same numbers are other stations. What was heard stays right, by its frequency.
    let hz = b.ui.book.at(&mut b.chip, Place { group: Group::Ham, n: 1 }, &b.ui.kept).unwrap().hears;
    b.keys("b2dddd");
    b.wait(STAYED, &SILENCE);
    b.speech(2);
    let (n, heard) = (b.at().1, b.ui.tuning().hears);
    assert_eq!(there(&b)[0].0, Place { group: Group::Ham, n }.key() as u32);
    b.ui.around(Go::Travel(2), &mut b.chip);
    assert_eq!((there(&b)[0].0, there(&b)[5].0, there(&b)[6].0, there(&b).len()), (heard, hz, family(5), 7));
    assert_eq!(b.heard(Place { group: Group::Ham, n }), None, "no green mark at a station nobody has heard");
}

/// What radio sense finds is only there for now: it's remembered by its frequency.
#[test]
fn calls_on_what_was_found() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    let v = b.ui.book.usual(&mut b.chip, 151_820_000, Tone::None);
    let n = b.ui.book.catch(v);
    b.ui.tune(Place { group: Group::Caught, n }, &mut b.chip);
    b.speech(1);
    b.check(&SPEECH);
    assert_eq!(b.ui.call(0), (151_820_000, 1));
    b.open(Part::Calls);
    b.check(&SPEECH);
    b.keys("m");
    assert_eq!((b.at().0, b.ui.tuning().hears), (Group::Vfo, 151_820_000));
}

/// What's written under the picture: the frequency at the mark, and the channel there.
fn marked(b: &mut Bench) -> (u32, Option<Place>) {
    b.ui.rooms.band().marked()
}

#[test]
fn the_picture_of_the_band() {
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], owner: EVERYTHING, ..USED });
    b.keys("b2");
    let was = b.at();
    see_the_band(&mut b);
    // Nobody there: the mark stays with the channel one came from.
    receive(&mut b, &[], 170);
    assert_eq!(marked(&mut b), (146_520_000, Some(Place { group: was.0, n: was.1 })));
    // The strongest one, and by its name: a repeater near the ZIP code.
    let air = [(146_960_000, -80), (145_330_000, -95), (147_555_000, -101)];
    receive(&mut b, &air, 400);
    let (hz, place) = marked(&mut b);
    assert_eq!(hz, 146_960_000);
    let seattle = place.expect("the lists know it");
    assert_eq!(seattle.group, Group::Ham);
    // The arrows go from one to the next. Whoever is in no list has at least the exact frequency.
    b.keys("d");
    receive(&mut b, &air, 200);
    assert_eq!(marked(&mut b).0, 145_330_000);
    b.keys("uu");
    receive(&mut b, &air, 200);
    assert_eq!(marked(&mut b), (147_555_000, None));
    // It stays there, although another one is stronger, and while the picture gets narrower around it.
    for wide in [2, 1, 8, 4] {
        b.keys("b");
        receive(&mut b, &air, 700);
        assert_eq!((marked(&mut b).0, b.ui.rooms.band().wide()), (147_555_000, wide));
    }
    // Green: there, in frequency mode. Orange leads back to where it all began.
    b.keys("m");
    assert_eq!((b.ui.screen, b.at().0, b.ui.tuning().hears), (Screen::Channel, Group::Vfo, 147_555_000));
    b.check(&SILENCE);
    b.keys("o");
    assert_eq!(b.at(), was);
    // Green on somebody the lists know: that's a channel like any other, with its shift and its tone.
    see_the_band(&mut b);
    receive(&mut b, &air, 400);
    b.keys("m");
    assert_eq!((b.at(), b.ui.here.hears, b.ui.here.talks), ((seattle.group, seattle.n), 146_960_000, 146_360_000));
    // Whoever stops talking is gone one round later. The mark goes to somebody else, or stays, and then it's quiet there.
    see_the_band(&mut b);
    receive(&mut b, &air, 700);
    assert_eq!((marked(&mut b).0, b.ui.rooms.band().talks()), (146_960_000, true));
    receive(&mut b, &[], 330);
    assert_eq!((marked(&mut b).0, b.ui.rooms.band().talks()), (146_960_000, false));
    receive(&mut b, &air[1..], 700);
    assert_eq!((marked(&mut b).0, b.ui.rooms.band().talks()), (145_330_000, true));
    // Red leads back step by step, and nothing has changed.
    b.keys("x");
    assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::List));
    b.check(&SILENCE);
    b.keys("x");
    assert_eq!((b.ui.screen, b.ui.rows().0[b.ui.row as usize]), (Screen::Options, Row::Apps));
    b.keys("x");
    assert_eq!((b.ui.screen, b.at()), (Screen::Channel, (seattle.group, seattle.n)));
}

/// Every channel that a list knows is found by its name, whichever piece of the band it's in and however wide the picture is.
#[test]
fn the_picture_knows_every_channel() {
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], owner: EVERYTHING, ..USED });
    let mut tried = 0;
    for (keys, group) in [("b1", Group::Family), ("b2", Group::Ham), ("b3", Group::Weather), ("b4", Group::Aircraft), ("b6", Group::Boats), ("b7", Group::Trains)] {
        let count = b.ui.book.count(group, false);
        for k in (0..count).step_by(1 + count as usize / 7) {
            b.hold(Key::Exit);
            b.keys(keys);
            let p = b.ui.book.nth(group, k, false).unwrap();
            let hz = b.ui.book.at(&mut b.chip, p, &b.ui.kept).unwrap().hears;
            see_the_band(&mut b);
            // To the piece where it is, and then so much narrower or wider.
            for _ in 0..200 {
                let (from, to) = b.ui.rooms.band().piece();
                match hz {
                    _ if hz < from => b.keys("d"),
                    _ if hz >= to => b.keys("u"),
                    _ => break,
                }
            }
            for _ in 0..tried % 4 {
                receive(&mut b, &[(hz, -88)], 700);
                b.keys("b");
            }
            receive(&mut b, &[(hz, -88)], 1_500);
            let (found, place) = marked(&mut b);
            let known = place.and_then(|p| b.ui.book.at(&mut b.chip, p, &b.ui.kept)).map(|c| c.hears);
            assert_eq!((found, known), (hz, Some(hz)), "{group:?} {}, {} MHz wide", p.n, b.ui.rooms.band().wide());
            tried += 1;
        }
    }
    assert!(tried > 30, "{tried}");
}

/// Whoever is just strong enough to be somebody has a frequency and a name like everybody else, and there's never one that no channel has.
#[test]
fn weak_signals_in_the_picture() {
    let mut bad = vec![];
    for (hz, known) in [(146_520_000, true), (146_960_000, true), (147_555_000, false), (145_287_500, false), (444_550_000, true), (462_637_500, true), (155_752_500, true), (121_500_000, true)] {
        for (i, dbm) in (-106..-70).step_by(3).enumerate() {
            let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], owner: EVERYTHING, ..USED });
            b.keys("o");
            b.ui.dial(hz + 200_000, b.ui.kept.vfo, &mut b.chip);
            see_the_band(&mut b);
            // The same on a band where everything reads much less, and on one where noise is as strong as a voice elsewhere.
            b.shift = [0, -24, 40][i % 3];
            receive(&mut b, &[(hz, dbm)], 700);
            let (found, place) = marked(&mut b);
            if found != hz && !(hz == 145_287_500 && found.abs_diff(hz) <= 2_500) || place.is_some() != known {
                bad.push((hz, dbm, found, place));
            }
        }
    }
    assert!(bad.is_empty(), "{} of them: {bad:?}", bad.len());
}

/// Around the ends of what the radio can hear, and with the strongest signals there are.
#[test]
fn the_ends_of_the_picture() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    for (hz, key) in [(LOWEST, "d"), (HIGHEST, "u")] {
        b.hold(Key::Exit);
        b.keys("b1");
        b.keys("o");
        b.ui.dial(hz, b.ui.kept.vfo, &mut b.chip);
        see_the_band(&mut b);
        for _ in 0..12 {
            receive(&mut b, &[(hz, -20)], 200);
            b.keys(key);
        }
        let (from, to) = b.ui.rooms.band().piece();
        assert!(from <= HIGHEST && to > LOWEST, "{from} to {to}");
        for zoom in 0..6usize {
            b.keys("b");
            receive(&mut b, &[(hz, -20), (hz.abs_diff(3_000_000), 10)], 700 + zoom);
        }
    }
    // From piece to piece over all of it, both ways: every piece has something, and nobody asks for a frequency that isn't there.
    for (hz, key, most) in [(619_000_000, "u", 896), (902_000_000, "d", 620)] {
        b.hold(Key::Exit);
        b.keys("b1");
        b.keys("o");
        b.ui.dial(hz, b.ui.kept.vfo, &mut b.chip);
        see_the_band(&mut b);
        let mut pieces = vec![];
        for _ in 0..40 {
            receive(&mut b, &[], 170);
            let (from, to) = b.ui.rooms.band().piece();
            pieces.push(from / 1_000_000);
            assert!(reach(from, true) < to, "{from} to {to}");
            b.keys(key);
        }
        assert!(if key == "u" { pieces.iter().any(|&p| p >= most) } else { pieces.iter().any(|&p| p < most) }, "{pieces:?}");
    }
    // Music comes from another chip. Then it's around the channel where calls come in meanwhile.
    b.hold(Key::Exit);
    b.keys("b17");
    b.wait(4_000, &SILENCE);
    b.keys("o885");
    b.wait(2_000, &SILENCE);
    assert!(b.ui.here.is_music());
    see_the_band(&mut b);
    assert_eq!(marked(&mut b), (family::hears(7), Some(Place { group: Group::Family, n: 7 })));
}

/// Five quick taps always lead to the question, whatever else the radio has to say, and green answers it however long somebody holds it. From a list or a scan, too: then the question stands on the
/// channel that's on the screen afterwards, and that's the one it hears.
#[test]
fn the_question_before_an_emergency_comes_first() {
    for hold in [false, true] {
        let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], ..USED });
        // It has noticed that it's somewhere else, but the light is out, so nobody has been told yet.
        b.wait(60_000, &SILENCE);
        b.ui.news = Some(Notice::Elsewhere);
        b.wait(1_000, &SILENCE);
        assert_eq!(b.ui.notice(), None);
        b.call_for_help();
        assert_eq!(b.ui.notice(), Some(Notice::Emergency));
        if hold {
            b.hold(Key::Menu);
        } else {
            b.keys("m");
        }
        assert!(b.ui.alarm && b.ui.kept.owner.anywhere && b.at() == (Group::Emergency, b.ui.book.shared()) && b.ui.tuning().hears == 146_520_000, "hold: {hold}");
    }
    for no in ["x", ""] {
        for from in ["#dddd", "scan", "busy", "b0"] {
            let mut b = bench(Kept { owner: EVERYTHING, ..USED });
            b.keys("5");
            b.wait(3_000, &SILENCE);
            match from {
                "scan" => b.hold(Key::Up),
                "busy" => b.keys("s"),
                keys => b.keys(keys),
            }
            b.wait(100, &SILENCE);
            b.call_for_help();
            assert_eq!(b.ui.notice(), Some(Notice::Emergency), "{from}");
            b.keys(no);
            b.wait(OFFER, &SILENCE);
            let five = family::hears(5);
            assert_eq!((b.ui.screen, b.at(), b.ui.here.hears, b.ui.here.talks, b.ui.tuning().hears), (Screen::Channel, (Group::Family, 5), five, five, five), "{from}, {no:?}");
        }
    }
}

/// The alarm gives way to every voice. So noise must not be one, nor a station that talks day and night.
#[test]
fn the_alarm_closes_the_squelch() {
    let mut b = bench(Kept { squelch: 0, ..USED });
    b.hold(Key::Side1);
    assert_eq!(b.ui.tuning().squelch, 0);
    b.call_for_help();
    b.keys("m");
    for _ in 0..3 {
        assert!(b.ui.alarm && b.ui.tuning().squelch > 0 && !b.ui.here.never_quiet());
        // It ends, and the owner's own setting is back.
        b.keys("x");
        assert!(!b.ui.alarm && b.ui.tuning().squelch == 0);
        b.keys("*");
        assert!(b.ui.here.never_quiet());
        b.call_for_help();
    }
    // With an empty battery it's still allowed to talk, and `src/main.rs` does it softly then.
    let go = b.ui.leave().unwrap();
    assert_eq!((go.power(), go.softly().power(), go.softly().hz()), (Power::High, Power::Low, go.hz()));
}

/// Which station it watches, and from where: the one that was on last, and in every app that leaves the receiver on its channel.
#[test]
fn where_the_storm_alert_looks() {
    let station = |n: u8| crate::channels::weather(n - 1);
    let looks = |b: &mut Bench| {
        let mut at = vec![];
        for _ in 0..1_000 {
            b.wait(10, &SILENCE);
            if b.ui.outlook != 0 && at.last() != Some(&b.ui.tuning().hears) {
                at.push(b.ui.tuning().hears);
            }
        }
        at
    };
    let mut b = bench(Kept { storm: true, saver: false, ..USED });
    b.keys("b1");
    assert_eq!(looks(&mut b), [station(1)]);
    // The second one was on last. If nobody is there, it tries the nearest, too, in turn with the other: each often enough for an alarm of ten seconds.
    b.keys("**");
    b.keys("b1");
    let at = looks(&mut b);
    assert!(at.len() > 1 && at.windows(2).all(|w| w[0] != w[1]) && at[0] == station(2) && at[1] == station(1), "{at:?}");
    // Whichever of the two is there, it stays with that. Unless the owner chooses again.
    for (there, chooses) in [(1, ""), (2, "**"), (1, "**"), (3, "***"), (1, "")] {
        b.keys(chooses);
        b.keys("b1");
        assert!(b.at() == (Group::Family, 1) && (chooses.is_empty() || b.ui.kept.at[Group::Weather as usize] == chooses.len() as u16), "{:?}", b.ui.kept.at);
        for i in 0..5_000 {
            let st = if b.ui.outlook == station(there) { Status { signal: true, ..SILENCE } } else { SILENCE };
            b.wait(10, &st);
            assert!(i < 2_000 || b.ui.outlook == 0 || b.ui.outlook == station(there), "{there}: it's at {}", b.ui.outlook);
        }
    }
    b.keys("**b1");
    for part in [Part::Exam, Part::Calls, Part::Share, Part::Edit] {
        b.open(part);
        // Nobody is at either of them, so it goes on trying both.
        let at = looks(&mut b);
        assert!(at.contains(&station(2)) && at.contains(&station(1)), "{part:?}: {at:?}");
        // There it is: the tone for a second, and it says so.
        while b.ui.outlook != station(2) {
            b.wait(10, &SILENCE);
        }
        for _ in 0..ALARM / 10 + 60 {
            b.wait(10, &SPEECH);
        }
        assert_eq!((b.ui.notice(), b.at()), (Some(Notice::Storm), (Group::Weather, 2)), "{part:?}");
        b.keys("xb1");
    }
    // Some apps have the receiver for themselves. Then it isn't at the station at all, so nobody can say that nobody is there.
    for part in [Part::Band, Part::Sideband, Part::Finder] {
        b.keys("x**b1");
        assert!(!b.ui.astray);
        b.open(part);
        let mut looked = 0;
        for _ in 0..1_000 {
            b.wait(10, &SILENCE);
            looked += (b.ui.outlook != 0) as u32;
            // As in the main loop: whoever asks has the receiver.
            if b.ui.probe(&mut b.chip).is_some() {
                b.ui.answer(Answer::Level(-120), 10, &mut b.chip);
            }
            assert!(!b.ui.astray, "{part:?}");
        }
        assert!(looked > 0, "{part:?}");
        b.hold(Key::Exit);
    }
    // More of them once than there are now: then the last one.
    let mut b = bench(Kept { storm: true, saver: false, zips: [98101, 0, 0, 0, 0], ..USED });
    b.keys("b1");
    b.ui.kept.at[Group::Weather as usize] = 7;
    (b.ui.reading, b.ui.check) = (READ, b.ui.now.wrapping_add(10_000_000));
    let last = b.ui.book.at(&mut b.chip, Place { group: Group::Weather, n: b.ui.book.weather() }, &b.ui.kept).unwrap().hears;
    assert_eq!((b.ui.book.weather() < 7, looks(&mut b)[0]), (true, last));
    // Short texts need the receiver all the time.
    let mut b = bench(Kept { storm: true, owner: EVERYTHING, group: Group::Ham, ..USED });
    b.sign("KJ7XQZ");
    b.open(Part::Texts);
    assert!(looks(&mut b).is_empty());
}

/// The station is on the air all day, and that's nobody's call: the battery saver sleeps between the looks. And the reading of the weather channels that says where the radio is waits until a look is over.
#[test]
fn a_weather_station_in_range() {
    let mut b = bench(Kept { storm: true, saver: true, zips: [98101, 0, 0, 0, 0], ..USED });
    b.keys("b3");
    b.keys("**b1");
    b.ui.check = b.ui.now.wrapping_add(10_000_000);
    let station = |b: &Bench| if b.ui.outlook != 0 { Status { signal: true, ..SILENCE } } else { SILENCE };
    let (mut asleep, mut looks) = (0, 0);
    for _ in 0..6_000 {
        let st = station(&b);
        let was = b.ui.outlook;
        b.wait(10, &st);
        asleep += b.ui.naps() as u32;
        looks += (was == 0 && b.ui.outlook != 0) as u32;
    }
    assert!(asleep > 2_500 && looks >= 12, "asleep for {asleep} of 6000, {looks} looks");
    // Due in the middle of a look, at any moment of it.
    let mut begun = 0;
    for when in (0..LOOK / 10).step_by(3) {
        while b.ui.outlook == 0 {
            b.ui.check = b.ui.now.wrapping_add(10_000_000);
            b.wait(10, &SILENCE);
        }
        for i in 0..200 {
            if i == when {
                b.ui.check = b.ui.now;
            }
            let (st, was) = (station(&b), b.ui.outlook);
            b.wait(10, &st);
            assert!(was == 0 || b.ui.reading == READ, "it reads while it looks");
            begun += (b.ui.reading != READ) as u32;
            b.ui.reading = READ;
        }
        assert!(!b.ui.astray, "the station was there all the time");
    }
    assert!(begun > 0);
}

/// A station that talks all the time is heard even if it's weak, whatever the squelch is set to. And it's known as such by its frequency, wherever the channel comes from.
#[test]
fn stations_that_are_never_quiet() {
    for (squelch, there, elsewhere) in [(0, 0, 0), (1, 1, 1), (3, 3, 3), (9, 3, 9)] {
        let mut b = bench(Kept { squelch, owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], ..USED });
        write_mine(&mut b.chip.bytes, 1, "NOAA", 162_475_000, None, (0, 0), 0, 4);
        b.ui = Ui::start(b.ui.kept, &mut b.chip);
        b.ui.settle(&mut b.chip);
        b.keys("x5");
        assert_eq!(b.ui.tuning().squelch, elsewhere);
        for keys in ["*", "b9", "o162400"] {
            b.keys("b1");
            b.wait(STAYED, &SILENCE);
            b.keys(keys);
            b.wait(2_100, &SILENCE);
            assert!(b.ui.here.never_quiet() && b.ui.tuning().squelch == there, "{keys}, squelch {squelch}");
            // Whoever listens to music from there isn't called back by it, but by the channel from before.
            b.wait(3_000, &SPEECH);
            b.keys("b5");
            b.wait(3_000, &SILENCE);
            assert_eq!((b.ui.music() != 0, b.ui.guards(), b.ui.kept.last), (true, true, Place { group: Group::Family, n: 5 }), "{keys}");
        }
    }
}

/// An arrow in frequency mode, or a scan: each frequency comes with what usually goes with it, as if it had been typed. Whoever calls off the scan has everything back as it was.
#[test]
fn each_frequency_with_its_own() {
    let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], group: Group::Ham, ..USED });
    b.ui.settle(&mut b.chip);
    let known: Vec<u32> = (4..=b.ui.book.last(Group::Ham, true)).filter_map(|n| b.ui.book.at(&mut b.chip, Place { group: Group::Ham, n }, &b.ui.kept)).map(|c| c.hears).filter(|h| (145_000_000..148_000_000).contains(h)).collect();
    assert!(known.len() > 5);
    b.keys("o146520");
    b.wait(2_100, &SILENCE);
    let (mut shifts, mut tones) = (vec![], vec![]);
    for i in 0..600 {
        b.keys(if i < 500 { "u" } else { "d" });
        let v = b.ui.kept.vfo;
        let usual = b.ui.book.usual(&mut b.chip, v.hz, Tone::None);
        assert_eq!((v.shift, v.tone, v.wide), (usual.shift, usual.tone, usual.wide), "{}", v.hz);
        assert_eq!((b.ui.here.hears, b.ui.here.talks), (v.hz, v.talks()));
        if known.contains(&v.hz) {
            shifts.push(v.shift);
            tones.push(v.tone);
        }
    }
    assert!(shifts.contains(&Shift::Down) && shifts.contains(&Shift::Up) && tones.iter().any(|&t| t > 0), "{shifts:?} {tones:?}");
    // More power than the rules leave was for that one frequency.
    b.ui.dial(462_562_500, b.ui.kept.vfo, &mut b.chip);
    b.ui.kept.vfo.power = Power::Full;
    b.keys("u");
    assert_eq!(b.ui.kept.vfo.power, Power::High);
    // A scan that's called off.
    b.ui.dial(146_520_000, b.ui.kept.vfo, &mut b.chip);
    (b.ui.kept.vfo.tone, b.ui.kept.vfo.shift) = (codes::place(Tone::Ctcss(1_000)), Shift::Up);
    b.ui.look_again(&mut b.chip);
    let was = b.ui.kept.vfo;
    b.hold(Key::Up);
    b.wait(5_000, &SILENCE);
    assert!(b.ui.screen == Screen::Scan && b.ui.kept.vfo.hz != was.hz);
    b.keys("x");
    assert_eq!((b.ui.kept.vfo, b.ui.here.hears, b.ui.here.talks), (was, 146_520_000, 147_120_000));
}

/// Shift, tone and width that somebody has set by hand go along with the arrows and with a scan, and only give way to a repeater that the lists know. In a scan they come back behind it.
#[test]
fn what_was_set_by_hand_goes_along() {
    let set = |b: &Bench| (b.ui.kept.vfo.shift, b.ui.kept.vfo.tone, b.ui.kept.vfo.wide);
    let mine = (Shift::Up, codes::place(Tone::Ctcss(670)), false);
    let begin = || {
        let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], ..USED });
        b.keys("o146930");
        b.wait(2_100, &SILENCE);
        (b.ui.kept.vfo.shift, b.ui.kept.vfo.tone, b.ui.kept.vfo.wide) = mine;
        b.ui.look_again(&mut b.chip);
        // Turning it off and on again changes nothing about it.
        b.ui = Ui::start(b.ui.kept, &mut b.chip);
        b.ui.settle(&mut b.chip);
        b.keys("x");
        b
    };
    // Where a repeater sends, or listens.
    let theirs = |b: &mut Bench, hz: u32| {
        let v = b.ui.book.usual(&mut b.chip, hz, Tone::None);
        (v.step == 0).then_some((v.shift, v.tone, v.wide))
    };
    let goes = |b: &mut Bench, hz: u32| {
        let u = b.ui.usual(&mut b.chip);
        b.ui.dial(hz, u, &mut b.chip);
    };
    let mut b = begin();
    b.keys("ud");
    assert_eq!((b.ui.kept.vfo.hz, set(&b)), (146_930_000, mine));
    // The first repeater on the way has its own, and behind it everything is as usual.
    let mut met = false;
    for _ in 0..12 {
        b.keys("u");
        let hz = b.ui.kept.vfo.hz;
        let want = match theirs(&mut b, hz) {
            Some(r) => {
                met = true;
                r
            }
            None if met => (Shift::Down, 0, true),
            None => mine,
        };
        assert_eq!(set(&b), want, "{hz}");
        assert_eq!((b.ui.here.sends, b.ui.here.wide, b.ui.here.talks), (codes::sorted(want.1), want.2, b.ui.kept.vfo.talks()));
    }
    assert!(met && b.ui.kept.vfo.hz > 146_960_000);
    let mut b = begin();
    let was = b.ui.kept.vfo;
    b.hold(Key::Up);
    let mut met = 0;
    for _ in 0..40 {
        let hz = b.ui.kept.vfo.hz;
        let r = theirs(&mut b, hz);
        met += r.is_some() as u32;
        assert_eq!((b.ui.screen, set(&b)), (Screen::Scan, r.unwrap_or(mine)), "{hz}");
        b.wait(HOP, &SILENCE);
    }
    assert!((1..20).contains(&met), "{met}");
    // Whichever way the scan ends: either it's where it was before, or on what the scan has found, with everything on the screen true.
    let keys = [Key::Exit, Key::Menu, Key::Band, Key::Ab, Key::Vfo, Key::Star, Key::Hash, Key::Side1, Key::Side2, Key::Digit(5), Key::Up];
    let (mut back, mut taken) = (0, 0);
    for hops in [3, 6, 9] {
        for (key, press) in keys.into_iter().flat_map(|k| [(k, Press::Tap), (k, Press::Hold)]) {
            let mut b = begin();
            b.hold(Key::Up);
            for _ in 0..hops {
                b.wait(HOP, &SILENCE);
            }
            let found = b.ui.kept.vfo;
            assert_ne!(found, was);
            for _ in 0..if key == Key::Side2 { TAPS } else { 1 } {
                b.ui.key(key, press, &mut b.chip);
            }
            if b.ui.screen == Screen::Scan {
                continue;
            }
            let v = b.ui.kept.vfo;
            assert!(v == was || v == found && b.at().0 == Group::Vfo, "{key:?} {press:?}: {v:?}, before the scan {was:?}");
            assert!(b.at().0 != Group::Vfo || (b.ui.here.hears, b.ui.here.talks, b.ui.here.sends) == (v.hz, v.talks(), codes::sorted(v.tone)), "{key:?} {press:?}: {:?}", b.ui.here);
            (back, taken) = (back + (v == was) as u32, taken + (v == found) as u32);
        }
    }
    assert!(back > 10 && taken > 2, "{back} {taken}");
    // Each for itself: with another tone for a repeater, the shift is still the usual one of wherever it goes. And no repeater is talked over where it listens.
    let only_a_tone = |hz: &str| {
        let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], ..USED });
        b.keys("o");
        b.keys(hz);
        b.wait(2_100, &SILENCE);
        b.ui.kept.vfo.tone = mine.1;
        b.ui.look_again(&mut b.chip);
        b
    };
    for (from, to, shift, tone) in [("146960", 146_965_000, Shift::Down, mine.1), ("146960", 146_520_000, Shift::None, mine.1), ("146960", 147_200_000, Shift::Up, mine.1), ("147200", 146_360_000, Shift::None, 0),
        ("146520", 146_800_000, Shift::Down, mine.1)] {
        let mut b = only_a_tone(from);
        goes(&mut b, to);
        assert_eq!((b.ui.kept.vfo.hz, set(&b)), (to, (shift, tone, true)), "from {from}");
        assert_eq!(b.ui.here.talks, b.ui.kept.vfo.talks());
    }
    // Another place knows other repeaters: the shift and the tone of the one here mean nothing there. What was set by hand stays.
    let known = |zip: u32| {
        let mut b = bench(Kept { owner: EVERYTHING, zips: [zip, 0, 0, 0, 0], ..USED });
        let all: Vec<u32> = (1..=b.ui.book.last(Group::Ham, true)).filter_map(|n| b.ui.book.at(&mut b.chip, Place { group: Group::Ham, n }, &b.ui.kept)).map(|c| c.hears).collect();
        all.into_iter().filter(|&hz| theirs(&mut b, hz).is_some_and(|t| t.1 != 0)).collect::<Vec<_>>()
    };
    let (here, there) = (known(98101), known(98399));
    let only_here: Vec<u32> = here.iter().copied().filter(|hz| !there.contains(hz)).collect();
    assert!(only_here.len() > 2, "{here:?} {there:?}");
    for hz in only_here {
        for by_hand in [false, true] {
            let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 98399, 0, 0, 0], ..USED });
            b.keys("o");
            b.ui.dial(hz, b.ui.kept.vfo, &mut b.chip);
            assert_eq!(Some(set(&b)), theirs(&mut b, hz));
            if by_hand {
                b.ui.kept.vfo.tone = mine.1;
            }
            b.ui.around(Go::Travel(1), &mut b.chip);
            let usual = b.ui.usual(&mut b.chip);
            assert_eq!((b.ui.kept.vfo.hz, set(&b)), (hz, (usual.shift, if by_hand { mine.1 } else { 0 }, usual.wide)), "by hand: {by_hand}");
        }
    }
    // The bar in the middle of the busy view is where it is already: nothing changes, also where the lists know a repeater.
    for mut b in [only_a_tone("146960"), begin()] {
        let was = b.ui.kept.vfo;
        b.keys("sm");
        assert_eq!((b.ui.screen, b.ui.kept.vfo, b.ui.here.sends), (Screen::Channel, was, codes::sorted(mine.1)));
    }
    // Nor does it when a list or a picture leads there, from frequency mode or from another group.
    for (mut b, group) in [(only_a_tone("146960"), "x"), (begin(), "x"), (only_a_tone("146960"), "b1"), (begin(), "b2")] {
        let was = b.ui.kept.vfo;
        b.keys(group);
        b.ui.to_frequency(was.hz, &mut b.chip);
        assert_eq!((b.at().0, b.ui.kept.vfo, b.ui.here.sends), (Group::Vfo, was, codes::sorted(mine.1)));
        b.ui.to_frequency(146_520_000, &mut b.chip);
        assert_eq!(set(&b), (Shift::None, 0, true));
    }
    // A GMRS repeater of the owner's in frequency mode: its shift isn't on the screen there and has no effect, so it doesn't come along into a ham band.
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    write_mine(&mut b.chip.bytes, 1, "Mine", 462_550_000, Some(467_550_000), (0, 770), 0, 4);
    b.ui = Ui::start(b.ui.kept, &mut b.chip);
    b.ui.settle(&mut b.chip);
    b.keys("xb9mmumdm");
    assert_eq!((b.at().0, b.ui.mends), (Group::Vfo, 1));
    // Another place changes nothing about the owner's channel.
    let was = b.ui.kept.vfo;
    b.ui.kept.zips = [98101, 98399, 0, 0, 0];
    b.ui.around(Go::Travel(1), &mut b.chip);
    assert_eq!((b.ui.kept.vfo, b.ui.mends), (was, 1));
    goes(&mut b, 446_000_000);
    assert_eq!((set(&b), b.ui.here.talks), ((Shift::None, codes::place(Tone::Ctcss(770)), true), 446_000_000));
    let mut b = begin();
    let was = b.ui.kept.vfo;
    // Turned off in the middle of a scan, or a computer takes over: what's written down is how it was before.
    b.hold(Key::Up);
    b.wait(3 * HOP, &SILENCE);
    assert_ne!(b.ui.kept.vfo, was);
    b.ui.cable(0);
    assert_eq!(b.ui.kept.vfo, was);
    // The talk button takes it, too, if somebody is there.
    let mut b = begin();
    b.hold(Key::Up);
    b.wait(HOP, &SILENCE);
    b.wait(10, &SPEECH);
    let found = b.ui.kept.vfo;
    b.talk(true);
    assert_eq!((b.at().0, b.ui.kept.vfo, b.ui.permit().map(|p| p.hz())), (Group::Vfo, found, Some(found.talks())));
    b.talk(false);
}

/// A repeater that the lists know has its name in frequency mode, too, from the first moment. And where nobody has been heard, nothing says so.
#[test]
fn turned_on_in_frequency_mode() {
    let vfo = Vfo { hz: 146_960_000, shift: Shift::Down, tone: codes::place(Tone::Ctcss(1035)), ..Vfo::NEW };
    let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], group: Group::Vfo, vfo, ..USED });
    assert_eq!((b.at().0, b.ui.here.name), (Group::Vfo, Name::Own(*b"Seattle         ")));
    b.check(&SILENCE);
    b.wait(5 * 60_000, &SILENCE);
    assert_eq!(b.ui.heard.ago(0, b.ui.now), None, "an empty line isn't somebody");
}

/// "Keep in Mine" writes down the name as it's on the screen, in every language, or none if it has letters that CHIRP doesn't know. Never a piece of it.
#[test]
fn a_kept_channel_has_its_whole_name_or_none() {
    let (mut whole, mut none) = (0, 0);
    for id in tongues::ids() {
        for hz in ["1602300", "1557000", "4626625", "1568000", "1469600"] {
            let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], ..USED });
            b.ui.speak(tongues::lang(id));
            b.keys("o");
            b.keys(&hz[..6]);
            b.wait(2_100, &SILENCE);
            let mut name = Line::new();
            b.ui.name(&mut name);
            let shown = name.text().to_vec();
            b.keys("m");
            let (rows, n) = b.ui.rows();
            b.keys(&"d".repeat(rows[..n as usize].iter().position(|&r| r == Row::Keep).unwrap()));
            b.keys("m");
            let kept: Vec<u8> = b.chip.bytes[32 + 20..64].iter().copied().take_while(|&c| c != 0 && c != 0xFF).collect();
            if shown.is_ascii() {
                assert_eq!(kept, shown[..shown.len().min(12)], "{hz}");
                whole += 1;
            } else if !shown[..shown.len().min(12)].is_ascii() {
                assert!(kept.is_empty(), "{kept:?} of {shown:?}");
                none += 1;
            }
        }
    }
    assert!(whole > 30 && none > 10, "{whole} {none}");
}

/// Each group has its number for good, also if the owner has no use for some of them and they aren't in the list.
#[test]
fn every_group_keeps_its_number() {
    for uses in [Uses::ALL, Uses { family: true, ham: false, listen: false }, Uses { family: false, ham: true, listen: false }, Uses { family: false, ham: false, listen: true }] {
        for d in 0..=9u8 {
            let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], uses, ..USED });
            b.keys("b");
            b.check(&SILENCE);
            b.tap(Key::Digit(d));
            let g = Group::ALL[(d as usize + 9) % 10];
            assert!(b.at().0 == g || g == Group::Caught && b.ui.screen == Screen::Scan, "{d} leads to {:?} instead of {g:?}", b.at());
        }
    }
}

/// What a scan leaves out are channels of the place it was at. Somewhere else the same numbers are others.
#[test]
fn another_place_has_other_channels() {
    let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 98040, 0, 0, 0], ..USED });
    b.keys("b2");
    b.hold(Key::Up);
    let all = b.ui.book.count(Group::Ham, true);
    for _ in 0..5 {
        b.keys("*");
    }
    let round = |b: &mut Bench| {
        let mut seen = vec![];
        for _ in 0..all + 5 {
            if !seen.contains(&b.ui.pick.n) {
                seen.push(b.ui.pick.n);
            }
            b.wait(HOP, &SILENCE);
        }
        seen.len() as u16
    };
    assert_eq!(round(&mut b), all - 5);
    b.keys("x");
    b.hold(Key::Up);
    assert_eq!(round(&mut b), all - 5, "a new scan leaves them out, too");
    b.keys("x");
    b.ui.around(Go::Travel(1), &mut b.chip);
    b.check(&SILENCE);
    b.keys("mx");
    assert_eq!((b.ui.screen, b.ui.kept.place), (Screen::Channel, 1));
    b.keys("b2");
    b.hold(Key::Up);
    assert_eq!((b.ui.screen, b.at().0), (Screen::Scan, Group::Ham));
    assert_eq!((round(&mut b), b.ui.book.count(Group::Ham, true)), (all, all));
}

/// Only for listening, and that's what a channel stays, until the owner chooses which way to talk on the same frequency.
#[test]
fn a_shift_for_a_channel_without_one() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    write_mine(&mut b.chip.bytes, 1, "Mine", 146_940_000, None, (0, 0), 0, 4);
    b.ui = Ui::start(b.ui.kept, &mut b.chip);
    b.ui.settle(&mut b.chip);
    b.keys("xb9m");
    assert_eq!((b.at(), b.ui.here.talks), ((Group::Mine, 1), 0));
    b.keys("mumdm");
    assert_eq!((b.at().0, b.ui.mends), (Group::Vfo, 1));
    for (what, times) in [(Row::Shift, 1), (Row::Keep, 1)] {
        b.keys("m");
        let (rows, n) = b.ui.rows();
        b.keys(&"d".repeat(rows[..n as usize].iter().position(|&r| r == what).unwrap()));
        b.keys(&"m".repeat(times));
        if what == Row::Shift {
            assert_eq!(b.ui.kept.vfo.shift, Shift::Down);
            b.keys("x");
        }
    }
    b.work();
    assert_eq!((b.at(), b.ui.here.hears, b.ui.here.talks), ((Group::Mine, 1), 146_940_000, 146_340_000));
}

/// The look around that tells it whether it's somewhere else comes late, after a long scan, but it comes.
#[test]
fn radio_sense_after_a_long_scan() {
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], saver: false, ..USED });
    for minutes in [1, 5, 20, 300] {
        b.keys("b1");
        while b.ui.reading < READ || b.ui.now.wrapping_sub(b.ui.check) < 1 << 31 {
            if let Some(Probe::Level(_)) = b.ui.probe(&mut b.chip) {
                b.ui.answer(Answer::Level(-120), 10, &mut b.chip);
            }
            b.wait(10, &SILENCE);
        }
        b.hold(Key::Up);
        for _ in 0..minutes * 60 {
            b.wait(1_000, &SILENCE);
        }
        assert_eq!(b.ui.screen, Screen::Scan);
        b.keys("x");
        let mut looked = false;
        for _ in 0..(CHECK + 5_000) / 100 {
            b.wait(100, &SILENCE);
            looked |= b.ui.reading < READ;
        }
        assert!(looked, "it never looks again after {minutes} minutes");
    }
}

/// An FM station plays, and then the owner is at a place where there's none.
#[test]
fn a_list_without_stations() {
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], ..USED });
    b.ui.settle(&mut b.chip);
    b.keys("b5");
    assert!(b.ui.music() != 0);
    b.keys("#");
    b.ui.pick.group = Group::Caught;
    assert_eq!(b.ui.book.count(Group::Caught, true), 0);
    for key in ["u", "d", "#", "u"] {
        b.keys(key);
    }
}

/// Somebody presses the talk button into a transmission that their voice has begun. It's still one transmission, and it ends in time.
#[test]
fn the_limit_counts_from_the_first_word() {
    let mut b = bench(Kept { owner: EVERYTHING, hands_free: 2, limit: 1, ..USED });
    b.wait(3_000, &SILENCE);
    for _ in 0..20 {
        b.ui.voice(200, &SILENCE, &mut b.chip);
        b.wait(10, &SILENCE);
    }
    assert!(b.ui.by_voice && b.ui.screen == Screen::Talking);
    let mut on = 0;
    for i in 0..700 {
        if i % 100 == 50 && i < 600 {
            b.talk(true);
            assert!(b.ui.permit().is_some());
        }
        on += b.ui.permit().is_some() as u32;
        b.wait(100, &SILENCE);
    }
    assert!((590..=602).contains(&on), "on the air for {on} tenths of a second");
    assert_eq!(b.ui.notice(), Some(Notice::TimesUp));
}

/// The owner may have a thousand channels, and a scan leaves out the last ones as well as the first.
#[test]
fn leaving_out_the_last_ones() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    for n in [1, 126, 127, 128, 129, 999, 1_000] {
        write_mine(&mut b.chip.bytes, n, &format!("No. {n}"), 146_000_000 + 10_000 * n as u32, None, (0, 0), 1, 4);
    }
    b.ui = Ui::start(b.ui.kept, &mut b.chip);
    b.ui.settle(&mut b.chip);
    b.keys("xb9m");
    assert_eq!(b.at().0, Group::Mine);
    b.hold(Key::Up);
    let mut left = vec![];
    while left.len() < b.ui.book.mine() as usize - 1 {
        left.push(b.ui.pick.n);
        b.keys("*");
        assert!(!left.contains(&b.ui.pick.n), "{} again, after {left:?}", b.ui.pick.n);
    }
    assert!([126, 127, 128, 129, 999, 1_000].iter().filter(|n| left.contains(n)).count() >= 5, "{left:?}");
}

/// Six of them, and together they must have come to every screen.
#[test]
fn anything_at_any_time() {
    let everybody: Vec<_> = (1..=6).map(|seed| std::thread::spawn(move || anything(seed))).collect();
    let (seen, texts): (Vec<Vec<Screen>>, Vec<u32>) = everybody.into_iter().map(|t| t.join().unwrap()).unzip();
    assert!(texts.iter().sum::<u32>() > 0, "no texts went out");
    let seen = seen.concat();
    let all = [Screen::Channel, Screen::Talking, Screen::Groups, Screen::Options, Screen::Code, Screen::Squelch, Screen::Tone, Screen::Licenses, Screen::FamilyTalk, Screen::List, Screen::Uses,
        Screen::Zip, Screen::Found, Screen::Places, Screen::Scan, Screen::Busy, Screen::Extra, Screen::Settings, Screen::Notice];
    let missing: Vec<_> = all.iter().filter(|s| !seen.contains(s)).collect();
    assert!(missing.is_empty(), "nobody saw {missing:?}");
}

// --- the first steps (`steps.rs`) ---

impl Bench {
    /// What's done, what's on the screen, and the line it's at.
    fn steps(&mut self) -> (Vec<u8>, steps::View, u8) {
        assert_eq!((self.ui.screen, self.ui.part), (Screen::Extra, Part::Steps));
        let (done, view) = self.ui.rooms.steps().now();
        ((0..steps::MANY).filter(|n| done >> n & 1 != 0).collect(), view, self.ui.row)
    }
    /// Off and on again.
    fn again(&mut self) {
        self.ui = Ui::start(self.ui.kept, &mut self.chip);
        self.ui.settle(&mut self.chip);
        self.keys("x");
        assert_eq!(self.ui.screen, Screen::Channel);
    }
    /// From wherever the radio is to one of them, and off it goes.
    fn step(&mut self, n: u8) {
        self.hold(Key::Exit);
        self.open(Part::Steps);
        self.check(&SILENCE);
        self.keys(&"d".repeat(((n + steps::MANY - self.ui.row) % steps::MANY) as usize));
        self.check(&SILENCE);
        self.keys("m");
        self.check(&SILENCE);
        assert_eq!((self.steps().1, self.ui.row), (steps::View::One, n));
        self.keys("m");
    }
}

/// A radio without channels of its owner's.
fn beginner() -> Bench {
    let mut b = bench(Kept { owner: EVERYTHING, zips: [98101, 0, 0, 0, 0], ..USED });
    b.chip.bytes[..32_000].fill(0xFF);
    b.chip.bytes[crate::exam::EXAMS as usize..][..crate::exam::pack::PACK.len()].copy_from_slice(&crate::exam::pack::PACK);
    b.again();
    b
}

/// Each one leads to the right place, and is done as soon as it has happened there. The radio stays on that channel meanwhile, and what's on it goes on.
#[test]
fn the_first_steps_that_listen() {
    use steps::{View, CATCH, HAM, MUSIC, PILOT, WEATHER};
    let mut b = beginner();
    b.step(WEATHER);
    assert_eq!((b.ui.screen, b.at().0), (Screen::Channel, Group::Weather));
    let hears = b.ui.tuning().hears;
    b.speech(1);
    assert_eq!(b.ui.screen, Screen::Channel, "a crackle is no voice");
    b.speech(2);
    b.check(&SPEECH);
    assert_eq!((b.steps(), b.ui.tuning().hears), ((vec![WEATHER], View::Did, WEATHER), hears));
    // The next one. Music plays at once, and that was all of it.
    b.keys("m");
    b.check(&SPEECH);
    assert_eq!(b.steps(), (vec![WEATHER], View::One, MUSIC));
    b.keys("m");
    b.check(&SILENCE);
    assert_eq!(b.steps(), (vec![WEATHER, MUSIC], View::Did, MUSIC));
    assert_ne!(b.ui.music(), 0);
    // Pilots and hams are somewhere among their channels, so it goes looking for them.
    for (n, group) in [(PILOT, Group::Aircraft), (HAM, Group::Ham)] {
        b.keys("mm");
        assert_eq!((b.ui.screen, b.ui.pick.group), (Screen::Scan, group));
        for _ in 0..25 {
            b.wait(100, &SILENCE);
        }
        b.speech(1);
        assert_eq!((b.ui.screen, b.ui.pick.group), (Screen::Scan, group));
        let hears = b.ui.tuning().hears;
        b.speech(2);
        b.check(&SPEECH);
        assert_eq!((b.steps().1, b.ui.row, b.at().0, b.ui.tuning().hears), (View::Did, n, group, hears));
    }
    // To catch a voice, the owner holds an arrow. Whoever is on the channel before that doesn't count.
    b.keys("mm");
    assert_eq!((b.ui.screen, b.at().0), (Screen::Channel, Group::Ham));
    b.speech(4);
    assert_eq!(b.ui.screen, Screen::Channel);
    b.wait(3_000, &SILENCE);
    b.hold(Key::Up);
    assert_eq!(b.ui.screen, Screen::Scan);
    for _ in 0..5 {
        b.wait(100, &SILENCE);
    }
    b.wait(100, &SPEECH);
    assert_eq!(b.steps(), (vec![WEATHER, MUSIC, PILOT, HAM, CATCH], View::Did, CATCH));
    // It's written down for good, and whoever does one again isn't told once more.
    b.hold(Key::Exit);
    b.again();
    b.step(WEATHER);
    b.speech(5);
    assert_eq!((b.ui.screen, b.at().0), (Screen::Channel, Group::Weather));
    b.step(MUSIC);
    assert_eq!((b.ui.screen, b.at().0), (Screen::Channel, Group::Music));
    b.open(Part::Steps);
    assert_eq!(b.steps(), (vec![WEATHER, MUSIC, PILOT, HAM, CATCH], View::List, steps::HELP));
}

/// Talking to a friend takes both: the owner has talked, and somebody has answered.
#[test]
fn a_friend_has_to_answer() {
    use steps::{View, TALK};
    let mut b = beginner();
    b.step(TALK);
    assert_eq!((b.ui.screen, b.at().0), (Screen::Channel, Group::Family));
    b.speech(5);
    b.wait(3_000, &SILENCE);
    assert_eq!(b.ui.screen, Screen::Channel, "nobody has answered, somebody just talks there");
    b.talk(true);
    assert_eq!(b.ui.screen, Screen::Talking);
    b.wait(2_000, &SILENCE);
    b.talk(false);
    b.wait(1_000, &SILENCE);
    assert_eq!(b.ui.screen, Screen::Channel);
    b.speech(3);
    b.check(&SPEECH);
    assert_eq!(b.steps(), (vec![TALK], View::Did, TALK));
    // The talk button works there, too, and nothing else opens it again.
    b.talk(true);
    assert_eq!(b.ui.screen, Screen::Talking);
    b.talk(false);
    b.speech(9);
    assert_eq!(b.ui.screen, Screen::Channel);
    // Looking whether it's done yet doesn't do it. Nor does somebody on another channel.
    let mut b = beginner();
    b.step(TALK);
    b.talk(true);
    b.wait(2_000, &SILENCE);
    b.talk(false);
    b.keys("b1");
    b.keys("b3");
    b.speech(9);
    assert_eq!(b.ui.screen, Screen::Channel);
    b.open(Part::Steps);
    assert_eq!(b.steps().0, [steps::WEATHER]);
}

/// The other apps open from here, back leads here, and what they've seen is done.
#[test]
fn the_first_steps_that_do_something() {
    use steps::{View, FOX, HELP, KEEP, LETTERS, MATCHED, NAME, PASS, TEN, TEXT};
    let mut b = beginner();
    b.step(HELP);
    assert_eq!((b.steps(), b.ui.alarms()), ((vec![HELP], View::Did, HELP), false));
    for (n, part) in [(MATCHED, Part::Match), (FOX, Part::Finder), (LETTERS, Part::Learn), (TEN, Part::Exam), (PASS, Part::Exam)] {
        b.step(n);
        assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, part));
        b.check(&SILENCE);
        b.keys("x");
        b.check(&SILENCE);
        assert_eq!(b.steps(), (vec![HELP], View::One, n), "nothing has happened there");
    }
    // From the list of the apps, back leads to that list as ever.
    b.hold(Key::Exit);
    b.open(Part::Finder);
    b.keys("x");
    assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::List));
    b.keys("xx");
    // And whoever leaves one of them for good, and opens another one later, has nothing to do with them any more.
    b.step(MATCHED);
    b.hold(Key::Exit);
    b.option(Row::Match);
    b.keys("x");
    assert_eq!(b.ui.screen, Screen::Channel);
    // Their name, and then a text needs none any more.
    b.step(NAME);
    assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::Asks));
    b.write("KJ7XQZ");
    b.keys("m");
    b.check(&SILENCE);
    assert_eq!((b.steps(), b.call()), ((vec![HELP, NAME], View::Did, NAME), Some("KJ7XQZ".into())));
    b.step(TEXT);
    assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::Texts));
    b.ui.texted_at = b.ui.now;
    b.keys("x");
    assert_eq!(b.steps(), (vec![HELP, NAME, TEXT], View::Did, TEXT));
    // A channel in "Mine".
    b.step(KEEP);
    assert_eq!(b.ui.screen, Screen::Channel);
    b.keys("b2");
    b.option(Row::Keep);
    b.keys("x");
    b.open(Part::Steps);
    assert_eq!(b.steps(), (vec![HELP, KEEP, NAME, TEXT], View::Did, KEEP));
    // Eight right answers bring the third letter.
    b.chip.bytes[super::keying::LEARNED as usize..][..2].copy_from_slice(&[super::keying::SIGN, 3]);
    b.step(LETTERS);
    b.keys("x");
    assert_eq!((b.steps().0, b.steps().1), (vec![HELP, KEEP, NAME, TEXT, LETTERS], View::One), "it was done when the list was opened");
    // Ten questions, and an exam of 35: every answer is the right one here.
    let right = |b: &mut Bench| {
        let (_, right, ..) = b.ui.rooms.quiz().now();
        b.keys(&right.to_string());
        b.keys("m");
    };
    b.step(TEN);
    b.keys("m");
    for n in 0..10 {
        assert_eq!(b.chip.bytes[steps::DONE as usize + 3] >> (TEN - 8) & 1, 1, "after {n}");
        right(&mut b);
    }
    b.keys("xx");
    assert_eq!((b.steps().1, b.ui.row), (View::Did, TEN));
    b.keys("m");
    b.keys("u".repeat(((b.ui.row + steps::MANY - PASS) % steps::MANY) as usize).as_str());
    b.keys("mmb");
    for _ in 0..35 {
        right(&mut b);
    }
    b.keys("mxx");
    assert_eq!((b.steps().1, b.ui.row), (View::Did, PASS));
}

/// Whoever calls for help sees the channel, and nothing else.
#[test]
fn no_first_step_in_an_emergency() {
    let mut b = beginner();
    b.step(steps::HAM);
    b.call_for_help();
    b.keys("m");
    assert!(b.ui.alarms());
    b.wait(1_000, &SILENCE);
    b.speech(9);
    assert_eq!(b.ui.screen, Screen::Channel);
}

/// The place in the memory chip may hold anything on a radio that never had them. And the last one of all is something to be proud of.
#[test]
fn all_of_the_first_steps() {
    use steps::{View, DONE, HELP, MANY};
    let mut b = beginner();
    b.chip.bytes[DONE as usize..][..4_096].fill(0x5A);
    b.open(Part::Steps);
    assert_eq!(b.steps(), (vec![], View::List, 0));
    b.keys("x");
    b.step(HELP);
    assert_eq!(b.chip.bytes[DONE as usize..][..5], [0x5E, 0xA1, !(1 << HELP), 0xFF, 0xFF]);
    b.chip.bytes[DONE as usize + 2..][..2].copy_from_slice(&[1 << HELP, 0x80]);
    b.step(HELP);
    b.check(&SILENCE);
    assert_eq!(b.steps(), ((0..MANY).collect(), View::Did, HELP));
    // Whatever one presses then, it leads to the list, and all of them are ticked there.
    b.keys("m");
    b.check(&SILENCE);
    assert_eq!(b.steps().1, View::List);
    for _ in 0..MANY {
        b.keys("d");
        b.check(&SILENCE);
    }
}

/// Their names stand in the list, and in larger letters over what they're about.
#[test]
fn the_first_steps_fit_in_every_language() {
    for id in crate::tongues::ids() {
        let mut b = beginner();
        b.ui.speak(crate::tongues::lang(id));
        for n in 0..steps::MANY {
            let mut t = Line::new();
            t.say(steps::SAYS[n as usize][0], &mut b.chip);
            let (small, large) = (crate::font::font(0).width(t.text()), crate::font::font(1).width(t.text()));
            assert!(small <= 132 && large <= 156, "{id}: number {n} takes {small} and {large} dots");
        }
        // And all of their letters are there, in both sizes.
        b.open(Part::Steps);
        b.keys("m");
        for _ in 0..steps::MANY {
            b.check(&SILENCE);
            b.keys("d");
        }
        b.step(steps::HELP);
        b.check(&SILENCE);
    }
}

// --- what one says, and how it's spelled ---

/// The channels that make a difference: a family's, hams directly, and through a repeater.
const THREE: [&str; 3] = ["b1", "b21", "b24"];

/// Ten pages that fit the channel, in every language, with the longest name there can be and without any. The words may take four lines and no more, which `draw_words` looks at itself.
#[test]
fn what_there_is_to_say() {
    use phrases::{phrase, View, MANY};
    // Hams have other words than families, and over a repeater less is said.
    let all: Vec<[String; 3]> = (0..MANY).map(|n| [0, 1, 2].map(|k| phrase(n, k))).collect();
    assert_eq!(all[0], ["Hello, this is %./Is anybody there?", "Hello, this is %./Is anybody there?", "%, listening."]);
    assert_eq!(all[1], ["Hello, this is %./I hear you.", "*,/this is %./Hello!", "*,/this is %./Hello!"]);
    assert_eq!(all[4], ["Say again, please."; 3]);
    assert!(all.iter().flatten().all(|s| !s.is_empty() && !s.contains(['|', '\n'])), "{all:?}");
    assert_eq!(phrase(MANY, 0), "", "and that's all of them");
    std::thread::scope(|all| {
        for id in crate::tongues::ids() {
            all.spawn(move || {
                for name in ["", "KJ7XQZ", "WWWWMMMM"] {
                    let mut b = beginner();
                    if !name.is_empty() {
                        b.sign(name);
                    }
                    b.ui.speak(crate::tongues::lang(id));
                    for (kind, keys) in THREE.into_iter().enumerate() {
                        b.keys(keys);
                        b.wait(1_000, &SILENCE);
                        assert_eq!(b.ui.kind() as usize, kind, "{keys}");
                        b.words();
                        for n in 0..MANY {
                            assert_eq!((b.ui.row, b.ui.rooms.phrases().view()), (n, View::List));
                            b.check(&SILENCE);
                            b.keys("m");
                            b.check(&SILENCE);
                            b.keys("xd");
                        }
                        // Green goes on to the next one, and the arrows go both ways.
                        b.keys("mmmu");
                        assert_eq!((b.ui.row, b.ui.rooms.phrases().view()), (1, View::One));
                        b.keys("xx");
                        assert_eq!(b.ui.part, Part::List);
                        b.keys("xx");
                    }
                }
            });
        }
    });
}

/// In frequency mode it says which tone lies under a voice, until somebody else begins there. Whoever opens "Tone" then finds the mark at it: that's what a repeater wants to hear.
#[test]
fn the_tone_under_a_voice() {
    let mut b = bench(Kept { owner: EVERYTHING, ..USED });
    let dots = |b: &mut Bench, st: &Status| {
        b.wait(100, st);
        b.check(st);
        (126..157).flat_map(|x| (96..109).map(move |y| (x, y))).filter(|&(x, y)| b.p.at(x, y) != crate::paint::PAPER).count()
    };
    let goes = |b: &mut Bench, hz: &str| {
        b.keys(hz);
        b.wait(2_500, &SILENCE);
    };
    let (tone, code) = (codes::place(Tone::Ctcss(1035)), codes::place(Tone::Dcs(0o23)));
    let begins = Status { network: 1, ..SPEECH };
    assert!(!b.ui.wonders());
    b.hold(Key::Vfo);
    goes(&mut b, "146580");
    assert!(b.ui.wonders());
    // Nobody yet, somebody begins, it's known, and it stays when they've gone. While the receiver is somewhere else for a moment nobody knows anything.
    assert_eq!((dots(&mut b, &SILENCE), dots(&mut b, &begins)), (0, 0));
    let a = dots(&mut b, &Status { network: tone + 1, ..SPEECH });
    assert!(a > 30, "{a}");
    assert_eq!([&Status { network: tone + 1, ..SILENCE }, &SILENCE, &SPEECH].map(|st| dots(&mut b, st)), [a; 3]);
    // The next one has another, and the one after that has none.
    assert_eq!(dots(&mut b, &begins), 0);
    let d = dots(&mut b, &Status { network: code + 1, ..SPEECH });
    assert!(d > 30 && d != a, "{d}");
    assert_eq!([&begins, &begins, &SILENCE].map(|st| dots(&mut b, st)), [0; 3]);
    // Only a digital voice's network has the same place, and isn't a tone.
    assert!(dots(&mut b, &Status { digital: Digital::Clear, group: 1, network: 0x293, ..SPEECH }) > 30);
    assert_eq!((dots(&mut b, &SILENCE), b.ui.under), (0, (146_580_000, 0)));
    // On another frequency it's gone.
    dots(&mut b, &Status { network: tone + 1, ..SPEECH });
    goes(&mut b, "146550");
    assert_eq!(dots(&mut b, &SILENCE), 0);
    goes(&mut b, "146580");
    assert_eq!(dots(&mut b, &SILENCE), a);
    // The options: the mark is at it, green takes it, and from then on it's sent.
    assert_eq!(b.ui.here.sends, Tone::None);
    b.option(Row::Tone);
    assert_eq!((b.ui.screen, b.ui.value), (Screen::Tone, tone));
    b.check(&SILENCE);
    b.keys("m");
    assert_eq!((b.ui.kept.vfo.tone, b.ui.here.sends), (tone, Tone::Ctcss(1035)));
    // Whoever has set one sees that one.
    dots(&mut b, &Status { network: code + 1, ..SPEECH });
    b.hold(Key::Exit);
    b.hold(Key::Vfo);
    b.option(Row::Tone);
    assert_eq!(b.ui.value, tone);
}

/// What hams say, in the order of the alphabet. Whoever has just heard a word finds it with the number keys, as on a telephone.
#[test]
fn the_ham_lingo() {
    use crate::lingo::{MANY, TABLE, TERMS};
    let terms: Vec<&str> = TERMS.lines().map(|l| l.split('|').next().unwrap()).collect();
    let mut sorted = terms.clone();
    sorted.sort_by_key(|t| t.to_lowercase());
    assert_eq!((terms.len(), TABLE.len(), &terms), (MANY, MANY, &sorted));
    assert!(TERMS.lines().all(|l| l.split('|').count() == 2 && l.split('|').all(|t| !t.is_empty() && t.is_ascii())));
    let mut b = beginner();
    b.keys("b21");
    b.open(Part::Lingo);
    let went = |b: &mut Bench, keys: &str, to: &str| {
        b.keys(keys);
        b.check(&SILENCE);
        assert_eq!((terms[b.ui.row as usize], b.ui.screen, b.ui.part), (to, Screen::Extra, Part::Lingo), "after {keys}");
    };
    // P, Q, R and S are on 7, and then it's P again. From the middle of a letter it goes on to the next one.
    for to in ["Phone", "QRM", "Rag chew", "Shack", "Phone"] {
        went(&mut b, "7", to);
    }
    went(&mut b, "7ddd7", "Rag chew");
    // All that begin with a number are on 1 and on 0.
    for to in ["2 meters", "59", "70 cm", "88"] {
        went(&mut b, "1", to);
    }
    went(&mut b, "0", "2 meters");
    // Up from the first one is the last one.
    went(&mut b, "u", "Zulu");
    went(&mut b, "9", "Wilco");
    went(&mut b, "d", "XYL");
    went(&mut b, "ddd", "2 meters");
    // The pages: green and the arrows go on, and the numbers jump there, too. Keys that mean nothing here change nothing.
    went(&mut b, "5", "Kerchunk");
    assert!(!b.ui.rooms.lingo().open);
    went(&mut b, "m", "Kerchunk");
    assert!(b.ui.rooms.lingo().open);
    went(&mut b, "m", "Lid");
    went(&mut b, "du", "Lid");
    went(&mut b, "7", "Phone");
    went(&mut b, "*#eba", "Phone");
    went(&mut b, "x", "Phone");
    assert!(!b.ui.rooms.lingo().open);
    b.keys("x");
    assert_eq!((b.ui.part, Ui::app(b.ui.row, !0)), (Part::List, Some(Part::Lingo)));
    // The key on the side leads straight to the channel, and the talk button talks on it.
    b.keys("mms");
    assert_eq!((b.ui.screen, b.at()), (Screen::Channel, (Group::Ham, 1)));
}

/// What each one means has three lines, in every language.
#[test]
fn the_ham_lingo_fits_in_every_language() {
    in_every_language(|l| {
        let mut b = beginner();
        b.ui.speak(l);
        b.open(Part::Lingo);
        b.keys("m");
        for n in 0..crate::lingo::MANY as u8 {
            assert_eq!(b.ui.row, n);
            b.check(&SILENCE);
            let lines = b.ui.lingo_means(&mut Picture::new(), n, &mut b.chip);
            assert!((1..=3).contains(&lines), "{:?} takes {lines} lines", crate::lingo::TABLE[n as usize]);
            b.keys("d");
        }
    });
}

/// Every app is opened in every language, and its first screens are painted: no word leaves the screen, and none is missing a letter.
#[test]
fn every_app_in_every_language() {
    in_every_language(|l| {
        let mut b = beginner();
        b.sign("KJ7XQZ");
        b.ui.speak(l);
        b.keys("b21");
        for part in (0..).map_while(|n| Ui::app(n, !0)) {
            b.open(part);
            b.check(&SILENCE);
            for key in ["m", "m", "d", "m"] {
                b.keys(key);
                b.wait(50, &SILENCE);
                b.check(&SILENCE);
            }
            for _ in 0..9 {
                if b.ui.screen != Screen::Channel {
                    b.keys("x");
                    b.check(&SILENCE);
                    // That's when it does what takes the memory chip some time.
                    b.ui.probe(&mut b.chip);
                    b.wait(50, &SILENCE);
                    b.check(&SILENCE);
                }
            }
            assert_eq!(b.ui.screen, Screen::Channel, "red doesn't lead out of {part:?}");
        }
    });
}

/// The talk button sends there, too, and somebody with their first radio could take it for a practice. So first comes a page that says so, with the channel where the button sends, and that stays under all the
/// words. While music plays it's the channel from before. Where nobody may talk, or the owner not yet, nothing is claimed.
#[test]
fn the_words_are_for_real() {
    use phrases::{View, MANY};
    const LISTENS: Owner = Owner { gmrs: false, ham: false, family_talk: false, anywhere: false };
    const FAMILY: Owner = Owner { family_talk: true, ..LISTENS };
    let band = |b: &Bench, top: i16, tall: i16| (top..top + tall).all(|y| b.p.at(W - 1, y) == draw::GLOW.color());
    for (owner, keys, real) in [
        (EVERYTHING, "b15", true),
        (EVERYTHING, "b21", true),
        (EVERYTHING, "b24", true),
        (EVERYTHING, "b15 b5", true),
        (EVERYTHING, "b24 b5", true),
        (EVERYTHING, "b15 *", false),
        (EVERYTHING, "b4", false),
        (FAMILY, "b15", true),
        (FAMILY, "b21", false),
        (FAMILY, "b21 b5", false),
        (LISTENS, "b15", false),
        (Owner { anywhere: true, ..LISTENS }, "b21", true),
    ] {
        let mut b = beginner();
        b.ui.kept.owner = owner;
        b.sign("KJ7XQZ");
        for k in keys.split(' ') {
            b.keys(k);
            b.wait(STAYED, &SILENCE);
        }
        b.open(Part::Phrases);
        b.check(&SILENCE);
        assert_eq!(b.ui.rooms.phrases().view(), if real { View::Real } else { View::List }, "{keys}");
        if real {
            assert!(band(&b, 82, 22), "{keys}");
            // Only green leads on, and red back to the apps.
            b.keys("ud5*");
            assert_eq!((b.ui.part, b.ui.rooms.phrases().view()), (Part::Phrases, View::Real));
            b.keys("x");
            assert_eq!(b.ui.part, Part::List);
            b.keys("m");
            b.keys("m");
        }
        let (place, hz) = (b.ui.airs().0, b.ui.airs().1.talks);
        b.keys("m");
        for _ in 0..MANY {
            b.check(&SILENCE);
            assert_eq!((b.ui.rooms.phrases().view(), band(&b, 101, 12)), (View::One, real), "{keys}");
            b.keys("d");
        }
        b.talk(true);
        b.check(&SILENCE);
        assert_eq!((b.ui.permit().map(|p| p.hz()), !real || b.ui.kept.here() == place), (real.then_some(hz), true), "{keys}: it says one channel and sends on another");
        b.talk(false);
        // And under the owner's name, spelled out. While somebody types there's nothing to read aloud yet.
        b.hold(Key::Exit);
        b.open(Part::Spell);
        b.check(&SILENCE);
        assert_eq!(band(&b, 101, 12), b.ui.is_real(), "{keys}");
        b.keys(&"b".repeat(6));
        b.check(&SILENCE);
        assert!(!band(&b, 101, 12));
    }
}

/// Two lines of the settings choose our own beeps, and each choice is heard right away. The first one sounds when the owner presses the talk button, if they may talk here. Nobody hears it who didn't ask for it, and
/// whoever talks hands-free is talking already.
#[test]
fn our_own_beeps() {
    let heard = |b: &mut Bench| core::mem::take(&mut b.ui.rings);
    let line = |b: &mut Bench, row: Row| {
        b.hold(Key::Exit);
        b.hold(Key::Menu);
        let (rows, _) = b.ui.rows();
        b.keys(&"d".repeat(rows.iter().position(|&r| r == row).unwrap()));
    };
    let mut b = beginner();
    b.keys("b15");
    b.wait(STAYED, &SILENCE);
    assert_eq!(b.ui.kept.rings(), (0, 0), "a new radio has none");
    b.talk(true);
    assert_eq!((b.ui.screen, heard(&mut b)), (Screen::Talking, 0));
    b.talk(false);
    for (row, first) in [(Row::Start, 0), (Row::End, beeps::MANY)] {
        line(&mut b, row);
        for n in (1..=beeps::MANY).chain([0, 1, 2]) {
            let other = b.ui.kept.rings();
            b.keys("m");
            b.check(&SILENCE);
            let now = b.ui.kept.rings();
            assert_eq!(now, if row == Row::Start { (n, other.1) } else { (other.0, n) });
            assert_eq!(heard(&mut b), if n > 0 { n + first } else { 0 }, "{row:?} {n}");
        }
    }
    // They're still there when it's turned on again, and nothing else has changed.
    b.ui.kept.beeps = Kept::read(&b.ui.kept.write()).beeps;
    assert_eq!(b.ui.kept.rings(), (2, 2));
    // A radio that watched two channels with 0.6.0 doesn't begin to beep.
    assert_eq!(Kept { beeps: 1, ..Kept::NEW }.rings(), (0, 0));
    b.hold(Key::Exit);
    b.talk(true);
    assert_eq!((b.ui.permit().is_some(), heard(&mut b)), (true, 2));
    b.talk(false);
    b.keys("*");
    b.wait(STAYED, &SILENCE);
    b.talk(true);
    assert_eq!((b.ui.permit().is_some(), heard(&mut b)), (false, 0), "nobody talks there");
    b.talk(false);
    // By voice.
    b.hold(Key::Exit);
    b.keys("x");
    b.ui.kept.hands_free = 3;
    b.wait(DEAF + 1_000, &SILENCE);
    for _ in 0..200 {
        b.ui.voice(255, &SILENCE, &mut b.chip);
    }
    assert_eq!((b.ui.screen, b.ui.by_voice, heard(&mut b)), (Screen::Talking, true, 0));
    // Every one of them fits beside its line, in every language.
    std::thread::scope(|all| {
        for id in crate::tongues::ids() {
            all.spawn(move || {
                let mut b = beginner();
                b.ui.speak(crate::tongues::lang(id));
                for row in [Row::Start, Row::End] {
                    b.hold(Key::Exit);
                    b.hold(Key::Menu);
                    let (rows, _) = b.ui.rows();
                    b.keys(&"d".repeat(rows.iter().position(|&r| r == row).unwrap()));
                    for _ in 0..=beeps::MANY {
                        b.keys("m");
                        b.check(&SILENCE);
                    }
                }
            });
        }
    });
}

/// Whoever presses the talk button there has the same words on the screen while they talk, and the same page afterwards. Everywhere else the button does what it always did.
#[test]
fn the_words_stay_while_talking() {
    use phrases::View;
    let mut b = beginner();
    b.sign("KJ7XQZ");
    let ink = |b: &Bench| -> Vec<(i16, i16)> { (18..95).flat_map(|y| (8..W).map(move |x| (x, y))).filter(|&(x, y)| [draw::INK, draw::MARK].iter().any(|i| i.color() == b.p.at(x, y))).collect() };
    for keys in THREE {
        b.keys(keys);
        b.wait(1_000, &SILENCE);
        b.words();
        b.keys("dm");
        b.check(&SILENCE);
        let (before, at) = (ink(&b), b.at());
        assert!(before.len() > 300, "{} dots", before.len());
        for _ in 0..2 {
            b.talk(true);
            assert_eq!(b.ui.screen, Screen::Talking);
            for _ in 0..30 {
                b.wait(100, &SILENCE);
                b.check(&SILENCE);
            }
            assert_eq!(ink(&b), before, "other words");
            b.talk(false);
            assert_eq!((b.ui.screen, b.ui.part, b.ui.row, b.ui.rooms.phrases().view(), b.at()), (Screen::Extra, Part::Phrases, 1, View::One, at));
            b.check(&SILENCE);
            assert_eq!(ink(&b), before, "and back");
        }
        // The answer is heard there. And the red key leads back as ever, one after the other: the ten pages, the apps, the options, the channel.
        b.speech(3);
        assert_eq!(b.ui.screen, Screen::Extra);
        let mut way = vec![];
        for _ in 0..4 {
            b.keys("x");
            b.check(&SILENCE);
            way.push((b.ui.screen, b.ui.part));
        }
        assert_eq!((way[0], way[1], way[2].0, way[3].0), ((Screen::Extra, Part::Phrases), (Screen::Extra, Part::List), Screen::Options, Screen::Channel), "{keys}");
        b.talk(true);
        b.wait(500, &SILENCE);
        b.check(&SILENCE);
        assert_ne!(ink(&b), before, "from the channel there's nothing to read");
        b.talk(false);
        assert_eq!(b.ui.screen, Screen::Channel);
    }
    // Another app has nothing to read, either.
    b.open(Part::Finder);
    b.talk(true);
    b.check(&SILENCE);
    b.talk(false);
    assert_eq!(b.ui.screen, Screen::Channel);
    // The end is near, and then it's over. Letting go doesn't lead anywhere then.
    b.open(Part::Phrases);
    b.keys("m");
    b.talk(true);
    for _ in 0..130 {
        b.wait(1_000, &SILENCE);
        b.check(&SILENCE);
    }
    assert_eq!(b.ui.notice(), Some(Notice::TimesUp));
    b.talk(false);
    b.check(&SILENCE);
    // A digital voice may have the place now, and nothing leads into the part any more.
    assert!(b.ui.lends(&mut b.chip, #[cfg(feature = "two")] false));
    b.keys("x");
    assert_eq!(b.ui.screen, Screen::Channel);
    b.talk(true);
    b.wait(500, &SILENCE);
    b.check(&SILENCE);
    b.talk(false);
    assert_eq!(b.ui.screen, Screen::Channel);
    // Without a license it says so, as everywhere.
    let mut b = bench(Kept { zips: [98101, 0, 0, 0, 0], ..USED });
    b.keys("b21");
    b.wait(1_000, &SILENCE);
    b.open(Part::Phrases);
    b.keys("m");
    b.talk(true);
    assert!(matches!(b.ui.notice(), Some(Notice::NoTalking(_))), "{:?}", b.ui.screen);
}

/// The first time it asks who the owner is, and puts that in at once. It's also one of the first steps, and the next time nobody asks. Hams have been asked when they set it up, families haven't.
#[test]
fn the_words_have_the_owners_name() {
    let mut b = beginner();
    b.chip.bytes[super::texts::OWNER as usize..][..4_096].fill(0xFF);
    b.keys("m");
    let (rows, n) = b.ui.rows();
    b.keys(&"d".repeat(rows[..n as usize].iter().position(|&r| r == Row::Apps).unwrap()));
    b.keys("mdm");
    assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::Asks));
    b.check(&SILENCE);
    b.write("KARA");
    b.keys("m");
    assert_eq!((b.ui.screen, b.ui.part, b.call()), (Screen::Extra, Part::Phrases, Some("KARA".into())));
    assert_eq!(&b.ui.rooms.phrases().name[..5], b"KARA\0");
    b.check(&SILENCE);
    b.hold(Key::Exit);
    b.open(Part::Phrases);
    b.hold(Key::Exit);
    b.open(Part::Steps);
    assert_eq!(b.steps().0, [steps::NAME]);
}

/// Talking to a friend counts from there, too: that's where somebody new would do it.
#[test]
fn a_friend_answers_what_was_read() {
    let mut b = beginner();
    b.step(steps::TALK);
    b.open(Part::Phrases);
    b.keys("m");
    b.speech(4);
    assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::Phrases), "only somebody who talks there");
    b.wait(3_000, &SILENCE);
    b.talk(true);
    b.wait(2_000, &SILENCE);
    b.talk(false);
    b.wait(1_000, &SILENCE);
    assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::Phrases), "nobody has answered");
    b.speech(3);
    b.check(&SPEECH);
    assert_eq!(b.steps(), (vec![steps::TALK], steps::View::Did, steps::TALK));
    // Once it's done nothing comes over the words any more, and nothing ever comes over anything else.
    b.hold(Key::Exit);
    for part in [Part::Phrases, Part::Learn] {
        b.step(steps::TALK);
        b.talk(true);
        b.wait(2_000, &SILENCE);
        b.talk(false);
        b.open(part);
        b.speech(5);
        assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, part));
        b.hold(Key::Exit);
    }
    let mut b = beginner();
    b.step(steps::TALK);
    b.talk(true);
    b.wait(2_000, &SILENCE);
    b.talk(false);
    b.open(Part::Learn);
    b.speech(5);
    assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::Learn));
}

/// The words of the spelling alphabet, and what's typed in them.
#[test]
fn spelling() {
    let of = |c: u8| {
        let mut t = Line::new();
        phrases::spelled(c, &mut t);
        String::from_utf8(t.text().to_vec()).unwrap()
    };
    let all: Vec<String> = (b'A'..=b'Z').map(of).collect();
    assert_eq!(all.join(" "), "Alfa Bravo Charlie Delta Echo Foxtrot Golf Hotel India Juliett Kilo Lima Mike November Oscar Papa Quebec Romeo Sierra Tango Uniform Victor Whiskey X-ray Yankee Zulu");
    assert_eq!((of(b'k'), of(b'7'), of(b'-')), ("Kilo".into(), "7".into(), "-".into()));
    for name in ["", "KJ7XQZ"] {
        let mut b = beginner();
        if !name.is_empty() {
            b.sign(name);
        }
        b.open(Part::Spell);
        let typed = |b: &mut Bench| String::from_utf8(b.ui.rooms.phrases().name.iter().copied().take_while(|&c| c != 0).collect()).unwrap();
        assert_eq!(typed(&mut b), name, "the owner's own to begin with");
        // Whoever types means something else. Eight letters fit, on four lines at most.
        for word in ["WWWWWWWW", "KARA"] {
            b.write(word);
            assert_eq!(typed(&mut b), word);
            for _ in word.chars() {
                b.keys("b");
                b.check(&SILENCE);
            }
            assert_eq!(typed(&mut b), "");
            // The hash key makes small letters, or large ones again, and what's on the keys says so.
            for _ in 0..2 {
                b.keys("#");
                b.check(&SILENCE);
            }
        }
        b.write("KARA");
        b.talk(true);
        b.wait(500, &SILENCE);
        b.check(&SILENCE);
        b.talk(false);
        assert_eq!((b.ui.screen, b.ui.part, typed(&mut b)), (Screen::Extra, Part::Spell, "KARA".into()));
        b.check(&SILENCE);
        // One letter after the other, never the same twice, and in time all of them.
        let (mut seen, mut last) = (std::collections::BTreeSet::new(), 0);
        b.keys("m");
        for i in 0..400u32 {
            let (letter, told) = b.ui.rooms.phrases().spell.asked().unwrap();
            assert!(!told && letter != last && letter.is_ascii_uppercase());
            seen.insert(letter);
            last = letter;
            if i < 40 {
                b.check(&SILENCE);
            }
            b.keys("m");
            assert_eq!(b.ui.rooms.phrases().spell.asked(), Some((letter, true)));
            if i < 40 {
                b.check(&SILENCE);
            }
            b.wait(300 + i * 37 % 1_900, &SILENCE);
            b.keys(if i % 3 == 0 { "d" } else { "m" });
        }
        assert_eq!(seen.len(), 26);
        b.keys("x");
        b.check(&SILENCE);
        assert_eq!((b.ui.rooms.phrases().spell.asked(), typed(&mut b)), (None, "KARA".into()));
        b.keys("x");
        assert_eq!((b.ui.screen, b.ui.part), (Screen::Extra, Part::List));
    }
}

