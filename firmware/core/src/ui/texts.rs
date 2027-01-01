//! Short texts from radio to radio. What's written here goes out on the channel the radio is on, and every radio there that has this open shows it and sends a receipt by itself. It lies in
//! the memory chip (`extra.rs`). The radio chip's own modem does the work on the air (`src/modem.rs` in the firmware); this decides what goes out, when, and what to make of what comes in.
//!
//! The packet is that of Kestrel's Messages, so texts go back and forth between the two, and nothing in it is hidden: 94 bytes, `GGM2`, a 2, what it is, a zero, a number, two ones, from
//! whom, to whom, how long, the text, and a checksum. Whoever writes says who they are, and that goes along with every text and every receipt: hams have to (47 CFR 97.119).
//!
//! The transmitter goes on like for a voice, with a permit and nothing else: `Ui::texting` only says that something wants out.

use super::asks::{ERASE, FAMILY, REPEATER, WHO, WRITE};
use super::draw::{at, bar, fill, put, put_in, sum, Put, BAR, DIM, GREEN, LINE, MARK, PAPER, SOFT};
use super::extras::{room, Rooms};
use super::typist::{typist, AGAIN};
use super::*;
use crate::extra_words::Say;
use crate::fonts::BODY;
use crate::keycaps::Cap;
use crate::memory::{checksum, SECTOR};
use crate::paint::{Canvas, W};
use crate::rules::{texts_here, Texting};

/// What goes over the air at once, in words of 16 bits: a sign, the packet, its checksum, and another sign.
pub const WORDS: usize = 50;
pub type Frame = [u16; WORDS];
/// So many of them are enough to know what's in it.
pub const ENOUGH_WORDS: usize = 1 + PACKET / 2;
const PACKET: usize = 94;
const BEGINS: u16 = 0xABCD;
const ENDS: u16 = 0xDCBA;
/// The longest text, and the longest name.
pub const LONGEST: usize = 36;
pub const NAME: usize = 8;
pub const EVERYBODY: [u8; NAME] = *b"ALL\0\0\0\0\0";
/// What a packet is. Kestrel knows three more, which mean nothing here.
pub const TEXT: u8 = 1;
pub const RECEIPT: u8 = 2;

/// Where they're kept: 256 of them, 64 bytes each, one after the other and round again. A sector is erased when the first new one goes into it, so there are always 192 at least.
pub const TEXTS: u32 = 0x1A_0000;
const RECORD: usize = 64;
pub(super) const SLOTS: u16 = 256;
pub(super) const PER_SECTOR: u16 = (SECTOR / RECORD as u32) as u16;
/// In a record: a sign, whether it came or went, what has become of it, how long it is, its number (2 bytes), the packet's (2), the minutes since the radio was turned on (2), a checksum (2),
/// from whom (8), who has confirmed it (8), and the text.
pub(super) const SIGN: u8 = 0xB3;
const CAME: u8 = 1;
const WENT: u8 = 2;
/// What has become of a text of one's own is written over the ones in there later, and who has it, too. So the checksum leaves both out. At first it hasn't been out yet.
const FRESH: u8 = 0xFF;
const OUT: u8 = 0xFE;
const UNANSWERED: u8 = 0xF0;
const DELIVERED: u8 = 0;
/// Behind them who the owner is (`asks.rs`).
pub(super) const OWNER: u32 = TEXTS + SLOTS as u32 * RECORD as u32;
/// For the examples: where it is, and a whole record of somebody who's called that.
#[cfg(feature = "picture")]
pub fn named(name: &[u8; NAME]) -> (usize, [u8; OWN]) {
    let mut b = [0; OWN];
    b[0] = SIGN;
    b[2..2 + NAME].copy_from_slice(name);
    let sum = checksum(&b[..OWN - 2]);
    b[OWN - 2..].copy_from_slice(&sum.to_le_bytes());
    (OWNER as usize, b)
}
pub(super) const OWN: usize = 4 + NAME;

/// A receipt comes after so many milliseconds, and up to so many more: then those of several radios don't all come at once (Kestrel).
const SOON: u32 = 800;
const SPREAD: u32 = 2_200;
/// So long a text waits for one. It goes out twice at most.
const PATIENCE: u32 = 6_000;
/// On family channels nobody may send more than one in thirty seconds (47 CFR 95.587 and 95.1787), and the processor's clock isn't exact. The receipt may have to wait for that as well.
const REST: u32 = 31_000;
/// Letters in a line.
const LETTERS: usize = 21;
/// The texts that are ready to send.
const PHRASES: u8 = 8;

