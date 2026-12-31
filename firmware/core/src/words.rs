//! Every word on the screen, in one place. `#` stands for a number.
//!
//! English is part of the program, packed to two thirds. All other languages are in `firmware/languages`, a text file for each, and lie in the memory chip with the letters they need
//! (`tongues.rs`, `letters.rs`). The radio has the words of the chosen one in its working memory. So a language costs the program nothing.
//!
//! The third column is the room a word has, in dots. The test in `tongues.rs` measures all languages against it.

use crate::codes::Tone;
use crate::font::Font;
use crate::letters::{Letters, LANGUAGES};
use crate::lists::Near;
use crate::memory::{checksum, Memory};
use crate::pairs::PAIRS;
use crate::rules::is_music;

/// The words of one language, one after the other, each closed by a zero, and the letters they're written with.
#[derive(Clone, Copy)]
pub struct Lang {
    words: &'static [u8],
    pub letters: Letters,
}

/// The room for the words of one in the working memory, with the widths of its letters behind them. The longest, Español, takes 2,604 bytes (2026-12-30); `tongues.rs` won't make one that doesn't
/// fit. 256 bytes less than before went to the parts from the memory chip, for Phase 2's digital voices.
pub const ROOM: usize = 2_816;
/// The first sector of the languages says which there are: `BEOT`, for which words of the program they were made (2 bytes), how many, and a spare byte. Then four bytes for each: its
/// number, which it keeps for good, a spare byte, and where it is, in steps of 64 bytes. The loader finds their names behind that.
pub const STEP: u32 = 64;
/// How each of them begins, all in two bytes: a checksum of what the radio takes to its working memory, and of the rest of this, its length in steps of 64 bytes, how much of it goes to the working
/// memory, and how much of that is words. Then how wide its letters are for text, headings and names, a byte each and a spare one (`Letters::wide`), and where the words of the extras and
/// those three kinds of letters are.
pub const HEAD: usize = 20;
/// Behind that its own name, as a picture for the list: how wide it is, and then eleven rows of twelve bytes. The words come at last.
pub const PICTURE: usize = 1 + 11 * 12;
pub const WORDS_AT: u32 = 160;

impl Lang {
    /// What a radio speaks before its words are there: nothing, so it mustn't. Tests and pictures begin with English.
    pub const START: Lang = Lang { words: if cfg!(any(test, feature = "picture")) { ENGLISH.as_bytes() } else { &[] }, letters: Letters::NONE };

    pub fn text(self, w: Word) -> &'static [u8] {
        let b = self.words;
        let (mut from, mut nth) = (0, w as usize);
        while nth > 0 {
            nth -= (b[from] == 0) as usize;
            from += 1;
        }
        let mut to = from;
        while b[to] != 0 {
            to += 1;
        }
        &b[from..to]
    }

    /// English, from the words in the program: every radio has them, also one whose memory chip is empty.
    #[inline(never)]
    pub fn english(room: &'static mut [u8; ROOM]) -> Lang {
        let n = PACKED.iter().fold(0, |n, &b| unpack(b, room, n));
        Lang { words: &room[..n], letters: Letters::NONE }
    }

    /// Puts the language with this number into `room`. English for 0, and if it isn't there, or was made for other words than this program's. On the radio this lies in the memory chip, with the
    /// list of the languages: without that there are no others anyway.
    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    pub fn read<M: Memory>(m: &mut M, number: u8, room: &'static mut [u8; ROOM]) -> Lang {
        match load(m, number, room) {
            Some((n, mut letters)) => {
                let (words, widths) = room.split_at(n);
                letters.widths = widths;
                Lang { words, letters }
            }
            None => Lang::english(room),
        }
    }
}

/// Which languages there are, and how many: nothing if the memory chip has none, or some for another program.
pub fn languages<M: Memory>(m: &mut M) -> u8 {
    let mut b = [0; 8];
    m.read(LANGUAGES, &mut b);
    let made_for = u16::from_le_bytes([b[4], b[5]]);
    if b[..4] == *b"BEOT" && made_for == VERSION { b[6] } else { 0 }
}

