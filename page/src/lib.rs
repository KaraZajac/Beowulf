//! Beowulf in a web page: the firmware's own core, with a made-up band around it instead of a radio chip.
//!
//! What `firmware/src/main.rs` and `radio.rs` do with real chips happens here with numbers, in the same rounds and with the same patience. The
//! repeaters, airports and weather stations are those of the real lists around the ZIP code that was typed; who talks on them, and when, is
//! made up.
//!
//! The page calls the functions at the end. Everything runs in one thread.

use std::ptr::addr_of_mut;

use beowulf_core::around;
use beowulf_core::beeps;
use beowulf_core::channels::Channel;
use beowulf_core::codes::Tone;
use beowulf_core::copying::{Answer, Probe};
use beowulf_core::family;
use beowulf_core::kept::{Kept, Uses};
use beowulf_core::lists::{units, Air, List, Lists, Near, AT};
use beowulf_core::memory::{Keeper, Memory, OURS};
use beowulf_core::paint::{Canvas, Color, H, W};
use beowulf_core::position;
use beowulf_core::ui::{finder, keying};
use beowulf_core::ui::texts::{self, Frame, EVERYBODY, RECEIPT, TEXT, TEXTS, WORDS};
use beowulf_core::ui::{Digital, Key, Notice, Press, Screen, Status, Tuning, Ui};
use beowulf_core::exam::EXAMS;
use beowulf_core::letters::LANGUAGES;
use beowulf_core::words::{self, Lang};

/// A hidden radio goes dark after so long, even with the light on all the time.
const HIDES: u32 = 15_000;
/// One round of the main loop, in milliseconds, and so many rounds between two looks at the squelch, two pictures, and so on.
const ROUND: u32 = 5;
const SQUELCH: u32 = 2;
const PICTURE: u32 = 6;
const SIGNAL: u32 = 24;
const BATTERY: u32 = 50;
const NOTHING: Status = Status { audio: false, signal: false, dbm: -125, battery: 3, flat: false, voice: 0, music: false, digital: Digital::None, group: 0, network: 0 };

const KEYS: [Key; 11] = [Key::Star, Key::Hash, Key::Menu, Key::Exit, Key::Up, Key::Down, Key::Vfo, Key::Ab, Key::Band, Key::Side1, Key::Side2];
const NO_KEY: u32 = 255;

/// The memory chip.
struct Flash(Vec<u8>);

impl Memory for Flash {
    fn read(&mut self, at: u32, to: &mut [u8]) {
        to.copy_from_slice(&self.0[at as usize..][..to.len()]);
    }
    fn write(&mut self, at: u32, data: &[u8]) {
        for (b, d) in self.0[at as usize..].iter_mut().zip(data) {
            *b &= d;
        }
    }
    fn erase(&mut self, at: u32) {
        self.0[at as usize..][..4_096].fill(0xFF);
    }
}

/// Red, green, blue and full, as the page paints them.
struct Display {
    dots: Vec<u32>,
    x: i16,
    y: i16,
    left: i16,
    right: i16,
    changed: bool,
    wiped: Option<Color>,
}

impl Canvas for Display {
    fn open(&mut self, x: i16, y: i16, w: i16, _h: i16) {
        (self.x, self.y, self.left, self.right, self.changed) = (x, y, x, x + w, true);
    }
    fn dot(&mut self, c: Color) {
        let c = c as u32;
        let (r, g, b) = ((c >> 11) * 255 / 31, (c >> 5 & 63) * 255 / 63, (c & 31) * 255 / 31);
        self.dots[self.y as usize * W as usize + self.x as usize] = 0xFF00_0000 | b << 16 | g << 8 | r;
        self.x += 1;
        if self.x == self.right {
            (self.x, self.y) = (self.left, self.y + 1);
        }
    }
    fn close(&mut self) {}
    fn wiped(&mut self) -> &mut Option<Color> {
        &mut self.wiped
    }
}

/// Somebody on the air: how strong, with which tone, and when. `every` 0 is all the time.
#[derive(Clone, Copy)]
struct Station {
    hz: u32,
    dbm: i16,
    tone: Tone,
    kind: Kind,
    every: u32,
    lasts: u32,
    shift: u32,
}

#[derive(Clone, Copy, PartialEq)]
#[repr(i32)]
enum Kind {
    Family = 1,
    Ham,
    Tower,
    Pilots,
    Approach,
    AirWeather,
    Ground,
    Weather,
    Boats,
    Friend,
    Work,
    Trains,
    /// An FM station, on the radio's other chip.
    Music,
    /// The weather station's alarm.
    Storm,
    /// Somebody who talks through a repeater, heard without it.
    Close,
    /// Rescue teams, and what they say to somebody who called them.
    Rescue,
    Help,
    /// Digital voices (P25): one that everybody may hear, and one that's encrypted.
    Digital,
    Secret,
    /// Whoever has a license in the list of police, fire and towns: a bus driver as well as an officer.
    Duty,
}

impl Station {
    /// Somebody who talks now and then. The frequency decides when, so it's the same every time.
    fn new(hz: u32, dbm: i16, tone: Tone, kind: Kind) -> Station {
        let h = (hz / 100).wrapping_mul(2_654_435_761) >> 8;
        let (every, lasts) = match kind {
            Kind::Weather | Kind::AirWeather | Kind::Friend | Kind::Music | Kind::Storm => (0, 0),
            Kind::Tower | Kind::Approach => (9_000 + h % 14_000, 2_500 + h % 2_500),
            Kind::Pilots | Kind::Ground => (24_000 + h % 40_000, 2_500 + h % 2_000),
            Kind::Family => (9_000 + h % 13_000, 3_000 + h % 3_500),
            Kind::Digital | Kind::Secret => (24_000, 20_000),
            _ => (16_000 + h % 30_000, 3_500 + h % 5_500),
        };
        Station { hz, dbm, tone, kind, every, lasts, shift: h % 60_000 }
    }