typist!(Writing, 36, false, ".extra4");

/// How far the text is whose turn it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    /// It's the next one's turn.
    Done,
    /// It goes out as soon as the channel is free.
    Due,
    /// It's out, and there may be a receipt.
    Out,
}

#[derive(Clone)]
pub struct Texts {
    /// One is being written.
    writes: bool,
    way: Way,
    /// It has gone out twice.
    twice: bool,
    /// What's on the air right now is a receipt.
    confirms: bool,
    /// Who the owner is.
    me: [u8; NAME],
    /// Texts on family channels are all right with them.
    family: bool,
    /// Where the next text goes, its number, and how many there are.
    next: u16,
    number: u16,
    many: u16,
    /// The one whose turn it is, and since when it has been out. They go one after the other, so everything from here to `next` hasn't been looked at. And the number of its packet.
    slot: u16,
    id: u16,
    since: u32,
    /// A receipt somebody waits for: for whom, for which packet, and when.
    owes: Option<([u8; NAME], u16, u32)>,
    /// The last four packets with a text. One that comes twice is shown once.
    seen: [u32; 4],
    turn: u8,
    dice: u32,
    writing: Writing,
    /// Which of the phrases is in there as it is, or 0.
    phrase: u8,
}

impl Texts {
    pub const NEW: Texts = Texts {
        writes: false,
        way: Way::Done,
        twice: false,
        confirms: false,
        me: [0; NAME],
        family: false,
        next: 0,
        number: 0,
        many: 0,
        slot: 0,
        id: 0,
        since: 0,
        owes: None,
        seen: [0; 4],
        turn: 0,
        dice: 1,
        writing: Writing::NEW,
        phrase: 0,
    };

    #[cfg(test)]
    pub fn writes(&self) -> bool {
        self.writes
    }

    /// What's being written.
    #[cfg(test)]
    pub fn writing(&self) -> (String, u8) {
        (String::from_utf8_lossy(&self.writing.b[..self.writing.n as usize]).into(), self.phrase)
    }

    #[cfg(any(test, feature = "picture"))]
    pub fn put(&mut self, text: &[u8]) {
        self.writing.b[..text.len()].copy_from_slice(text);
        self.writing.n = text.len() as u8;
    }

    /// The next number from the dice.
    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    fn roll(&mut self) -> u32 {
        let mut x = self.dice;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.dice = x;
        x
    }
}

room!(texts, Texts, ".extra4.room");

/// Puts a packet into a frame.
#[cfg_attr(target_arch = "arm", link_section = ".extra4")]
pub fn pack(f: &mut Frame, what: u8, id: u16, from: &[u8; NAME], to: &[u8; NAME], text: &[u8]) {
    let mut p = [0; PACKET];
    let mut i = 0;
    while i < NAME {
        p[11 + i] = from[i];
        p[19 + i] = to[i];
        i += 1;
    }
    (p[0], p[1], p[2], p[3], p[4], p[5]) = (b'G', b'G', b'M', b'2', 2, what);
    (p[7], p[8], p[9], p[10]) = (id as u8, (id >> 8) as u8, 1, 1);
    p[27] = text.len() as u8;
    i = 0;
    while i < text.len() && i < LONGEST {
        p[28 + i] = text[i];
        i += 1;
    }
    let sum = checksum(&p[..PACKET - 2]);
    (p[PACKET - 2], p[PACKET - 1]) = (sum as u8, (sum >> 8) as u8);
    f[0] = BEGINS;
    i = 0;
    while i < PACKET / 2 {
        f[1 + i] = p[2 * i] as u16 | (p[2 * i + 1] as u16) << 8;
        i += 1;
    }
    f[WORDS - 2] = checksum(&p);
    f[WORDS - 1] = ENDS;
}