/// The number of the i-th one, and where it is in the memory chip.
pub fn language<M: Memory>(m: &mut M, i: u8) -> (u8, u32) {
    let mut b = [0; 4];
    m.read(LANGUAGES + 8 + 4 * i as u32, &mut b);
    (b[0], LANGUAGES + u16::from_le_bytes([b[2], b[3]]) as u32 * STEP)
}

/// A language from the memory chip: how many bytes of words it has.
#[cfg_attr(target_arch = "arm", link_section = ".extra0")]
fn load<M: Memory>(m: &mut M, number: u8, room: &mut [u8; ROOM]) -> Option<(usize, Letters)> {
    let mut i = 0;
    let at = loop {
        if number == 0 || i >= languages(m) {
            return None;
        }
        let (n, at) = language(m, i);
        if n == number {
            break at;
        }
        i += 1;
    };
    let mut head = [0; HEAD];
    m.read(at, &mut head);
    let word = |i: usize| u16::from_le_bytes([head[i], head[i + 1]]);
    let (all, words) = (word(4) as usize, word(6) as usize);
    if words > all {
        return None;
    }
    // What's behind it is for the shorter one: nobody looks there.
    let b = room.get_mut(..all)?;
    m.read(at + WORDS_AT, b);
    if checksum(b) ^ checksum(&head[2..]) != word(0) || b[..words].iter().filter(|&&c| c == 0).count() != COUNT {
        return None;
    }
    b[all..].fill(0);
    let mut letters = Letters { wide: [head[8], head[9], head[10]], said: at + word(12) as u32, ..Letters::NONE };
    for k in 0..3 {
        letters.at[k] = at + word(14 + 2 * k) as u32;
    }
    #[cfg(any(test, feature = "letters"))]
    {
        let mut there = vec![0; word(2) as usize * STEP as usize];
        m.read(at, &mut there);
        (letters.from, letters.there) = (at, there.leak());
    }
    Some((words, letters))
}

/// The English words with every pair of `PAIRS` as one byte. The compiler packs them.
#[allow(long_running_const_eval)]
const PAIRED: ([u8; ENGLISH.len()], usize) = {
    let mut b = [0; ENGLISH.len()];
    let mut n = 0;
    while n < b.len() {
        b[n] = ENGLISH.as_bytes()[n];
        n += 1;
    }
    let mut p = 0;
    while p < PAIRS.len() {
        let (mut from, mut to) = (0, 0);
        while from < n {
            let hit = from + 1 < n && b[from] == PAIRS[p][0] && b[from + 1] == PAIRS[p][1];
            b[to] = if hit { 128 + p as u8 } else { b[from] };
            from += 1 + hit as usize;
            to += 1;
        }
        n = to;
        p += 1;
    }
    (b, n)
};
static PACKED: [u8; PAIRED.1] = {
    let mut b = [0; PAIRED.1];
    let mut n = 0;
    while n < b.len() {
        b[n] = PAIRED.0[n];
        n += 1;
    }
    b
};
/// Which English words a language was made for: those of the program and those of the extras.
pub const VERSION: u16 = checksum(ENGLISH.as_bytes()) ^ checksum(crate::extra_words::ENGLISH.as_bytes()).rotate_left(1);

/// One byte of the packed words: a letter, or a pair of what may be pairs again. The next free place in the room.
fn unpack(b: u8, room: &mut [u8; ROOM], n: usize) -> usize {
    match PAIRS.get((b as usize).wrapping_sub(128)) {
        Some(&[one, two]) => {
            let n = unpack(one, room, n);
            unpack(two, room, n)
        }
        None => {
            room[n] = b;
            n + 1
        }
    }
}