    fn talks(&self, now: u32) -> bool {
        self.every == 0 || (now + self.shift) % self.every < self.lasts
    }

    /// Which of its transmissions this is.
    fn turn(&self, now: u32) -> u32 {
        (now + self.shift).checked_div(self.every).unwrap_or(now / 9_000) + self.shift / 100
    }
}

struct Page {
    chip: Flash,
    lcd: Display,
    ui: Ui,
    keeper: Keeper,
    status: Status,
    on: bool,
    round: u32,
    now: u32,
    /// Milliseconds not yet used up, and until the display's light goes out.
    left: u32,
    dark: u32,
    // The keypad: what's down, for how long, and whether it has counted as held.
    key: u32,
    down: u32,
    held: bool,
    talk: bool,
    /// Whoever holds this radio says something.
    speaks: bool,
    /// They have called for help.
    called: bool,
    // The receiver.
    tuning: Option<Tuning>,
    count: i8,
    signals: u8,
    asked: Option<(Probe, u32)>,
    /// When it had its last answer.
    told: u32,
    sending: bool,
    /// Everybody around the place where the radio really is. That's wherever its owner last said it is, until they drive somewhere else.
    said: Option<u32>,
    place: Option<u32>,
    air: Vec<Station>,
    friend: Option<Station>,
    /// The FM stations that reach this place, and which one the other chip plays, since when.
    music: Vec<Station>,
    /// What the other chip hears on every step of the dial here, in decibels above a microvolt, and the radio chip on the weather channels, in dBm (`position.rs`).
    dial: ([u8; position::STEPS], [i8; position::WEATHER]),
    plays: (u32, u32),
    /// Until when the weather station sends its alarm.
    alarm: u32,
    /// The last moment without a digital voice.
    before: u32,
    /// Short texts: when the one that's going out is through, or 0. What the friend is about to send, and when. How often they've written, and when they last did.
    through: u32,
    mail: Vec<(u32, Frame)>,
    wrote: (u32, u32),
    beacon: (Vec<(u32, u32)>, u32),
    /// Since when somebody is in the speaker.
    began: u32,
    /// Morse in the speaker: whether there's a tone, and since the browser asked last, every time it began or ended. How many, and then for each the millisecond, and whether it began.
    tone: bool,
    tones: [u32; 64],
    /// Our own beeps that the browser hasn't asked for yet: when each of them begins, and its number, or 0. At the end of the time there are two at once.
    rang: [(u32, u8); 2],
    /// Somebody looks for a hidden transmitter: on which frequency, and since when. 0: there's none.
    fox: (u32, u32),
    /// What the page wants to know: see `info`.
    info: [i32; 16],
}

/// The friend has messages, too, and is always on the same channel. Not the name that the example types: a radio doesn't listen to itself. What they answer, one after the other.
const KIM: &[u8; 8] = b"KIM\0\0\0\0\0";
const ANSWERS: [&[u8]; 3] = [b"Got it! See you soon.", b"OK. Bring something to eat?", b"Almost there."];
/// How long the search for a hidden transmitter takes.
const FOX_LASTS: u32 = 34_000;
/// How long a text is on the air, how long until the receipt comes, and until the answer.
const TEXT_LASTS: u32 = 900;
const CONFIRMS: u32 = 1_600;
const WRITES_BACK: u32 = 6_500;

/// A beacon sends this in Morse, over and over, 16 words a minute. Nobody has that call sign.
const BEACON: (u32, &str) = (144_280_000, "VVV DE W1XQZ BEACON = 10 WATTS AND A SMALL ANTENNA = ");
const DOT: u32 = 75;
const CODE: [&str; 37] = [
    ".-", "-...", "-.-.", "-..", ".", "..-.", "--.", "....", "..", ".---", "-.-", ".-..", "--", "-.", "---", ".--.", "--.-", ".-.", "...", "-", "..-", "...-", ".--", "-..-", "-.--", "--..", "-----",
    ".----", "..---", "...--", "....-", ".....", "-....", "--...", "---..", "----.", "-...-",
];

/// When its wave goes up and down, in milliseconds, and how long it takes once.
fn beacon() -> (Vec<(u32, u32)>, u32) {
    let (mut keys, mut t) = (vec![], 0);
    for c in BEACON.1.chars() {
        if c == ' ' {
            t += 4 * DOT;
            continue;
        }
        let i = if c == '=' { 36 } else { c.to_digit(10).map_or_else(|| c as usize - 65, |d| 26 + d as usize) };
        for s in CODE[i].chars() {
            let long = if s == '-' { 3 * DOT } else { DOT };
            keys.push((t, t + long));
            t += long + DOT;
        }
        t += 2 * DOT;
    }
    (keys, t + 1_500)
}

/// How long it takes until a digital voice has said whether everybody may hear it, which group this one calls, and the number of its network.
const OPENS: u32 = 500;
/// And until the tone under an ordinary one is known, in milliseconds.
const FINDS: u32 = 550;
const CALLED: u16 = 1234;
const NETWORK: u16 = 0x293;

const PATIENCE_OPEN: i8 = 2;
const PATIENCE_CLOSE: i8 = 10;

