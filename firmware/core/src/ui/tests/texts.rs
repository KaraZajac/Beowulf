//! Short texts between radios on a table: what each of them shows, sends and keeps.

use super::*;
use crate::extra_words::Say;
use crate::ui::texts::{pack, Frame, EVERYBODY, LONGEST, NAME, RECEIPT, TEXT, TEXTS, WORDS};

// Nobody's call sign: the FCC gives hams none that go on with an X, or with QRA to QUZ.
/// How long one is on the air, in milliseconds.
const AIR: u32 = 900;
const HAM: Kept = Kept { owner: EVERYTHING, group: Group::Ham, ..USED };

/// Radios on one channel. What `src/modem.rs` does in the firmware is done here in a few lines.
struct Table {
    radios: Vec<Bench>,
    /// What each one is sending, for how much longer, and whether somebody else has talked into it.
    sends: Vec<Option<(Frame, u32, bool)>>,
    /// Everything that was sent: by whom, when it began, and what.
    sent: Vec<(usize, u32, Frame)>,
    /// So many of a hundred get lost on the way to each of the others.
    lost: u32,
    dice: u32,
    now: u32,
}

impl Table {
    fn new(kept: Kept, names: &[&str]) -> Table {
        let mut t = Table { radios: vec![], sends: vec![None; names.len()], sent: vec![], lost: 0, dice: 7, now: 0 };
        for (i, name) in names.iter().enumerate() {
            let mut b = bench(kept);
            // Nobody turns theirs on at the same moment.
            b.ui.now = 1_000 + 777 * i as u32;
            named(&mut b, name);
            t.radios.push(b);
        }
        t
    }

    fn random(&mut self, n: u32) -> u32 {
        self.dice = self.dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.dice >> 8) % n
    }

    /// Five milliseconds.
    fn round(&mut self) {
        self.now += 5;
        for i in 0..self.radios.len() {
            let busy = (0..self.sends.len()).any(|k| k != i && self.sends[k].is_some());
            let b = &mut self.radios[i];
            b.ui.tick(5, &Status { signal: busy, ..SILENCE }, &mut b.chip);
            if !b.ui.texts() {
                self.sends[i] = None;
                continue;
            }
            match &mut self.sends[i] {
                Some((_, left, _)) if *left > 5 => {
                    assert!(b.ui.permit().is_some(), "it goes on without a permit");
                    *left -= 5;
                }
                Some((frame, _, spoiled)) => {
                    let (frame, spoiled) = (*frame, *spoiled);
                    self.sends[i] = None;
                    b.ui.text_sent(&mut b.chip);
                    assert!(b.ui.permit().is_none(), "it's out, and the transmitter is still wanted");
                    for k in 0..self.radios.len() {
                        if k != i && self.sends[k].is_none() && !spoiled && self.random(100) >= self.lost && self.radios[k].ui.texts() {
                            let b = &mut self.radios[k];
                            *b.ui.text_frame() = frame;
                            b.ui.text_came(&mut b.chip);
                        }
                    }
                }
                None => {
                    b.ui.text_round(busy, false, &mut b.chip);
                    if b.ui.permit().is_some() {
                        assert!(!busy, "it talks into somebody else's");
                        let frame = *b.ui.text_frame();
                        self.sent.push((i, self.now, frame));
                        // Two that begin within the same moment spoil each other.
                        let both = self.sends.iter().any(|s| s.is_some());
                        self.sends.iter_mut().flatten().for_each(|s| s.2 = true);
                        self.sends[i] = Some((frame, AIR, both));
                    }
                }
            }
        }
    }

    fn wait(&mut self, ms: u32) {
        for _ in 0..ms / 5 {
            self.round();
        }
    }

    fn check(&mut self) {
        for b in &mut self.radios {
            b.check(&SILENCE);
        }
    }

    /// One of them writes something.
    fn write(&mut self, i: usize, text: &str) {
        self.radios[i].keys("m");
        assert!(self.radios[i].ui.rooms.texts().writes(), "it can't be written");
        for c in text.chars() {
            self.radios[i].sentence(c);
        }
        self.radios[i].keys("m");
    }
}

