//! What the radio shows, and what its keys do.
//!
//! The hardware tells `Ui` about keys, time and signals. `tuning()` says what the radio should listen to, `permit()` whether it may
//! transmit right now, and `draw()` paints what has changed. So the screen can't show one channel while the radio is on another.
//!
//! This file is the radio's behaviour, `draw.rs` its looks.

mod draw;
pub mod extras;
// The apps themselves.
mod area;
mod asks;
mod band;
mod calls;
mod edit;
pub mod finder;
pub mod keying;
mod lists;
mod matching;
mod phrases;
mod lingo;
mod icons;
mod quiet;
mod quiz;
mod settings;
mod share;
mod sideband;
mod spell;
mod steps;
pub mod texts;
mod typist;
#[cfg(test)]
mod tests;

use crate::channels::{loud, self, Book, Channel, Group, Name, Place};
use crate::codes::{self, Tone, CODES, SORTED};
use crate::copying::{Answer, Probe};
use crate::extra::{self, Part};
use crate::extra_words::Say;
use crate::family;
use crate::letters;
use crate::kept::{reach, tunes, Kept, Vfo, HIGHEST, LIGHT, LIMITS, LOWEST, SQUELCH, STEPS};
use crate::lists::Zip;
use crate::memory::Memory;
use crate::rules::{self, is_music, shift_of, Permit, Power, Shift, Use, Why};
use crate::sense::{self, Rover, UNKNOWN};
use crate::start;
use crate::typing::Typing;
use crate::within;
use crate::words::{self, Lang, Line, Word};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Digit(u8),
    Star,
    Hash,
    /// Green.
    Menu,
    /// Red.
    Exit,
    Up,
    Down,
    /// Orange.
    Vfo,
    /// Blue.
    Ab,
    /// Lime.
    Band,
    Side1,
    Side2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    Tap,
    Hold,
    /// Again and again while an arrow is held.
    Repeat,
}

/// See `Go::Label`.
const LISTS: u8 = 10;

/// What a key press means on any screen but the channel's own.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Go {
    Up,
    Down,
    /// Green.
    Ok,
    /// Red.
    Back,
    Digit(u8),
    Lime,
    Hash,
    Star,
    /// Side key 1.
    Side,
    /// A number that was held on the channel: the setting printed on it in blue. `LISTS` is the blue key itself, and one more is the same in the small list.
    Label(u8),
    /// Not a key, but what the program wants from the part that knows places: look around, go to this one.
    Around,
    Travel(u8),
    Other,
}

/// There a key counts when it's let go, and an arrow again and again while it's held. Holding any other key means nothing.
fn in_a_menu(key: Key, press: Press) -> Option<Go> {
    let go = match key {
        Key::Up => Go::Up,
        Key::Down => Go::Down,
        Key::Menu => Go::Ok,
        Key::Exit => Go::Back,
        Key::Digit(d) => Go::Digit(d),
        Key::Band => Go::Lime,
        Key::Hash => Go::Hash,
        Key::Star => Go::Star,
        Key::Side1 => Go::Side,
        _ => Go::Other,
    };
    match press {
        Press::Tap => Some(go),
        Press::Repeat if matches!(go, Go::Up | Go::Down) => Some(go),
        _ => None,
    }
}

/// What the radio hears and how it is doing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Status {
    /// The speaker is on: a signal with the right code.
    pub audio: bool,
    /// Somebody is on the frequency, whatever their code.
    pub signal: bool,
    pub dbm: i16,
    /// 0 to 4 bars.
    pub battery: u8,
    /// Too empty to talk.
    pub flat: bool,
    /// How loud the microphone is, 0 to 24, while the transmitter is on.
    pub voice: u8,
    /// The station the other chip plays is there. The strength is that station's then.
    pub music: bool,
    /// A digital voice, which group it's for, and the number of its network (NAC). 0: that isn't known.
    /// With an ordinary one in frequency mode the last of them says which tone lies under it: 1 as soon as somebody begins, and once it's known its place in `codes::sorted` and one more.
    pub digital: Digital,
    pub group: u16,
    pub network: u16,
}

/// What's known about a digital voice.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Digital {
    #[default]
    None,
    /// Whether everybody may hear it, that shows in a moment.
    Begins,
    Clear,
    Secret,
    /// No voice at all.
    Data,
}

impl Status {
    /// Somebody is in the speaker, not only the noise of a squelch that's held open.
    pub fn somebody(&self) -> bool {
        self.audio && self.signal
    }
}

/// What the receiver should be set to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tuning {
    pub hears: u32,
    pub wide: bool,
    pub am: bool,
    pub tone: Tone,
    pub squelch: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Start,
    Channel,
    Talking,
    Groups,
    /// The channels of a group, four at a time, the chosen one in the speaker.
    List,
    /// The green key: what can be set here.
    Options,
    /// The green key held: what can be set for good.
    Settings,
    /// Going through the channels until somebody talks.
    Scan,
    /// All channels of the group at once, a bar for each.
    Busy,
    /// One of the parts that are fetched from the memory chip.
    Extra,
    /// Choosing a number: the code of a family channel, the squelch, the tone in frequency mode.
    Code,
    Squelch,
    Tone,
    Licenses,
    /// The question before talking on family radio is switched on.
    FamilyTalk,
    /// Why something doesn't happen: see `notice`.
    Notice,
    /// What the owner uses the radio for.
    Uses,
    Zip,
    /// What's near a ZIP code.
    Found,
    Places,
    /// A computer works on the radio.
    Cable,
}

impl Screen {
    /// Most screens live in the memory chip, in one of its parts, and are fetched when somebody wants them. None: it's in the program, or an app that somebody opens by itself.
    const fn house(self) -> Option<Part> {
        match self {
            Screen::Options | Screen::Settings | Screen::Code | Screen::Squelch | Screen::Tone | Screen::Licenses | Screen::FamilyTalk => Some(Part::Settings),
            Screen::Groups | Screen::List | Screen::Busy => Some(Part::Lists),
            Screen::Uses | Screen::Zip | Screen::Found | Screen::Places => Some(Part::Area),
            _ => None,
        }
    }
}

/// Why something doesn't happen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Notice {
    NoTalking(Why),
    TimesUp,
    Flat,
    /// The memory chip doesn't say how much current this radio's transmitter may draw.
    NoPowerTable,
    /// The owner has no channels of their own yet.
    Empty,
    /// The memory chip has no lists.
    NoLists,
    Locked,
    /// The channel is among the owner's own now, with this number.
    Kept(u16),
    Full,
    /// The radio isn't where it thinks it is. Perhaps at another of the owner's places.
    Elsewhere,
    BackAgain(u8),
    /// This channel is on the watch list now, and with it so many.
    Watched(u8),
    /// The weather station has sent its alarm.
    Storm,
    /// From now on the radio is stronger on this channel than the rules allow, because the owner says so.
    Loud,
    /// Is this really an emergency?
    Emergency,
    /// Ten minutes of talking are over.
    CallSign,
    /// Somebody has held a key whose setting this channel hasn't got.
    NotHere,
}

/// The number of a notice's word in the memory chip, among those a notice says: behind all words of the program.
const fn there(w: Say) -> u8 {
    let n = words::COUNT + w as usize - Say::Kept_ as usize;
    assert!(n < 256);
    n as u8
}

/// The places of the keys among the touch tones, by their numbers: 0 to 9, `*`, `#`, and then green, red, up and down, which are A, D, B and C as on
/// other Baofengs.
const PAD: [u8; 16] = [14, 1, 2, 3, 5, 6, 7, 9, 10, 11, 13, 15, 4, 16, 8, 12];

/// The names of the five places.
const PLACES: [Word; 5] = [Word::Home, Word::Work, Word::Weekend, Word::Vacation, Word::Trip];

/// A line of the options or of the settings.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Row {
    Code,
    Match,
    Apps,
    Power,
    Talking,
    License,
    Squelch,
    Shift,
    Tone,
    Width,
    Step,
    Keep,
    Edit,
    Places,
    Light,
    Beep,
    Start,
    End,
    Limit,
    Saver,
    Voice,
    Storm,
    Watch,
    Direct,
    Language,
    Call,
    Questions,
    About,
}
const ROWS: usize = 13;

/// From here on the screen counts down, in seconds.
const LAST: u32 = 10;
/// How long a notice stays, and one with something to press.
const EXPLAIN: u32 = 2_500;
const OFFER: u32 = 6_000;
/// The blue key goes back to a channel that was typed, talked on or listened to for this long, not to one only turned past.
const STAYED: u32 = 3_000;

/// A scan stays on a channel this long. On Kara's radios it takes 60 to 80 ms until a voice is certain, the way there included.
const HOP: u32 = 100;
/// So long it takes to ask how strong one is, on the way to the next one.
const GLANCE: u32 = 12;
/// See `Ui::skips`.
const SKIPS: usize = 8;
/// So many decibels above the usual noise somebody begins (worked out with real noise, docs/PLAN.md).
const OVER: i16 = 6;
/// The music chip takes its time: it's asked for the first time 200 ms after it was tuned (`main.rs`).
const MUSIC_HOP: u32 = 300;
/// The search for the next FM station stops on top of a hill: where the strength is so many decibels above the lowest place since the last station, and falls by so many behind it. By strength alone everything was a station where
/// there's much noise, 205 of 206 frequencies on Kara's desk. There this stops 31 times, and 22 of the 28 stations that the lists have around it are among them (2027-01-01, docs/HARDWARE.md).
const CLIMB: i16 = 5;
const FALL: i16 = 3;
/// A lower one isn't worth a stop. And from here on, one that the lists know is a station, on a hill or not. In dBm, as the chip has them at that first question.
const WORTH: i16 = -77;
const STRONG: i16 = -62;
/// So much more it says once it has settled.
const SETTLED: i16 = 6;
/// Somebody is there, but not with the right code: how long to wait for one.
const TONE_WAIT: u32 = 700;
/// How long a scan waits for an answer after somebody stopped talking.
const GRACE: u32 = 2_000;
/// Radio sense gives the squelch this long to confirm that there's somebody, and moves on after this long even if they're still talking.
const SURE: u32 = 700;
const ENOUGH: u32 = 8_000;
/// It checks where it is this often, and soon after it was turned on or found something strange. That takes a twentieth of a second.
const CHECK: u32 = 240_000;
const SOON: u32 = 3_000;
/// The seven weather channels have been read.
const READ: u8 = 7;
/// So many strange readings in a row, and it asks. Only once.
const STRANGE: u8 = 3;
/// The battery saver: when nobody has talked or touched a key for this long, the receiver sleeps, and wakes up for a moment to listen, again and again. The
/// times are Kestrel's, from real radios, with a little more to listen: on Kara's it takes some 90 ms until a voice is certain.
const CALM: u32 = 10_000;
const NAP: u32 = 300;
const AWAKE: u32 = 120;
/// How long it can take until a digital voice is in the speaker.
const DIGITAL_WAIT: u32 = 1_300;
/// Hands-free, for a low, a medium and a high sensitivity: how loud it takes, of 255 (Kestrel, on real radios), and how much softer one may go on. So many
/// loud moments in a row are a voice and not a click, a pause may be this long, and for a while after anything else it's deaf.
const LOUD: [u8; 4] = [255, 117, 84, 62];
const SOFTER: u8 = 8;
const MOMENTS: u8 = 3;
const PAUSE: u32 = 1_200;
const DEAF: u32 = 500;
/// Music stops for a call at once. If that goes on for so long, it's more than a crackle, and the screen follows. The music comes back when nobody has
/// said anything for a while.
const CRACKLE: u32 = 300;
const BACK: u32 = 6_000;
/// The storm alert. A weather station sends its alarm, a tone of 1,050 Hz, for ten seconds. So a look every four seconds can't miss it. It takes the radio
/// chip so long to know, or to know that there's no station at all; and if the tone goes on for so long, it's no accident. The emulator needs 180 ms for the tone, and nobody has measured the real
/// chip: so there's more time than that, and on Kara's radios it takes some 90 ms until a station is certain.
const LOOKS: u32 = 4_000;
const LOOK: u32 = 400;
const NOBODY: u32 = 150;
/// A forecaster's beep of 0.7 seconds was enough for an alarm until 0.8.1, if the look began with it: the receiver goes on for 0.4 seconds when a tone is over.
const ALARM: u32 = 2_000;
/// Touch tones: one lasts at least so long, and after it there's silence for so long. Some repeaters don't understand quicker ones.
const TOUCH: u32 = 100;
const GAP: u32 = 60;
/// The alarm, SOS: three short, three long, three short, and a pause. A bit is a quarter of a second, the last one comes first.
const SOS: u32 = 0b0000_0101_0100_0111_0111_0111_0001_0101;
/// So many taps on the light's key are a call for help, if each comes so soon after the last one. One key that's held could be a pocket (Kara, 2026-12-27).
const TAPS: u8 = 5;
const QUICK: u32 = 700;
/// So often a ham says their call sign, and the reminder comes a little earlier.
const TEN: u32 = 600_000;
const EARLY: u32 = 30_000;
/// The most bars of the busy view, and in frequency mode how many of them are left of the middle.
const BARS: usize = 50;
const LEFT: u32 = 24;
/// Where a scan in frequency mode stays, in tenths of a megahertz: in the band that it begins in.
const TENTH: u32 = 100_000;
const SCANS: [(u16, u16); 10] = [(875, 1_080), (1_080, 1_370), (1_370, 1_740), (2_000, 2_600), (3_500, 3_900), (4_000, 5_200), (8_510, 8_690), (8_960, 9_020), (9_020, 9_280), (9_280, 9_600)];
/// A bit for each of the most channels a group can have.
const OUT: usize = crate::channels::MINE as usize / 8 + 1;
/// Loud enough to be somebody, in dBm: about where the squelch opens.
const SOMEBODY: i16 = -112;
/// The squelch that Baofeng's own firmware has, and that has been tried on real radios.
const USUAL: u8 = 3;