impl Page {
    fn turn_on(chip: Flash, friend: Option<Station>) -> Page {
        let mut chip = chip;
        let (keeper, kept) = Keeper::open(&mut chip);
        let mut ui = Ui::start(kept.map_or(Kept::NEW, |b| Kept::read(&b)), &mut chip);
        // It's never given back: a few KB each time the radio is turned on.
        ui.speak(Lang::read(&mut chip, ui.kept.lang, Box::leak(Box::new([0; words::ROOM]))));
        ui.settle(&mut chip);
        let lcd = Display { dots: vec![0xFF00_0000; W as usize * H as usize], x: 0, y: 0, left: 0, right: 0, changed: true, wiped: None };
        Page {
            chip,
            lcd,
            ui,
            keeper,
            status: NOTHING,
            on: true,
            round: 0,
            now: 0,
            left: 0,
            dark: 15_000,
            key: NO_KEY,
            down: 0,
            held: false,
            talk: false,
            speaks: false,
            called: false,
            tuning: None,
            count: 0,
            signals: 0,
            asked: None,
            told: 0,
            sending: false,
            said: Some(u32::MAX),
            place: None,
            air: vec![],
            friend,
            music: vec![],
            dial: ([30; position::STEPS], [-120; position::WEATHER]),
            plays: (0, 0),
            alarm: 0,
            before: 0,
            through: 0,
            mail: vec![],
            wrote: (0, 0),
            beacon: beacon(),
            began: 0,
            tone: false,
            tones: [0; 64],
            rang: [(0, 0); 2],
            fox: (0, 0),
            info: [0; 16],
        }
    }

    fn light(&self) -> u32 {
        if self.ui.light() > 0 { self.ui.light() as u32 * 1_000 } else { HIDES }
    }

    /// Who's around: the same families everywhere, and what the lists know near the place.
    fn look_around(&mut self) {
        let zip = self.ui.kept.zip();
        if zip != self.said {
            self.said = zip;
            self.settle(zip);
        }
    }

    fn settle(&mut self, zip: Option<u32>) {
        self.place = zip;
        self.air.clear();
        self.music.clear();
        let code = |n: u16| beowulf_core::codes::tone(n as u8);
        for (n, dbm, tone) in [(1u8, -88, 0u16), (3, -76, 0), (7, -97, 7), (9, -70, 0), (12, -104, 0), (16, -82, 12), (19, -64, 22), (20, -91, 0), (22, -99, 3)] {
            self.air.push(Station::new(family::hears(n), dbm, code(tone), Kind::Family));
        }
        for hz in [156_800_000, 156_450_000] {
            self.air.push(Station::new(hz, -98, Tone::None, Kind::Boats));
        }
        // People no list knows.
        for (hz, dbm, tone, kind) in [
            (146_595_000, -86, Tone::Ctcss(1230), Kind::Ham),
            (464_325_000, -78, Tone::Dcs(0o023), Kind::Work),
            (151_625_000, -92, Tone::None, Kind::Work),
            (160_230_000, -84, Tone::None, Kind::Trains),
            (160_800_000, -79, Tone::None, Kind::Trains),
            (161_550_000, -90, Tone::None, Kind::Trains),
            (154_600_000, -83, Tone::None, Kind::Work),
            (461_037_500, -95, Tone::Ctcss(1567), Kind::Work),
            (155_160_000, -81, Tone::Ctcss(1273), Kind::Rescue),
            (157_100_000, -97, Tone::None, Kind::Rescue),
            (154_280_000, -89, Tone::Ctcss(1567), Kind::Rescue),
            (155_340_000, -93, Tone::Ctcss(1567), Kind::Rescue),
            (860_550_000, -84, Tone::None, Kind::Secret),
            (860_625_000, -79, Tone::None, Kind::Digital),
        ] {
            self.air.push(Station::new(hz, dbm, tone, kind));
        }
        // Nobody has said where it is yet? Then it's in Seattle, as in all our examples, and can find that out.
        if let Some(z) = Lists::open(&mut self.chip).and_then(|l| l.zip(&mut self.chip, zip.unwrap_or(98_101))) {
            self.dial = position::heard(&mut self.chip, z.spot);
        }
        let Some((l, z)) = Lists::open(&mut self.chip).and_then(|l| Some((l, l.zip(&mut self.chip, zip?)?))) else {
            self.air.push(Station::new(162_550_000, -80, Tone::None, Kind::Weather));
            return;
        };
        let mut near = [Near::NOTHING; 64];
        let n = l.near(&mut self.chip, List::Music, z.spot, units(68), &mut near);
        for o in &near[..n] {
            let hz = 87_900_000 + o.far as u32 * 200_000;
            self.music.push(Station::new(hz, -50 - (hz / 200_000 % 7) as i16 * 5, Tone::None, Kind::Music));
        }
        let n = l.near(&mut self.chip, List::Repeaters, z.spot, units(75), &mut near[..40]);
        for o in &near[..n] {
            let r = l.repeater(&mut self.chip, o.at());
            let repeater = Station::new(r.hears, -58 - o.miles() as i16 * 3 / 4, r.tone, Kind::Ham);
            // Whoever talks through it, on its other frequency. Farther away than the repeater they're soon too weak.
            self.air.push(Station { hz: r.talks, dbm: -88 - o.miles() as i16 * 3 / 2, kind: Kind::Close, ..repeater });
            self.air.push(repeater);
        }
        let n = l.near(&mut self.chip, List::Airports, z.spot, units(50), &mut near[..16]);
        for o in &near[..n] {
            for c in 0..l.airport(&mut self.chip, o.at()).1 {
                let (hz, what) = l.airport_channel(&mut self.chip, o.at(), c);
                let kind = match what {
                    Air::Tower => Kind::Tower,
                    Air::Traffic => Kind::Pilots,
                    Air::Approach => Kind::Approach,
                    Air::Weather => Kind::AirWeather,
                    Air::Ground => Kind::Ground,
                };
                self.air.push(Station::new(hz, -74 - o.miles() as i16, Tone::None, kind));
            }
        }
        let n = l.near(&mut self.chip, List::Weather, z.spot, units(100), &mut near[..4]);
        for o in &near[..n] {
            let channel = l.station(&mut self.chip, o.at()).channel;
            let hz = [162_550_000, 162_400_000, 162_475_000, 162_425_000, 162_450_000, 162_500_000, 162_525_000][channel as usize - 1];
            self.air.push(Station::new(hz, self.dial.1[channel as usize - 1].max(-118) as i16, Tone::None, Kind::Weather));
        }
        // Police, fire and towns: at every other one somebody is on the air now and then, on one of its frequencies. So the radio has something to find when it looks through them.
        let n = around::near(&mut self.chip, z.spot, around::REACH, &mut near[..around::MOST]);
        for i in (1..n).step_by(2) {
            let mut c = Channel::plain(0, false);
            if around::tell(&mut self.chip, &near[i..n], i as u32 * 5 + 2, &mut c) {
                self.air.push(Station::new(c.hears, -72 - near[i].miles() as i16 / 2, Tone::None, Kind::Duty));
            }
        }
    }