macro_rules! words {
    ($($(#[$doc:meta])* $id:ident $font:ident $room:literal $en:literal;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum Word { $($(#[$doc])* $id),* }

        pub const COUNT: usize = [$(Word::$id),*].len();

        // One long text each, every word closed by a zero. A list of texts would take 8 bytes more for each word.
        const ENGLISH: &str = concat!($($en, "\0"),*);

        /// Each word's name, font, room and English.
        #[cfg(any(test, feature = "picture"))]
        pub const TABLE: [(&str, &str, i16, &str); COUNT] = [$((stringify!($id), stringify!($font), $room, $en)),*];
    };
}

words! {
    // the groups, in the top bar and in their list
    Family       HEAD  70  "Family";
    Ham          HEAD  70  "Ham";
    Mine         HEAD  70  "Mine";
    Caught       HEAD  70  "Heard";
    Music        HEAD  70  "FM radio";
    Groups       BODY  84  "Groups";
    Nothing      BODY  60  "none";
    // channels that come with the radio
    CallingTwo     HEAD 144  "Calling 2 m";
    CallingSeventy HEAD 144  "Calling 70 cm";
    CallingOne     HEAD 144  "Calling 1.25 m";
    Weather        HEAD 144  "Weather #";
    AirEmergency   HEAD 144  "Air emergency";
    AirToAir       HEAD 144  "Plane to plane";
    Helicopters    HEAD 144  "Helicopters";
    SmallAirfields HEAD 144  "Small airfields";
    Boats          HEAD 144  "Boats #";
    CoastGuard     HEAD 144  "Coast Guard";
    SpaceStation   HEAD 144  "Space station";
    Emergency      HEAD  84  "Emergency";
    Train          HEAD 144  "Trains #";
    // who else is on the air
    Aircraft       HEAD 144  "Aircraft";
    SomeBoats      HEAD 144  "Boats";
    Trains         HEAD 144  "Trains";
    Unknown        HEAD 144  "Unknown";
    // north and so on, clockwise
    Ways         BODY 156  "N NE E SE S SW W NW";
    // what a channel of the lists is for, beside its frequency
    Forecast     BODY  90  "Weather";
    Tower        BODY  90  "Tower";
    Traffic      BODY  90  "Pilots";
    Approach     BODY  90  "Approach";
    AirWeather   BODY  90  "Weather AM";
    Ground       BODY  90  "Ground";
    // the channel screen
    Code         HEAD  78  "Code #";
    NoCode       HEAD  78  "No code";
    Quiet        BODY  49  "Quiet";
    Hearing      BODY  49  "Hearing";
    /// Hands-free is waiting for a voice.
    Speak        BODY  49  "Speak";
    /// Somebody is on the channel, but with another code.
    Others       BODY  49  "Others";
    NothingYet   BODY 148  "Nothing heard yet";
    HeardNow     BODY 148  "Heard just now";
    HeardMinutes BODY 148  "Last heard # min ago";
    HeardHours   BODY 148  "Last heard # h ago";
    // the same, shorter, beside a distance
    NotYet       BODY  88  "Not heard";
    Now          BODY  88  "Heard now";
    Minutes      BODY  88  "Heard # min";
    Hours        BODY  88  "Heard # h";
    // talking
    YoureOn      HEAD  90  "You're on";
    ChannelNo    NAME 140  "Channel #";
    LetGo        BODY 156  "Let go to listen";
    Pause        BODY 156  "Pause to listen";
    SecondsLeft  BODY 148  "# s left";
    // why not
    TalkOff      HEAD 150  "Talking is off";
    CanListen    BODY 156  "You can listen.";
    WhyFamily    BODY 156  "Family channel.";
    WhyAircraft  BODY 156  "Aircraft channel.";
    WhyWeather   BODY 156  "Weather channel.";
    WhyBoats     BODY 156  "Boat channel.";
    WhyTrains    BODY 156  "Train channel.";
    WhyMusic     BODY 156  "FM station.";
    WhyOther     BODY 156  "Not for this radio.";
    WhyLocked    BODY 156  "Set to listen only.";
    HamNeeds     BODY 156  "Talking here takes";
    HamLicense   BODY 156  "a ham license.";
    GmrsNeeds    BODY 156  "Repeaters take a";
    GmrsLicense  BODY 156  "GMRS license.";
    // an emergency
    Help         HEAD 150  "Loud alarm";
    Help1        BODY 156  "Talk on any channel,";
    Help2        BODY 156  "only to save a life.";
    // the owner wants more
    Loud         HEAD 150  "High power";
    Loud1        BODY 156  "More than the rules";
    Loud2        BODY 156  "allow here.";
    TimesUp      HEAD 150  "Time's up";
    TimesUp1     BODY 156  "Stop for a moment,";
    TimesUp2     BODY 156  "then go on.";
    SayCall      HEAD 150  "Your call sign";
    SayCall1     BODY 156  "Ten minutes are over:";
    SayCall2     BODY 156  "say it once more.";
    Flat         HEAD 150  "Battery too low";
    Flat1        BODY 156  "Charge it to talk.";
    NoTable      HEAD 150  "Can't talk";
    NoTable1     BODY 156  "Power table missing.";
    Empty        HEAD 150  "Nothing here yet";
    Empty1       BODY 156  "Load your channels";
    Empty2       BODY 156  "with CHIRP.";
    NoLists      HEAD 150  "No lists yet";
    NoLists1     BODY 156  "Load them from";
    NoLists2     BODY 156  "a computer.";
    // switching talking on
    TalkTitle    BODY 120  "Talk on Family";
    TalkLine1    BODY 156  "The FCC allows only";
    TalkLine2    BODY 156  "approved radios here.";
    TalkLine3    BODY 156  "This one isn't. GMRS";
    TalkLine4    BODY 156  "also needs a license.";
    // licenses
    Licenses     BODY  84  "Licenses";
    WhichHave    HEAD 150  "Which do you have?";
    Gmrs         BODY 100  "GMRS";
    NoneEmpty    BODY 156  "None? Tick nothing.";
    Both         BODY  60  "both";
    NoLicense    BODY  60  "none";
    // the first questions
    SetUp        BODY  84  "Set up";
    WhatFor      HEAD 150  "What's it for?";
    UseFamily    BODY 120  "Family & friends";
    UseHam       BODY 120  "Ham radio";
    Frequency    HEAD  84  "Frequency";
    UseListen    BODY 120  "Just listening";
    WhereAre     HEAD 150  "Where are you?";
    TypeZip      BODY 156  "Type your ZIP code";
    NoZip        BODY 156  "No such ZIP code";
    FoundZip     BODY 156  "Found it";
    NearZip      BODY 156  "The nearest one";
    NearBy       BODY  70  "Near";
    Repeaters    BODY 110  "Repeaters";
    Airports     BODY 110  "Airports";
    Stations     BODY 123  "Weather radio";
    // places
    Places       BODY  84  "Places";
    Home         BODY  90  "Home";
    Work         BODY  90  "Work";
    Weekend      BODY  90  "Weekend";
    Vacation     BODY  90  "Vacation";
    Trip         BODY  90  "On the way";
    // the options of a channel
    OptCode      BODY  80  "Code";
    OptPower     BODY  80  "Power";
    OptTalking   BODY  80  "Talking";
    OptLicense   BODY  80  "License";
    OptSquelch   BODY  80  "Squelch";
    OptMatch     BODY 100  "Match a radio";
    OptExtras    BODY 100  "Extras";
    /// Whether this channel is on the watch list, and whether the radio goes through that list.
    OptWatch     BODY  80  "Watch it";
    OptBoth      BODY  80  "Watch list";
    OptDirect    BODY 100  "Hear directly";
    OptKeep      BODY 130  "Keep in Mine";
    OptEdit      BODY 100  "Change it";
    OptShift     BODY  80  "Shift";
    OptTone      BODY  80  "Tone";
    OptWidth     BODY  80  "Width";
    OptStep      BODY  80  "Step";
    Wide         BODY  60  "wide";
    Narrow       BODY  60  "narrow";
    // the settings
    Settings     BODY  84  "Settings";
    SetLight     BODY  80  "Light";
    SetBeep      BODY  80  "Key beep";
    SetLimit     BODY  80  "Talk limit";
    SetSaver     BODY 100  "Battery saver";
    SetVoice     BODY  90  "Hands-free";
    SetStorm     BODY 100  "Storm alert";
    Storm1       BODY 156  "Listen to what the";
    Storm2       BODY 156  "station says.";
    SetLanguage  BODY  63  "Language";
    /// Its own name for itself.
    Itself       BODY  77  "English";
    SetCall      BODY 130  "My call sign";
    SetQuestions BODY 130  "Set up again";
    SetAbout     BODY 100  "About";
    Always       BODY  60  "always";
    // scanning
    Scanning     BODY  84  "Scanning";
    Looking      BODY 112  "Looking around";
    KeyStay      BODY  56  "Stay";
    KeyStop      BODY  56  "Stop";
    // the busy view
    TalkingNow   BODY  80  "Talking now";
    // a computer works on the radio
    Computer     BODY  84  "Computer";
    Connected    HEAD 150  "Connected";
    LeaveOn      BODY 156  "Leave the radio on.";
    // little notices
    Locked       HEAD 150  "Keys are locked";
    Locked1      BODY 156  "Hold * to unlock.";
    Locked2      BODY 156  "Talking works.";
    Kept_        HEAD 150  "Kept as channel #";
    Kept1        BODY 156  "Now it's in Mine.";
    Elsewhere    HEAD 150  "Somewhere new?";
    Elsewhere1   BODY 156  "The weather stations";
    Elsewhere2   BODY 156  "aren't the usual ones.";
    BackAgain    HEAD 150  "Back again?";
    /// Nobody is on the watch list yet.
    Both1        BODY 156  "Mark channels first:";
    Both2        BODY 156  "green key, \"Watch it\"";
    Full         HEAD 150  "No room left";
    Full1        BODY 156  "Mine is full.";
    Blank        BODY  21  "";
    /// The squelch is held open.
    Open         BODY  49  "Open";
    /// Without the repeater in between.
    Direct       BODY  49  "Direct";
    Low          BODY  60  "low";
    Mid          BODY  60  "medium";
    High         BODY  60  "high";
    On           BODY  60  "on";
    Off          BODY  60  "off";
    /// There's no room for it on the watch list.
    ListFull     BODY  60  "full";
    // choosing a number
    HearsAll     BODY 156  "Hears everybody";
    SameNumber   BODY 156  "Same on most brands";
    OtherNumber  BODY 156  "Differs by brand";
    SquelchOpen  BODY 156  "Always open: noise";
    SquelchLow   BODY 156  "Hears weak signals";
    SquelchMid   BODY 156  "Weak ones drop out";
    SquelchHigh  BODY 156  "Only strong signals";
    // beside the key pictures at the bottom
    KeyChannel   BODY  56  "Channel";
    KeyOptions   BODY  56  "Options";
    /// Beside the blue key: so many are on the watch list.
    Watching     BODY 120  "Watching #";
    KeyBack      BODY  49  "Back";
    KeyOpen      BODY  56  "Open";
    KeyChoose    BODY  56  "Choose";
    KeyChange    BODY  56  "Change";
    KeyKeep      BODY  56  "Keep";
    KeySwitchOn  BODY  70  "Switch on";
    KeyLicense   BODY  63  "License";
    KeyTick      BODY  56  "Tick";
    KeyDone      BODY  49  "Done";
    KeyNext      BODY  56  "Next";
    KeySkip      BODY  56  "Skip";
    KeyDelete    BODY  56  "Delete";
    KeyStart     BODY  56  "Start";
    KeyNewZip    BODY  56  "New ZIP";
    KeyGo        BODY  56  "Go here";
}

/// Everything from `AT` on, as the loader puts it into the memory chip: 48 KB that wait for something, the English words of the parts, the large letters, and at the very end a checksum for
/// the loader. The parts themselves are a pack of their own (`extra.rs`), and so are the languages (`tongues.rs`).
#[cfg(any(test, feature = "picture"))]
pub fn pack() -> Vec<u8> {
    use crate::font::{LARGE_AT, LARGE_END};
    const AT: u32 = 0x0B_0000;
    let mut b = vec![0xFF; (LARGE_END - AT) as usize];
    let words = crate::extra_words::pack();
    b[(crate::extra_words::AT - AT) as usize..][..words.len()].copy_from_slice(&words);
    let letters = include_bytes!("large.bin");
    b[(LARGE_AT - AT) as usize..][..letters.len()].copy_from_slice(letters);
    let end = b.len() - 2;
    let sum = checksum(&b[..end]).to_be_bytes();
    b[end..].copy_from_slice(&sum);
    b
}

#[cfg(any(test, feature = "picture"))]
impl Lang {
    pub const ENGLISH: Lang = Lang { words: ENGLISH.as_bytes(), letters: Letters::NONE };
}

/// A short line of text put together on the spot.
pub struct Line {
    b: [u8; 40],
    n: usize,
}

impl Line {
    pub const fn new() -> Line {
        Line { b: [0; 40], n: 0 }
    }

    /// Adds what fits, whole letters only.
    pub fn add(&mut self, s: &[u8]) -> &mut Self {
        for &c in s {
            self.byte(c);
        }
        self.whole()
    }

    fn byte(&mut self, c: u8) {
        if let Some(room) = self.b.get_mut(self.n) {
            *room = c;
            self.n += 1;
        }
    }

    /// Not with the first half of a letter at its end (`letters.rs`).
    fn whole(&mut self) -> &mut Self {
        self.n -= (self.n > 0 && self.b[self.n - 1] >= 0xF0) as usize;
        self
    }

    /// Adds a number with at least `digits` digits.
    pub fn number(&mut self, mut v: u32, digits: usize) -> &mut Self {
        let mut d = [b'0'; 10];
        let mut i = d.len();
        while v > 0 || i > d.len() - digits.max(1) {
            i -= 1;
            d[i] = b'0' + (v % 10) as u8;
            v /= 10;
        }
        for &x in &d[i..] {
            self.ascii(x);
        }
        self
    }

    /// A word with its `#` filled in.
    pub fn word(&mut self, w: Word, lang: Lang, n: u32) -> &mut Self {
        self.with(lang.text(w), n)
    }

    /// A text with this number in place of its `#`.
    pub fn with(&mut self, s: &[u8], n: u32) -> &mut Self {
        for &c in s {
            if c == b'#' {
                self.number(n, 1);
            } else {
                self.byte(c);
            }
        }
        self.whole()
    }

    /// A frequency as 146.520, 462.6625 or 446.00625: three decimals, and more if it has them. FM stations are known by one: 88.5.
    pub fn frequency(&mut self, hz: u32) -> &mut Self {
        if is_music(hz) {
            return self.number(hz / 1_000_000, 1).add(b".").number(hz / 100_000 % 10, 1);
        }
        self.number(hz / 1_000_000, 1).add(b".").number(hz / 1_000 % 1_000, 3);
        if hz % 1_000 != 0 {
            self.number(hz / 100 % 10, 1);
        }
        if hz % 100 != 0 {
            self.number(hz / 10 % 10, 1);
        }
        self
    }

    /// The step from hearing to talking as hams write it: -0.6 or +5. Nothing if there's none. Into another band it's whole megahertz: there's no room for more, and while talking the frequency itself
    /// is on the screen.
    pub fn shift(&mut self, hears: u32, talks: u32) -> &mut Self {
        if talks == 0 || talks == hears {
            return self;
        }
        let by = hears.abs_diff(talks) / 1_000;
        self.add(if talks > hears { b"+" } else { b"-" }).number(by / 1_000, 1);
        let mut rest = if by < 100_000 { by % 1_000 } else { 0 };
        if rest > 0 {
            self.add(b".");
        }
        while rest > 0 {
            self.number(rest / 100, 1);
            rest = rest % 100 * 10;
        }
        self
    }

    /// 100.0 Hz, or DCS 023.
    pub fn tone(&mut self, t: Tone) -> &mut Self {
        match t {
            Tone::None => self,
            Tone::Ctcss(tenths) => self.number(tenths as u32 / 10, 1).add(b".").number(tenths as u32 % 10, 1).add(b" Hz"),
            Tone::Dcs(code) => self.add(b"DCS ").octal(code),
            Tone::DcsInverted(code) => self.add(b"DCS ").octal(code).add(b"i"),
        }
    }

    /// The same without the unit, for a crowded line: T100.0, D023.
    pub fn short_tone(&mut self, t: Tone) -> &mut Self {
        match t {
            Tone::None => self,
            Tone::Ctcss(tenths) => self.add(b"T").number(tenths as u32 / 10, 1).add(b".").number(tenths as u32 % 10, 1),
            Tone::Dcs(code) => self.add(b"D").octal(code),
            Tone::DcsInverted(code) => self.add(b"D").octal(code).add(b"i"),
        }
    }

    /// 10 mi NW.
    pub fn distance(&mut self, near: &Near, lang: Lang) -> &mut Self {
        let miles = near.miles();
        if miles == 0 {
            self.add(b"<1 mi ");
        } else {
            self.number(miles, 1).add(b" mi ");
        }
        // The way-th word of a line of eight.
        let mut left = near.way & 7;
        for &c in lang.text(Word::Ways) {
            if c == b' ' {
                if left == 0 {
                    break;
                }
                left -= 1;
            } else if left == 0 {
                self.byte(c);
            }
        }
        self.whole()
    }

    fn octal(&mut self, code: u16) -> &mut Self {
        self.number((code >> 6 & 7) as u32 * 100 + (code >> 3 & 7) as u32 * 10 + (code & 7) as u32, 3)
    }

    /// What the owner wrote, without the spaces at its end.
    pub fn own(&mut self, name: &[u8]) -> &mut Self {
        let end = name.iter().rposition(|&c| c != b' ').map_or(0, |i| i + 1);
        for &c in &name[..end] {
            self.ascii(c);
        }
        self
    }

    /// A word of an extra, straight from the memory chip: up to the first zero.
    pub fn extra(&mut self, b: &[u8]) -> &mut Self {
        self.add(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())])
    }

    /// At most so many letters, for the name of one of the owner's channels. Those know only the letters of English: with any others it's no name, and the channel is called by its number.
    pub fn letters(&self, most: usize) -> &[u8] {
        let b = &self.b[..self.n.min(most)];
        if b.iter().all(|c| c.is_ascii()) {
            b
        } else {
            &[]
        }
    }

    pub fn ascii(&mut self, c: u8) {
        if c.is_ascii() {
            self.byte(c);
        }
    }

    /// Shortens the text until it fits: by whole words, or by letters if it's one long word.
    pub fn fit(&mut self, f: &Font, room: i16) {
        while f.width(self.text()) > room && self.n > 0 {
            match self.b[..self.n].iter().rposition(|&c| c == b' ') {
                Some(space) if space > 2 => self.n = space,
                _ => {
                    self.n -= 1;
                    self.whole();
                }
            }
        }
    }

    /// Without its first letters, which must be plain ones.
    pub fn skip(&mut self, letters: usize) -> &mut Self {
        self.b.copy_within(letters.min(self.n)..self.n, 0);
        self.n -= letters.min(self.n);
        self
    }

    /// Without these at its end.
    pub fn trim(&mut self, c: u8) -> &mut Self {
        while self.n > 0 && self.b[self.n - 1] == c {
            self.n -= 1;
        }
        self
    }

    pub fn text(&self) -> &[u8] {
        &self.b[..self.n]
    }

    /// For tests, as long as there are only plain letters in it.
    #[cfg(any(test, feature = "picture"))]
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.text()).unwrap()
    }
}