/// Who was on the air, the latest ones, each a channel with the time it was last heard: the newest first.
struct Heard {
    /// The channel, as `logged` has it, or 0. Then when it was last heard, in milliseconds since turning on, but the lowest bits of that, `LONG`, are for how long, in seconds.
    list: [(u32, u32); 32],
    /// For how long the newest one has talked, in milliseconds.
    spent: u32,
}

const LONG: u32 = 0xFFF;
/// A conversation has pauses. Whoever is heard again before that is still the same call.
const BREAK: u32 = 30_000;

impl Heard {
    /// Somebody has been there for the last `ms`.
    fn mark(&mut self, what: u32, now: u32, ms: u32) {
        if what == 0 {
            return;
        }
        let last = self.list.len() - 1;
        let mut n = 0;
        while self.list[n].0 != what || now.wrapping_sub(self.list[n].1 & !LONG) >= BREAK {
            n += 1;
            if n > last {
                // A new one. The oldest one goes that was heard again since, or simply the oldest.
                n = (1..last + 1).rev().find(|&i| self.list[..i].iter().any(|e| e.0 == self.list[i].0)).unwrap_or(last);
                self.list[n] = (what, 0);
                break;
            }
        }
        if n > 0 {
            self.spent = (self.list[n].1 & LONG) * 1_000;
            while n > 0 {
                self.list.swap(n, n - 1);
                n -= 1;
            }
        }
        self.spent += ms;
        self.list[0].1 = now & !LONG | (self.spent / 1_000).min(LONG);
    }

    /// The minutes since a channel was last heard.
    fn ago(&self, what: u32, now: u32) -> Option<u32> {
        self.list.iter().find(|e| e.0 == what && what != 0).map(|e| now.wrapping_sub(e.1 & !LONG) / 60_000)
    }
}

/// The order matters, not for what it does but for how much room the program takes: the processor reaches the first 32 bytes, and then 32 halves and 32 words, with instructions half as long as all the
/// others. So whatever is used most stands first, and that has saved half a kilobyte. What's all zeros when the radio is turned on stands together at the end.
#[repr(C)]
pub struct Ui {
    /// The chosen line of a list.
    row: u8,
    screen: Screen,
    /// How many digits of `code` there are.
    digits: u8,
    /// Which app is open, and which one that wants to have opened in its place.
    part: Part,
    /// The first questions are being asked.
    asking: bool,
    wants: Option<Part>,
    /// The number of the part that's in the working memory right now.
    fetched: u8,
    /// A question that's answered, for `goes_on`.
    done: Option<Screen>,
    /// The next bar of the busy view.
    next: u8,
    /// A short text wants out, or a receipt for one: the transmitter goes on for it like for a voice.
    texting: bool,
    /// Where it is: the weather channel it's reading. `check` is when to read them again.
    reading: u8,
    /// The scan has stopped on somebody.
    stopped: bool,
    /// A call has interrupted the music.
    guest: bool,
    alarm: bool,
    /// The place a ZIP code is for.
    slot: u8,
    /// Radio sense: the squelch agrees that there's somebody.
    sure: bool,
    /// The touch tone that's being sent, by its place, or 0.
    tone: u8,
    /// Hands-free: a voice holds the talk button.
    by_voice: bool,
    /// One of our own beeps (`beeps.rs`) for the owner alone, as soon as the main loop comes by: before they talk, or because they're choosing one.
    pub rings: u8,
    /// The line of the list of apps that leads to the one that's open.
    extra_row: u8,
    /// It hears the others directly, on the frequency they talk to the repeater on.
    direct: bool,
    /// The keys do nothing.
    locked: bool,
    /// The squelch is held open.
    open: bool,
    /// Where the red key leads.
    came: Screen,
    /// The mark of the busy view goes to the strongest one.
    follow: bool,
    /// How many readings of the weather channels were strange.
    strange: u8,
    /// How many languages are in the memory chip.
    languages: u8,
    /// Which way the scan goes.
    up: bool,
    /// The light on top is on.
    torch: bool,
    /// The touch tone that comes next.
    soon: u8,
    /// Which one of its group the chosen channel of the list is.
    rank: u16,
    /// The number being chosen.
    value: u16,
    /// Frequency mode is there to change this channel of the owner's, by its number, or 0.
    mends: u16,

    /// Milliseconds since the radio was turned on.
    now: u32,
    /// A ZIP code or a frequency being typed.
    code: u32,
    /// When this screen began.
    since: u32,
    /// The scan, and watching several: since when it has been quiet or on this channel.
    hopped: u32,
    /// The storm alert: the weather station it's looking at right now, in hertz, or 0.
    outlook: u32,
    check: u32,
    /// When this channel began.
    arrived: u32,
    /// When a key was last pressed, and when somebody was last on the air.
    touched: u32,
    busy: u32,
    /// On ham channels: when this conversation began, or the last reminder of the call sign was. `talked` is when the owner talked last.
    began: u32,

    /// The talk button is down.
    held: bool,
    /// The line that the red key leads back to.
    came_row: u8,
    /// Quick taps on the light's key so far. `tapped` is when the last one was.
    taps: u8,
    /// Hands-free: so many loud moments so far. `spoke` is when the last one was.
    loud: u8,
    typing: Typing,
    /// The channel the radio is on: the one at `on()`. And the one it was on before, which is still heard beside music.
    here: Channel,
    pub kept: Kept,
    /// The words on the screen.
    lang: Lang,
    there: Channel,
    /// The tone under whoever was heard last in frequency mode, its place in `codes::sorted`, and on which frequency. 0: none, or nobody knows yet.
    under: (u32, u16),
    /// What the notice says, if that's the screen.
    notice: Notice,
    /// The chosen channel of the list.
    pick: Place,
    /// What the app that's open remembers.
    rooms: extras::Rooms,
    /// What to tell the owner as soon as they look at the radio.
    news: Option<Notice>,
    spoke: u32,
    talked: u32,
    /// How frequency mode was set when the scan began.
    from: Vfo,
    /// The search for an FM station: how strong it was at the lowest place since the last one and at the highest place after that, in dBm, and the frequency of that one.
    hill: (i16, i16, u32),
    /// If the station it's on has several frequencies (`around.rs`), it looks through them by itself, until the owner wants to stay on one.
    looks: bool,
    /// The storm alert: when it last looked, and whether nobody was at the station that was on last, so that it watches the nearest one.
    looked_out: u32,
    astray: bool,
    shown: draw::Shown,
    book: Book,
    /// Radio sense, and the search for another radio's channel.
    rover: Rover,
    /// The busy view: how strong each channel is, in dBm.
    levels: [i16; BARS],
    /// What the lists say to the ZIP code that was typed.
    zip: Option<Zip>,
    heard: Heard,
    /// Channels the scan leaves out until the radio is turned off, and which group's they are.
    left_out: [u8; OUT],
    left_in: Group,
    /// What's near has been looked up.
    looked: bool,
    tapped: u32,
    /// Touch tones: what the finger is on, by its place, and since when one is being sent or none.
    finger: u8,
    rang: u32,
    /// Short texts: when the last one was out. And the number of the first one since the radio was turned on, and one. 0: nobody has looked yet.
    texted_at: u32,
    texted: u16,
    /// The owner has just chosen another language.
    relearn: bool,
    /// Whoever talks has the words for it on the screen, and that's where they come back to (`phrases.rs`). Its part stays in the working memory meanwhile.
    reads: bool,
    /// The first steps (`steps.rs`): what the radio waits for, so that one of them has been done, and which one that is.
    goal: u8,
    step: u8,
    /// Frequencies of police and fire where something sends all the time, such as a network's own data. Their scan leaves them out until the radio is turned off. A ninth one takes the place of the first.
    skips: [u32; SKIPS],
    skipped: u8,
}

impl Ui {
    /// Starts on the channel the radio was turned off on.
    pub fn start<M: Memory>(kept: Kept, m: &mut M) -> Ui {
        let mut ui = Ui::new(kept);
        ui.wake(m);
        ui
    }