    fn loudest(&self, hz: u32) -> Option<Station> {
        // A digital voice only makes sense where its frequency is right.
        let fits = |s: &Station| s.hz.abs_diff(hz) <= if matches!(s.kind, Kind::Digital | Kind::Secret) { 2_000 } else { 6_000 };
        self.air.iter().chain(&self.friend).filter(|s| fits(s) && s.talks(self.now)).max_by_key(|s| s.dbm).copied()
    }

    /// The chip's reading: somebody, or noise. A filter is flat to so far beside the middle, then it falls.
    fn dbm(&self, hz: u32, wide: bool) -> i16 {
        let jitter = (self.round.wrapping_mul(2_654_435_761) >> 28) as i16;
        let flat = if wide { 10_500 } else { 4_000 };
        let through = |s: &Station| s.dbm - (s.hz.abs_diff(hz).saturating_sub(flat) / 280).min(200) as i16;
        self.air.iter().chain(&self.friend).filter(|s| s.talks(self.now)).map(through).max().unwrap_or(-128).max(-126) - 2 + jitter / 4
    }

    /// SSB and Morse: how strong it is right now. Beside the beacon by more than its filter is wide there's only noise. The beacon begins when somebody comes, or they'd hear half a word first.
    fn sideband(&self, hz: u32, since: u32) -> i16 {
        let t = (since + self.beacon.1 - 700) % self.beacon.1;
        let on = hz.abs_diff(BEACON.0) <= 3_000 && self.beacon.0.iter().any(|k| (k.0..k.1).contains(&t));
        (if on { -89 } else { -122 }) + (self.round.wrapping_mul(2_654_435_761) >> 30) as i16
    }

    /// A hidden transmitter. Somebody turns around once with the radio at the chest, and then they walk towards it until they stand in front of it. How strong it is here meanwhile.
    fn fox(&self, hz: u32) -> i16 {
        let t = self.now.wrapping_sub(self.fox.1);
        if self.fox.0 == 0 || t > FOX_LASTS {
            return -128;
        }
        // Behind them after two thirds of the turn: the body holds back 16 dB.
        let behind = 16 - (t as i32 - 6_800).abs().min(2_600) * 16 / 2_600;
        let near = (t as i32 - 10_500).clamp(0, 17_500) * 72 / 17_500;
        let beside = (hz.abs_diff(self.fox.0) as i32 - 4_000).max(0) / 280;
        (-84 - behind + near - beside + (self.round.wrapping_mul(2_654_435_761) >> 30) as i32) as i16
    }

    /// The questions of the busy view and of the search for another radio's channel. The answers take as long as on the chip.
    fn answer(&self, p: Probe, since: u32) -> Option<Answer> {
        let friend = |high: bool| self.friend.filter(|f| (f.hz > 300_000_000) == high);
        Some(match p {
            Probe::Sideband(hz) => Answer::Level(self.sideband(hz, since)),
            // The chip's filter is a narrow one then, and it can't measure anything stronger than this.
            Probe::Trace(what) => Answer::Level(self.dbm((what & (finder::VOICE - 1)) * 50, false).max(self.fox((what & (finder::VOICE - 1)) * 50)).min(-42)),
            Probe::Morse(_) => Answer::Level(0),
            Probe::Dial(_) if since < 150 => Answer::Gone,
            Probe::Dial(hz) => Answer::Level(self.dial.0[(hz.saturating_sub(position::LOWEST) / 100_000) as usize % position::STEPS] as i16 - 107),
            Probe::Level(t) if t.wide || self.round % 2 == 0 => Answer::Level(self.dbm(t.hears, t.wide)),
            Probe::Level(_) => return None,
            Probe::Count { high } if since > 0 && since % 200 == 0 => Answer::Count(Some(friend(high).map_or(self.round.wrapping_mul(77_777) % 500_000_000, |f| f.hz + self.round % 300))),
            Probe::Count { .. } => Answer::Count(None),
            Probe::Tone { hz, least } => match self.loudest(hz).filter(|s| s.dbm >= least) {
                None => Answer::Gone,
                Some(f) => Answer::Tone(Some(f.tone).filter(|t| *t != Tone::None && since > 250)),
            },
        })
    }

    fn keypad(&mut self) {
        if self.key == NO_KEY {
            return;
        }
        let before = self.down;
        self.down += ROUND;
        let arrow = matches!(self.key, 14 | 15);
        if !self.held && self.down >= 1_000 {
            self.held = true;
            self.event(Press::Hold);
        } else if arrow && self.down >= 1_500 && before / 100 != self.down / 100 {
            self.event(Press::Repeat);
        }
    }

    fn event(&mut self, press: Press) {
        self.dark = self.light();
        let key = if self.key < 10 { Key::Digit(self.key as u8) } else { KEYS[(self.key as usize - 10) % KEYS.len()] };
        self.ui.key(key, press, &mut self.chip);
        if self.ui.kept.beep && press == Press::Tap && !self.sending && !self.status.audio && self.asked.is_none() && !self.ui.texts() {
            self.ring(0, beeps::KEY);
        }
    }

    /// One of our own beeps, by its number, in so many milliseconds.
    fn ring(&mut self, later: u32, n: u8) {
        self.rang[(self.rang[0].1 != 0) as usize] = (self.now + later, n);
    }