/// Says who the owner is, as the question does, and opens the messages.
fn named(b: &mut Bench, name: &str) {
    b.keys("m");
    let (rows, n) = b.ui.rows();
    b.keys(&"d".repeat(rows[..n as usize].iter().position(|&r| r == Row::Apps).unwrap()));
    b.keys("m");
    b.keys(&"d".repeat((0..).position(|n| Ui::app(n, !0).unwrap() == Part::Texts).unwrap()));
    b.keys("m");
    assert_eq!((b.ui.part, b.ui.value), (Part::Asks, super::super::asks::WHO));
    b.check(&SILENCE);
    b.write(name);
    b.keys("m");
    assert!(b.ui.texts());
    b.check(&SILENCE);
}

impl Bench {
    /// One letter of a text.
    fn sentence(&mut self, c: char) {
        match ".,?!1'-/:".find(c) {
            Some(n) => (0..=n).for_each(|_| self.keys("1")),
            None => self.write(&c.to_string()),
        }
        self.wait(1_000, &SILENCE);
    }
}

/// What a radio has kept, the oldest first: whether it went out, what has become of it, whose it is, who has confirmed it, and the text.
fn texts(chip: &Chip) -> Vec<(bool, u8, String, String, String)> {
    let name = |b: &[u8]| b.iter().take_while(|&&c| c != 0 && c != 0xFF).map(|&c| c as char).collect::<String>();
    // Half of one doesn't count, nor what an erase has left of them.
    let whole = |b: &[u8]| {
        let mut c = b.to_vec();
        for i in [2, 10, 11].into_iter().chain(20..28) {
            c[i] = 0xFF;
        }
        b[0] == 0xB3 && memory::checksum(&c) == u16::from_le_bytes([b[10], b[11]])
    };
    let mut all: Vec<(u16, _)> = chip.bytes[TEXTS as usize..][..0x4000]
        .chunks(64)
        .filter(|b| whole(b))
        .map(|b| (u16::from_le_bytes([b[4], b[5]]), (b[1] == 2, b[2], name(&b[12..20]), name(&b[20..28]), name(&b[28..28 + b[3] as usize]))))
        .collect();
    all.sort_by_key(|t| t.0);
    all.into_iter().map(|t| t.1).collect()
}

const FRESH: u8 = 0xFF;
const OUT: u8 = 0xFE;
const UNANSWERED: u8 = 0xF0;
const DELIVERED: u8 = 0;

fn frame(what: u8, id: u16, from: &str, text: &[u8]) -> Frame {
    let mut name = [0; NAME];
    name[..from.len()].copy_from_slice(from.as_bytes());
    let mut f = [0; WORDS];
    pack(&mut f, what, id, &name, &EVERYBODY, text);
    f
}

/// For the one who presses anything at any time: every other one has a name already.
pub fn introduced(b: &mut Bench, seed: u32) {
    let at = TEXTS as usize + 256 * 64;
    // Nobody has been asked yet, or they didn't say.
    if matches!(b.chip.bytes[at + 2], 0 | 0xFF) {
        let mut r = [0xB3, (seed % 4 == 0) as u8, b'K', b'J', b'7', b'X', b'Q', b'Z', 0, 0, 0, 0];
        let sum = memory::checksum(&r[..10]).to_le_bytes();
        r[10..].copy_from_slice(&sum);
        b.chip.bytes[at..at + 12].copy_from_slice(&r);
    }
}

pub fn somebody_writes(b: &mut Bench, id: u16) {
    hand_over(b, frame(TEXT, id, "N7XYZ", b"Anybody there?"));
}

fn hand_over(b: &mut Bench, f: Frame) -> bool {
    *b.ui.text_frame() = f;
    b.ui.text_came(&mut b.chip)
}

