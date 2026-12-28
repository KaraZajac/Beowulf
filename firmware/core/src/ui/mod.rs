//! What the radio shows, and what its keys do.
//!
//! The hardware tells `Ui` about keys, time and signals. `tuning()` says what the radio should listen to, `permit()` whether it may
//! transmit right now, and `draw()` paints what has changed. So the screen can't show one channel while the radio is on another.
//!
//! This file is the radio's behaviour, `draw.rs` its looks.

mod draw;
pub mod extras;
// The extras themselves.
mod asks;
mod band;
mod calls;
mod edit;
pub mod finder;
pub mod keying;
mod matching;
mod quiet;
mod quiz;
mod share;
mod sideband;
pub mod texts;
mod typist;
#[cfg(test)]
mod tests;

use crate::channels::{loud, self, Book, Channel, Group, Name, Place};
use crate::codes::{self, Tone, CODES, SORTED};
use crate::copying::{Answer, Probe};
use crate::extra::{self, Part};
use crate::family;
use crate::letters;
use crate::kept::{Kept, Vfo, HIGHEST, LIGHT, LIMITS, LOWEST, SQUELCH, STEPS};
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
    /// There's no second channel to watch yet.
    OnlyOne,
    /// The weather station has sent its alarm.
    Storm,
    /// From now on the radio is stronger on this channel than the rules allow, because the owner says so.
    Loud,
    /// Is this really an emergency?
    Emergency,
    /// Ten minutes of talking are over.
    CallSign,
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
    Extras,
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
    Limit,
    Saver,
    Voice,
    Storm,
    Both,
    Direct,
    Language,
    Call,
    Questions,
    About,
}
const ROWS: usize = 12;

/// From here on the screen counts down, in seconds.
const LAST: u32 = 10;
/// How long a notice stays, and one with something to press.
const EXPLAIN: u32 = 2_500;
const OFFER: u32 = 6_000;
/// The blue key goes back to a channel that was typed, talked on or listened to for this long, not to one only turned past.
const STAYED: u32 = 3_000;