    /// What `firmware/src/modem.rs` does with the chip's modem, and the friend at the other end.
    fn modem(&mut self) {
        if self.sending {
            if self.through == 0 {
                self.through = self.now + TEXT_LASTS;
            } else if self.now >= self.through {
                self.through = 0;
                let (what, id) = texts::what(self.ui.text_frame());
                self.ui.text_sent(&mut self.chip);
                if what == TEXT {
                    let mut f = [0; WORDS];
                    texts::pack(&mut f, RECEIPT, id, KIM, &EVERYBODY, &id.to_le_bytes());
                    self.mail.push((self.now + CONFIRMS, f));
                    let n = self.wrote.0;
                    texts::pack(&mut f, TEXT, id ^ 1, KIM, &EVERYBODY, ANSWERS[n as usize % ANSWERS.len()]);
                    self.mail.push((self.now + WRITES_BACK, f));
                }
            }
            return;
        }
        self.through = 0;
        match self.mail.first() {
            Some(&(at, f)) if at <= self.now => {
                self.mail.remove(0);
                *self.ui.text_frame() = f;
                if self.ui.text_came(&mut self.chip) && texts::what(&f).0 == TEXT {
                    self.wrote = (self.wrote.0 + 1, self.now);
                    self.ring(0, beeps::NEWS);
                }
                self.dark = self.light();
            }
            _ => self.ui.text_round(self.status.signal, false, &mut self.chip),
        }
    }