#[test]
fn a_text_and_its_receipt() {
    let mut t = Table::new(HAM, &["KJ7XQZ", "N7XYZ"]);
    t.check();
    t.write(0, "On my way, OK?");
    t.check();
    t.wait(500);
    t.check();
    assert_eq!(texts(&t.radios[0].chip), [(true, FRESH, "KJ7XQZ".into(), "".into(), "On my way, ok?".into())]);
    // Out within a second, and the receipt comes within four more.
    t.wait(1_000);
    t.check();
    let there = (false, FRESH, "KJ7XQZ".into(), "".into(), "On my way, ok?".into());
    assert_eq!(texts(&t.radios[1].chip), [there]);
    t.wait(4_000);
    t.check();
    assert_eq!(texts(&t.radios[0].chip), [(true, DELIVERED, "KJ7XQZ".into(), "N7XYZ".into(), "On my way, ok?".into())]);
    assert_eq!(t.sent.iter().map(|s| s.0).collect::<Vec<_>>(), [0, 1], "one text, one receipt");
    let gap = t.sent[1].1 - t.sent[0].1 - AIR;
    assert!((800..3_100).contains(&gap), "the receipt after {gap} ms");
    // And nothing after that.
    t.wait(60_000);
    assert_eq!(t.sent.len(), 2);
    t.check();
    // The other way round, one that's ready: down five times. The first line is empty again before the first of them.
    t.radios[1].keys("md");
    t.check();
    t.radios[1].keys("dddd");
    t.check();
    t.radios[1].keys("uuuuu");
    assert_eq!(t.radios[1].ui.rooms.texts().writing().0, "");
    t.radios[1].keys("u");
    assert_eq!(t.radios[1].ui.rooms.texts().writing().0, "Thank you", "round and round");
    t.radios[1].keys("dddddd");
    assert_eq!(t.radios[1].ui.rooms.texts().writing().0, "Where are you?");
    // It's a text like any other from then on.
    t.radios[1].keys("bbbbb");
    t.radios[1].sentence('w');
    t.radios[1].keys("u");
    assert_eq!(t.radios[1].ui.rooms.texts().writing().0, "Where arew", "the arrows don't take away what somebody wrote");
    t.radios[1].keys("m");
    t.wait(6_000);
    t.check();
    assert_eq!(texts(&t.radios[0].chip)[1], (false, FRESH, "N7XYZ".into(), "".into(), "Where arew".into()));
    assert_eq!(texts(&t.radios[1].chip)[1].1, DELIVERED);
}

/// Three of them, written faster than they can go out. Each one waits for its turn, and has its own receipt. Whatever still waits when the owner leaves never goes out.
#[test]
fn one_after_the_other() {
    let mut t = Table::new(HAM, &["KJ7XQZ", "N7XYZ"]);
    for keys in ["mdm", "mddm", "mdddm"] {
        t.radios[0].keys(keys);
        t.wait(300);
        t.check();
    }
    assert_eq!(texts(&t.radios[0].chip).iter().map(|x| x.1).collect::<Vec<_>>(), [FRESH; 3]);
    t.wait(30_000);
    t.check();
    assert_eq!(texts(&t.radios[1].chip).iter().map(|x| x.4.as_str()).collect::<Vec<_>>(), ["OK", "Yes", "No"]);
    assert_eq!(texts(&t.radios[0].chip).iter().map(|x| x.1).collect::<Vec<_>>(), [DELIVERED; 3]);
    assert_eq!(t.sent.iter().map(|s| s.0).collect::<Vec<_>>(), [0, 1, 0, 1, 0, 1]);
    // Two more. The first one is out, and then the owner leaves.
    t.radios[0].keys("mdmmddm");
    t.wait(1_200);
    t.radios[0].keys("xu");
    t.wait(500);
    t.radios[0].keys("dm");
    t.wait(20_000);
    t.check();
    assert!(t.radios[0].ui.texts());
    assert_eq!(texts(&t.radios[0].chip)[3..].iter().map(|x| x.1).collect::<Vec<_>>(), [OUT, FRESH]);
    assert_eq!(texts(&t.radios[1].chip).len(), 4);
}