    /// The first half of that. It does nothing else and is never inlined: then it's built where it stays, and not in the working memory twice. That's half of what the stack may take.
    #[inline(never)]
    pub fn new(kept: Kept) -> Ui {
        Ui {
            kept,
            lang: Lang::START,
            book: Book::new(),
            here: Channel::first(&kept),
            there: Channel::first(&kept),
            under: (0, 0),
            screen: Screen::Start,
            notice: Notice::Empty,
            came: Screen::Channel,
            asking: false,
            row: 0,
            came_row: 0,
            pick: Place::FIRST,
            rank: 0,
            value: 0,
            code: 0,
            digits: 0,
            zip: None,
            slot: 0,
            looked: false,
            up: true,
            stopped: false,
            hopped: 0,
            left_out: [0; OUT],
            left_in: Group::Family,
            from: Vfo::NEW,
            hill: (0, 0, 0),
            looks: true,
            skips: [0; SKIPS],
            skipped: 0,
            looked_out: 0,
            astray: false,
            outlook: 0,
            rover: Rover::NEW,
            rooms: extras::Rooms::NEW,
            part: Part::List,
            wants: None,
            fetched: extra::NOBODY,
            done: None,
            extra_row: 0,
            mends: 0,
            sure: false,
            reading: READ,
            check: SOON,
            strange: 0,
            news: None,
            touched: 0,
            busy: 0,
            guest: false,
            torch: false,
            alarm: false,
            taps: 0,
            tapped: 0,
            direct: false,
            finger: 0,
            soon: 0,
            tone: 0,
            rang: 0,
            by_voice: false,
            rings: 0,
            loud: 0,
            spoke: 0,
            talked: 0,
            began: 0,
            levels: [-128; BARS],
            next: 0,
            follow: true,
            locked: false,
            open: false,
            texting: false,
            texted_at: 0,
            texted: 0,
            languages: 0,
            relearn: false,
            reads: false,
            goal: 0,
            step: 0,
            now: 0,
            since: 0,
            arrived: 0,
            typing: Typing::NONE,
            held: false,
            // All zeros, as the lists of the book (`Book::new`).
            heard: Heard { list: unsafe { core::mem::zeroed() }, spent: 0 },
            shown: draw::Shown::NOTHING,
        }
    }

    /// And the second half.
    pub fn wake<M: Memory>(&mut self, m: &mut M) {
        if self.borrow(Part::Start, m) {
            self.part = Part::Start;
            self.extra_open(m);
        }
        self.book.open(m);
        let mut p = self.kept.here();
        let gmrs = self.kept.owner.gmrs;
        if p.group.is_local() {
            self.around(Go::Around, m);
            if !self.book.exists(p, gmrs) {
                p.n = self.book.opens(p.group);
            }
        }
        // The owner's own channels aren't counted yet, but the record itself says whether there is one.
        let there = p.group == Group::Mine || self.book.exists(p, gmrs);
        match self.book.at(m, p, &self.kept).filter(|_| there) {
            Some(c) => self.here = c,
            None => p = Place::FIRST,
        }
        self.kept.group = p.group;
        if let Some(at) = self.kept.at.get_mut(p.group as usize) {
            *at = p.n;
        }
    }

    /// What takes a moment: the owner's own channels, and what's near. So the radio listens first.
    pub fn settle<M: Memory>(&mut self, m: &mut M) {
        self.book.look_for_mine(m);
        self.languages = words::languages(m);
        if !self.looked {
            self.around(Go::Around, m);
        }
        // Now it knows what's near, and what it's called.
        self.look_again(m);
    }

    /// For a page in the browser, which fetches some of the lists when its radio is on already: it looks around once more.
    #[cfg(not(target_arch = "arm"))]
    pub fn lists_came<M: Memory>(&mut self, m: &mut M) {
        self.looked = false;
        self.settle(m);
    }

    /// Has something done by the part that knows places (`area.rs`): it looks around, or goes to another one. Without it there's nothing near, as there is without the lists.
    fn around<M: Memory>(&mut self, go: Go, m: &mut M) {
        self.looked = true;
        let was = self.part;
        if self.borrow(Part::Area, m) {
            self.part = Part::Area;
            self.extra_key(go, m);
        }
        if matches!(self.screen, Screen::Start | Screen::Extra) {
            // Its program comes back when it's painted again (`at_home`).
            self.part = was;
        }
    }

    /// The place of the channel in the speaker.
    fn on(&self) -> Place {
        // In the small list it's still the radio's own one, until somebody chooses another.
        if self.screen == Screen::Scan || self.screen == Screen::List && self.pick.n != 0 {
            self.book.real(self.pick)
        } else {
            self.kept.here()
        }
    }