    /// One round of `firmware/src/main.rs`.
    fn step(&mut self) {
        self.now = self.now.wrapping_add(ROUND);
        self.ui.tick(ROUND, &self.status, &mut self.chip);
        self.keypad();
        if self.ui.wants_words() {
            self.ui.speak(Lang::read(&mut self.chip, self.ui.kept.lang, Box::leak(Box::new([0; words::ROOM]))));
        }
        self.look_around();

        if self.ui.kept.hands_free > 0 && self.round % SQUELCH == 0 && !self.status.audio {
            self.ui.voice(if self.speaks { 150 } else { 30 }, &self.status, &mut self.chip);
        }
        let permit = self.ui.permit();
        let was = self.sending;
        self.sending = permit.is_some();
        if let Some(p) = &permit {
            (self.info[5], self.info[6], self.info[7]) = (p.hz() as i32, p.power() as i32, number(p.tone()));
            self.called |= self.ui.kept.owner.anywhere;
        }
        let mut elsewhere = was != self.sending;
        // Our own beeps, when `Radio::our_beep` plays them: once the transmitter has been on for a moment, when somebody chooses one, and at the end of what somebody has said.
        let (ring, end) = (std::mem::take(&mut self.ui.rings), self.ui.kept.rings().1);
        if ring > 0 {
            self.ring(150 * self.sending as u32, ring);
        } else if was && !self.sending && !self.ui.hides() && !self.ui.texts() {
            if end > 0 {
                self.ring(0, end + beeps::MANY);
            }
            // When the time is up the owner hears that, once the transmission is over.
            if self.ui.notice() == Some(Notice::TimesUp) {
                self.ring(600, beeps::TIME);
            }
        }
        let asked = if self.sending && !self.ui.hides() { None } else { self.ui.probe(&mut self.chip) };
        let tone = matches!(asked, Some(Probe::Morse(what)) if what == keying::DOWN);
        if std::mem::replace(&mut self.tone, tone) != tone && self.tones[0] < 63 {
            self.tones[0] += 1;
            self.tones[self.tones[0] as usize] = self.now << 1 | tone as u32;
        }
        if let Some(p) = asked {
            let since = match self.asked {
                Some((q, at)) if q == p => self.now - at,
                _ => {
                    self.asked = Some((p, self.now));
                    0
                }
            };
            if let Some(a) = self.answer(p, since) {
                // The narrow filter takes two rounds, so it isn't always one.
                self.ui.answer(a, self.now - std::mem::replace(&mut self.told, self.now), &mut self.chip);
            }
            (self.tuning, elsewhere) = (None, true);
            if self.ui.screen() != Screen::Channel && !self.ui.hides() {
                self.dark = self.light();
            }
        } else {
            (self.asked, self.told) = (None, self.now);
            let wanted = self.ui.tuning();
            if self.ui.naps() {
                // The battery saver, or music with nobody to wait for: asleep it hears nothing, not even whoever was there a moment ago.
                elsewhere |= self.tuning.take().is_some();
            } else if !self.sending && self.tuning != Some(wanted) {
                (self.tuning, elsewhere) = (Some(wanted), true);
            }
        }
        if self.ui.texts() {
            self.modem();
        } else {
            // Nobody hears them any more.
            self.mail.clear();
        }
        if elsewhere {
            (self.count, self.signals, self.before) = (0, 0, self.now);
            // The other chip's station stays where it is.
            self.status = Status { music: self.status.music, dbm: if self.status.music { self.status.dbm } else { NOTHING.dbm }, ..NOTHING };
        }
        // While the alarm sounds the display stays lit.
        if self.ui.blinks() {
            self.dark = self.light();
        }
        let music = if self.sending || self.status.audio || matches!(asked, Some(Probe::Sideband(_) | Probe::Trace(_) | Probe::Morse(_) | Probe::Dial(_))) { 0 } else { self.ui.music() };
        if music != self.plays.0 {
            (self.plays, self.status.music) = ((music, self.now), false);
        }

        if self.sending {
            // A text and a hidden radio's call have no use for any of this.
            if self.ui.screen() == Screen::Talking {
                self.dark = self.light();
                // With the talk button down the keys are those of a telephone, and that's their whole work.
                let finger = if self.ui.dials() && self.key < 16 { self.key as u8 } else { 255 };
                if finger < 16 {
                    (self.held, self.down) = (true, 0);
                }
                self.info[11] = match self.ui.touch(finger) {
                    0 => 0,
                    place => beowulf_core::codes::TOUCH[place as usize - 1] as i32,
                };
                if self.round % 12 == 0 {
                    self.status.voice = 6 + (self.round.wrapping_mul(2_654_435_761) >> 29) as u8;
                }
            }
        } else if let Some(t) = self.tuning.filter(|_| self.round % SQUELCH == 0) {
            let who = self.loudest(t.hears);
            let signal = who.is_some_and(|s| s.dbm > -118 + 2 * t.squelch as i16);
            self.signals = if signal == self.status.signal { 0 } else { self.signals + 1 };
            if self.signals >= 2 {
                (self.status.signal, self.signals) = (signal, 0);
            }
            let alarm = who.is_some_and(|s| s.kind == Kind::Weather) && self.now < self.alarm;
            let looks = t.tone == Tone::Ctcss(beowulf_core::codes::ALARM);
            let audio = (signal || t.squelch == 0) && if looks { alarm } else { t.tone == Tone::None || who.is_some_and(|s| s.tone == t.tone) };
            // A digital voice: what it is shows at once, and whether everybody may hear it a moment later. Until then nothing is in the speaker, and after its last word nothing any more.
            let was = self.status.digital;
            let kind = who.filter(|_| signal).map(|s| s.kind).filter(|k| matches!(k, Kind::Digital | Kind::Secret));
            self.before = if kind.is_none() { self.now } else { self.before };
            // In frequency mode it finds out which tone lies under a voice. That takes a moment.
            self.began = if self.status.audio { self.began } else { self.now };
            let under = match who {
                Some(s) if self.status.audio && self.ui.wonders() && t.tone == Tone::None && !t.am => if self.now - self.began < FINDS { 1 } else { beowulf_core::codes::place(s.tone) + 1 },
                _ => 0,
            };
            (self.status.digital, self.status.group, self.status.network) = match kind {
                None => (Digital::None, 0, under),
                Some(_) if self.now - self.before < OPENS => (Digital::Begins, 0, 0),
                Some(Kind::Secret) => (Digital::Secret, 0, NETWORK),
                Some(_) => (Digital::Clear, CALLED, NETWORK),
            };
            if (was, self.status.digital) != (Digital::None, Digital::None) {
                (self.status.audio, self.count) = (self.status.digital == Digital::Clear, 0);
            } else {
                self.count = if audio == self.status.audio { 0 } else { self.count + 1 };
                if self.count >= if audio { PATIENCE_OPEN } else { PATIENCE_CLOSE } {
                    (self.status.audio, self.count) = (audio, 0);
                }
            }
            if self.status.somebody() && !looks {
                self.dark = self.light();
            }
            if self.round % SIGNAL == 0 {
                let dbm = self.dbm(t.hears, t.wide);
                if dbm.abs_diff(self.status.dbm) > 2 {
                    self.status.dbm = dbm;
                }
            }
            // A look at the weather station is silent.
            let heard = who.filter(|_| self.status.audio && !looks).map(|s| match s.kind {
                Kind::Weather if alarm => Station { kind: Kind::Storm, ..s },
                Kind::Rescue if self.called => Station { kind: Kind::Help, ..s },
                _ => s,
            });
            (self.info[1], self.info[2], self.info[3], self.info[4]) = heard.map_or((0, 0, t.hears as i32, 0), |s| (s.kind as i32, s.turn(self.now) as i32, s.hz as i32, number(s.tone)));
        }
        // For the first time 200 ms after it was tuned, and then eight times a second.
        let since = self.now - self.plays.1;
        if music != 0 && since >= 200 && (since - 200) % 125 < ROUND {
            let there = self.music.iter().find(|s| s.hz == music);
            self.status.dbm = there.map_or(-95, |s| s.dbm - (self.round / SIGNAL % 3) as i16);
            self.status.music = there.is_some() && !self.ui.seeks();
            self.ui.finds(self.status.dbm, &mut self.chip);
        }
        if self.round % BATTERY == 0 && !self.sending && (!self.status.somebody() || self.ui.never_quiet()) {
            // A record is written into blank memory: fewer ones than before means something was saved.
            let ones = |c: &Flash| c.0[OURS as usize..][..16_384].iter().map(|b| b.count_ones()).sum::<u32>();
            let before = ones(&self.chip);
            self.keeper.look(&mut self.chip, &self.ui.kept.write());
            self.info[14] += (before != ones(&self.chip)) as i32;
        }
        if self.round % PICTURE == 0 {
            self.ui.draw(&mut self.lcd, &self.status, &mut self.chip);
        }
        self.dark = self.dark.saturating_sub(ROUND);
        self.round = self.round.wrapping_add(1);
    }
}

/// A tone as one number: tenths of a hertz, or the digits of a digital code after 10,000, or after 20,000 for an inverted one.
fn number(t: Tone) -> i32 {
    let digits = |c: u16| (c >> 6) as i32 * 100 + (c >> 3 & 7) as i32 * 10 + (c & 7) as i32;
    match t {
        Tone::None => 0,
        Tone::Ctcss(t) => t as i32,
        Tone::Dcs(c) => 10_000 + digits(c),
        Tone::DcsInverted(c) => 20_000 + digits(c),
    }
}

static mut PAGE: Option<Page> = None;
static mut CHIP: Option<Flash> = None;

fn page() -> Option<&'static mut Page> {
    unsafe { (*addr_of_mut!(PAGE)).as_mut() }
}

fn chip() -> &'static mut Flash {
    match page() {
        Some(p) => &mut p.chip,
        None => unsafe { (*addr_of_mut!(CHIP)).get_or_insert_with(|| Flash(vec![0xFF; 0x20_0000])) },
    }
}