/// Nobody has it open, or nobody's there: it goes out twice, and then the radio says so. Whoever sends again because the receipt got lost isn't shown twice.
#[test]
fn nobody_answers() {
    let mut t = Table::new(HAM, &["KJ7XQZ", "N7XYZ"]);
    t.radios[1].keys("x");
    assert!(!t.radios[1].ui.texts());
    t.write(0, "a");
    t.wait(20_000);
    t.check();
    assert_eq!((t.sent.len(), texts(&t.radios[0].chip)[0].1, texts(&t.radios[1].chip).len()), (2, UNANSWERED, 0));
    let gap = t.sent[1].1 - t.sent[0].1 - AIR;
    assert!((6_000..6_100).contains(&gap), "the second time after {gap} ms");
    assert_eq!(t.sent[0].2, t.sent[1].2, "the same packet");
    // Somebody's there, but their receipt gets lost.
    let mut b = bench(HAM);
    named(&mut b, "N7XYZ");
    assert!(hand_over(&mut b, t.sent[0].2), "that's news");
    assert!(!hand_over(&mut b, t.sent[1].2), "that isn't");
    b.ui.tick(4_000, &SILENCE, &mut b.chip);
    b.ui.text_round(false, false, &mut b.chip);
    assert!(b.ui.permit().is_some(), "but there's a receipt all the same");
    assert_eq!(texts(&b.chip).len(), 1);
}

/// Three radios and bad air. Whatever gets lost, nobody sees a text twice, and what's said to be delivered is there.
#[test]
fn a_lot_of_texts_and_bad_air() {
    for (lost, seed) in [(0, 1), (30, 2), (60, 3)] {
        let names = ["KJ7XQZ", "N7XYZ", "WA7QRS"];
        let mut t = Table::new(HAM, &names);
        (t.lost, t.dice) = (lost, seed);
        let mut wrote = [0; 3];
        for k in 0..60u32 {
            let i = t.random(3) as usize;
            let text = format!("T{k}");
            // The phrases are quick to write and this one isn't, so it's put in there.
            t.radios[i].keys("m");
            t.radios[i].ui.rooms.texts().put(text.as_bytes());
            t.radios[i].keys("m");
            wrote[i] += 1;
            let pause = if t.random(4) == 0 { 2_000 } else { 8_000 + t.random(25_000) };
            t.wait(pause);
        }
        t.wait(40_000);
        t.check();
        let kept: Vec<_> = t.radios.iter().map(|b| texts(&b.chip)).collect();
        let mut delivered = 0;
        for i in 0..3 {
            let mine: Vec<_> = kept[i].iter().filter(|x| x.0).collect();
            assert_eq!(mine.len(), wrote[i], "{lost}: all of one's own");
            for x in &mine {
                if x.1 == DELIVERED {
                    delivered += 1;
                    let who = names.iter().position(|n| *n == x.3).unwrap();
                    assert!(who != i && kept[who].iter().any(|y| !y.0 && y.2 == names[i] && y.4 == x.4), "{lost}: {x:?} isn't there");
                }
            }
            for x in kept[i].iter().filter(|x| !x.0) {
                assert_eq!(kept[i].iter().filter(|y| !y.0 && y.4 == x.4).count(), 1, "{lost}: twice there: {x:?}");
                let from = names.iter().position(|n| *n == x.2).unwrap();
                assert!(from != i && kept[from].iter().any(|y| y.0 && y.4 == x.4), "{lost}: nobody wrote {x:?}");
            }
        }
        assert!(delivered >= [50, 40, 15][seed as usize - 1], "{lost}% lost, and only {delivered} of 60 were delivered");
    }
}