/// The packet in a frame. The first byte is 0 if it isn't whole, or none of these.
#[cfg_attr(target_arch = "arm", link_section = ".extra4")]
fn unpack(f: &Frame) -> [u8; PACKET] {
    let mut p = [0; PACKET];
    // A receiver that began early has a word too many in front.
    let mut begins = 0;
    while begins < 2 && f[begins] != BEGINS {
        begins += 1;
    }
    let mut i = 0;
    while i < PACKET {
        p[i] = (f[begins + 1 + i / 2] >> (8 * (i & 1))) as u8;
        i += 1;
    }
    if p[..5] != *b"GGM2\x02" || p[27] as usize > LONGEST || checksum(&p[..PACKET - 2]) != two(&p, PACKET - 2) {
        p[0] = 0;
    }
    p
}

/// The frame is where the busy view keeps how strong each channel is. That's looked at by nobody while this is open, and it's as large to the byte: this part has no room left for one.
#[inline(always)]
fn framed(levels: &mut [i16; BARS]) -> &mut Frame {
    const { assert!(BARS == WORDS) };
    // The same bits, only read without a sign.
    unsafe { &mut *(levels as *mut [i16; BARS]).cast() }
}

/// What a packet is, and its number. For whoever plays the other radio: tests, pictures and the page.
#[cfg(any(test, feature = "letters"))]
pub fn what(f: &Frame) -> (u8, u16) {
    ((f[3] >> 8) as u8, f[4] >> 8 | f[5] << 8)
}

/// Two bytes as a number.
#[cfg_attr(target_arch = "arm", link_section = ".extra4")]
fn two(b: &[u8], i: usize) -> u16 {
    b[i] as u16 | (b[i + 1] as u16) << 8
}

/// One of the kept texts. The first byte is 0 if there's none, or a damaged one.
#[cfg_attr(target_arch = "arm", link_section = ".extra4")]
fn kept<M: Memory>(m: &mut M, slot: u16) -> [u8; RECORD] {
    let mut b = [0; RECORD];
    m.read(TEXTS + slot as u32 * RECORD as u32, &mut b);
    if b[0] != SIGN || b[3] as usize > LONGEST || summed(&b) != two(&b, 10) {
        b[0] = 0;
    }
    b
}

/// The checksum of a record, without itself and what's written later.
#[cfg_attr(target_arch = "arm", link_section = ".extra4")]
fn summed(b: &[u8; RECORD]) -> u16 {
    let mut b = *b;
    (b[2], b[10], b[11]) = (0xFF, 0xFF, 0xFF);
    let mut i = 20;
    while i < 28 {
        b[i] = 0xFF;
        i += 1;
    }
    checksum(&b)
}

/// Where the first of two lines ends: behind a word, if the rest fits into the second one.
#[cfg_attr(target_arch = "arm", link_section = ".extra4")]
pub(super) fn breaks(text: &[u8], n: usize) -> usize {
    let mut i = LETTERS;
    while n > LETTERS && i > 0 && n - i <= LETTERS {
        if text[i] == b' ' {
            return i;
        }
        i -= 1;
    }
    n.min(LETTERS)
}

/// Adds a name or a text, up to the first zero. What isn't a plain letter becomes a question mark: nobody knows what the other radio meant.
#[cfg_attr(target_arch = "arm", link_section = ".extra4")]
fn plain(t: &mut Line, b: &[u8], from: usize, to: usize) {
    let mut i = from;
    while i < to && b[i] != 0 {
        t.ascii(if b[i] >= b' ' && b[i] <= b'~' { b[i] } else { b'?' });
        i += 1;
    }
}