/// The memory chip, all 2 MB of it. The page puts the lists, the languages and the license questions there before it turns the radio on.
#[no_mangle]
pub extern "C" fn chip_at() -> *mut u8 {
    chip().0.as_mut_ptr()
}

#[no_mangle]
pub extern "C" fn lists_at() -> u32 {
    AT
}

/// Police, fire and towns. A page may put them there when the radio is on already, and tell it so with `lists_came`.
#[no_mangle]
pub extern "C" fn safety_at() -> u32 {
    around::AT
}

#[no_mangle]
pub extern "C" fn lists_came() {
    if let Some(p) = page().filter(|p| p.on) {
        p.ui.lists_came(&mut p.chip);
        // Who's on the air there, too.
        p.settle(p.ui.kept.zip());
    }
}

#[no_mangle]
pub extern "C" fn languages_at() -> u32 {
    LANGUAGES
}

#[no_mangle]
pub extern "C" fn exams_at() -> u32 {
    EXAMS
}

/// Where the radio keeps what the owner set, 16 KB.
#[no_mangle]
pub extern "C" fn settings_at() -> u32 {
    OURS
}

#[no_mangle]
pub extern "C" fn turn_on() {
    let flash = Flash(std::mem::take(&mut chip().0));
    let (friend, was) = page().map_or((None, None), |p| (p.friend, Some((p.said, p.place))));
    let mut new = Page::turn_on(flash, friend);
    if let Some((said, place)) = was.filter(|w| w.0 == new.ui.kept.zip()) {
        new.said = said;
        new.settle(place);
    }
    unsafe { *addr_of_mut!(PAGE) = Some(new) };
}

/// The knob: it saves what's new and goes dark.
#[no_mangle]
pub extern "C" fn turn_off() {
    let Some(p) = page() else { return };
    // This ends a scan: frequency mode is as it was before.
    p.ui.cable(0);
    let kept = p.ui.kept.write();
    p.keeper.save(&mut p.chip, &kept);
    p.lcd.dots.fill(0xFF00_0000);
    (p.on, p.lcd.changed, p.sending, p.status) = (false, true, false, NOTHING);
    p.info[14] += 1;
}

/// As if the first questions were answered: everything ticked, and this ZIP code if there's none yet. For the examples on the page.
/// True: something was new, and the radio has started again.
#[no_mangle]
pub extern "C" fn answer_questions(zip: u32) -> bool {
    let Some(p) = page() else { return false };
    let mut k = p.ui.kept;
    if k.zip().is_none() {
        (k.zips[0], k.place) = (zip, 0);
        // After the three calling channels comes the nearest repeater.
        k.at[1] = 4;
    }
    if k.set_up && k.uses.family && k.uses.ham && k.uses.listen && k.zip() == p.ui.kept.zip() {
        return false;
    }
    (k.set_up, k.uses) = (true, Uses { family: true, ham: true, listen: true });
    p.keeper.save(&mut p.chip, &k.write());
    turn_on();
    true
}

/// A key goes down, or 255: it's let go.
#[no_mangle]
pub extern "C" fn key(k: u32) {
    let Some(p) = page().filter(|p| p.on) else { return };
    if k == p.key {
        return;
    }
    if p.key != NO_KEY && !p.held {
        p.event(Press::Tap);
    }
    (p.key, p.down, p.held) = (k, 0, false);
}

#[no_mangle]
pub extern "C" fn talk(down: bool) {
    let Some(p) = page().filter(|p| p.on) else { return };
    if p.talk != down {
        p.talk = down;
        p.dark = p.light();
        p.ui.talk(down, &p.status, &mut p.chip);
    }
}

/// Somebody speaks into this radio, or stops. Only hands-free listens to it.
#[no_mangle]
pub extern "C" fn speak(on: bool) {
    if let Some(p) = page() {
        p.speaks = on;
    }
}

/// Every tone that began or ended in the speaker since the last time: how many, and then for each of them how long ago that was, in milliseconds, twice that, and one if it began.
#[no_mangle]
pub extern "C" fn tones() -> *const u32 {
    static mut OUT: [u32; 64] = [0; 64];
    // The browser calls from one place only, and reads this before it calls again.
    let out = unsafe { &mut *std::ptr::addr_of_mut!(OUT) };
    out[0] = 0;
    if let Some(p) = page() {
        *out = std::mem::replace(&mut p.tones, [0; 64]);
        for t in &mut out[1..64] {
            *t = p.now.wrapping_sub(*t >> 1) << 1 | *t & 1;
        }
    }
    out.as_ptr()
}

/// The beep that has begun since the last time, if there's one: in how many milliseconds, how many steps it has, and the tone in each of them, in hertz or 0. A step is four milliseconds.
#[no_mangle]
pub extern "C" fn beep() -> *const u32 {
    static mut OUT: [u32; 128] = [0; 128];
    // As above.
    let out = unsafe { &mut *std::ptr::addr_of_mut!(OUT) };
    *out = [0; 128];
    if let Some(p) = page() {
        let [(at, n), next] = p.rang;
        p.rang = [next, (0, 0)];
        if let Some(tune) = (n as usize).checked_sub(1).and_then(|n| beeps::TUNES.get(n)) {
            let (mut player, mut k) = (beeps::Player::NEW, 2);
            while let Some(hz) = player.next(tune) {
                (out[k], k) = (hz, k + 1);
            }
            (out[0], out[1]) = (at.saturating_sub(p.now), k as u32 - 2);
        }
    }
    out.as_ptr()
}

/// Somebody has hidden a transmitter on the channel the radio is on, and the search for it begins. It takes half a minute.
#[no_mangle]
pub extern "C" fn hide() {
    if let Some(p) = page() {
        p.fox = (p.ui.tuning().hears, p.now);
    }
}

/// The weather stations send their alarm: a tone of ten seconds, and then what's coming. For the example half a minute of it.
#[no_mangle]
pub extern "C" fn storm() {
    if let Some(p) = page() {
        p.alarm = p.now + 30_000;
    }
}