/// On family channels it asks first, sends one in thirty seconds at most, and never over a repeater. In an emergency nobody asks.
#[test]
fn only_as_the_rules_say() {
    use super::super::asks::{FAMILY, REPEATER};
    // Without leave to talk there are no texts either, and it says why.
    let mut b = bench(USED);
    named(&mut b, "Kim");
    b.keys("m");
    assert_eq!(b.ui.notice(), Some(Notice::NoTalking(Why::FamilyOff)));
    let mut b = bench(Kept { group: Group::Ham, ..USED });
    named(&mut b, "Kim");
    b.keys("m");
    assert_eq!(b.ui.notice(), Some(Notice::NoTalking(Why::NeedsHam)));
    // A receipt isn't sent there either. Nor on a family channel, as long as the owner hasn't said that texts are all right there, nor into a repeater.
    for kept in [USED, Kept { owner: EVERYTHING, ..USED }, Kept { owner: EVERYTHING, group: Group::Mine, ..USED }] {
        let mut b = bench(kept);
        named(&mut b, "Kim");
        assert!(hand_over(&mut b, frame(TEXT, 5, "N7XYZ", b"hello")));
        for _ in 0..500 {
            b.wait(100, &SILENCE);
            b.ui.text_round(false, false, &mut b.chip);
            assert!(b.ui.permit().is_none() && !b.ui.texting, "{:?}", b.ui.here);
        }
    }

    let family = Kept { owner: EVERYTHING, ..USED };
    let mut t = Table::new(family, &["Kim", "Sam"]);
    for i in 0..2 {
        t.radios[i].keys("m");
        assert_eq!((t.radios[i].ui.part, t.radios[i].ui.value), (Part::Asks, FAMILY));
        t.check();
        // Red: back to the list, and it asks again the next time. Green: on to writing, and never again.
        t.radios[i].keys("x");
        assert!(t.radios[i].ui.texts());
        t.radios[i].keys("mm");
        assert!(t.radios[i].ui.texts() && t.radios[i].ui.rooms.texts().writes());
        t.radios[i].keys("xxm");
        assert!(t.radios[i].ui.texts() && !t.radios[i].ui.rooms.texts().writes());
        t.radios[i].keys("m");
        assert!(t.radios[i].ui.rooms.texts().writes());
        t.radios[i].keys("x");
    }
    for k in 0..12 {
        let i = k as usize % 2;
        t.radios[i].keys("mdm");
        t.wait(if k % 3 == 0 { 45_000 } else { 9_000 });
        t.check();
    }
    t.wait(200_000);
    for i in 0..2 {
        let begins: Vec<u32> = t.sent.iter().filter(|s| s.0 == i).map(|s| s.1).collect();
        assert!(begins.len() > 5 && begins.windows(2).all(|w| w[1] - w[0] >= 30_000 + AIR), "{begins:?}");
        // The last one, with all the time in the world, got its receipt.
        assert_eq!(texts(&t.radios[i].chip).iter().rfind(|x| x.0).unwrap().1, DELIVERED);
    }

    // Closing it and coming back makes the pause no shorter.
    let b = &mut t.radios[0];
    b.keys("mdm");
    let mut waited = 0;
    for again in 0..3 {
        waited = 0;
        while !b.ui.texting {
            b.wait(100, &SILENCE);
            b.ui.text_round(false, false, &mut b.chip);
            waited += 100;
        }
        b.ui.text_sent(&mut b.chip);
        b.keys("xmmdm");
        assert!(b.ui.texts() && (again == 0 || waited >= 30_000), "only {waited} ms");
    }
    assert!(waited < 32_000);

    // A repeater: "Long Lake" is one.
    let mut b = bench(Kept { owner: EVERYTHING, group: Group::Mine, ..USED });
    named(&mut b, "KJ7XQZ");
    assert!(b.ui.here.talks != b.ui.here.hears);
    b.keys("m");
    assert_eq!((b.ui.part, b.ui.value), (Part::Asks, REPEATER));
    b.check(&SILENCE);
    b.keys("m");
    assert_eq!((b.ui.part, b.ui.value), (Part::Asks, REPEATER), "green doesn't help");
    b.keys("x");
    assert!(b.ui.texts());

    // An emergency.
    let mut b = bench(USED);
    b.call_for_help();
    b.keys("m");
    b.keys("b1");
    b.wait(100, &SILENCE);
    assert!(b.ui.kept.owner.anywhere);
    named(&mut b, "Kim");
    b.keys("m");
    assert!(b.ui.rooms.texts().writes());
    b.keys("dm");
    b.ui.text_round(false, false, &mut b.chip);
    assert!(b.ui.permit().is_some());
}