impl Default for Line {
    fn default() -> Self {
        Line::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::BODY;

    #[test]
    fn numbers_and_frequencies() {
        let f = |hz| Line::new().frequency(hz).as_str().to_string();
        assert_eq!((f(462_662_500), f(146_520_000), f(446_006_250), f(27_185_000)), ("462.6625".into(), "146.520".into(), "446.00625".into(), "27.185".into()));
        assert_eq!(Line::new().word(Word::HeardMinutes, Lang::ENGLISH, 3).as_str(), "Last heard 3 min ago");
        assert_eq!(Line::new().word(Word::Code, crate::tongues::lang("es"), 121).text(), b"C\x83digo 121");
        let shift = |a, b| Line::new().shift(a, b).as_str().to_string();
        // Into another band, for a satellite: with its tone and a long frequency that's still less than a line.
        assert_eq!([shift(436_795_000, 145_850_000), shift(146_525_000, 446_000_000), shift(446_006_250, 346_100_000), shift(446_006_250, 346_000_000)], ["-290", "+299", "-99.906", "-100"]);
        assert_eq!(shift(146_910_000, 146_310_000) + &shift(462_550_000, 467_550_000) + &shift(1, 1) + &shift(146_520_000, 0), "-0.6+5");
        assert_eq!(shift(224_100_000, 222_500_000) + &shift(53_050_000, 53_000_000) + &shift(1_293_120_000, 1_273_095_000), "-1.6-0.05-20.025");
        let tone = |t| Line::new().tone(t).as_str().to_string() + " " + Line::new().short_tone(t).as_str();
        assert_eq!((tone(Tone::Ctcss(770)), tone(Tone::Dcs(0o023)), tone(Tone::DcsInverted(0o754))), ("77.0 Hz T77.0".into(), "DCS 023 D023".into(), "DCS 754i D754i".into()));
        assert_eq!(Line::new().own(b"Long Lake   ").as_str(), "Long Lake");
        // Letters of the text font are 7 dots wide.
        let fit = |s: &str, room| {
            let mut t = Line::new();
            t.add(s.as_bytes()).fit(&BODY, room);
            t.as_str().to_string()
        };
        assert_eq!((fit("Kenmore Air Hbr", 105), fit("Kenmore Air Hbr", 90), fit("Aerodromo", 28), fit("St Louis", 50), fit("x", 0)), ("Kenmore Air Hbr".into(), "Kenmore Air".into(), "Aero".into(), "St Loui".into(), "".into()));
        assert_eq!(Line::new().number(0, 1).number(7, 3).as_str(), "0007");
        // English fits into the working memory, and packed it's a lot smaller.
        assert!(ENGLISH.len() <= ROOM && PACKED.len() + 2 * PAIRS.len() < ENGLISH.len() * 3 / 4, "{} of {}: run tools/pairs.py", PACKED.len(), ENGLISH.len());
        // A letter of two bytes is never cut in two, neither at the end of the line nor when it's shortened.
        let two = [0xF1, 0x85];
        let mut t = Line::new();
        t.add(&[b'x'; 39]).add(&two);
        assert_eq!(t.text(), [b'x'; 39]);
        let mut t = Line::new();
        t.add(b"ab").add(&two).add(b"c");
        t.fit(&BODY, 3 * 7);
        assert_eq!(t.text(), [b'a', b'b', 0xF1, 0x85]);
        t.fit(&BODY, 2 * 7);
        assert_eq!(t.text(), b"ab");
    }
}