/// The radio speaks this language from now on, by its number in `firmware/languages` (0 is English), as if its owner had chosen it. For a page in that language. Before the radio is
/// turned on for the first time it's the one that its list of languages begins with.
#[no_mangle]
pub extern "C" fn language(number: u32) {
    let c = chip();
    let (mut keeper, kept) = Keeper::open(c);
    let new = Kept { lang: number as u8, ..kept.map_or(Kept::NEW, |b| Kept::read(&b)) };
    keeper.save(c, &new.write());
    let Some(p) = page() else { return };
    (p.keeper, p.ui.kept.lang) = (keeper, number as u8);
    p.ui.speak(Lang::read(&mut p.chip, number as u8, Box::leak(Box::new([0; words::ROOM]))));
}

/// Whoever uses the channel the radio is on says something, for some seconds from now on. For the examples.
#[no_mangle]
pub extern "C" fn somebody_talks() {
    let Some(p) = page() else { return };
    let (hears, now) = (p.ui.tuning().hears, p.now);
    let Some(turn) = p.air.iter().find(|s| s.hz == hears && s.every > 0).map(|s| s.shift) else { return };
    for s in p.air.iter_mut().filter(|s| s.shift == turn) {
        (s.shift, s.lasts) = (s.every - now % s.every, s.lasts.max(8_500));
    }
}

/// A long drive: from now on the radio is around this ZIP code, whatever it thinks.
#[no_mangle]
pub extern "C" fn drive(zip: u32) {
    let Some(p) = page() else { return };
    p.said = p.ui.kept.zip();
    p.settle(Some(zip));
}

/// The friend's radio next to this one: on the air on a family channel with a code, or 0 for silent.
#[no_mangle]
pub extern "C" fn friend(channel: u32, code: u32) {
    let Some(p) = page() else { return };
    p.friend = (1..=22).contains(&channel).then(|| Station::new(family::hears(channel as u8), -28, beowulf_core::codes::tone(code as u8), Kind::Friend));
}

/// Time passes, in milliseconds. True: there's a new picture.
#[no_mangle]
pub extern "C" fn run(ms: u32) -> bool {
    let Some(p) = page() else { return false };
    if p.on {
        p.left += ms.min(500);
        while p.left >= ROUND && p.on {
            p.left -= ROUND;
            p.step();
        }
    }
    let p = page().unwrap();
    std::mem::take(&mut p.lcd.changed)
}

#[no_mangle]
pub extern "C" fn screen() -> *const u32 {
    page().map_or(std::ptr::null(), |p| p.lcd.dots.as_ptr())
}

/// 16 numbers: the lights (1 green, 2 red, 4 display, 8 flashlight, 16 turned on, 32 the alarm, 64 everything is unlocked for an emergency); who is heard, or who's encrypted, which transmission of theirs, on how many hertz,
/// with which tone; what the radio sends on, its power (0 to 2) and tone; the ZIP code; the nearest repeater's hertz; 1 if talking on family radio is
/// switched on, 2 if the storm alert is, 4 with a ham license, and 8 if the owner has said who they are, for short texts; the letter of the touch tone it sends, or 0; 1 if the friend has just written;
/// 1 while the beacon with its Morse can be heard, 2 while somebody turns around with the radio to find a transmitter, 4 while they walk towards it; how many times something was saved; whether a notice is on the screen that talking is off.
#[no_mangle]
pub extern "C" fn info() -> *const i32 {
    let Some(p) = page() else { return std::ptr::null() };
    let lit = p.on && (p.dark > 0 || p.ui.light() == 0 && !p.ui.hides());
    let lights = [p.status.audio, p.sending, lit, p.on && p.ui.lamp(), p.on, p.on && p.ui.alarms(), p.ui.kept.owner.anywhere];
    p.info[0] = lights.iter().rev().fold(0, |n, &on| n << 1 | on as i32);
    if !p.status.audio {
        // Who's encrypted isn't heard, but the page says what the padlock means.
        p.info[1] = if p.status.digital == Digital::Secret { Kind::Secret as i32 } else { 0 };
        if p.status.music {
            (p.info[1], p.info[2]) = (Kind::Music as i32, (p.now / 9_000 + p.plays.0 / 200_000) as i32);
        }
    }
    if !p.sending {
        (p.info[5], p.info[11]) = (0, 0);
    }
    p.info[8] = p.ui.kept.zip().unwrap_or(0) as i32;
    // What an example types: the nearest repeater, right behind the one ham whom no list knows. Without lists it's that one.
    p.info[9] = p.air.iter().filter(|s| s.kind == Kind::Ham).take(2).last().map_or(0, |s| s.hz as i32);
    let named = !matches!(p.chip.0[TEXTS as usize + 0x4002], 0 | 0xFF);
    p.info[10] = p.ui.kept.owner.family_talk as i32 | (p.ui.kept.storm as i32) << 1 | (p.ui.kept.owner.ham as i32) << 2 | (named as i32) << 3;
    p.info[13] = p.asked.is_some_and(|(q, _)| matches!(q, Probe::Sideband(hz) if hz.abs_diff(BEACON.0) <= 3_000)) as i32;
    // The search for a hidden transmitter: 2 while somebody turns around, 4 while they walk.
    if p.asked.is_some_and(|(q, _)| matches!(q, Probe::Trace(_))) && p.fox.0 != 0 && p.now.wrapping_sub(p.fox.1) < FOX_LASTS {
        p.info[13] |= if p.now.wrapping_sub(p.fox.1) < 10_500 { 2 } else { 4 };
    }
    p.info[12] = (p.ui.texts() && p.wrote.0 > 0 && p.now - p.wrote.1 < 8_000) as i32;
    p.info[15] = matches!(p.ui.notice(), Some(Notice::NoTalking(_))) as i32;
    p.info.as_ptr()
}