/// The permit is there for the text and for nothing else: whatever ends the part ends that, too.
#[test]
fn the_transmitter_goes_off_with_it() {
    for end in 0..5 {
        let mut b = bench(HAM);
        named(&mut b, "KJ7XQZ");
        b.keys("mdm");
        // Not into somebody else's voice, and not with an empty battery.
        b.ui.text_round(true, false, &mut b.chip);
        assert!(b.ui.permit().is_none());
        if end == 4 {
            b.ui.text_round(false, true, &mut b.chip);
            assert_eq!((b.ui.permit(), b.ui.notice()), (None, Some(Notice::Flat)));
            // It never was on the air, and never will be.
            assert_eq!(texts(&b.chip)[0].1, FRESH);
            continue;
        }
        b.ui.text_round(false, false, &mut b.chip);
        let p = b.ui.permit().unwrap();
        assert_eq!(Ok(p), rules::permit(b.ui.here.talks, b.ui.here.wide, b.ui.here.power, b.ui.here.sends, &b.ui.kept.owner));
        match end {
            0 => b.keys("x"),
            1 => b.hold(Key::Exit),
            2 => b.talk(true),
            _ => b.keys("s"),
        }
        assert!(!b.ui.texts() && !b.ui.texting && b.ui.permit().is_some() == (end == 2), "{end}");
        b.talk(false);
        assert!(b.ui.permit().is_none());
    }
    // With the squelch held open there's always a signal. It sends all the same.
    let mut b = bench(Kept { squelch: 0, ..HAM });
    named(&mut b, "KJ7XQZ");
    b.keys("mdm");
    b.ui.text_round(true, false, &mut b.chip);
    assert!(b.ui.permit().is_some());
}

/// 700 of them go round and round: the newest 193 at least are there, the newest first, also after the radio was off.
#[test]
fn they_are_kept() {
    let mut b = bench(HAM);
    named(&mut b, "KJ7XQZ");
    for n in 0..700u32 {
        b.wait(1_000, &SILENCE);
        assert!(hand_over(&mut b, frame(TEXT, n as u16, "N7XYZ", format!("No. {n}").as_bytes())));
        if n % 50 == 49 {
            let now = b.ui.now;
            let there = texts(&b.chip);
            assert!(there.len() > (n as usize).min(192) && there.len() <= 256, "{} after {n}", there.len());
            for (i, x) in there.iter().rev().enumerate() {
                assert_eq!(x.4, format!("No. {}", n - i as u32));
            }
            b.check(&SILENCE);
            // To the last one and one further, and back to the top with the next one.
            let many = there.len();
            b.keys(&"d".repeat(many + 1));
            assert_eq!(b.ui.rank as usize, many - 1);
            b.check(&SILENCE);
            if n % 100 == 99 {
                // Off and on.
                let chip = b.chip.clone();
                b = bench(HAM);
                b.chip = chip;
                b.ui.now = now;
                b.open(Part::Texts);
                b.check(&SILENCE);
                b.keys("d");
                assert_eq!(b.ui.rank, 1);
            }
        }
    }
    // Erase them all: it asks, red changes nothing, and after green there's nothing left.
    b.keys("b");
    b.check(&SILENCE);
    b.keys("x");
    assert!(b.ui.texts() && texts(&b.chip).len() > 192);
    b.keys("bm");
    assert!(b.ui.texts() && texts(&b.chip).is_empty());
    b.check(&SILENCE);
    b.keys("b");
    assert!(b.ui.texts(), "nothing to erase");
    // Another name: it's asked again, and the texts from then on have it.
    b.keys("#");
    b.write("wa7xqz");
    b.keys("mmdm");
    assert_eq!(texts(&b.chip)[0].2, "WA7XQZ");
}