/// A scan stays on a channel this long. On Kara's radios it takes 60 to 80 ms until a voice is certain, the way there included.
const HOP: u32 = 100;
/// The music chip takes its time to tune, and it's asked only eight times a second.
const MUSIC_HOP: u32 = 300;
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
/// Watching two channels: how long to wait for the right code when somebody is there. Not longer, because the other one goes unheard in the meantime.
const CODE_WAIT: u32 = 300;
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
const ALARM: u32 = 1_100;
/// Touch tones: one lasts at least so long, and after it there's silence for so long. Some repeaters don't understand quicker ones.
const TOUCH: u32 = 100;
const GAP: u32 = 60;
/// The alarm, SOS: three short, three long, three short, and a pause. A bit is a quarter of a second, the last one comes first.
const SOS: u32 = 0b0_0000_1010_1000_1110_1110_1110_0010_101;
/// So many taps on the light's key are a call for help, if each comes so soon after the last one. One key that's held could be a pocket (Kara, 2026-12-27).
const TAPS: u8 = 5;
const QUICK: u32 = 700;
/// So often a ham says their call sign, and the reminder comes a little earlier.
const TEN: u32 = 600_000;
const EARLY: u32 = 30_000;
/// The most bars of the busy view, and in frequency mode how many of them are left of the middle.
const BARS: usize = 50;
const LEFT: u32 = 24;
/// Where a scan in frequency mode stays, in megahertz.
const SCANS: [(u16, u16); 6] = [(87, 108), (108, 137), (137, 174), (200, 260), (350, 390), (400, 520)];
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
    /// Which extra is open, and which one that wants to have opened in its place.
    part: Part,
    /// The first questions are being asked.
    asking: bool,
    wants: Option<Part>,
    /// The next bar of the busy view.
    next: u8,
    /// A short text wants out, or a receipt for one: the transmitter goes on for it like for a voice.
    texting: bool,
    /// Where it is: the weather channel it's reading. `check` is when to read them again.
    reading: u8,
    /// The scan has stopped on somebody, or watching two stays with this one for a moment.
    stopped: bool,
    /// The radio listens to the other channel right now, because it watches both.
    other: bool,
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
    /// The line of the list of extras that leads to the one that's open.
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
    /// The scan, and watching two: since when it has been quiet or on this channel.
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
    pub kept: Kept,
    /// The words on the screen.
    lang: Lang,
    book: Book,
    /// The channel the radio is on: the one at `on()`. And the one the blue key goes to.
    here: Channel,
    there: Channel,
    /// What the notice says, if that's the screen.
    notice: Notice,
    /// The chosen channel of the list.
    pick: Place,
    /// What the lists say to the ZIP code that was typed.
    zip: Option<Zip>,
    /// Radio sense, and the search for another radio's channel.
    rover: Rover,
    /// What the extra that's open remembers.
    rooms: extras::Rooms,
    /// What to tell the owner as soon as they look at the radio.
    news: Option<Notice>,
    /// The busy view: how strong each channel is, in dBm.
    levels: [i16; BARS],
    typing: Typing,
    spoke: u32,
    talked: u32,
    /// How frequency mode was set when the scan began.
    from: Vfo,
    /// The storm alert: when it last looked, and whether nobody was at the station that was on last, so that it watches the nearest one.
    looked_out: u32,
    astray: bool,
    shown: draw::Shown,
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
            other: false,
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
            looked_out: 0,
            astray: false,
            outlook: 0,
            rover: Rover::NEW,
            rooms: extras::Rooms::NEW,
            part: Part::List,
            wants: None,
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
            now: 0,
            since: 0,
            arrived: 0,
            typing: Typing::NONE,
            held: false,
            heard: Heard { list: [(0, 0); 32], spent: 0 },
            shown: draw::Shown::NOTHING,
        }
    }

    /// And the second half.
    pub fn wake<M: Memory>(&mut self, m: &mut M) {
        if extra::fetch(m, Part::Start) {
            self.part = Part::Start;
            self.extra_open(m);
        }
        self.book.open(m);
        let mut p = self.kept.here();
        let gmrs = self.kept.owner.gmrs;
        if p.group.is_local() {
            self.look_around(m);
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
            self.look_around(m);
        }
        // Now it knows what's near, and what it's called.
        self.look_again(m);
    }

    fn look_around<M: Memory>(&mut self, m: &mut M) {
        self.looked = true;
        if let Some(z) = self.kept.zip().and_then(|code| self.book.zip(m, code)) {
            self.book.go_to(m, z.spot);
        }
    }

    /// The place of the channel in the speaker.
    fn on(&self) -> Place {
        if matches!(self.screen, Screen::List | Screen::Scan) {
            self.pick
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
            self.wanted(if self.other { &self.there } else { &self.here })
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

    fn wanted(&self, c: &Channel) -> Tuning {
        // At 0 the squelch never closes, and everybody is heard. That's no use to whatever has to know when it's quiet.
        let closes = self.alarm || self.screen == Screen::Scan || self.music() != 0 || self.guest || self.kept.both || self.kept.hands_free > 0;
        let level = self.kept.squelch.max(closes as u8);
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
            Screen::Scan if self.wanders() => self.rover.probe(),
            Screen::Channel if self.reading < READ => {
                Some(Probe::Level(Tuning { hears: channels::weather(self.reading), wide: true, am: false, tone: Tone::None, squelch: 1 }))
            }
            Screen::Busy => {
                let i = self.next as u16;
                let c = self.bar(i, m)?;
                Some(Probe::Level(Tuning { hears: c.hears, wide: c.wide, am: c.am, tone: Tone::None, squelch: 1 }))
            }
            _ => None,
        }
    }

    /// The answer, and the milliseconds since the last one.
    pub fn answer(&mut self, a: Answer, ms: u32) {
        // Whoever asked had the receiver, so it wasn't at the weather station, and nobody can say who's there.
        self.outlook = 0;
        match (self.screen, a) {
            (Screen::Extra, a) => self.extra_answer(a, ms),
            (Screen::Scan, a) => self.rover.hear(a, ms, self.book.finds()),
            (Screen::Channel, Answer::Level(dbm)) if self.reading < READ => {
                self.levels[self.reading as usize] = dbm;
                self.reading += 1;
                if self.reading == READ {
                    self.whereabouts();
                }
            }
            (Screen::Busy, Answer::Level(dbm)) => {
                let bars = self.bars();
                self.levels[self.next as usize % BARS] = dbm;
                self.next = (self.next + 1) % bars as u8;
                if self.follow && self.next == 0 {
                    // The mark goes to the strongest, if there's somebody at all.
                    let (i, dbm) = self.levels[..bars as usize].iter().enumerate().max_by_key(|l| *l.1).map_or((0, -128), |(i, &l)| (i, l));
                    if dbm > SOMEBODY {
                        self.rank = i as u16;
                    }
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

    /// The receiver only waits for somebody, and has time for something else. In an extra, too: those that have it for themselves ask for it in every round, and short texts need it all the time.
    fn idle(&self) -> bool {
        !matches!(self.screen, Screen::Start | Screen::Scan | Screen::Busy | Screen::Talking | Screen::Cable) && !self.texts() && self.reading == READ && !self.alarm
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
        // Two channels get a turn each, the first one with the time it takes to wake up.
        let round = NAP + if self.both() { 2 * HOP + 20 } else { AWAKE };
        self.saves() && (self.calm() - CALM) % round < NAP
    }

    /// Two channels in turn, unless one of them is never quiet.
    fn both(&self) -> bool {
        self.kept.both && !self.alarm && self.screen == Screen::Channel && self.has_other() && !self.here.never_quiet() && !self.there.never_quiet()
    }

    /// Is there another channel the blue key goes to?
    fn has_other(&self) -> bool {
        self.kept.last != self.kept.here() && self.book.exists(self.kept.last, self.kept.owner.gmrs)
    }

    /// Whoever talks first on one of the two gets the screen, and the talk button answers there.
    fn watch<M: Memory>(&mut self, st: &Status, m: &mut M) {
        if self.naps() {
            // Awake again, it begins with this one.
            (self.other, self.stopped, self.hopped) = (false, false, self.now);
        } else if st.audio {
            if self.other {
                self.swap(m);
            }
            self.stay();
        } else if self.now.wrapping_sub(self.hopped) >= if self.stopped { GRACE } else if st.signal { CODE_WAIT } else { HOP } {
            (self.other, self.stopped, self.hopped) = (!self.other, false, self.now);
        }
    }

    /// To the channel the blue key goes to. Both are worth coming back to.
    fn swap<M: Memory>(&mut self, m: &mut M) {
        self.meant();
        self.tune(self.kept.last, m);
        self.meant();
    }

    /// Watching two, it stays with this one for a moment: somebody may answer.
    fn stay(&mut self) {
        (self.other, self.stopped, self.hopped, self.outlook) = (false, true, self.now, 0);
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
            (self.by_voice, self.loud, self.spoke) = (true, 0, self.now);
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
                self.go(Screen::Channel);
                self.remind(m);
            }
            return;
        }
        if self.wanders() {
            // It isn't on any channel. The button leads back to the one it was on, and works there the next time.
            return self.home(m);
        }
        // A number being tried out counts as chosen, and so does a channel of the list.
        self.keep(m);
        if matches!(self.screen, Screen::List | Screen::Scan) {
            self.take(m);
        }
        self.typing.stop();
        if self.music() != 0 && self.has_other() {
            // Nobody talks to a music station.
            self.swap(m);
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
        if self.both() && !away {
            self.watch(st, m);
        } else {
            self.other = false;
        }
        if self.screen == Screen::Channel && (self.guest || self.guards()) {
            // A call is on the screen when no finger goes from station to station: the next press would change its channel instead.
            let called = self.now.wrapping_sub(self.hopped) >= CRACKLE && self.now.wrapping_sub(self.touched) >= GRACE;
            if if self.guest { self.calm() >= BACK } else { st.audio && called } {
                let back = self.guest;
                self.swap(m);
                self.guest = !back;
            } else if !st.audio {
                self.hopped = self.now;
            }
        }
        if st.somebody() && self.screen != Screen::Talking {
            let there = if self.music() != 0 { self.kept.last } else { self.on() };
            let there = self.logged(there);
            self.heard.mark(there, self.now, ms);
        }
        let here = self.now.wrapping_sub(self.since);
        match self.screen {
            // Without the part that draws it there's no animation.
            Screen::Start if here >= start::RUN + start::STAY || st.somebody() || self.part != Part::Start => self.begin(m),
            Screen::Talking if here >= self.limit() => self.tell(Notice::TimesUp),
            // Music plays on where it finds some, and so does the weather.
            Screen::Scan if (self.here.is_music() || self.pick.group == Group::Weather) && self.heard_here(st).audio => self.take(m),
            Screen::Scan => self.scan_on(&self.heard_here(st), m),
            Screen::Channel if self.alarm => {}
            Screen::Channel if self.news.is_some() && (self.light() == 0 || self.now.wrapping_sub(self.touched) < self.light() as u32 * 1_000) => self.break_news(),
            // Nothing else is going on: a look at where it is.
            Screen::Channel if !st.signal && !away && self.reading == READ && self.now.wrapping_sub(self.check) < 1 << 31 && self.kept.zip().is_some() => self.reading = 0,
            // It stays while the button is down.
            Screen::Notice if self.held => self.since = self.now,
            Screen::Notice if here >= if self.notice.offers() || self.notice == Notice::CallSign { OFFER } else { EXPLAIN } => self.go(Screen::Channel),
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

    /// The station's strength and presence instead of the other channel's, if there's music.
    fn heard_here(&self, st: &Status) -> Status {
        if self.music() != 0 {
            Status { audio: st.music, signal: st.music, ..*st }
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
    #[inline(never)]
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
            self.tune(Place { group: Group::Emergency, n: 1 }, m);
        }
        (self.alarm, self.guest, self.torch, self.open) = (true, false, false, false);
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
        if self.other || self.outlook != 0 {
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
        if key == Key::Menu && self.notice() == Some(Notice::Emergency) {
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
            (self.asking, self.open, self.kept.both, self.kept.hands_free) = (false, false, false, 0);
            self.home(m);
            if self.kept.group == Group::Vfo {
                // Out of frequency mode, as with the orange key.
                self.channel_key(Key::Vfo, Press::Tap, m);
            }
            return;
        }
        if self.screen == Screen::Start {
            // Any key ends the animation, and does its job unless there's something to ask first: nobody has seen that yet.
            self.begin(m);
            if self.screen != Screen::Channel {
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
                        self.ask_zip(4, m);
                    }
                    Notice::BackAgain(i) => self.travel(i, m),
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
        if self.screen == Screen::Channel {
            return self.channel_key(key, press, m);
        }
        // A hidden radio is ended by any key, however long somebody holds it.
        let Some(go) = in_a_menu(key, press).or(self.hides().then_some(Go::Hash)) else { return };
        // In lists the arrows move the mark.
        let lines = self.lines();
        let by = match go {
            Go::Up => lines.wrapping_sub(1),
            Go::Down => 1,
            _ => 0,
        };
        if lines > 0 && by > 0 {
            self.row = (self.row + by) % lines;
            return;
        }
        let row = self.row;
        match (self.screen, go) {
            (Screen::Groups, Go::Lime) => self.row = (row + 1) % lines,
            (Screen::Groups, Go::Ok) => self.enter(self.groups().0[row as usize % 10], m),
            // Each one has its own number, also one that isn't in the list. 0 is the tenth.
            (Screen::Groups, Go::Digit(d)) => self.enter(Group::ALL[(d as usize + 9) % 10], m),

            (Screen::Options | Screen::Settings, Go::Ok | Go::Digit(_)) => {
                let what = self.rows().0[row as usize % ROWS];
                // Typing a number on a line that is a number begins with that digit.
                if go == Go::Ok || matches!(what, Row::Code | Row::Squelch | Row::Tone) {
                    self.change(what, m);
                    if go != Go::Ok {
                        self.key(key, press, m);
                    }
                }
            }

            (Screen::Code | Screen::Squelch | Screen::Tone, Go::Up | Go::Down) => {
                let end = self.numbers().0 + 1;
                self.typing.stop();
                self.value = (self.value + if go == Go::Up { 1 } else { end - 1 }) % end;
            }
            (Screen::Code | Screen::Squelch | Screen::Tone, Go::Digit(d)) => {
                if let Some(n) = self.typing.digit(d, self.numbers().1, self.now) {
                    self.typed(n, m);
                }
            }
            (Screen::Code | Screen::Squelch | Screen::Tone, Go::Ok) => {
                self.keep(m);
                self.go(Screen::Channel);
            }
            (Screen::FamilyTalk, Go::Ok) => {
                self.kept.owner.family_talk = true;
                self.go(Screen::Channel);
            }

            (Screen::Licenses, Go::Ok) => {
                let o = &mut self.kept.owner;
                o.gmrs ^= row == 0;
                o.ham ^= row != 0;
                // Without the license the repeater channels are gone, and maybe the one the radio is on.
                if !self.book.exists(self.kept.here(), self.kept.owner.gmrs) {
                    self.tune(Place::FIRST, m);
                }
            }
            (Screen::Uses, Go::Ok) => {
                let u = &mut self.kept.uses;
                u.family ^= row == 0;
                u.ham ^= row == 1;
                u.listen ^= row == 2;
            }
            (Screen::Uses | Screen::Licenses, Go::Lime) if self.asking => self.ask_after(self.screen, m),
            (Screen::Found, Go::Ok) if self.asking => self.ask_after(Screen::Found, m),
            (Screen::Found, Go::Back) => self.ask_zip(self.slot, m),
            // Back to the question before this one. The first has none before it.
            (Screen::Licenses | Screen::Zip, Go::Back) if self.asking && self.digits == 0 => {
                let found = self.screen == Screen::Licenses && self.kept.zip().is_some();
                self.row = 0;
                self.go(if found { Screen::Found } else { Screen::Uses });
            }
            (Screen::Uses, Go::Back) => self.ask_language(m),

            (Screen::Zip, Go::Digit(d)) => {
                // A sixth digit begins a new code.
                if self.digits == 5 {
                    (self.code, self.digits) = (0, 0);
                }
                self.code = self.code * 10 + d as u32;
                self.digits += 1;
                self.zip = if self.digits == 5 { self.book.zip(m, self.code) } else { None };
            }
            (Screen::Zip, Go::Back) if self.digits > 0 => {
                self.code /= 10;
                self.digits -= 1;
                self.zip = None;
            }
            (Screen::Zip, Go::Back) => {
                self.row = self.slot;
                self.go(Screen::Places);
            }
            (Screen::Zip, Go::Ok) => {
                if self.zip.is_some() {
                    let i = self.slot as usize % 5;
                    if core::mem::replace(&mut self.kept.zips[i], self.code) != self.code {
                        self.kept.areas[i] = UNKNOWN;
                    }
                    self.travel(self.slot, m);
                } else if self.asking && self.digits == 0 {
                    self.ask_after(Screen::Zip, m);
                }
            }
            (Screen::Places, Go::Ok) if self.kept.zips[row as usize % 5] != 0 => self.travel(row, m),
            // Typing over a place gives it another ZIP code.
            (Screen::Places, Go::Ok | Go::Digit(_)) => {
                self.ask_zip(row, m);
                if go != Go::Ok {
                    self.key(key, press, m);
                }
            }

            (Screen::List, Go::Up | Go::Down | Go::Hash) => self.look_at(go, m),
            (Screen::List | Screen::Scan, Go::Ok) => self.take(m),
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
            (Screen::Busy, Go::Up | Go::Down) => {
                self.follow = false;
                // The arrows go along the bars as they go along the channels.
                let n = self.bars();
                self.rank = (self.rank + if go == Go::Up { 1 } else { n - 1 }) % n;
            }
            (Screen::Busy, Go::Ok) => {
                if let Some(c) = self.bar(self.rank, m) {
                    self.pick = self.behind(self.rank).unwrap_or(Place::FIRST);
                    if self.kept.group == Group::Vfo {
                        self.go(Screen::Channel);
                        self.dial(c.hears, self.usual(m), m);
                    } else {
                        self.take(m);
                    }
                }
            }
            (Screen::Busy, Go::Side) => self.home(m),
            (Screen::Extra, go) => {
                self.extra_key(go, m);
                if let Some(p) = self.wants {
                    self.open_extra(p, m);
                }
            }
            (Screen::Licenses | Screen::Places | Screen::Code | Screen::Squelch | Screen::Tone | Screen::FamilyTalk, Go::Back) => self.back(),
            (_, Go::Back) | (Screen::Found, Go::Ok) => self.home(m),
            // Some keys do here what they do on the channel: a number, the lime key.
            (Screen::List | Screen::Busy, _) | (Screen::Options | Screen::Settings, Go::Lime) if press == Press::Tap => {
                self.home(m);
                self.channel_key(key, press, m);
            }
            _ => {}
        }
    }

    /// How many lines the list on the screen has.
    fn lines(&self) -> u8 {
        match self.screen {
            Screen::Groups => self.groups().1 as u8,
            Screen::Options | Screen::Settings => self.rows().1,
            Screen::Licenses => 2,
            Screen::Uses => 3,
            Screen::Places => 5,
            _ => 0,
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
        let p = self.pick;
        self.from = self.kept.vfo;
        self.home(m);
        self.tune(p, m);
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
            (Key::Digit(d), Press::Hold) => self.label(d),
            (Key::Menu, Press::Tap | Press::Hold) => {
                self.row = 0;
                self.go(if press == Press::Tap { Screen::Options } else { Screen::Settings });
            }
            // Orange: frequency mode and back.
            (Key::Vfo, Press::Tap) => {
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
                self.rank = if dial { LEFT as u16 } else { (self.book.rank(here) - self.before()).min(self.bars() - 1) };
                self.go(Screen::Busy);
            }
            (Key::Side1, Press::Hold) => (self.open, self.guest) = (!self.open, false),
            (Key::Vfo, Press::Hold) => self.change(Row::Direct, m),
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
            (Key::Ab, Press::Tap) => {
                if self.book.exists(self.kept.last, gmrs) {
                    self.swap(m);
                }
            }
            (Key::Ab, Press::Hold) => self.change(Row::Both, m),
            (Key::Exit, _) => {
                self.typing.stop();
                self.digits = 0;
            }
            _ => {}
        }
    }

    // --- frequency mode ---

    /// The frequency one step up or down, round and round what the chip can tune to.
    fn turn(&mut self, up: bool) -> u32 {
        self.digits = 0;
        let v = &self.kept.vfo;
        let step = if is_music(v.hz) { 100_000 } else { STEPS[v.step as usize % STEPS.len()] };
        // Onto the grid of the step first, then along it.
        let hz = if up { (v.hz / step + 1) * step } else { (v.hz - 1) / step * step };
        if hz > HIGHEST { LOWEST } else if hz < LOWEST { HIGHEST } else { hz }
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
        if within(hz, LOWEST, HIGHEST) {
            self.dial(hz, self.kept.vfo, m);
        }
    }

    /// Frequency mode, and there to this frequency.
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

    /// Hold a number: the setting printed on it in blue.
    fn label(&mut self, d: u8) {
        (self.came, self.came_row) = (Screen::Channel, 0);
        let (screen, row) = match d {
            0 => {
                self.value = self.kept.squelch as u16;
                return self.go(Screen::Squelch);
            }
            1 => (Screen::Options, Row::Step),
            2 => (Screen::Options, Row::Power),
            3 => (Screen::Settings, Row::Saver),
            4 => (Screen::Settings, Row::Voice),
            5 => (Screen::Options, Row::Width),
            6 => (Screen::Settings, Row::Light),
            7 => (Screen::Options, Row::Both),
            8 => (Screen::Settings, Row::Beep),
            9 => (Screen::Settings, Row::Limit),
            _ => return,
        };
        self.go(screen);
        let (rows, n) = self.rows();
        match rows[..n as usize].iter().position(|&r| r == row) {
            Some(i) => self.row = i as u8,
            // There's nothing like that to set on this channel.
            None => self.go(Screen::Channel),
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
        (self.open, self.direct) = (false, false);
        self.go(Screen::Scan);
        self.up = up;
        self.hop(m);
    }

    /// To the next channel that's worth a stop.
    fn hop<M: Memory>(&mut self, m: &mut M) {
        if self.pick.group == Group::Caught {
            // Among its finds it would only find those. So it goes looking for others.
            self.pick.n = 0;
            self.rover.go_on();
            self.passing();
        } else if self.pick.group == Group::Vfo {
            // Within its band, or it would take a day.
            let mhz = (self.kept.vfo.hz / 1_000_000) as u16;
            let (low, high) = SCANS.iter().find(|&&(low, high)| (low..high).contains(&mhz)).map_or((LOWEST, HIGHEST), |&(low, high)| (low as u32 * 1_000_000, high as u32 * 1_000_000));
            let mut hz = self.turn(self.up);
            if !(low..high).contains(&hz) {
                hz = if self.up { low } else { high - STEPS[self.kept.vfo.step as usize % STEPS.len()] };
            }
            // What has been set by hand comes back behind a repeater that was on the way.
            self.kept.vfo = self.from;
            self.dial(hz, self.usual(m), m);
        } else {
            for _ in 0..self.book.count(self.pick.group, self.kept.owner.gmrs) {
                self.pick = self.book.step(self.pick, self.up, self.kept.owner.gmrs);
                let n = self.pick.n as usize;
                // Repeater channels sound the same as 15 to 22.
                let twice = self.pick.group == Group::Family && n > family::CHANNELS as usize;
                let out = self.left_out.get(n / 8).is_some_and(|b| b >> (n % 8) & 1 != 0);
                if !twice && !out && self.book.at(m, self.pick, &self.kept).is_some_and(|c| c.scan && (!c.never_quiet() || matches!(self.pick.group, Group::Weather | Group::Music))) {
                    break;
                }
            }
        }
        self.look_again(m);
        self.hopped = self.now;
        self.stopped = false;
    }

    /// While it wanders, the screen has the megahertz it's at.
    fn passing(&mut self) {
        self.here = Channel::plain(self.rover.hz / 1_000_000 * 1_000_000, true);
    }

    fn scan_on<M: Memory>(&mut self, st: &Status, m: &mut M) {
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
                return self.hop(m);
            }
            if self.now.wrapping_sub(self.since) >= ENOUGH {
                return self.hop(m);
            }
        }
        if st.audio {
            self.stopped = true;
            self.hopped = self.now;
        } else if here >= if self.stopped { GRACE } else if self.music() != 0 { MUSIC_HOP } else if st.signal { TONE_WAIT } else { HOP } {
            self.hop(m);
        }
    }

    // --- the busy view ---

    /// How many bars: the channels of the group, or the frequencies around the one dialed. A long group has several screens full of them.
    fn bars(&self) -> u16 {
        match self.kept.group {
            Group::Vfo => 2 * LEFT as u16 + 1,
            Group::Family => family::CHANNELS as u16,
            g => (self.book.count(g, self.kept.owner.gmrs) - self.before()).min(BARS as u16),
        }
    }

    /// How many channels of the group come before the first bar.
    fn before(&self) -> u16 {
        let rank = self.book.rank(self.kept.here());
        rank - rank % BARS as u16
    }

    /// The place that belongs to a bar.
    fn behind(&self, i: u16) -> Option<Place> {
        self.book.nth(self.kept.group, i + self.before(), self.kept.owner.gmrs)
    }

    /// The channel of a bar.
    fn bar<M: Memory>(&self, i: u16, m: &mut M) -> Option<Channel> {
        if self.kept.group == Group::Vfo {
            let v = &self.kept.vfo;
            let step = STEPS[v.step as usize % STEPS.len()];
            return Some(Channel::plain((v.hz + i as u32 * step).checked_sub(LEFT * step)?, v.wide));
        }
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

    /// Opens a group on the channel it was left on.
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
        if !self.book.exists(p, self.kept.owner.gmrs) {
            p = self.book.step(p, true, self.kept.owner.gmrs);
        }
        self.go(Screen::Channel);
        self.tune(p, m);
    }

    /// Another line of the list, or another page, and into the speaker with it.
    fn look_at<M: Memory>(&mut self, go: Go, m: &mut M) {
        let count = self.book.count(self.pick.group, self.kept.owner.gmrs).max(1);
        self.rank = match go {
            Go::Up => (self.rank + count - 1) % count,
            Go::Down => (self.rank + 1) % count,
            // From the last page to the top.
            _ if self.rank / 4 == (count - 1) / 4 => 0,
            _ => (self.rank / 4 + 1) * 4,
        };
        if let Some(p) = self.book.nth(self.pick.group, self.rank, self.kept.owner.gmrs) {
            self.pick = p;
            self.look_again(m);
        }
    }

    /// The settings, or the options that make sense on this channel, from the top.
    fn rows(&self) -> ([Row; ROWS], u8) {
        // Which groups a line belongs to, a bit for each kind of them. `L` are all those where there's only listening. The last bit is the settings.
        const F: u8 = 1;
        const H: u8 = 2;
        const L: u8 = 4;
        const M: u8 = 8;
        const V: u8 = 16;
        const P: u8 = 32;
        const C: u8 = 64;
        const S: u8 = 128;
        const KINDS: [u8; 11] = [F, H, L, L, P, L, L, L, M, V, C];
        const ALL: [(Row, u8); 26] = [
            (Row::Code, F),
            (Row::Shift, V),
            (Row::Tone, V),
            (Row::Width, V),
            (Row::Step, V),
            (Row::Power, F | H | V),
            (Row::Talking, F),
            (Row::License, F | H),
            (Row::Squelch, F | H | L | M | V | P | C),
            (Row::Both, F | H | L | M | V | C),
            (Row::Direct, F | H | M | V | C),
            (Row::Extras, F | H | L | M | V | P | C),
            (Row::Match, F | V),
            (Row::Keep, H | L | V | P | C),
            (Row::Edit, H | L | M | P | C),
            (Row::Places, S),
            (Row::Light, S),
            (Row::Beep, S),
            (Row::Limit, S),
            (Row::Saver, S),
            (Row::Voice, S),
            (Row::Storm, L | S),
            (Row::Language, S),
            (Row::Call, S),
            (Row::Questions, S),
            (Row::About, S),
        ];
        let group = self.kept.group;
        let place = if self.screen == Screen::Settings { S } else { KINDS[group as usize % KINDS.len()] };
        let mut rows = [Row::Squelch; ROWS];
        let mut n = 0;
        for (row, places) in ALL {
            // Only where there's something to choose.
            let choice = match row {
                Row::Shift => rules::usual_shift(self.kept.vfo.hz) != 0,
                Row::Power => !matches!(rules::most(self.here.talks, &self.kept.owner), Err(Why::OnlyListening(_))),
                Row::Language => self.languages != 0,
                Row::Direct => self.direct || self.relayed(),
                Row::Storm => place == S || group == Group::Weather,
                _ => true,
            };
            if places & place != 0 && choice && n < ROWS {
                rows[n] = row;
                n += 1;
            }
        }
        (rows, n as u8)
    }

    /// There's a repeater on this channel: it talks on another frequency than it hears.
    fn relayed(&self) -> bool {
        self.here.talks != 0 && self.here.talks != self.here.hears
    }

    fn change<M: Memory>(&mut self, row: Row, m: &mut M) {
        (self.came, self.came_row) = (self.screen, self.row);
        // Whatever it is, it's about the channel as it really is, also while it hears the others directly.
        let through = self.relayed();
        self.look_again(m);
        let k = &mut self.kept;
        match row {
            Row::Code => {
                self.value = self.privacy_code() as u16;
                self.go(Screen::Code);
            }
            Row::Squelch => {
                self.value = k.squelch as u16;
                self.go(Screen::Squelch);
            }
            Row::Tone => {
                self.value = k.vfo.tone;
                self.go(Screen::Tone);
            }
            Row::Power => match rules::most(self.here.talks, &k.owner) {
                Err(why) => self.tell(Notice::NoTalking(why)),
                Ok(most) => {
                    // Up from what the rules leave here, over that to the top if the owner likes, and from there to the lowest or back to the rules.
                    let next = match self.here.power {
                        Power::Full if most > Power::Low => Power::Low,
                        Power::Full => Power::High,
                        p => match p.min(most) {
                            Power::Low if most > Power::Low => Power::Mid,
                            Power::High => Power::Low,
                            _ if most == Power::High => Power::High,
                            _ => Power::Full,
                        },
                    };
                    let full = next == Power::Full;
                    match k.group {
                        Group::Vfo => k.vfo.power = next,
                        Group::Family => {
                            // Every channel has a switch of its own for that.
                            let bit = loud(k.at[0]);
                            k.loud = k.loud & !bit | if full { bit } else { 0 };
                            if !full {
                                k.power[0] = next;
                            }
                        }
                        _ => k.power[1] = next,
                    }
                    if full {
                        self.tell(Notice::Loud);
                    }
                }
            },
            Row::Shift => {
                k.vfo.shift = match k.vfo.shift {
                    Shift::None => Shift::Down,
                    Shift::Down => Shift::Up,
                    Shift::Up => Shift::None,
                }
            }
            Row::Width => k.vfo.wide = !k.vfo.wide,
            Row::Step => k.vfo.step = (k.vfo.step + 1) % STEPS.len() as u8,
            Row::Talking if k.owner.family_talk => k.owner.family_talk = false,
            Row::Talking => self.go(Screen::FamilyTalk),
            Row::License => {
                self.row = (k.group != Group::Family) as u8;
                self.go(Screen::Licenses);
            }
            Row::Match => self.open_extra(Part::Match, m),
            Row::Extras => {
                self.extra_row = 0;
                self.open_extra(Part::List, m);
            }
            // Back into its place.
            Row::Keep if self.mends != 0 => self.open_extra(Part::Edit, m),
            Row::Keep => {
                // The owner's channels have names of 12 letters.
                let mut name = Line::new();
                match self.here.name {
                    Name::Own(_) | Name::Word(..) => self.name(&mut name),
                    Name::Number => {}
                }
                let n = self.book.keep(m, &self.here, name.letters(12));
                self.tell(n.map_or(Notice::Full, Notice::Kept));
            }
            Row::Edit if k.group == Group::Mine => {
                self.extra_row = edit::STRAIGHT;
                self.open_extra(Part::Edit, m);
            }
            Row::Edit => {
                let c = self.here;
                if k.group != Group::Vfo {
                    k.left = k.group;
                }
                k.vfo = Vfo { hz: c.hears, shift: shift_of(c.hears, c.talks), tone: codes::place(c.sends), wide: c.wide, power: c.power, ..k.vfo };
                self.go(Screen::Channel);
                self.tune(Place { group: Group::Vfo, n: 1 }, m);
            }
            Row::Places => self.places(),
            Row::Light => k.light = (k.light + 1) % LIGHT.len() as u8,
            Row::Beep => k.beep = !k.beep,
            Row::Limit => k.limit = k.limit % LIMITS + 1,
            Row::Saver => k.saver = !k.saver,
            Row::Voice => k.hands_free = (k.hands_free + 1) % 4,
            Row::Storm => k.storm = !k.storm,
            Row::Both => {
                k.both = !k.both;
                if self.kept.both && !self.has_other() {
                    self.tell(Notice::OnlyOne);
                }
            }
            Row::Direct => {
                self.go(Screen::Channel);
                if through {
                    (self.here.hears, self.here.wants, self.direct) = (self.here.talks, Tone::None, true);
                    return;
                }
            }
            Row::Language => self.open_extra(Part::Tongues, m),
            Row::Call => self.ask_call(m),
            Row::Questions => {
                self.asking = true;
                self.row = 0;
                self.go(Screen::Uses);
            }
            Row::About => self.open_extra(Part::About, m),
        }
        self.look_again(m);
    }

    /// On a screen where a number is chosen: the highest one, and the largest that can be typed. Tones are typed as they're written, 770 for
    /// 77.0.
    fn numbers(&self) -> (u16, u16) {
        match self.screen {
            Screen::Code => (CODES as u16, CODES as u16),
            Screen::Squelch => (SQUELCH as u16, SQUELCH as u16),
            _ => (SORTED, 2_541),
        }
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
            return self.ask_zip(self.kept.place, m);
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
    fn ask_zip<M: Memory>(&mut self, slot: u8, m: &mut M) {
        self.go(Screen::Zip);
        self.slot = slot % 5;
        self.code = self.kept.zips[self.slot as usize];
        self.digits = if self.code == 0 { 0 } else { 5 };
        self.zip = if self.code == 0 { None } else { self.book.zip(m, self.code) };
    }

    /// The radio is at another place now: the numbers of its ham and listening channels mean other stations.
    fn travel<M: Memory>(&mut self, slot: u8, m: &mut M) {
        let usual = self.usual(m);
        self.unplace(false, m);
        self.kept.place = slot;
        self.slot = slot;
        // The owner has said where it is, or wants to look at another place from here. Either way: no questions, unless it fits first and then doesn't.
        (self.strange, self.check) = (STRANGE, self.now.wrapping_add(SOON));
        // What the scan left out was something else.
        self.left_in = Group::Vfo;
        self.look_around(m);
        for g in Group::ALL.into_iter().filter(|g| g.is_local()) {
            self.kept.at[g as usize] = self.book.opens(g);
            if self.kept.last.group == g {
                self.kept.last = Place::FIRST;
            }
        }
        // The shift and the tone of a repeater there mean nothing here. But what one of the owner's channels is set to is theirs, wherever they are.
        if self.mends == 0 {
            self.dial(self.kept.vfo.hz, usual, m);
        } else {
            self.look_again(m);
        }
        self.go(Screen::Found);
    }

    // --- moving about ---

    fn go(&mut self, s: Screen) {
        if self.screen == Screen::Scan {
            // Frequency mode is as it was before, unless somebody has taken what the scan has found (`take`).
            self.kept.vfo = self.from;
        }
        if s != self.screen {
            // Even if it's the one that is still on the display, from a moment ago: it may show something else now.
            self.shown = draw::Shown::NOTHING;
        }
        self.screen = s;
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
        let Some(c) = self.book.at(m, p, &self.kept) else { return };
        let stayed = self.now.wrapping_sub(self.arrived) >= STAYED;
        if p != was {
            // From one music station to the next, calls still come in on the same channel.
            if stayed && !(self.here.is_music() && c.is_music()) {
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
        if let Some(c) = self.book.at(m, self.on(), &self.kept) {
            (self.here, self.direct) = (c, false);
        }
        self.look_there(m);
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

    /// The title and the two lines under it.
    fn says(self) -> [Word; 3] {
        match self {
            Notice::NoTalking(why) => {
                let (a, b) = match why {
                    Why::FamilyOff => (Word::WhyFamily, Word::CanListen),
                    Why::NeedsGmrs => (Word::GmrsNeeds, Word::GmrsLicense),
                    Why::NeedsHam => (Word::HamNeeds, Word::HamLicense),
                    Why::OnlyListening(what) => (
                        match what {
                            Use::Aircraft => Word::WhyAircraft,
                            Use::Weather => Word::WhyWeather,
                            Use::Boats => Word::WhyBoats,
                            Use::Trains => Word::WhyTrains,
                            Use::Music => Word::WhyMusic,
                            Use::Other => Word::WhyOther,
                            Use::Family | Use::GmrsRepeater | Use::Ham => Word::WhyLocked,
                        },
                        Word::CanListen,
                    ),
                };
                [Word::TalkOff, a, b]
            }
            Notice::TimesUp => [Word::TimesUp, Word::TimesUp1, Word::TimesUp2],
            Notice::Flat => [Word::Flat, Word::Flat1, Word::CanListen],
            Notice::NoPowerTable => [Word::NoTable, Word::NoTable1, Word::CanListen],
            Notice::Empty => [Word::Empty, Word::Empty1, Word::Empty2],
            Notice::NoLists => [Word::NoLists, Word::NoLists1, Word::NoLists2],
            Notice::Locked => [Word::Locked, Word::Locked1, Word::Locked2],
            Notice::Kept(_) => [Word::Kept_, Word::Kept1, Word::Blank],
            Notice::Full => [Word::Full, Word::Full1, Word::Blank],
            Notice::Elsewhere => [Word::Elsewhere, Word::Elsewhere1, Word::Elsewhere2],
            Notice::BackAgain(i) => [Word::BackAgain, PLACES[i as usize % 5], Word::Blank],
            Notice::OnlyOne => [Word::OptBoth, Word::Both1, Word::Both2],
            Notice::Storm => [Word::SetStorm, Word::Storm1, Word::Storm2],
            Notice::Loud => [Word::Loud, Word::Loud1, Word::Loud2],
            Notice::Emergency => [Word::Help, Word::Help1, Word::Help2],
            Notice::CallSign => [Word::SayCall, Word::SayCall1, Word::SayCall2],
        }
    }
}