impl Ui {
    /// The modem is this part's as long as it's open.
    pub fn texts(&self) -> bool {
        self.screen == Screen::Extra && self.part == Part::Texts
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    pub(super) fn texts_open<M: Memory>(&mut self, m: &mut M) {
        self.rank = 0;
        let now = self.now;
        let t = self.rooms.texts();
        // Nobody gets here without having said who they are.
        let mut b = [0; OWN];
        m.read(OWNER, &mut b);
        let mut i = 0;
        while i < NAME {
            t.me[i] = b[2 + i];
            i += 1;
        }
        t.family = b[1] == 1;
        t.writes = self.value == WRITE;
        // The newest one has the highest number.
        let mut slot = 0;
        while slot < SLOTS {
            let b = kept(m, slot);
            if b[0] != 0 {
                let n = two(&b, 4);
                if t.many == 0 || n.wrapping_sub(t.number) < 0x8000 {
                    (t.number, t.next) = (n.wrapping_add(1), (slot + 1) % SLOTS);
                }
                t.many += 1;
            }
            slot += 1;
        }
        // What didn't go out before this was closed doesn't go out now either.
        t.slot = t.next;
        t.dice = now ^ (t.number as u32) << 16 | 1;
        if self.texted == 0 {
            self.texted = t.number.wrapping_add(1);
        }
    }

    /// To the list, or to writing one.
    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    fn turn_to(&mut self, writes: bool) {
        let t = self.rooms.texts();
        (t.writes, t.phrase) = (writes, 0);
        t.writing = Writing::NEW;
        self.repaint();
    }

    /// Something to ask first.
    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    fn ask(&mut self, what: u16) {
        self.value = what;
        self.wants = Some(Part::Asks);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    pub(super) fn texts_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        let now = self.now;
        let t = self.rooms.texts();
        let (writes, n) = (t.writes, t.writing.n);
        match go {
            Go::Side => self.home(m),
            Go::Back if writes => self.turn_to(false),
            Go::Back => self.wants = Some(Part::List),

            Go::Up if !writes => self.rank = self.rank.saturating_sub(1),
            Go::Down if !writes => self.rank += (self.rank + 1 < t.many) as u16,
            Go::Hash if !writes => self.ask(WHO),
            Go::Lime if !writes => {
                if t.many > 0 {
                    self.ask(ERASE);
                }
            }
            Go::Ok if !writes => {
                let family = t.family;
                match (self.leave(), texts_here(self.here.hears, self.here.talks, &self.kept.owner)) {
                    (Err(why), _) => self.tell(Notice::NoTalking(why)),
                    (_, Texting::OnlyDirectly) => self.ask(REPEATER),
                    (_, Texting::Family) if !family => self.ask(FAMILY),
                    _ => self.turn_to(true),
                }
            }

            Go::Up | Go::Down if n == 0 || t.phrase > 0 => {
                // They stand one after the other. In front of the first one there's nothing.
                let step = if go == Go::Down { 1 } else { PHRASES };
                t.phrase = (t.phrase + step) % (PHRASES + 1);
                let phrase = t.phrase;
                let mut l = Line::new();
                if phrase > 0 {
                    l.say(Self::phrase(phrase), m);
                }
                let w = &mut self.rooms.texts().writing;
                *w = Writing::NEW;
                let b = l.text();
                while (w.n as usize) < b.len() && (w.n as usize) < LONGEST {
                    w.b[w.n as usize] = b[w.n as usize];
                    w.n += 1;
                }
            }
            Go::Digit(_) | Go::Hash | Go::Lime if writes => {
                t.phrase = 0;
                match go {
                    Go::Digit(d) => t.writing.digit(d, now),
                    Go::Hash => t.writing.hash(),
                    _ => t.writing.wipe(),
                }
            }
            Go::Ok if n > 0 => {
                let (id, me, text) = (t.roll() as u16, t.me, t.writing.b);
                self.keep_text(WENT, id, &me, &text, n, m);
                self.turn_to(false);
            }
            _ => {}
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    pub(super) fn phrase(n: u8) -> Say {
        match n {
            1 => Say::Phrase1,
            2 => Say::Phrase2,
            3 => Say::Phrase3,
            4 => Say::Phrase4,
            5 => Say::Phrase5,
            6 => Say::Phrase6,
            7 => Say::Phrase7,
            _ => Say::Phrase8,
        }
    }

    /// Keeps a text.
    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    fn keep_text<M: Memory>(&mut self, what: u8, id: u16, from: &[u8; NAME], text: &[u8], n: u8, m: &mut M) {
        let minutes = self.now / 60_000;
        self.rank = 0;
        let t = self.rooms.texts();
        if t.many == 0 {
            // The first one takes the place of what stood there.
            self.repaint();
        }
        let t = self.rooms.texts();
        let mut b = [0xFF; RECORD];
        (b[0], b[1], b[3]) = (SIGN, what, n);
        (b[4], b[5], b[6], b[7]) = (t.number as u8, (t.number >> 8) as u8, id as u8, (id >> 8) as u8);
        (b[8], b[9]) = (minutes as u8, (minutes >> 8) as u8);
        let mut i = 0;
        while i < NAME {
            b[12 + i] = from[i];
            i += 1;
        }
        i = 0;
        while i < n as usize {
            b[28 + i] = text[i];
            i += 1;
        }
        let sum = summed(&b);
        (b[10], b[11]) = (sum as u8, (sum >> 8) as u8);
        loop {
            let to = TEXTS + t.next as u32 * RECORD as u32;
            let mut there = [0];
            if t.next % PER_SECTOR == 0 {
                m.erase(to);
                t.many = t.many.min(SLOTS - PER_SECTOR);
            }
            m.read(to, &mut there);
            // Something half written, from when the power went.
            if there[0] == 0xFF || t.next % PER_SECTOR == 0 {
                m.write(to, &b);
                break;
            }
            t.next += 1;
            t.next %= SLOTS;
        }
        (t.next, t.number, t.many) = ((t.next + 1) % SLOTS, t.number.wrapping_add(1), t.many + 1);
    }

    /// What has become of the text whose turn it was, and then it's the next one's.
    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    fn end_text<M: Memory>(&mut self, state: u8, who: &[u8], m: &mut M) {
        let t = self.rooms.texts();
        let to = TEXTS + t.slot as u32 * RECORD as u32;
        m.write(to + 2, &[state]);
        m.write(to + 20, who);
        (t.way, t.slot) = (Way::Done, (t.slot + 1) % SLOTS);
    }

    // --- what the modem asks and tells (`src/modem.rs`, and `page/src/lib.rs`) ---

    /// Time has passed, and nothing is just coming in. `busy`: somebody is on the channel. If it's time for something of ours it goes into the frame, and `texting` asks for the transmitter.
    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    pub fn text_round<M: Memory>(&mut self, busy: bool, flat: bool, m: &mut M) {
        let now = self.now;
        let leave = self.leave().is_ok();
        let here = texts_here(self.here.hears, self.here.talks, &self.kept.owner);
        let family = here == Texting::Family;
        let t = self.rooms.texts();
        if t.way == Way::Done && t.slot != t.next {
            let b = kept(m, t.slot);
            if b[0] != 0 && b[1] == WENT && b[2] == FRESH {
                (t.way, t.twice, t.id) = (Way::Due, false, two(&b, 6));
            } else {
                t.slot = (t.slot + 1) % SLOTS;
            }
        }
        // An open squelch is no sign of anybody. On family channels there's a pause after everything, also if this was closed in between.
        if self.texting || busy && !self.noisy() || family && now.wrapping_sub(self.texted_at) < REST {
            return;
        }
        let t = self.rooms.texts();
        // A receipt goes out by itself, but not where the owner couldn't write.
        if !leave || flat || here == Texting::OnlyDirectly || family && !t.family {
            t.owes = None;
            let waits = t.way != Way::Done;
            (t.way, t.slot) = (Way::Done, t.next);
            if waits && flat {
                self.tell(Notice::Flat);
            }
            return;
        }
        let patience = PATIENCE + if family { REST } else { 0 };
        match t.owes {
            Some((to, id, when)) if now.wrapping_sub(when) < 0x8000_0000 => {
                t.owes = None;
                t.confirms = true;
                pack(framed(&mut self.levels), RECEIPT, id, &t.me, &to, &id.to_le_bytes());
                self.texting = true;
            }
            _ if t.way == Way::Due => {
                let b = kept(m, t.slot);
                pack(framed(&mut self.levels), TEXT, t.id, &t.me, &EVERYBODY, &b[28..28 + (b[3] as usize).min(LONGEST)]);
                self.texting = true;
            }
            _ if t.way == Way::Out && now.wrapping_sub(t.since) >= patience => {
                if t.twice {
                    self.end_text(UNANSWERED, &[], m);
                } else {
                    (t.way, t.twice) = (Way::Due, true);
                }
            }
            _ => {}
        }
        if self.texting {
            // Also if somebody breaks it off: it was on the air.
            self.texted_at = now;
        }
    }

    /// What to send, once the transmitter is on. And the place for what comes in: never both at a time.
    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    pub fn text_frame(&mut self) -> &mut Frame {
        framed(&mut self.levels)
    }

    /// It's out.
    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    pub fn text_sent<M: Memory>(&mut self, m: &mut M) {
        self.texting = false;
        let now = self.now;
        self.texted_at = now;
        let t = self.rooms.texts();
        if !core::mem::replace(&mut t.confirms, false) {
            (t.way, t.since) = (Way::Out, now);
            m.write(TEXTS + t.slot as u32 * RECORD as u32 + 2, &[OUT]);
        }
    }

    /// Something has come in and is in the frame. True if that's news for the owner: a text, or that theirs has arrived.
    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    pub fn text_came<M: Memory>(&mut self, m: &mut M) -> bool {
        let now = self.now;
        let t = self.rooms.texts();
        let p = unpack(framed(&mut self.levels));
        let mut from = [0; NAME];
        let mut i = 0;
        while i < NAME {
            from[i] = p[11 + i];
            i += 1;
        }
        let (id, n) = (two(&p, 7), p[27]);
        if p[0] == 0 {
            return false;
        }
        if p[5] == RECEIPT {
            let news = t.way != Way::Done && two(&p, 28) == t.id;
            if news {
                self.end_text(DELIVERED, &from, m);
            }
            return news;
        }
        if p[5] != TEXT || n == 0 {
            return false;
        }
        // Whoever sends it a second time hasn't got the receipt. So there's another one, but it isn't shown again.
        t.owes = Some((from, id, now.wrapping_add(SOON + t.roll() % SPREAD)));
        let sign = (id as u32) << 16 | checksum(&from) as u32;
        if t.seen[0] == sign || t.seen[1] == sign || t.seen[2] == sign || t.seen[3] == sign {
            return false;
        }
        t.seen[t.turn as usize & 3] = sign;
        t.turn = t.turn.wrapping_add(1);
        self.keep_text(CAME, id, &from, &p[28..28 + LONGEST], n, m);
        true
    }

    // --- the door for questions to the receiver, which goes on listening instead ---

    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    pub(super) fn texts_probe<M: Memory>(&mut self, _: &mut M) -> Option<Probe> {
        None
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    pub(super) fn texts_answer(&mut self, _: Answer, _: u32) {}

    // --- how it looks ---

    /// Writes a word.
    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    fn put_word<C: Canvas, M: Memory>(c: &mut C, w: Say, p: Put, m: &mut M) {
        put(c, Line::new().say(w, m).text(), p);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    pub(super) fn draw_texts<C: Canvas, M: Memory>(&mut self, c: &mut C, _: &Status, m: &mut M, fresh: bool) {
        let t = self.rooms.texts();
        let (writes, many) = (t.writes, t.many);
        if fresh {
            // Where it goes is at the top: everybody has to be on the same channel.
            let (mut title, mut name) = (Line::new(), Line::new());
            self.name_of(&mut name, self.kept.here(), &self.here);
            if !writes {
                title.say(Say::Messages, m);
            }
            name.fit(&BODY, 147 - BODY.width(title.text()));
            let (left, right) = if writes { (name.text(), title.text()) } else { (title.text(), name.text()) };
            bar(c, left, right);
            if writes {
                fill(c, 0, 17, W, 34, BAR);
            } else {
                self.more_keys(c, m, Cap::Menu, Say::KeyWrite, Cap::Exit, Say::KeyBack);
                if many == 0 {
                    Self::put_word(c, Say::NoTexts1, at(W / 2, 46).head().mid(), m);
                    Self::put_word(c, Say::NoTexts2, at(W / 2, 70).mid().ink(SOFT), m);
                    Self::put_word(c, Say::NoTexts3, at(W / 2, 85).mid().ink(SOFT), m);
                }
            }
        }
        if writes {
            return self.draw_written(c, m);
        }
        let mut i = 0;
        while i < 3 && many > 0 {
            self.draw_text(c, i, m);
            i += 1;
        }
    }

    /// The text that's being written, on two lines.
    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    fn draw_written<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M) {
        let now = self.now;
        let w = &self.rooms.texts().writing;
        let (n, open, caps, what) = (w.n as usize, w.open(now), w.caps, sum(w.text(w.n).text()));
        if self.shown.new(2, caps as u32) {
            self.rooms.texts().writing.draw_keys(c, 68);
        }
        if self.shown.new(3, (n > 0) as u32) {
            // The bottom line says what one can do now.
            if n > 0 {
                self.more_keys(c, m, Cap::Menu, Say::KeySend, Cap::Band, Say::KeyWipe);
            } else {
                self.more_keys(c, m, Cap::UpDown, Say::KeyPhrases, Cap::Exit, Say::KeyBack);
            }
        }
        if !self.shown.new(1, what ^ open as u32) {
            return;
        }
        let mut k = 0;
        while k < 2 {
            let mut l = Line::new();
            plain(&mut l, &self.rooms.texts().writing.b, k * LETTERS, n.min((k + 1) * LETTERS));
            let y = 28 + 15 * k as i16;
            put_in(c, l.text(), at(6, y).on(BAR), W);
            fill(c, 0, y + 3, W, 1, BAR);
            k += 1;
        }
        // The mark is under the letter that can still change, or where the next one goes.
        let i = n - (open && n > 0) as usize;
        if i < LONGEST {
            fill(c, 6 + 7 * (i % LETTERS) as i16, 31 + 15 * (i / LETTERS) as i16, 7, 1, MARK);
        }
        put_in(c, Line::new().number(n as u32, 1).add(b"/").number(LONGEST as u32, 1).text(), at(118, 10).right().ink(DIM).on(BAR), 155);
    }

    /// One of the texts in the list: who and what about it, and under that the text.
    #[cfg_attr(target_arch = "arm", link_section = ".extra4")]
    fn draw_text<C: Canvas, M: Memory>(&mut self, c: &mut C, i: u16, m: &mut M) {
        let (nth, y, minutes, texted) = (self.rank + i, 14 + 33 * i as i16, self.now / 60_000, self.texted);
        let t = self.rooms.texts();
        let slot = (t.next + SLOTS - 1 - nth % SLOTS) % SLOTS;
        let b = if nth < t.many { kept(m, slot) } else { [0; RECORD] };
        // From the one whose turn it is to the newest, they're still waiting.
        let (went, waits) = (b[1] == WENT, nth < (t.next + SLOTS - t.slot) % SLOTS);
        // How long ago is only known since the radio was turned on.
        let now = two(&b, 4).wrapping_sub(texted.wrapping_sub(1)) < 0x8000;
        let ago = if went || !now { 0 } else { 1 + minutes.wrapping_sub(two(&b, 8) as u32) & 0xFFFF };
        if !self.shown.new(4 + i as usize, sum(&b) ^ ago << 1 ^ waits as u32) {
            return;
        }
        fill(c, 0, y, W, 33, PAPER);
        if b[0] == 0 {
            return;
        }
        let (mut left, mut right) = (Line::new(), Line::new());
        if went {
            if b[2] == DELIVERED {
                left.add(b"> ");
                plain(&mut left, &b, 20, 28);
            } else {
                left.say(Say::You, m);
            }
            right.say(
                match b[2] {
                    FRESH if waits => Say::Sending,
                    FRESH => Say::NotSent,
                    DELIVERED => Say::Delivered,
                    UNANSWERED => Say::NoAnswer,
                    _ => Say::Sent,
                },
                m,
            );
        } else {
            plain(&mut left, &b, 12, 20);
            match ago {
                0 => {}
                1 => {
                    right.say(Say::JustNow, m);
                }
                _ => {
                    let (word, n) = if ago <= 60 { (Say::MinutesAgo, ago - 1) } else { (Say::HoursAgo, (ago - 1) / 60) };
                    right.with(Line::new().say(word, m).text(), n);
                }
            }
        }
        let n = b[3] as usize;
        let ends = breaks(&b[28..], n);
        let (mut one, mut two) = (Line::new(), Line::new());
        plain(&mut one, &b, 28, 28 + ends);
        plain(&mut two, &b, 28 + ends + (ends < n && b[28 + ends] == b' ') as usize, 28 + n);
        // Three lines fill it to the last row. What separates it from the one above is the rule between its first two words.
        let from = put(c, left.text(), at(6, y + 9).ink(if went { SOFT } else { MARK })) + 5;
        put(c, right.text(), at(155, y + 9).right().ink(if went && b[2] == DELIVERED { GREEN } else { DIM }));
        fill(c, from, y + 5, 150 - BODY.width(right.text()) - from, 1, LINE);
        put(c, one.text(), at(6, y + 20));
        put(c, two.text(), at(6, y + 31));
    }
}