/// The power goes while one is written down. The others stay, and there's room for the next one.
#[test]
fn a_power_cut_while_one_comes() {
    // In the middle of a sector, at its end, and where the next one has to be erased first.
    for before in [10u32, 63, 64, 255, 256, 320] {
        let mut whole = bench(HAM);
        named(&mut whole, "KJ7XQZ");
        for n in 0..before {
            hand_over(&mut whole, frame(TEXT, n as u16, "N7XYZ", format!("No. {n}").as_bytes()));
        }
        let old = texts(&whole.chip);
        for cut in 0..90 {
            let mut chip = whole.chip.clone();
            let mut b = bench(HAM);
            std::mem::swap(&mut b.chip, &mut chip);
            b.open(Part::Texts);
            b.chip.steps = Some(cut);
            hand_over(&mut b, frame(TEXT, 9_999, "N7XYZ", b"cut"));
            (b.chip.steps, b.chip.dead) = (None, false);
            let chip = b.chip;
            let mut b = bench(HAM);
            b.chip = chip;
            b.open(Part::Texts);
            b.check(&SILENCE);
            hand_over(&mut b, frame(TEXT, 10_000, "N7XYZ", b"after it"));
            b.check(&SILENCE);
            let new = texts(&b.chip);
            assert_eq!(new.last().unwrap().4, "after it", "{before}, cut at {cut}");
            let fewer = if before % 64 == 0 || before % 64 == 63 { 64 } else { 0 };
            let there = new.iter().filter(|x| x.4.starts_with("No.")).count();
            assert!(there + fewer >= old.len().min(before as usize), "{before}, cut at {cut}: {there} of {} are left", old.len());
        }
    }
}

/// A single wrong bit, anywhere in the packet, and it doesn't count.
#[test]
fn only_whole_ones() {
    let mut b = bench(HAM);
    named(&mut b, "KJ7XQZ");
    let good = frame(TEXT, 321, "N7XYZ", b"Hello there");
    for bit in 16..48 * 16 {
        let mut f = good;
        f[bit / 16] ^= 1 << (bit % 16);
        assert!(!hand_over(&mut b, f), "bit {bit}");
    }
    // With a word too many in front, or two.
    for more in 1..=2 {
        let mut f = frame(TEXT, 400 + more as u16, "N7XYZ", b"late");
        f.copy_within(0..WORDS - more, more);
        f[0] = 0x1234;
        assert!(hand_over(&mut b, f), "{more} too many");
    }
    // A receipt for nothing, what only Kestrel knows, and one without a text.
    assert!(!hand_over(&mut b, frame(RECEIPT, 1, "N7XYZ", &[1, 0])));
    for what in 3..=5 {
        assert!(!hand_over(&mut b, frame(what, 1, "N7XYZ", b"ALL")));
    }
    assert!(!hand_over(&mut b, frame(TEXT, 2, "N7XYZ", b"")));
    assert_eq!(texts(&b.chip).len(), 2);
    // Letters nobody knows here become question marks, and any name will do.
    let strange: Vec<u8> = (0..LONGEST as u8).map(|i| 200 + i).collect();
    assert!(hand_over(&mut b, frame(TEXT, 3, "\u{1}\u{7f}ab", &strange)));
    b.check(&SILENCE);
    // Anything at all.
    let mut x = 5u32;
    for _ in 0..20_000 {
        let f: Frame = std::array::from_fn(|_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 12) as u16
        });
        assert!(!hand_over(&mut b, f));
    }
}

/// Somebody with two radios has the same name on both, and they write to each other like any others. A radio never hears itself: it sends then. Until 0.8.0 it took such a text for its own, and the other one said "No answer".
#[test]
fn two_radios_of_one_owner() {
    let mut b = bench(HAM);
    named(&mut b, "KJ7XQZ");
    assert!(hand_over(&mut b, frame(TEXT, 7, "KJ7XQZ", b"from my other radio")));
    assert_eq!(texts(&b.chip).len(), 1);
}