    /// Speaks another language from now on.
    pub fn speak(&mut self, lang: Lang) {
        self.lang = lang;
        letters::speak(lang.letters);
        self.relearn = false;
        self.shown = draw::Shown::NOTHING;
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// The next picture is painted as if nothing were on the display.
    pub fn repaint(&mut self) {
        self.shown = draw::Shown::NOTHING;
    }

    // --- what the radio should do ---

    /// What the radio chip listens to. While the other chip plays music, it waits for calls on the channel the blue key goes to.
    pub fn tuning(&self) -> Tuning {
        if self.outlook != 0 {
            Tuning { hears: self.outlook, wide: true, am: false, tone: Tone::Ctcss(codes::ALARM), squelch: 1 }
        } else if self.music() != 0 {
            self.wanted(&self.there)
        } else {
            self.wanted(&self.here)
        }
    }

    /// The FM station to play, in hertz, or 0.
    pub fn music(&self) -> u32 {
        if self.here.is_music() && self.screen != Screen::Talking {
            self.here.hears
        } else {
            0
        }
    }

    /// Music plays, and a call on the other channel would interrupt it.
    fn guards(&self) -> bool {
        self.music() != 0 && self.has_other() && !self.there.never_quiet()
    }

    /// Whoever is heard now may have a tone that the owner wants to know: in frequency mode nobody else does.
    pub fn wonders(&self) -> bool {
        self.kept.group == Group::Vfo
    }

    fn wanted(&self, c: &Channel) -> Tuning {
        // At 0 the squelch never closes, and everybody is heard. That's no use to whatever has to know when it's quiet.
        let closes = self.alarm || self.screen == Screen::Scan || self.music() != 0 || self.guest || self.kept.hands_free > 0;
        // A scan of police and fire goes past hundreds of channels, and on some of them something buzzes that's strong and nearly clean: with Baofeng's level, 3, it stayed there for good (on a real radio, docs/HARDWARE.md). So it wants one step more, and 4 at least.
        let mut level = self.kept.squelch.max(closes as u8);
        if self.screen == Screen::Scan && c.many > 0 {
            level = (level + 1).max(4);
        }
        // A weather station talks all the time, so a weak one is worth more than silence: never stricter than Baofeng is.
        let mut t = Tuning { hears: c.hears, wide: c.wide, am: c.am, tone: c.wants, squelch: if c.never_quiet() { level.min(USUAL) } else { level } };
        match self.screen {
            Screen::Code => t.tone = codes::numbered(self.value as u8),
            Screen::Squelch => t.squelch = self.value as u8,
            _ => {}
        }
        if self.open && self.music() == 0 {
            (t.squelch, t.tone) = (0, Tone::None);
        }
        t
    }

    /// The squelch is open: there's noise when nobody talks.
    fn noisy(&self) -> bool {
        self.wanted(&self.here).squelch == 0
    }

    /// What the busy view or the copying of another radio wants to know. The receiver is theirs while they ask.
    pub fn probe<M: Memory>(&mut self, m: &mut M) -> Option<Probe> {
        match self.screen {
            Screen::Extra => self.extra_probe(m),
            Screen::Scan if self.wanders() => {
                // Radio sense lies in the part with the groups and lists.
                if !self.borrow(Part::Lists, m) {
                    self.tell(Notice::NoLists);
                    return None;
                }
                self.part = Part::Lists;
                self.extra_probe(m)
            }
            // Police and fire have hundreds of channels. To listen to one takes 100 ms, and to ask how strong it is 10. At squelch 0 that's all it's asked: a digital voice isn't clean.
            Screen::Scan if self.sure && self.pick.group == Group::Emergency && !self.naps() => {
                self.hop(m);
                Some(Probe::Level(Tuning { hears: self.here.hears, wide: true, am: self.here.am, tone: Tone::None, squelch: 0 }))
            }
            Screen::Channel if self.reading < READ => {
                Some(Probe::Level(Tuning { hears: channels::weather(self.reading), wide: true, am: false, tone: Tone::None, squelch: 1 }))
            }
            // The part that has this screen measures for it, too.
            Screen::Busy => {
                if self.at_home(m) {
                    self.extra_probe(m)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// The answer, and the milliseconds since the last one.
    pub fn answer(&mut self, a: Answer, ms: u32) {
        // Whoever asked had the receiver, so it wasn't at the weather station, and nobody can say who's there.
        self.outlook = 0;
        match (self.screen, a) {
            (Screen::Extra | Screen::Busy, a) => self.extra_answer(a, ms),
            (Screen::Scan, Answer::Level(dbm)) if self.pick.group == Group::Emergency => {
                // Somebody, perhaps, if it's stronger than what's usual there. Then it listens, and otherwise it has learned something about the noise.
                self.hopped = self.now;
                self.sure = self.skips.contains(&self.here.hears) || dbm <= SOMEBODY.max(self.learn(dbm) + OVER);
            }
            (Screen::Scan, a) if self.fetched == Part::Lists.number() as u8 => self.extra_answer(a, ms),
            (Screen::Channel, Answer::Level(dbm)) if self.reading < READ => {
                self.levels[self.reading as usize] = dbm;
                self.reading += 1;
                if self.reading == READ {
                    self.whereabouts();
                }
            }
            _ => {}
        }
    }

    /// For how long nobody has been on the air and no key was touched.
    fn calm(&self) -> u32 {
        self.now.wrapping_sub(self.busy).min(self.now.wrapping_sub(self.touched))
    }

    /// The battery saver is at work. Not while something else goes on, and not with an ear on the microphone.
    fn saves(&self) -> bool {
        self.kept.saver && self.kept.hands_free == 0 && self.idle() && self.calm() >= CALM && !self.noisy()
    }

    /// The receiver only waits for somebody, and has time for something else. In an app, too: those that have it for themselves ask for it in every round, and short texts need it all the time.
    fn idle(&self) -> bool {
        (self.sweeps() || !matches!(self.screen, Screen::Start | Screen::Scan | Screen::Busy | Screen::Talking | Screen::Cable)) && !self.texts() && self.reading == READ && !self.alarm
    }

    /// Looks at the weather station every few seconds, and says when it sends its alarm. True while the receiver is there and not on its channel.
    fn looks_out<M: Memory>(&mut self, st: &Status, m: &mut M) -> bool {
        let t = self.now.wrapping_sub(self.looked_out);
        // The one that was on last, because perhaps the nearest can't be heard here. But if nobody is there, it tries the nearest, and stays with that as long as there's somebody. Newer lists may
        // have fewer of them.
        let n = if self.astray { 1 } else { self.kept.at[Group::Weather as usize].min(self.book.weather()) };
        let station = Place { group: Group::Weather, n };
        let away = self.outlook != 0;
        if away {
            if st.audio && t >= ALARM {
                self.meant();
                self.tune(station, m);
                self.tell(Notice::Storm);
            } else if !st.audio && t >= if st.signal { LOOK } else { NOBODY } {
                self.outlook = 0;
                self.astray ^= !st.signal;
            }
        } else if self.kept.storm && t >= LOOKS && self.calm() >= GRACE && !st.signal && self.idle() {
            // Somebody may still answer, so it isn't right after a voice, or after a key. Noise is nobody.
            self.looked_out = self.now;
            // Not when it's playing already.
            self.outlook = self.book.at(m, station, &self.kept).map_or(0, |c| if c.hears == self.here.hears { 0 } else { c.hears });
        }
        // Also when it has just finished: what was heard until now came from there.
        away || self.outlook != 0
    }

    /// The receiver should sleep right now.
    pub fn naps(&self) -> bool {
        if self.outlook != 0 {
            return false;
        }
        if self.music() != 0 && !self.guards() {
            // The other chip does it all.
            return true;
        }
        // Every channel of the watch list gets a turn, or every one that the station has, the first one with the time it takes to wake up.
        let round = NAP
            + match self.sweeps() {
                true if self.looks => self.here.many as u32 * GLANCE + AWAKE,
                true => self.book.marks() as u32 * HOP + 20,
                false => AWAKE,
            };
        self.saves() && (self.calm() - CALM) % round < NAP
    }

    /// The scan of the watch list, or of one station's channels. It may go on all day, so it saves the battery and looks out for the weather like the channel's own screen does.
    fn sweeps(&self) -> bool {
        self.screen == Screen::Scan && (self.pick.group == Group::Watch || self.looks)
    }

    /// Is there another channel that the radio was on before? Beside music that one is still heard.
    fn has_other(&self) -> bool {
        self.kept.last != self.kept.here() && self.book.exists(self.kept.last, self.kept.owner.gmrs)
    }

    /// How long it stays on a channel where nothing is in the speaker, if that's usual for one.
    fn waits(&self, st: &Status, usual: u32) -> u32 {
        match st.digital {
            // There's never going to be anything.
            Digital::Secret | Digital::Data => 0,
            _ if self.stopped => GRACE,
            Digital::None => usual,
            _ => DIGITAL_WAIT,
        }
    }

    /// To another channel. Both are worth coming back to.
    fn swap<M: Memory>(&mut self, p: Place, m: &mut M) {
        self.meant();
        self.tune(p, m);
        self.meant();
    }

    /// It stays with this one for a moment: somebody may answer.
    fn stay(&mut self) {
        (self.stopped, self.hopped, self.outlook) = (true, self.now, 0);
    }

    /// A voice would switch the transmitter on here. Never in an emergency: every channel is open then, and rescuers may be on this one.
    fn invites(&self) -> bool {
        self.kept.hands_free > 0 && self.screen == Screen::Channel && !self.kept.owner.anywhere && self.leave().is_ok()
    }

    /// Hands-free: how loud the microphone is, of 255, a hundred times a second while the speaker is off. A voice is as good as the talk button.
    pub fn voice<M: Memory>(&mut self, loud: u8, st: &Status, m: &mut M) {
        let least = LOUD[self.kept.hands_free as usize & 3];
        if self.by_voice {
            if loud >= least - SOFTER {
                self.spoke = self.now;
            } else if self.now.wrapping_sub(self.spoke) >= PAUSE {
                self.talk(false, st, m);
            }
            return;
        }
        let voice = loud >= least && !st.flat && !st.signal && self.invites() && self.calm() >= DEAF;
        self.loud = if voice { self.loud + 1 } else { 0 };
        if self.loud >= MOMENTS {
            self.talk(true, st, m);
            // They're talking already, so there's nothing to wait for.
            (self.by_voice, self.rings, self.loud, self.spoke) = (true, 0, 0, self.now);
        }
    }

    /// Another language was chosen: `speak` it, as soon as its words are there.
    pub fn wants_words(&self) -> bool {
        self.relearn
    }

    /// A computer has taken over, and this much of its work is done, in percent.
    pub fn cable(&mut self, percent: u8) {
        if self.screen != Screen::Cable {
            self.go(Screen::Cable);
        }
        self.value = percent.min(100) as u16;
    }

    /// The flashlight and the light know no lock. Everything else does.
    #[inline(never)]
    pub fn light(&self) -> u16 {
        LIGHT[self.kept.light as usize % LIGHT.len()]
    }

    /// How long a transmission may last, in milliseconds.
    pub fn limit(&self) -> u32 {
        self.kept.limit as u32 * 60_000
    }

    /// What the rules say about talking here.
    fn leave(&self) -> Result<Permit, Why> {
        let c = &self.here;
        if c.talks == 0 {
            return Err(Why::OnlyListening(rules::used_for(c.hears)));
        }
        rules::permit(c.talks, c.wide, c.power, c.sends, &self.kept.owner)
    }

    /// Leave to transmit, for as long as the button is down and nothing speaks against it. The moment this says None, transmitting ends.
    pub fn permit(&self) -> Option<Permit> {
        if self.screen == Screen::Talking && self.held || self.texting {
            self.leave().ok()
        } else {
            None
        }
    }

    /// Is this still the area it was? If not, there's something to ask.
    fn whereabouts(&mut self) {
        self.check = self.now.wrapping_add(CHECK);
        let Some(now) = sense::area(&self.levels[..READ as usize]) else { return };
        let k = &mut self.kept;
        let usual = &mut k.areas[k.place as usize % 5];
        if *usual == UNKNOWN || !sense::strange(*usual, now) {
            *usual = sense::learn(*usual, now);
            self.strange = 0;
            return;
        }
        self.strange = self.strange.saturating_add(1);
        if self.strange < STRANGE {
            self.check = self.now.wrapping_add(SOON);
        } else if self.strange == STRANGE {
            let other = (0..5).find(|&i| k.zips[i] != 0 && k.areas[i] != UNKNOWN && !sense::strange(k.areas[i], now));
            self.news = Some(other.map_or(Notice::Elsewhere, |i| Notice::BackAgain(i as u8)));
        }
    }

    /// The talk button goes down or up. It works on every screen and always talks on the channel the radio is on.
    pub fn talk<M: Memory>(&mut self, pressed: bool, st: &Status, m: &mut M) {
        self.alarm = false;
        self.held = pressed;
        self.by_voice = false;
        self.touched = self.now;
        if !pressed {
            if self.screen == Screen::Talking {
                if self.goal == steps::TALKS {
                    // Now somebody has to answer.
                    self.goal = steps::ANSWER | (self.kept.group as u8 + 1);
                }
                self.go(if self.reads { Screen::Extra } else { Screen::Channel });
                self.remind(m);
            }
            return;
        }
        if self.screen == Screen::Scan && !self.stopped {
            // Nobody has talked for a moment, so it's on its way, and nobody means whichever channel that is just now. The button leads back to the one the radio was on, and works there the next time.
            return self.home(m);
        }
        // A number being tried out counts as chosen, and so does a channel of the list.
        self.keep(m);
        if matches!(self.screen, Screen::List | Screen::Scan) {
            self.take(m);
        }
        self.typing.stop();
        if self.guards() {
            // Nobody talks to a music station.
            self.swap(self.kept.last, m);
            self.guest = true;
        }
        if self.direct {
            // The answer comes through the repeater.
            self.look_again(m);
        }
        match self.leave() {
            Err(why) => self.tell(Notice::NoTalking(why)),
            // In an emergency it tries with whatever is left.
            Ok(_) if st.flat && !self.kept.owner.anywhere => self.tell(Notice::Flat),
            Ok(_) => {
                // Not into one that a voice has begun: that's still the same transmission, and its time goes on.
                if self.screen != Screen::Talking {
                    self.reads = self.screen == Screen::Extra && self.fetched == Part::Phrases.number() as u8;
                    self.rings = self.kept.rings().0;
                    self.go(Screen::Talking);
                }
                (self.finger, self.soon, self.tone) = (0, 0, 0);
            }
        }
        self.meant();
    }

    /// Hams say their call sign at least every ten minutes while they talk to somebody (47 CFR 97.119). Whoever has told the radio theirs gets reminded, once they let go of the button.
    fn remind<M: Memory>(&mut self, m: &mut M) {
        if rules::used_for(self.here.talks) != Use::Ham || !asks::known(m) {
            return;
        }
        let quiet = self.now.wrapping_sub(core::mem::replace(&mut self.talked, self.now));
        if self.began == 0 || quiet >= TEN {
            // Nobody has talked for so long that it's a new conversation.
            self.began = self.now;
        } else if self.now.wrapping_sub(self.began) >= TEN - EARLY {
            self.began = self.now;
            self.tell(Notice::CallSign);
        }
    }

    /// Somebody holds the talk button down. The keys are those of a telephone then, unless they're locked.
    pub fn dials(&self) -> bool {
        self.screen == Screen::Talking && !self.by_voice && !self.locked
    }

    /// The touch tone to send now instead of the voice, by its place, or 0. `key` is the number of the one that's down, if it `dials`. Often, while talking. A
    /// tone lasts as long as its key is down.
    #[inline(never)]
    pub fn touch(&mut self, key: u8) -> u8 {
        let down = PAD.get(key as usize).map_or(0, |&p| p);
        if core::mem::replace(&mut self.finger, down) != down && down != 0 {
            self.soon = down;
        }
        let t = self.now.wrapping_sub(self.rang);
        let over = if self.tone != 0 { t >= TOUCH && (down != self.tone || self.soon != 0) } else { t >= GAP && self.soon != 0 };
        if over {
            self.rang = self.now;
            self.tone = if self.tone != 0 { 0 } else { core::mem::take(&mut self.soon) };
            if self.tone != 0 {
                // The last eight of them stand on the screen.
                self.code = self.code << 4 | (self.tone - 1) as u32;
                self.digits = (self.digits + 1).min(8);
            }
        }
        self.tone
    }

    /// The hardware can't do it after all.
    pub fn refuse(&mut self, why: Notice) {
        // And no beep says that they can talk now.
        self.rings = 0;
        self.tell(why);
    }

    /// Time passes: call often, with the milliseconds since the last call and what was heard on `tuning()` during them. After a key has
    /// changed the channel, what was heard before it no longer counts.
    pub fn tick<M: Memory>(&mut self, ms: u32, st: &Status, m: &mut M) {
        self.now = self.now.wrapping_add(ms);
        // What it hears from the weather station isn't on the channel.
        let nobody = Status { audio: false, signal: false, ..*st };
        let away = self.looks_out(st, m);
        let st = if away { &nobody } else { st };
        if st.signal {
            self.busy = self.now;
        }
        if st.digital == Digital::None && st.network != 0 {
            self.under = (self.here.hears, st.network - 1);
        }
        if self.screen == Screen::Channel && (self.guest || self.guards()) {
            // A call is on the screen when no finger goes from station to station: the next press would change its channel instead.
            let called = self.now.wrapping_sub(self.hopped) >= CRACKLE && self.now.wrapping_sub(self.touched) >= GRACE;
            if if self.guest { self.calm() >= BACK } else { st.audio && called } {
                let back = self.guest;
                self.swap(self.kept.last, m);
                self.guest = !back;
            } else if !st.audio {
                self.hopped = self.now;
            }
        }
        if st.somebody() && self.screen != Screen::Talking {
            let there = if self.music() != 0 { self.kept.last } else { self.on() };
            let there = self.logged(there);
            self.heard.mark(there, self.now, ms);
            // A first step that's about hearing somebody has come true: a scan has stopped, or this is the group it's about. The voice goes on under it. Nothing else on the screen is covered by it, but for what one says to a friend.
            let scans = self.screen == Screen::Scan;
            let meant = there >> 12 == (self.goal as u32 & 15).wrapping_sub(1) && self.heard.list[0].1 & LONG >= steps::ENOUGH;
            let reads = self.screen == Screen::Extra && self.fetched == Part::Phrases.number() as u8;
            if (meant || scans && self.goal == steps::CATCHES) && (scans || reads || self.screen == Screen::Channel) {
                if scans {
                    self.take(m);
                }
                (self.came, self.extra_row) = (Screen::Channel, 0);
                self.open_extra(Part::Steps, m);
            }
        }
        let here = self.now.wrapping_sub(self.since);
        match self.screen {
            // Without the part that draws it there's no animation.
            Screen::Start if here >= start::RUN + start::STAY || st.somebody() || self.part != Part::Start => self.begin(m),
            Screen::Talking if here >= self.limit() => self.tell(Notice::TimesUp),
            // Music plays on where it finds some, and so does the weather.
            Screen::Scan if (self.here.is_music() || self.pick.group == Group::Weather) && self.heard_here(st).audio => self.take(m),
            // There it goes by what the music chip says, see `finds`.
            Screen::Scan if self.seeks() => {}
            Screen::Scan => self.scan_on(&self.heard_here(st), m),
            Screen::Channel if self.alarm => {}
            // Somebody has chosen a station with several frequencies, and nobody talks on this one. In an emergency it stays: whoever calls for help wants to hear the answer.
            Screen::Channel if self.looks && self.here.many > 1 && !st.signal && self.calm() >= QUICK && !self.kept.owner.anywhere && self.typing.so_far().is_none() => {
                self.pick = self.kept.here();
                self.go(Screen::Scan);
                self.hop(m);
            }
            Screen::Channel if self.news.is_some() && (self.light() == 0 || self.now.wrapping_sub(self.touched) < self.light() as u32 * 1_000) => self.break_news(),
            // Nothing else is going on: a look at where it is.
            Screen::Channel if !st.signal && !away && self.reading == READ && self.now.wrapping_sub(self.check) < 1 << 31 && self.kept.zip().is_some() => self.reading = 0,
            // It stays while the button is down.
            Screen::Notice if self.held => self.since = self.now,
            Screen::Notice if here >= if self.notice.offers() || matches!(self.notice, Notice::CallSign) { OFFER } else { EXPLAIN } => self.go(Screen::Channel),
            _ => {}
        }
        if let Some(n) = self.typing.wait(self.now) {
            self.typed(n, m);
        }
        // A frequency that breaks off after its megahertz is filled up with zeros. Less than that means nothing.
        if self.screen == Screen::Channel && self.digits > 0 && self.now.wrapping_sub(self.arrived) >= 2_000 {
            if self.digits >= 3 {
                self.dialed(m);
            } else {
                self.digits = 0;
            }
        }
    }

    /// Is it on the way to the next FM station? There's nothing to hear until it's there.
    pub fn seeks(&self) -> bool {
        self.screen == Screen::Scan && self.pick.group == Group::Vfo && self.here.is_music()
    }

    /// The music chip has said how strong it is here. A search goes from step to step by that, and back to the top when it's over one.
    pub fn finds<M: Memory>(&mut self, dbm: i16, m: &mut M) {
        let hz = self.here.hears;
        if !self.seeks() {
            // That's where the next one begins.
            self.hill = (dbm - SETTLED, dbm - SETTLED, hz);
            return;
        }
        let (low, mut top, mut at) = self.hill;
        let known = dbm >= STRONG && matches!(self.here.name, Name::Own(_));
        if known || dbm > top {
            (top, at) = (dbm, hz);
        }
        let high = top - low >= CLIMB;
        if known || high && top >= WORTH && top - dbm >= FALL {
            self.dial_on(at, m);
            return self.take(m);
        }
        self.hill = if high || dbm > low { (low, top, at) } else { (dbm, dbm, hz) };
        self.hop(m);
    }

    /// The station's strength and presence instead of the other channel's, if there's music. What's digital is always on that one.
    fn heard_here(&self, st: &Status) -> Status {
        if self.music() != 0 {
            Status { audio: st.music, signal: st.music, digital: Digital::None, ..*st }
        } else {
            *st
        }
    }

    fn break_news(&mut self) {
        if let Some(n) = self.news.take() {
            self.tell(n);
        }
    }

    /// The numbers of the owner's channels, or those of what's near, will mean others. Whoever was heard there is known by the frequency from now on.
    #[inline(always)]
    fn unplace<M: Memory>(&mut self, mine: bool, m: &mut M) {
        for i in 0..self.heard.list.len() {
            let what = self.heard.list[i].0;
            let p = Place::of(what as u16);
            // (`calls.rs` leaves out the weather, by its number or its frequency.)
            if what >> 16 == 0 && if mine { p.group == Group::Mine } else { p.group.is_local() } {
                if let Some(c) = self.book.at(m, p, &self.kept) {
                    self.heard.list[i].0 = c.hears;
                }
            }
        }
    }

    /// How `Heard` knows a channel: by its place, or by its frequency in hertz where the places are only for now.
    fn logged(&self, p: Place) -> u32 {
        match p.group {
            // Whether the lists know somebody there would take the memory chip half of the time.
            Group::Vfo => self.kept.vfo.hz,
            Group::Caught => self.book.caught_at(p.n),
            _ => p.key() as u32,
        }
    }

    // --- the keys ---

    /// The light on top.
    pub fn lamp(&self) -> bool {
        self.torch || self.blinks()
    }

    /// The alarm, for the light and for a loud tone. It begins with the first of the three short ones.
    pub fn blinks(&self) -> bool {
        self.alarm && SOS >> (self.now.wrapping_sub(self.since) >> 8 & 31) & 1 != 0
    }

    /// The alarm. It gives way to every voice, so it needs a channel where somebody may answer and not one that's never quiet, and a squelch that closes. And a light that's dark in between.
    fn call_for_help<M: Memory>(&mut self, first: bool, m: &mut M) {
        self.home(m);
        if first || self.here.never_quiet() {
            // Without lists it begins on the first family channel.
            self.tune(Place::FIRST, m);
            self.tune(Place { group: Group::Emergency, n: self.book.shared() }, m);
        }
        (self.alarm, self.guest, self.torch, self.open) = (true, false, false, false);
        // Nothing may come over this screen now.
        self.goal = 0;
    }

    /// Somebody is on this channel day and night.
    pub fn never_quiet(&self) -> bool {
        self.here.never_quiet()
    }

    /// The alarm is on, also between two of its sounds. For the page, which puts it into words.
    pub fn alarms(&self) -> bool {
        self.alarm
    }

    pub fn key<M: Memory>(&mut self, key: Key, press: Press, m: &mut M) {
        // Any key ends the alarm.
        let alarm = core::mem::take(&mut self.alarm);
        if key == Key::Side2 {
            if self.hides() {
                // Any key ends a hidden radio. This one gives light, too.
                self.extra_key(Go::Hash, m);
            }
            if press != Press::Tap {
                return;
            }
            self.torch = !self.torch && !alarm;
            self.taps = if self.now.wrapping_sub(self.tapped) < QUICK { self.taps + 1 } else { 1 };
            self.tapped = self.now;
            if self.taps < TAPS {
                return;
            }
            // Dark while it asks. The alarm has a light of its own.
            self.torch = false;
        }
        self.taps = 0;
        if self.screen == Screen::Talking {
            if !self.by_voice {
                // Fingers land on keys while talking.
                return;
            }
            // Nobody holds the talk button, so this finger means something. Silence, first of all.
            (self.held, self.by_voice) = (false, false);
            self.go(Screen::Channel);
        }
        self.touched = self.now;
        if self.outlook != 0 {
            // Whatever the key does, it does it to the channel on the screen.
            self.stay();
        }
        if key == Key::Side2 {
            // Nobody has to unlock the keys first, and whatever else there is to say has to wait. The question stands on the channel that the radio is on.
            if self.kept.owner.anywhere {
                return self.call_for_help(false, m);
            }
            self.home(m);
            return self.tell(Notice::Emergency);
        }
        if self.news.is_some() && self.screen == Screen::Channel {
            // The owner is looking now.
            return self.break_news();
        }
        if key == Key::Menu && matches!(self.notice(), Some(Notice::Emergency)) {
            // Until the radio is turned off.
            (self.kept.owner.anywhere, self.locked) = (true, false);
            return self.call_for_help(true, m);
        }
        if (key, press) == (Key::Star, Press::Hold) {
            self.locked = !self.locked;
            if self.locked {
                self.home(m);
            }
            return if self.locked { self.tell(Notice::Locked) } else { self.go(Screen::Channel) };
        }
        if self.locked {
            return self.tell(Notice::Locked);
        }
        if key == Key::Exit && press == Press::Hold {
            // Everything back to normal, wherever you are. The first questions count as answered.
            self.kept.set_up |= self.asking;
            (self.asking, self.open, self.kept.hands_free) = (false, false, 0);
            self.home(m);
            if self.kept.group == Group::Vfo {
                // Out of frequency mode, as with the orange key.
                self.channel_key(Key::Vfo, Press::Hold, m);
            }
            return;
        }
        if self.screen == Screen::Start {
            // Any key ends the animation, and all but the red one do their job, unless there's something to ask first: nobody has seen that yet.
            self.begin(m);
            if self.screen != Screen::Channel || key == Key::Exit {
                return;
            }
        }
        if self.screen == Screen::Notice {
            if (key, press) == (Key::Menu, Press::Tap) && self.notice.offers() {
                (self.came, self.came_row, self.row) = (Screen::Channel, 0, 0);
                return match self.notice {
                    Notice::NoTalking(Why::FamilyOff) => self.go(Screen::FamilyTalk),
                    Notice::Elsewhere => {
                        self.came = Screen::Channel;
                        self.ask_zip(4);
                    }
                    Notice::BackAgain(i) => self.around(Go::Travel(i), m),
                    _ => self.go(Screen::Licenses),
                };
            }
            // Any key ends a notice, and all but the red one still do their job.
            self.go(Screen::Channel);
            if key == Key::Exit {
                if matches!(self.notice, Notice::Elsewhere | Notice::BackAgain(_)) {
                    // The same place after all. It learns anew what that's like.
                    self.kept.areas[self.kept.place as usize % 5] = UNKNOWN;
                    self.check = self.now;
                }
                return;
            }
        }
        let stays = press == Press::Tap && (matches!(key, Key::Menu | Key::Exit) || key == Key::Star && self.stopped);
        if self.screen == Screen::Scan && self.looks && !stays {
            // That it looks through a station's channels began by itself. So every key does what it does on the channel, but for three: green and red stay on the frequency where it is, and the star leaves it out if it has
            // stopped there.
            self.home(m);
        }
        if self.screen == Screen::Channel {
            return self.channel_key(key, press, m);
        }
        if key == Key::Ab && matches!(self.screen, Screen::List | Screen::Scan) {
            return self.blue(press, m);
        }
        if press == Press::Hold && self.screen == Screen::List && !matches!(key, Key::Up | Key::Down) {
            // Held, all others do in a list what they do on the channel.
            self.home(m);
            return self.channel_key(key, press, m);
        }
        // A hidden radio is ended by any key, however long somebody holds it.
        let Some(go) = in_a_menu(key, press).or(self.hides().then_some(Go::Hash)) else { return };
        // Some keys do here what they do on the channel: a number, the lime key.
        let passes = match self.screen {
            // In the small one a number is a line.
            Screen::List => !matches!(go, Go::Up | Go::Down | Go::Hash | Go::Ok | Go::Back) && !(self.is_small() && matches!(go, Go::Digit(_))),
            Screen::Busy => !matches!(go, Go::Up | Go::Down | Go::Side | Go::Ok | Go::Back),
            Screen::Options | Screen::Settings => go == Go::Lime,
            _ => false,
        };
        if passes {
            if press == Press::Tap {
                self.home(m);
                self.channel_key(key, press, m);
            }
            return;
        }
        if self.screen.house().is_some() {
            if self.at_home(m) {
                self.extra_key(go, m);
                self.goes_on(m);
            }
            return;
        }
        match (self.screen, go) {
            (Screen::Scan, Go::Ok) => self.take(m),
            (Screen::Scan, Go::Star) if self.pick.group == Group::Emergency => {
                // Only this frequency, and not all that the station has.
                self.skip();
            }
            (Screen::Scan, Go::Up | Go::Down | Go::Star) => {
                let n = self.pick.n as usize;
                match (go, self.left_out.get_mut(n / 8)) {
                    // Not this one again, until the radio is turned off.
                    (Go::Star, Some(b)) => *b |= 1 << (n % 8),
                    (Go::Star, None) => {}
                    _ => self.up = go == Go::Up,
                }
                self.hop(m);
            }
            (Screen::Extra, go) => {
                self.extra_key(go, m);
                self.goes_on(m);
            }
            (_, Go::Back) => {
                self.looks = false;
                self.home(m);
            }
            _ => {}
        }
    }

    /// Fetches the part that this screen lives in, unless it's there already. False: it isn't to be had, and the screen says so.
    fn at_home<M: Memory>(&mut self, m: &mut M) -> bool {
        let part = match self.screen.house() {
            Some(p) => p,
            None if self.screen == Screen::Start && self.part == Part::Start => Part::Start,
            None => return true,
        };
        if self.borrow(part, m) {
            self.part = part;
            return true;
        }
        if part == Part::Start {
            // No animation, then. The radio goes on without it.
            self.part = Part::List;
        } else {
            self.tell(Notice::NoLists);
        }
        false
    }

    /// Something of the program's own wants this part, for a moment: it's fetched unless it's there. False if it can't be had, or if an app has the place.
    pub fn borrow<M: Memory>(&mut self, part: Part, m: &mut M) -> bool {
        if self.fetched == part.number() as u8 {
            return true;
        }
        if self.screen == Screen::Extra {
            return false;
        }
        self.fetched = extra::NOBODY;
        if !extra::fetch(m, part) {
            return false;
        }
        self.fetched = part.number() as u8;
        true
    }

    /// A digital voice wants the place in the working memory. It gets it unless the screen itself lives there: true if what it needs is there now. Phase 2 needs its own part (`two`).
    pub fn lends<M: Memory>(&mut self, m: &mut M, #[cfg(feature = "two")] two: bool) -> bool {
        if self.screen.house().is_some() || matches!(self.screen, Screen::Extra | Screen::Start | Screen::Cable | Screen::Talking) {
            return false;
        }
        self.fetched = extra::NOBODY;
        #[cfg(feature = "two")]
        if two {
            return extra::fetch(m, Part::Two);
        }
        extra::fetch(m, Part::Digital)
    }

    /// What a part has left for the program, because it would pull the floor from under its own feet: the next question, or another part.
    fn goes_on<M: Memory>(&mut self, m: &mut M) {
        if let Some(s) = self.done.take() {
            self.ask_after(s, m);
        }
        if let Some(p) = self.wants {
            // Whoever came from the first steps goes back there.
            let back = p == Part::List && self.goal & steps::LEADS != 0 && self.screen == Screen::Extra;
            self.open_extra(if back { Part::Steps } else { p }, m);
        }
    }

    /// Past the repeater, straight to whoever talks into it, or back again.
    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    fn hear_directly<M: Memory>(&mut self, m: &mut M) {
        let through = self.relayed();
        self.look_again(m);
        self.go(Screen::Channel);
        if through {
            (self.here.hears, self.here.wants, self.direct) = (self.here.talks, Tone::None, true);
        }
    }

    /// To the screen this one was opened from, and its line.
    fn back(&mut self) {
        self.go(self.came);
        self.row = self.came_row;
    }

    /// Home, work and the others, if there are lists that know what's there.
    fn places(&mut self) {
        self.row = self.kept.place;
        if self.book.has_lists() {
            self.go(Screen::Places);
        } else {
            self.tell(Notice::NoLists);
        }
    }

    /// The channel that was only looked at becomes the one the radio is on.
    fn take<M: Memory>(&mut self, m: &mut M) {
        let (p, sub, lists) = (self.book.real(self.pick), self.book.sub, self.screen == Screen::List);
        self.from = self.kept.vfo;
        self.home(m);
        self.tune(p, m);
        if !lists {
            // The scan was on this frequency, or the mark among the bars, and that's the one, if the station has several.
            (self.looks, self.book.sub) = (false, sub);
            self.look_again(m);
        }
        self.meant();
    }

    /// Radio sense is between two finds.
    fn wanders(&self) -> bool {
        self.screen == Screen::Scan && self.pick.group == Group::Caught && !self.stopped
    }

    fn channel_key<M: Memory>(&mut self, key: Key, press: Press, m: &mut M) {
        let (here, gmrs) = (self.kept.here(), self.kept.owner.gmrs);
        let dial = here.group == Group::Vfo;
        match (key, press) {
            (Key::Up | Key::Down, Press::Tap) if dial => {
                let hz = self.turn(key == Key::Up);
                self.dial(hz, self.usual(m), m);
            }
            (Key::Up | Key::Down, Press::Tap) => self.tune(self.book.step(here, key == Key::Up, gmrs), m),
            (Key::Up | Key::Down | Key::Hash, Press::Hold) => self.scan(key != Key::Down, m),
            (Key::Digit(d), Press::Tap) if dial => {
                self.code = if self.digits == 0 { 0 } else { self.code * 10 } + d as u32;
                self.digits += 1;
                self.arrived = self.now;
                if self.digits == 6 {
                    self.dialed(m);
                }
            }
            (Key::Digit(d), Press::Tap) => {
                if let Some(n) = self.typing.digit(d, self.book.last(here.group, gmrs), self.now) {
                    self.typed(n, m);
                }
            }
            // What's printed on the number keys in blue.
            (Key::Digit(d), Press::Hold) => self.label(d, m),
            (Key::Menu, Press::Tap | Press::Hold) => {
                self.row = 0;
                self.go(if press == Press::Tap { Screen::Options } else { Screen::Settings });
            }
            // Orange: the apps.
            (Key::Vfo, Press::Tap) => {
                self.look_again(m);
                (self.came, self.came_row, self.extra_row) = (Screen::Channel, 0, 0);
                self.open_extra(Part::List, m);
            }
            // Held: frequency mode and back.
            (Key::Vfo, _) => {
                let to = if dial {
                    Place { group: self.kept.left, n: self.kept.at[self.kept.left as usize % 11] }
                } else {
                    self.kept.left = here.group;
                    Place { group: Group::Vfo, n: 1 }
                };
                self.digits = 0;
                self.tune(if self.book.exists(to, gmrs) { to } else { Place::FIRST }, m);
            }
            // The radio chip can't see FM stations, and they have no squelch.
            (Key::Side1, _) if self.here.is_music() => {}
            (Key::Side1, Press::Tap) => {
                self.levels = [-128; BARS];
                (self.next, self.follow) = (0, true);
                // Which of a station's channels it's on, for when it comes back from there.
                self.value = self.book.sub;
                let on = if self.here.many > 1 { self.value % self.here.many } else { self.book.rank(here) - self.before() };
                self.rank = if dial { LEFT as u16 } else { on.min(self.bars() - 1) };
                self.go(Screen::Busy);
            }
            (Key::Side1, Press::Hold) => (self.open, self.guest) = (!self.open, false),
            (Key::Band, Press::Tap) => {
                let (groups, n) = self.groups();
                self.row = groups[..n].iter().position(|&g| g == here.group).unwrap_or(0) as u8;
                self.go(Screen::Groups);
            }
            (Key::Band, Press::Hold) => {
                self.came = Screen::Channel;
                self.places();
            }
            // What's near, or all channels of the group.
            (Key::Hash, Press::Tap) if !dial => {
                self.pick = here;
                self.rank = self.book.rank(here);
                self.go(Screen::List);
            }
            // The weather; again for the next station.
            (Key::Star, Press::Tap) => {
                let n = if here.group == Group::Weather && here.n < self.book.weather() { here.n + 1 } else { 1 };
                self.tune(Place { group: Group::Weather, n }, m);
                self.meant();
            }
            (Key::Ab, _) => self.blue(press, m),
            (Key::Exit, _) => {
                self.typing.stop();
                self.digits = 0;
                // Whoever hears the others directly has the repeater again.
                self.look_again(m);
                if self.leads_back() {
                    self.swap(self.kept.last, m);
                }
            }
            _ => {}
        }
    }

    /// The weather, or music: that's for a while, and the red key leads back to the channel the radio was on before.
    fn leads_back(&self) -> bool {
        self.here.never_quiet() && self.has_other()
    }

    /// The small list, the owner's favorites, is on the screen: it's a list like that of a group, only of the watch list.
    fn is_small(&self) -> bool {
        self.screen == Screen::List && self.pick.group == Group::Watch
    }

    /// Shows it. As long as nobody has chosen a line, none has a number (`on`), and the radio's own channel is heard, also after a scan.
    fn favorites<M: Memory>(&mut self, m: &mut M) {
        self.pick = Place { group: Group::Watch, n: 0 };
        self.go(Screen::List);
        // Another list may be on the screen.
        self.repaint();
        self.look_again(m);
    }

    /// The blue key: the small list, and in there its scan. Held, it puts the channel in the speaker on it, and in there it takes the marked one off.
    fn blue<M: Memory>(&mut self, press: Press, m: &mut M) {
        let small = self.is_small();
        if press == Press::Tap {
            if !small {
                self.favorites(m);
            } else if self.book.marks() > 0 {
                self.wander(true, m);
            }
        } else if self.screen != Screen::Scan || self.stopped {
            if !small && self.screen != Screen::Channel {
                // From another list or a scan: that's the channel now.
                self.take(m);
            }
            self.label(LISTS + small as u8, m);
        }
    }

    // --- frequency mode ---

    /// The frequency one step up or down, round and round what the chip can tune to.
    fn turn(&mut self, up: bool) -> u32 {
        self.digits = 0;
        let v = &self.kept.vfo;
        let step = v.by();
        // Onto the grid of the step first, then along it.
        let hz = if up { (v.hz / step + 1) * step } else { (v.hz - 1) / step * step };
        reach(hz, up)
    }

    /// Six digits are megahertz and kilohertz: 146520. Fewer are filled up with zeros.
    fn dialed<M: Memory>(&mut self, m: &mut M) {
        let whole = self.digits == 6;
        let khz = self.code * 10u32.pow(6 - self.digits as u32);
        // 462562 is 462.5625: nobody is on a frequency that ends with 2 or 7 kHz.
        let hz = khz * 1_000 + if khz % 5 == 2 { 500 } else { 0 };
        // 885 is 88.5.
        let hz = if !whole && is_music(hz / 10) { hz / 10 } else { hz };
        self.digits = 0;
        self.code = 0;
        if tunes(hz) {
            self.dial(hz, self.kept.vfo, m);
        }
    }

    /// Frequency mode, and there to this frequency.
    #[inline(always)]
    fn to_frequency<M: Memory>(&mut self, hz: u32, m: &mut M) {
        if self.kept.group != Group::Vfo {
            self.kept.left = self.kept.group;
        }
        self.tune(Place { group: Group::Vfo, n: 1 }, m);
        if hz != self.kept.vfo.hz {
            self.dial(hz, self.kept.vfo, m);
        }
        self.meant();
    }

    /// What usually goes with the frequency that frequency mode is on.
    fn usual<M: Memory>(&self, m: &mut M) -> Vfo {
        self.book.usual(m, self.kept.vfo.hz, Tone::None)
    }

    /// Goes to a frequency and fills in what usually goes with it: the repeater's own shift and tone if the lists know it. `usual` is what went with the one before. Whatever was different there, somebody
    /// has set by hand: shift, tone and width, each for itself. That goes along, and only gives way to a repeater that the lists know, unless it was set for that very frequency.
    fn dial<M: Memory>(&mut self, hz: u32, usual: Vfo, m: &mut M) {
        let was = self.kept.vfo;
        let mut v = self.book.usual(m, hz, Tone::None);
        if v.step != 0 || hz == was.hz {
            // Outside of the ham bands a shift means nothing, and isn't on the screen.
            if was.shift != usual.shift && rules::usual_shift(was.hz) != 0 {
                v.shift = was.shift;
            }
            if was.tone != usual.tone {
                v.tone = was.tone;
            }
            if was.wide != usual.wide {
                v.wide = was.wide;
            }
        }
        (v.power, v.step) = (was.power.min(Power::High), was.step);
        self.kept.vfo = v;
        self.look_again(m);
    }

    /// The next step of a scan. What has been set by hand comes back behind a repeater that was on the way.
    fn dial_on<M: Memory>(&mut self, hz: u32, m: &mut M) {
        self.kept.vfo = self.from;
        self.dial(hz, self.usual(m), m);
    }

    /// Hold a number: the setting printed on it in blue. Where that is, the settings know.
    fn label<M: Memory>(&mut self, d: u8, m: &mut M) {
        (self.came, self.came_row) = (Screen::Channel, 0);
        if d == 0 {
            self.value = self.kept.squelch as u16;
            return self.go(Screen::Squelch);
        }
        self.go(if matches!(d, 1 | 2 | 5 | 7) { Screen::Options } else { Screen::Settings });
        if self.at_home(m) {
            self.extra_key(Go::Label(d), m);
            self.goes_on(m);
        }
    }

    // --- scanning ---

    fn scan<M: Memory>(&mut self, up: bool, m: &mut M) {
        self.pick = self.kept.here();
        self.wander(up, m);
    }

    fn wander<M: Memory>(&mut self, up: bool, m: &mut M) {
        if core::mem::replace(&mut self.left_in, self.pick.group) != self.pick.group {
            self.left_out = [0; OUT];
        }
        self.from = self.kept.vfo;
        (self.open, self.direct, self.looks) = (false, false, false);
        // What's scanned now may be another group, so how many channels the last station had doesn't count any more.
        self.here.many = 0;
        self.go(Screen::Scan);
        self.up = up;
        self.hop(m);
    }

    /// To the next channel that's worth a stop.
    fn hop<M: Memory>(&mut self, m: &mut M) {
        if self.pick.group == Group::Caught {
            // Among its finds it would only find those. So it goes looking for others.
            self.pick.n = 0;
            self.rover.leave();
            self.passing();
        } else if self.pick.group == Group::Vfo {
            // Within its band, or it would take a day.
            let at = (self.kept.vfo.hz / TENTH) as u16;
            let (low, high) = SCANS.iter().find(|&&(low, high)| (low..high).contains(&at)).map_or((LOWEST, HIGHEST), |&(low, high)| (low as u32 * TENTH, high as u32 * TENTH));
            let mut hz = self.turn(self.up);
            if !(low..high).contains(&hz) {
                hz = if self.up { low } else { reach(high - self.kept.vfo.by(), false) };
            }
            if is_music(hz) && hz / TENTH % 2 == 0 && self.kept.zip().is_some() {
                // American stations are on the odd tenths only. What seems to be one on the others is a clock in the radio or in a computer beside it.
                hz = if self.up { hz + TENTH } else { hz - TENTH };
            }
            self.dial_on(hz, m);
        } else if self.looks || self.book.sub + 1 < self.here.many {
            // The next frequency of the same station, round and round if it's only about that one.
            self.book.sub = self.book.sub.wrapping_add(1);
        } else {
            self.book.sub = 0;
            for _ in 0..self.book.count(self.pick.group, self.kept.owner.gmrs) {
                self.pick = self.book.step(self.pick, self.up, self.kept.owner.gmrs);
                let n = self.pick.n as usize;
                // Repeater channels sound the same as 15 to 22.
                let twice = self.pick.group == Group::Family && n > family::CHANNELS as usize;
                let out = self.left_out.get(n / 8).is_some_and(|b| b >> (n % 8) & 1 != 0);
                if !twice && !out && self.book.at(m, self.pick, &self.kept).is_some_and(|c| (c.scan || self.pick.group == Group::Watch) && (!c.never_quiet() || matches!(self.pick.group, Group::Weather | Group::Music))) {
                    break;
                }
            }
        }
        self.look_here(m);
        self.hopped = self.now;
        self.stopped = false;
    }

    /// Police and fire: how strong it usually is when nobody talks, in this part of the dial, in dBm, until now. Beside a computer that can be more than a voice from far away elsewhere, and then the scan would stop everywhere.
    /// A look that's weaker counts for half, a stronger one for a quarter and 4 dB at most: a voice isn't noise, nor is a signal that the radio can't open, and whoever comes right after it should be heard, too.
    /// The bars and the short texts use the same place for something else, so it may begin with anything, and learns it anew within some rounds.
    fn learn(&mut self, dbm: i16) -> i16 {
        let l = &mut self.levels[(self.here.hears / 20_000_000) as usize % BARS];
        let was = (*l).clamp(-128, -40);
        *l = was + (dbm - was >> if dbm < was { 1 } else { 2 }).min(4);
        was
    }

    /// Police and fire: nothing to listen to on this frequency.
    fn skip(&mut self) {
        self.skips[self.skipped as usize % SKIPS] = self.here.hears;
        self.skipped = self.skipped.wrapping_add(1);
        (self.sure, self.stopped) = (true, false);
    }

    /// While it wanders, the screen has the megahertz it's at.
    fn passing(&mut self) {
        self.here = Channel::plain(self.rover.hz / 1_000_000 * 1_000_000, true);
    }

    fn scan_on<M: Memory>(&mut self, st: &Status, m: &mut M) {
        if self.music() == 0 && self.naps() || self.outlook != 0 {
            // Asleep, or at the weather station for a moment. Whoever's turn it is has all of it afterwards. While it looks for music the receiver rests, too, if it has no channel to guard: that isn't a nap.
            (self.hopped, self.sure) = (self.now, false);
            return;
        }
        let here = self.now.wrapping_sub(self.hopped);
        if self.wanders() {
            match self.rover.found() {
                Some((hz, tone)) => {
                    let v = self.book.usual(m, hz, tone);
                    self.pick.n = self.book.catch(v);
                    self.look_again(m);
                    (self.stopped, self.sure, self.hopped, self.since) = (true, false, self.now, self.now);
                }
                None => self.passing(),
            }
            return;
        }
        if self.pick.group == Group::Caught {
            self.sure |= st.somebody();
            if !self.sure && here >= SURE {
                // Something of the radio's own, or of a computer nearby.
                self.book.drop_newest();
                // The last one stands in its place now. Perhaps that's where the radio was before the scan.
                let own = &mut self.kept.at[Group::Caught as usize];
                if *own > self.book.last(Group::Caught, false) {
                    *own = self.pick.n;
                }
                return self.hop(m);
            }
            if self.now.wrapping_sub(self.since) >= ENOUGH {
                return self.hop(m);
            }
        }
        if st.audio {
            self.stopped = true;
            self.hopped = self.now;
        } else if here >= self.waits(st, if self.music() != 0 { MUSIC_HOP } else if st.signal { TONE_WAIT } else { HOP }) {
            if self.pick.group == Group::Emergency {
                // On to the next ones, by how strong they are (`probe`). Never again to what says itself that there's only data.
                if st.digital == Digital::Data {
                    self.skip();
                }
                self.sure = true;
            } else {
                self.hop(m);
            }
        }
    }

    // --- the busy view ---

    /// How many bars: the channels of the group, those of the station if it has several, or the frequencies around the one dialed. A long group has several screens full of them.
    fn bars(&self) -> u16 {
        match self.kept.group {
            Group::Vfo => 2 * LEFT as u16 + 1,
            Group::Family => family::CHANNELS as u16,
            _ if self.here.many > 1 => self.here.many.min(BARS as u16),
            g => (self.book.count(g, self.kept.owner.gmrs) - self.before()).min(BARS as u16),
        }
    }

    /// How many channels of the group come before the first bar.
    fn before(&self) -> u16 {
        let rank = self.book.rank(self.kept.here());
        rank - rank % BARS as u16
    }

    /// The place that belongs to a bar.
    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    fn behind(&self, i: u16) -> Option<Place> {
        if self.here.many > 1 {
            return Some(self.kept.here());
        }
        self.book.nth(self.kept.group, i + self.before(), self.kept.owner.gmrs)
    }

    /// The channel of a bar.
    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    fn bar<M: Memory>(&mut self, i: u16, m: &mut M) -> Option<Channel> {
        if self.kept.group == Group::Vfo {
            let v = &self.kept.vfo;
            let step = v.by();
            // Beside a gap in what the chip can tune to, and at either end, the last frequency before it.
            return Some(Channel::plain(reach((v.hz + i as u32 * step).saturating_sub(LEFT * step).max(LOWEST), false), v.wide));
        }
        self.book.sub = if self.here.many > 1 { i } else { 0 };
        self.book.at(m, self.behind(i)?, &self.kept)
    }

    /// A number is typed to its end.
    fn typed<M: Memory>(&mut self, n: u16, m: &mut M) {
        match self.screen {
            Screen::Channel => {
                let p = Place { n, ..self.kept.here() };
                if self.book.exists(p, self.kept.owner.gmrs) {
                    self.tune(p, m);
                    self.meant();
                }
            }
            Screen::Tone => self.value = codes::typed(n).unwrap_or(self.value),
            Screen::Code | Screen::Squelch => self.value = n,
            _ => {}
        }
    }

    /// The groups the owner wants to see.
    fn groups(&self) -> ([Group; 10], usize) {
        let mut out = Group::ALL;
        let mut n = 0;
        for g in Group::ALL {
            if self.kept.uses.has(g) {
                out[n] = g;
                n += 1;
            }
        }
        (out, n)
    }

    /// Opens a group on the channel it was left on. "Mine" opens at the top, if there's a watch list.
    fn enter<M: Memory>(&mut self, group: Group, m: &mut M) {
        if group == Group::Mine && self.book.mine() == 0 {
            return self.tell(Notice::Empty);
        }
        if matches!(group, Group::Music | Group::Emergency) && self.book.last(group, false) == 0 {
            // They come with a ZIP code, or at least with the lists.
            return self.channel_key(Key::Band, Press::Hold, m);
        }
        if group == Group::Caught && self.book.count(group, false) == 0 {
            // Nothing yet: it goes and looks.
            self.pick = Place { group, n: 0 };
            return self.wander(true, m);
        }
        let mut p = Place { group, n: self.kept.at[group as usize] };
        if group == Group::Mine && self.book.marks() > 0 {
            // Those begin with the watch list, and whoever goes there sees that first.
            p.n = self.book.mark(0);
        }
        if !self.book.exists(p, self.kept.owner.gmrs) {
            p = self.book.step(p, true, self.kept.owner.gmrs);
        }
        self.go(Screen::Channel);
        self.tune(p, m);
        if group == Group::Mine {
            // All of them, the watch list first. The one that's in the speaker is marked.
            self.channel_key(Key::Hash, Press::Tap, m);
        }
    }

    /// There's a repeater on this channel: it talks on another frequency than it hears.
    fn relayed(&self) -> bool {
        self.here.talks != 0 && self.here.talks != self.here.hears
    }

    /// The number on the screen is chosen, if there's one.
    fn keep<M: Memory>(&mut self, m: &mut M) {
        if let Some(n) = self.typing.so_far() {
            self.typed(n, m);
            self.typing.stop();
        }
        let n = self.value;
        match self.screen {
            Screen::Code => self.kept.codes[self.kept.at[0] as usize - 1] = n as u8,
            Screen::Squelch => self.kept.squelch = n as u8,
            Screen::Tone => self.kept.vfo.tone = n,
            _ => return,
        }
        self.look_again(m);
    }

    // --- the first questions, and places ---

    /// After the animation.
    fn begin<M: Memory>(&mut self, m: &mut M) {
        self.asking = !self.kept.set_up;
        self.row = 0;
        self.go(if self.asking { Screen::Uses } else { Screen::Channel });
        if self.asking {
            self.ask_language(m);
        } else if self.wants.is_some() {
            // A ham who has never been asked for the call sign: this version is newer than the settings.
            self.ask_call(m);
        }
    }

    /// Asks for the call sign. On the way to the first channel, or in the settings.
    fn ask_call<M: Memory>(&mut self, m: &mut M) {
        self.value = asks::CALL;
        self.open_extra(Part::Asks, m);
    }

    /// The very first question: somebody has to be able to read the others. Only if there's more than English.
    fn ask_language<M: Memory>(&mut self, m: &mut M) {
        if self.languages > 0 {
            self.open_extra(Part::Tongues, m);
        }
    }

    /// What it's for, where you are, what's there, which licenses. Only what matters for what it's for.
    fn ask_after<M: Memory>(&mut self, done: Screen, m: &mut M) {
        let u = self.kept.uses;
        if done == Screen::Uses && self.book.has_lists() {
            return self.ask_zip(self.kept.place);
        }
        if done == Screen::Zip && self.kept.zip().is_some() {
            return self.go(Screen::Found);
        }
        if !matches!(done, Screen::Licenses | Screen::Extra) && (u.family || u.ham) {
            self.row = !u.family as u8;
            return self.go(Screen::Licenses);
        }
        if done == Screen::Licenses && self.kept.owner.ham {
            self.ask_call(m);
            if self.screen == Screen::Extra {
                return;
            }
            // Without the part that asks it there's no such question.
        }
        self.asking = false;
        self.kept.set_up = true;
        self.go(Screen::Channel);
        self.enter(self.groups().0[0], m);
        self.meant();
    }

    /// Asks for the ZIP code of a place, beginning with the one it has.
    fn ask_zip(&mut self, slot: u8) {
        self.go(Screen::Zip);
        self.slot = slot % 5;
        self.code = self.kept.zips[self.slot as usize];
        self.digits = if self.code == 0 { 0 } else { 5 };
        self.zip = None;
    }

    // --- moving about ---

    fn go(&mut self, s: Screen) {
        if self.screen == Screen::Scan {
            // Frequency mode is as it was before, unless somebody has taken what the scan has found (`take`).
            self.kept.vfo = self.from;
        }
        if self.screen == Screen::Busy {
            self.book.sub = self.value;
        }
        if s != self.screen {
            // Even if it's the one that is still on the display, from a moment ago: it may show something else now.
            self.shown = draw::Shown::NOTHING;
        }
        self.screen = s;
        // The talk button, the lock or the weather can end the first questions in the middle.
        self.asking &= s != Screen::Channel;
        self.since = self.now;
        self.texting = false;
        self.reading = READ;
        self.stay();
        // Half a number typed on one screen means nothing on the next.
        self.typing.stop();
        self.digits = 0;
    }

    fn tell(&mut self, n: Notice) {
        self.shown = draw::Shown::NOTHING;
        self.notice = n;
        self.go(Screen::Notice);
    }

    /// What the radio is explaining, if it is.
    pub fn notice(&self) -> Option<Notice> {
        (self.screen == Screen::Notice).then_some(self.notice)
    }

    /// Back to the channel, whatever was going on.
    fn home<M: Memory>(&mut self, m: &mut M) {
        self.typing.stop();
        self.go(Screen::Channel);
        self.look_again(m);
    }

    fn tune<M: Memory>(&mut self, p: Place, m: &mut M) {
        self.typing.stop();
        let was = self.kept.here();
        (self.looks, self.book.sub) = (true, 0);
        let Some(c) = self.book.at(m, p, &self.kept) else { return };
        let stayed = self.now.wrapping_sub(self.arrived) >= STAYED;
        if p != was {
            // From one music station to the next, calls still come in on the same channel. And from the weather, too, the red key leads back to the last one that wasn't like that.
            if stayed && !(self.here.never_quiet() && c.never_quiet()) {
                self.kept.last = was;
            }
            self.arrived = self.now;
            self.kept.group = p.group;
            if let Some(at) = self.kept.at.get_mut(p.group as usize) {
                *at = p.n;
            }
            // Whoever chooses a weather station means that one.
            self.astray &= p.group != Group::Weather;
        }
        if p.group != Group::Vfo {
            self.mends = 0;
        }
        self.here = c;
        (self.guest, self.direct) = (false, false);
        self.stay();
        self.look_there(m);
    }

    fn look_there<M: Memory>(&mut self, m: &mut M) {
        if let Some(c) = self.book.at(m, self.kept.last, &self.kept) {
            self.there = c;
        }
    }

    /// This channel is one to come back to.
    fn meant(&mut self) {
        self.arrived = self.now.wrapping_sub(STAYED);
    }

    /// Something about the channel has changed, or it's another one now.
    fn look_again<M: Memory>(&mut self, m: &mut M) {
        self.look_here(m);
        self.look_there(m);
    }

    fn look_here<M: Memory>(&mut self, m: &mut M) {
        if let Some(c) = self.book.at(m, self.on(), &self.kept) {
            (self.here, self.direct) = (c, false);
        }
    }

    /// The code of the family channel the radio is on.
    fn privacy_code(&self) -> u8 {
        self.kept.codes[self.kept.at[0] as usize - 1]
    }
}

impl Notice {
    /// Something the green key does about it.
    fn offers(self) -> bool {
        self.green().is_some()
    }

    fn green(self) -> Option<Word> {
        match self {
            Notice::NoTalking(Why::FamilyOff) => Some(Word::KeySwitchOn),
            Notice::NoTalking(Why::NeedsGmrs | Why::NeedsHam) => Some(Word::KeyLicense),
            Notice::Elsewhere => Some(Word::KeyNewZip),
            Notice::BackAgain(_) => Some(Word::KeyGo),
            Notice::Emergency => Some(Word::KeyStart),
            _ => None,
        }
    }

    /// The title and the two lines under it, by their numbers: a word of the program, or one from the memory chip (`there`).
    fn says(self) -> [u8; 3] {
        match self {
            Notice::NoTalking(why) => {
                let (a, b) = match why {
                    Why::FamilyOff => (Word::WhyFamily as u8, Word::CanListen as u8),
                    Why::NeedsGmrs => (Word::GmrsNeeds as u8, Word::GmrsLicense as u8),
                    Why::NeedsHam => (Word::HamNeeds as u8, Word::HamLicense as u8),
                    Why::OnlyListening(what) => (
                        match what {
                            Use::Aircraft => Word::WhyAircraft as u8,
                            Use::Weather => Word::WhyWeather as u8,
                            Use::Boats => Word::WhyBoats as u8,
                            Use::Trains => Word::WhyTrains as u8,
                            Use::Music => Word::WhyMusic as u8,
                            Use::Other => Word::WhyOther as u8,
                            Use::Family | Use::GmrsRepeater | Use::Ham => Word::WhyLocked as u8,
                        },
                        Word::CanListen as u8,
                    ),
                };
                [Word::TalkOff as u8, a, b]
            }
            Notice::TimesUp => [Word::TimesUp as u8, Word::TimesUp1 as u8, Word::TimesUp2 as u8],
            Notice::Flat => [Word::Flat as u8, Word::Flat1 as u8, Word::CanListen as u8],
            Notice::NoPowerTable => [Word::NoTable as u8, Word::NoTable1 as u8, Word::CanListen as u8],
            Notice::Empty => [const { there(Say::Empty) }, const { there(Say::Empty1) }, const { there(Say::Empty2) }],
            Notice::NoLists => [Word::NoLists as u8, Word::NoLists1 as u8, Word::NoLists2 as u8],
            Notice::Locked => [Word::Locked as u8, Word::Locked1 as u8, Word::Locked2 as u8],
            Notice::Kept(_) => [const { there(Say::Kept_) }, const { there(Say::Kept1) }, Word::Blank as u8],
            Notice::Full => [const { there(Say::Full) }, const { there(Say::Full1) }, Word::Blank as u8],
            Notice::Elsewhere => [const { there(Say::Elsewhere) }, const { there(Say::Elsewhere1) }, const { there(Say::Elsewhere2) }],
            Notice::BackAgain(i) => [const { there(Say::BackAgain) }, PLACES[i as usize % 5] as u8, Word::Blank as u8],
            Notice::Watched(_) => [const { there(Say::Watched) }, const { there(Say::Watched1) }, const { there(Say::Watched2) }],
            Notice::Storm => [Word::SetStorm as u8, Word::Storm1 as u8, Word::Storm2 as u8],
            Notice::Loud => [const { there(Say::Strong) }, const { there(Say::Strong1) }, const { there(Say::Strong2) }],
            Notice::Emergency => [Word::Help as u8, Word::Help1 as u8, Word::Help2 as u8],
            Notice::NotHere => [const { there(Say::NotHere) }, const { there(Say::NotHere1) }, const { there(Say::NotHere2) }],
            Notice::CallSign => [const { there(Say::SayCall) }, const { there(Say::SayCall1) }, const { there(Say::SayCall2) }],
        }
    }
}