/// Every one of its screens, in every language, with the widest texts and the longest names there can be.
#[test]
fn every_screen_with_texts() {
    in_every_language(|lang| {
        let mut b = bench(HAM);
        b.ui.speak(lang);
        named(&mut b, "WWWWWWWW");
        for (i, text) in ["WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW", "WWWWWWWWWWWWWWWWWWWW WWWWWWWWWWWWWWW", "W WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW", "a b c d e f g h i j k l m n o p q r"].iter().enumerate() {
            assert!(hand_over(&mut b, frame(TEXT, i as u16, "WWWWWWWM", text.as_bytes())));
            b.check(&SILENCE);
            b.wait(50 * 60_000, &SILENCE);
            b.check(&SILENCE);
        }
        // One of one's own through all it can become.
        b.keys("m");
        b.check(&SILENCE);
        for _ in 0..9 {
            b.keys("d");
            b.check(&SILENCE);
        }
        b.keys("dm");
        b.check(&SILENCE);
        // The receipt for the last of those goes out first.
        let mut id = 0;
        for what in [RECEIPT, TEXT] {
            // It looks at one of the kept ones in each round, for the next one that's its own.
            for _ in 0..8 {
                b.ui.text_round(false, false, &mut b.chip);
            }
            assert!(b.ui.texting);
            let f = crate::ui::texts::what(b.ui.text_frame());
            assert_eq!(f.0, what);
            id = f.1;
            b.ui.text_sent(&mut b.chip);
            b.check(&SILENCE);
        }
        assert!(hand_over(&mut b, frame(RECEIPT, id, "WWWWWWWM", &id.to_le_bytes())));
        assert_eq!(texts(&b.chip).last().unwrap().1, DELIVERED);
        b.check(&SILENCE);
        // Red leads to the list of the apps, with the mark at this one.
        b.keys("x");
        assert_eq!((b.ui.part, Ui::app(b.ui.row, !0).unwrap()), (Part::List, Part::Texts));
        b.check(&SILENCE);
    });
}

/// The two lines hold every text, and no word is cut that needn't be.
#[test]
fn a_text_on_two_lines() {
    let mut x = 3u32;
    for _ in 0..50_000 {
        let mut random = |n: u32| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 8) % n
        };
        let n = 1 + random(LONGEST as u32) as usize;
        let text: Vec<u8> = (0..n).map(|_| if random(5) == 0 { b' ' } else { b'x' }).collect();
        let i = crate::ui::texts::breaks(&text, n);
        let rest = &text[i + (i < n && text[i] == b' ') as usize..];
        assert!(i <= 21 && rest.len() <= 21, "{i} of {n}");
        if n <= 21 {
            assert_eq!(i, n);
        } else if text[i] != b' ' {
            assert!(!text[n - 21..=21].contains(&b' '), "{:?} is cut at {i}", String::from_utf8_lossy(&text));
        }
    }
    assert!(crate::fonts::BODY.width(&[b'W'; 21]) + 6 <= W - 5);
}

/// Lines so close to each other mustn't cut anything off: every letter there is, on all three of them, dot for dot as it looks alone.
#[test]
fn nothing_is_cut_off() {
    let mut b = bench(HAM);
    named(&mut b, "KJ7XQZ");
    let letters: Vec<u8> = (b'!'..=b'~').collect();
    for (n, twenty) in letters.chunks(20).enumerate() {
        let text = [twenty, b" ", &twenty[..twenty.len().min(15)]].concat();
        assert!(hand_over(&mut b, frame(TEXT, n as u16, "gjpqy(g)", &text)));
        b.check(&SILENCE);
        for (line, y) in [(&b"gjpqy(g)"[..], 23), (twenty, 34), (&twenty[..twenty.len().min(15)], 45)] {
            let mut alone = Picture::new();
            draw::put(&mut alone, line, draw::at(6, y));
            let lit = |p: &Picture, x, y| p.at(x, y) != Picture::NOTHING && p.at(x, y) != draw::PAPER.color();
            for (x, y) in (y - 9..y + 2).flat_map(|y| (6..6 + 7 * line.len() as i16).map(move |x| (x, y))) {
                assert!(!lit(&alone, x, y) || lit(&b.p, x, y), "{:?} is cut off at {x}, {y}", String::from_utf8_lossy(line));
            }
        }
    }
}

/// What's ready to send has only letters that every other radio knows, and fits, in every language.
#[test]
fn phrases_in_plain_letters() {
    for id in tongues::ids() {
        letters::speak(tongues::lang(id).letters);
        for n in 1..=8 {
            let w = Ui::phrase(n);
            let mut m = Chip::blank();
            let mut l = Line::new();
            l.say(w, &mut m);
            assert!(!l.text().is_empty() && l.text().len() <= LONGEST && l.text().iter().all(|c| (b' '..=b'~').contains(c)), "{id}: {w:?}");
        }
    }
    letters::speak(letters::Letters::NONE);
    assert_eq!(Ui::phrase(1) as u8 + 7, Say::Phrase8 as u8);
}
