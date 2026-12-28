//! Every word on the screen, in every language, in one place. `#` stands for a number.
//!
//! English is part of the program, packed to two thirds. The other languages here are made into files (`cargo run --example language`), which the loader puts
//! into the memory chip. The radio puts the words of the chosen one into its working memory when it's turned on. So a language costs the program nothing.
//!
//! The third column is the room a word has, in dots. The test at the bottom measures all languages against it.

use crate::codes::Tone;
use crate::font::Font;
use crate::lists::Near;
use crate::memory::{checksum, Memory};
use crate::pairs::PAIRS;
use crate::rules::is_music;

/// The words of one language, one after the other, each closed by a zero.
#[derive(Clone, Copy)]
pub struct Lang(&'static [u8]);

/// Where the languages lie in the memory chip, 4 KB each: behind the lists and the parts of the program that are fetched from there (`extra::AT`). Behind them come the large
/// letters (`font::LARGE_AT`).
pub const LANGUAGES: u32 = 0x0B_8000;
pub const SPACE: u32 = 4_096;
pub const SLOTS: u8 = 5;
/// A language's file begins with `BEOW`, the checksum of the English words it was made for, its length, its name in 16 bytes, and the
/// checksum of the words. Then come the words.
pub const HEAD_SIZE: usize = 28;
/// The room for one in the working memory.
pub const ROOM: usize = 3_584;

impl Lang {
    /// What a radio speaks before its words are there: nothing, so it mustn't. Tests and pictures begin with English.
    pub const START: Lang = Lang(if cfg!(any(test, feature = "picture")) { ENGLISH.as_bytes() } else { &[] });

    pub fn text(self, w: Word) -> &'static str {
        let b = self.0;
        let (mut from, mut nth) = (0, w as usize);
        while nth > 0 {
            nth -= (b[from] == 0) as usize;
            from += 1;
        }
        let mut to = from;
        while b[to] != 0 {
            to += 1;
        }
        // Zeros stand between whole words, so this cuts no letter in two. That they're letters at all was checked in `load`.
        unsafe { core::str::from_utf8_unchecked(&b[from..to]) }
    }

    /// Puts the language in this slot, from 1, into `room`. English for 0, and if there's none, or if it was made for another version of the words.
    pub fn read<M: Memory>(m: &mut M, slot: u8, room: &'static mut [u8; ROOM]) -> Lang {
        let n = match load(m, slot, room) {
            Some(n) => n,
            None => PACKED.iter().fold(0, |n, &b| unpack(b, room, n)),
        };
        Lang(&room[..n])
    }
}

/// A language from the memory chip: how many bytes it has.
fn load<M: Memory>(m: &mut M, slot: u8, room: &mut [u8; ROOM]) -> Option<usize> {
    let head = head(m, slot)?;
    let at = LANGUAGES + ((slot - 1) % SLOTS) as u32 * SPACE;
    let word = |i: usize| u16::from_le_bytes([head[i], head[i + 1]]);
    let b = room.get_mut(..word(6) as usize)?;
    m.read(at + HEAD_SIZE as u32, b);
    (checksum(b) == word(24) && whole(b)).then_some(b.len())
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
/// Which English words a language was made for.
const VERSION: u16 = checksum(ENGLISH.as_bytes());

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

fn head<M: Memory>(m: &mut M, slot: u8) -> Option<[u8; HEAD_SIZE]> {
    let mut b = [0; HEAD_SIZE];
    m.read(LANGUAGES + (slot.checked_sub(1)? % SLOTS) as u32 * SPACE, &mut b);
    (&b[..4] == b"BEOW" && u16::from_le_bytes([b[4], b[5]]) == VERSION).then_some(b)
}

/// Which slots have a language this program can speak, a bit for each.
pub fn languages<M: Memory>(m: &mut M) -> u8 {
    (1..=SLOTS).filter(|&n| head(m, n).is_some()).fold(0, |bits, n| bits | 1 << (n - 1))
}

/// A language's own name for itself.
pub fn name_of<M: Memory>(m: &mut M, slot: u8, t: &mut Line) {
    match head(m, slot) {
        Some(b) if whole_letters(&b[8..24]) => t.own_letters(&b[8..24]),
        _ => t.add("English"),
    };
}

/// Only letters of one or two bytes, none of them cut.
fn whole_letters(b: &[u8]) -> bool {
    let mut second = false;
    for &c in b {
        second = match (second, c) {
            (false, 0..=0x7F) | (true, 0x80..=0xBF) => false,
            (false, 0xC2..=0xDF) => true,
            _ => return false,
        }
    }
    !second
}

/// As many words as there should be, each closed.
fn whole(b: &[u8]) -> bool {
    whole_letters(b) && b.iter().filter(|&&c| c == 0).count() == COUNT && b.last() == Some(&0)
}

macro_rules! words {
    ($($(#[$doc:meta])* $id:ident $font:ident $room:literal $en:literal $es:literal;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum Word { $($(#[$doc])* $id),* }

        const COUNT: usize = [$(Word::$id),*].len();

        // One long text each, every word closed by a zero. A list of texts would take 8 bytes more for each word.
        const ENGLISH: &str = concat!($($en, "\0"),*);
        #[cfg(any(test, feature = "picture"))]
        pub const SPANISH: &str = concat!($($es, "\0"),*);

        /// Each word's name, font and room.
        #[cfg(test)]
        const TABLE: &[(&str, &str, i16)] = &[$((stringify!($id), stringify!($font), $room)),*];
    };
}

words! {
    // the groups, in the top bar and in their list
    Family       HEAD  70  "Family"              "Familia";
    Ham          HEAD  70  "Ham"                 "Ham";
    Mine         HEAD  70  "Mine"                "Míos";
    Caught       HEAD  70  "Heard"               "Oídos";
    Music        HEAD  70  "FM radio"            "Radio FM";
    Groups       BODY  84  "Groups"              "Grupos";
    Nothing      BODY  60  "none"                "ninguno";
    // channels that come with the radio
    CallingTwo     HEAD 144  "Calling 2 m"       "Llamada 2 m";
    CallingSeventy HEAD 144  "Calling 70 cm"     "Llamada 70 cm";
    CallingOne     HEAD 144  "Calling 1.25 m"    "Llamada 1.25 m";
    Weather        HEAD 144  "Weather #"         "Tiempo #";
    AirEmergency   HEAD 144  "Air emergency"     "Emergencia aérea";
    AirToAir       HEAD 144  "Plane to plane"    "Entre aviones";
    Helicopters    HEAD 144  "Helicopters"       "Helicópteros";
    SmallAirfields HEAD 144  "Small airfields"   "Aeródromos";
    Boats          HEAD 144  "Boats #"           "Barcos #";
    CoastGuard     HEAD 144  "Coast Guard"       "Guardacostas";
    SpaceStation   HEAD 144  "Space station"     "Estación espacial";
    Emergency      HEAD  84  "Emergency"         "Emergencia";
    Train          HEAD 144  "Trains #"          "Trenes #";
    // who else is on the air
    Aircraft       HEAD 144  "Aircraft"          "Aviones";
    SomeBoats      HEAD 144  "Boats"             "Barcos";
    Trains         HEAD 144  "Trains"            "Trenes";
    Unknown        HEAD 144  "Unknown"           "Desconocido";
    // north and so on, clockwise
    Ways         BODY 156  "N NE E SE S SW W NW" "N NE E SE S SO O NO";
    // what a channel of the lists is for, beside its frequency
    Forecast     BODY  90  "Weather"             "Tiempo";
    Tower        BODY  90  "Tower"               "Torre";
    Traffic      BODY  90  "Pilots"              "Pilotos";
    Approach     BODY  90  "Approach"            "Aproximación";
    AirWeather   BODY  90  "Weather AM"          "Tiempo AM";
    Ground       BODY  90  "Ground"              "Tierra";
    // the channel screen
    Code         HEAD  78  "Code #"              "Código #";
    NoCode       HEAD  78  "No code"             "Sin código";
    Quiet        BODY  49  "Quiet"               "Libre";
    Hearing      BODY  49  "Hearing"             "Oyendo";
    /// Hands-free is waiting for a voice.
    Speak        BODY  49  "Speak"               "Habla";
    /// Somebody is on the channel, but with another code.
    Others       BODY  49  "Others"              "Otros";
    NothingYet   BODY 148  "Nothing heard yet"   "Nada oído todavía";
    HeardNow     BODY 148  "Heard just now"      "Oído ahora mismo";
    HeardMinutes BODY 148  "Last heard # min ago" "Oído hace # min";
    HeardHours   BODY 148  "Last heard # h ago"  "Oído hace # h";
    // the same, shorter, beside a distance
    NotYet       BODY  88  "Not heard"           "Sin oír";
    Now          BODY  88  "Heard now"           "Oído ahora";
    Minutes      BODY  88  "Heard # min"         "Oído # min";
    Hours        BODY  88  "Heard # h"           "Oído # h";
    // talking
    YoureOn      HEAD  90  "You're on"           "Estás al aire";
    ChannelNo    NAME 140  "Channel #"           "Canal #";
    LetGo        BODY 156  "Let go to listen"    "Suelta para oír";
    Pause        BODY 156  "Pause to listen"     "Pausa para oír";
    SecondsLeft  BODY 148  "# s left"            "Quedan # s";
    // why not
    TalkOff      HEAD 150  "Talking is off"      "No puedes hablar";
    CanListen    BODY 156  "You can listen."     "Puedes escuchar.";
    WhyFamily    BODY 156  "Family channel."     "Canal familiar.";
    WhyAircraft  BODY 156  "Aircraft channel."   "Canal de aviones.";
    WhyWeather   BODY 156  "Weather channel."    "Canal del tiempo.";
    WhyBoats     BODY 156  "Boat channel."       "Canal de barcos.";
    WhyTrains    BODY 156  "Train channel."      "Canal de trenes.";
    WhyMusic     BODY 156  "FM station."         "Emisora FM.";
    WhyOther     BODY 156  "Not for this radio." "No es para este radio.";
    WhyLocked    BODY 156  "Set to listen only." "Solo para escuchar.";
    HamNeeds     BODY 156  "Talking here takes"  "Hablar aquí requiere";
    HamLicense   BODY 156  "a ham license."      "licencia de ham.";
    GmrsNeeds    BODY 156  "Repeaters take a"    "Los repetidores piden";
    GmrsLicense  BODY 156  "GMRS license."       "licencia GMRS.";
    // an emergency
    Help         HEAD 150  "Loud alarm"          "Alarma fuerte";
    Help1        BODY 156  "Talk on any channel," "Abre todos los canales";
    Help2        BODY 156  "only to save a life." "solo para salvar vidas";
    // the owner wants more
    Loud         HEAD 150  "High power"          "Potencia alta";
    Loud1        BODY 156  "More than the rules" "Más de lo que las";
    Loud2        BODY 156  "allow here."         "reglas permiten aquí.";
    TimesUp      HEAD 150  "Time's up"           "Se acabó el tiempo";
    TimesUp1     BODY 156  "Stop for a moment,"  "Para un momento";
    TimesUp2     BODY 156  "then go on."         "y luego sigue.";
    Flat         HEAD 150  "Battery too low"     "Batería muy baja";
    Flat1        BODY 156  "Charge it to talk."  "Cárgala para hablar.";
    NoTable      HEAD 150  "Can't talk"          "No se puede hablar";
    NoTable1     BODY 156  "Power table missing." "Falta la calibración.";
    Empty        HEAD 150  "Nothing here yet"    "Aún no hay nada";
    Empty1       BODY 156  "Load your channels"  "Carga tus canales";
    Empty2       BODY 156  "with CHIRP."         "con CHIRP.";
    NoLists      HEAD 150  "No lists yet"        "Aún sin listas";
    NoLists1     BODY 156  "Load them from"      "Cárgalas desde";
    NoLists2     BODY 156  "a computer."         "una computadora.";
    // switching talking on
    TalkTitle    BODY 120  "Talk on Family"      "Hablar en Familia";
    TalkLine1    BODY 156  "The FCC allows only" "La FCC solo permite";
    TalkLine2    BODY 156  "approved radios here." "radios aprobados aquí.";
    TalkLine3    BODY 156  "This one isn't. GMRS" "Este no lo es. GMRS";
    TalkLine4    BODY 156  "also needs a license." "pide además licencia.";
    // licenses
    Licenses     BODY  84  "Licenses"            "Licencias";
    WhichHave    HEAD 150  "Which do you have?"  "¿Cuáles tienes?";
    Gmrs         BODY 100  "GMRS"                "GMRS";
    NoneEmpty    BODY 156  "None? Tick nothing."  "¿Ninguna? No marques.";
    Both         BODY  60  "both"                "ambas";
    NoLicense    BODY  60  "none"                "ninguna";
    // the first questions
    SetUp        BODY  84  "Set up"              "Empezar";
    WhatFor      HEAD 150  "What's it for?"      "¿Para qué es?";
    UseFamily    BODY 120  "Family & friends"    "Familia y amigos";
    UseHam       BODY 120  "Ham radio"           "Radioafición";
    Frequency    HEAD  84  "Frequency"           "Frecuencia";
    UseListen    BODY 120  "Just listening"      "Solo escuchar";
    WhereAre     HEAD 150  "Where are you?"      "¿Dónde estás?";
    TypeZip      BODY 156  "Type your ZIP code"  "Escribe tu ZIP";
    NoZip        BODY 156  "No such ZIP code"    "Ese ZIP no existe";
    FoundZip     BODY 156  "Found it"            "Encontrado";
    NearZip      BODY 156  "The nearest one"     "El más cercano";
    NearBy       BODY  70  "Near"                "Cerca de";
    Repeaters    BODY 110  "Repeaters"           "Repetidores";
    Airports     BODY 110  "Airports"            "Aeropuertos";
    Stations     BODY 123  "Weather radio"       "Radio del tiempo";
    // places
    Places       BODY  84  "Places"              "Lugares";
    Home         BODY  90  "Home"                "Casa";
    Work         BODY  90  "Work"                "Trabajo";
    Weekend      BODY  90  "Weekend"             "Descanso";
    Vacation     BODY  90  "Vacation"            "Vacaciones";
    Trip         BODY  90  "On the way"          "De viaje";
    // the options of a channel
    OptCode      BODY  80  "Code"                "Código";
    OptPower     BODY  80  "Power"               "Potencia";
    OptTalking   BODY  80  "Talking"             "Hablar";
    OptLicense   BODY  80  "License"             "Licencia";
    OptSquelch   BODY  80  "Squelch"             "Silenciador";
    OptMatch     BODY 100  "Match a radio"       "Igualar radio";
    OptExtras    BODY 100  "Extras"              "Extras";
    OptBoth      BODY  80  "Watch two"           "Vigilar dos";
    OptDirect    BODY 100  "Hear directly"       "Oír directo";
    OptKeep      BODY 130  "Keep in Mine"        "Guardar en Míos";
    OptEdit      BODY 100  "Change it"           "Cambiarlo";
    OptShift     BODY  80  "Shift"               "Salto";
    OptTone      BODY  80  "Tone"                "Tono";
    OptWidth     BODY  80  "Width"               "Ancho";
    OptStep      BODY  80  "Step"                "Paso";
    Wide         BODY  60  "wide"                "ancho";
    Narrow       BODY  60  "narrow"              "estrecho";
    // the settings
    Settings     BODY  84  "Settings"            "Ajustes";
    SetLight     BODY  80  "Light"               "Luz";
    SetBeep      BODY  80  "Key beep"            "Pitido";
    SetLimit     BODY  80  "Talk limit"          "Límite";
    SetSaver     BODY 100  "Battery saver"       "Ahorro";
    SetVoice     BODY  90  "Hands-free"          "Manos libres";
    SetStorm     BODY 100  "Storm alert"         "Aviso tormenta";
    Storm1       BODY 156  "Listen to what the"  "Escucha lo que dice";
    Storm2       BODY 156  "station says."       "la emisora.";
    SetLanguage  BODY  80  "Language"            "Idioma";
    SetQuestions BODY 130  "Set up again"        "Empezar otra vez";
    SetAbout     BODY 100  "About"               "Acerca de";
    Always       BODY  60  "always"              "siempre";
    // scanning
    Scanning     BODY  84  "Scanning"            "Buscando";
    Looking      BODY 112  "Looking around"      "Explorando";
    KeyStay      BODY  56  "Stay"                "Quedarse";
    KeyStop      BODY  56  "Stop"                "Parar";
    // the busy view
    TalkingNow   BODY  80  "Talking now"         "Hablan";
    // a computer works on the radio
    Computer     BODY  84  "Computer"            "Computadora";
    Connected    HEAD 150  "Connected"           "Conectado";
    LeaveOn      BODY 156  "Leave the radio on."  "No apagues el radio.";
    // little notices
    Locked       HEAD 150  "Keys are locked"     "Teclas bloqueadas";
    Locked1      BODY 156  "Hold * to unlock."   "Mantén * pulsada";
    Locked2      BODY 156  "Talking works."      "para desbloquear.";
    Kept_        HEAD 150  "Kept as channel #"   "Guardado: canal #";
    Kept1        BODY 156  "Now it's in Mine."   "Ahora está en Míos.";
    Elsewhere    HEAD 150  "Somewhere new?"      "¿Otro lugar?";
    Elsewhere1   BODY 156  "The weather stations" "Las emisoras de aquí";
    Elsewhere2   BODY 156  "aren't the usual ones." "no son las de siempre.";
    BackAgain    HEAD 150  "Back again?"         "¿De vuelta?";
    Both1        BODY 156  "First go to the other" "Primero ve al otro";
    Both2        BODY 156  "channel and back."   "canal y vuelve.";
    Full         HEAD 150  "No room left"        "No queda sitio";
    Full1        BODY 156  "Mine is full."       "Míos está lleno.";
    Blank        BODY  21  ""                    "";
    /// The squelch is held open.
    Open         BODY  49  "Open"                "Abierto";
    /// Without the repeater in between.
    Direct       BODY  49  "Direct"              "Directo";
    Low          BODY  60  "low"                 "baja";
    Mid          BODY  60  "medium"              "media";
    High         BODY  60  "high"                "alta";
    On           BODY  60  "on"                  "sí";
    Off          BODY  60  "off"                 "no";
    // choosing a number
    HearsAll     BODY 156  "Hears everybody"     "Oye a todos";
    SameNumber   BODY 156  "Same on most brands" "Igual en casi todos";
    OtherNumber  BODY 156  "Differs by brand"    "Varía según la marca";
    SquelchOpen  BODY 156  "Always open: noise"  "Abierto: se oye ruido";
    SquelchLow   BODY 156  "Hears weak signals"  "Oye señales débiles";
    SquelchMid   BODY 156  "Weak ones drop out"  "Omite las débiles";
    SquelchHigh  BODY 156  "Only strong signals" "Solo señales fuertes";
    // beside the key pictures at the bottom
    KeyChannel   BODY  56  "Channel"             "Canal";
    KeyOptions   BODY  56  "Options"             "Opciones";
    KeyBack      BODY  49  "Back"                "Atrás";
    KeyOpen      BODY  56  "Open"                "Abrir";
    KeyChoose    BODY  56  "Choose"              "Elegir";
    KeyChange    BODY  56  "Change"              "Cambiar";
    KeyKeep      BODY  56  "Keep"                "Guardar";
    KeySwitchOn  BODY  70  "Switch on"           "Activar";
    KeyLicense   BODY  63  "License"             "Licencia";
    KeyTick      BODY  56  "Tick"                "Marcar";
    KeyDone      BODY  49  "Done"                "Listo";
    KeyNext      BODY  56  "Next"                "Sigue";
    KeySkip      BODY  56  "Skip"                "Saltar";
    KeyDelete    BODY  56  "Delete"              "Borrar";
    KeyStart     BODY  56  "Start"               "Empezar";
    KeyNewZip    BODY  56  "New ZIP"             "Otro ZIP";
    KeyGo        BODY  56  "Go here"             "Ir aquí";
}

/// The file of a language, as the loader puts it into the memory chip.
#[cfg(any(test, feature = "picture"))]
pub fn file(name: &str, words: &str) -> Vec<u8> {
    let mut head = b"BEOW".to_vec();
    head.extend(VERSION.to_le_bytes());
    head.extend((words.len() as u16).to_le_bytes());
    head.extend(name.bytes().chain(std::iter::repeat(b' ')).take(16));
    head.extend(checksum(words.as_bytes()).to_le_bytes());
    head.extend([0xFF; 2]);
    head.extend(words.bytes());
    head
}

/// Everything from `extra::AT` on, as the loader puts it into the memory chip: the parts of the program and their words, these languages, the large letters, and at the very end
/// a checksum for the loader.
#[cfg(any(test, feature = "picture"))]
pub fn pack(languages: &[Vec<u8>], parts: &[u8]) -> Vec<u8> {
    use crate::extra::{AT, SECTOR, SECTORS};
    use crate::font::{LARGE_AT, LARGE_END};
    assert!(languages.len() <= SLOTS as usize && parts.len() <= (SECTORS - 1) * SECTOR);
    let mut b = vec![0xFF; (LARGE_END - AT) as usize];
    b[..parts.len()].copy_from_slice(parts);
    let words = crate::extra_words::pack();
    b[(crate::extra_words::AT - AT) as usize..][..words.len()].copy_from_slice(&words);
    for (i, l) in languages.iter().enumerate() {
        b[(LANGUAGES - AT) as usize + i * SPACE as usize..][..l.len()].copy_from_slice(l);
    }
    let letters = include_bytes!("large.bin");
    b[(LARGE_AT - AT) as usize..][..letters.len()].copy_from_slice(letters);
    let end = b.len() - 2;
    let sum = checksum(&b[..end]).to_be_bytes();
    b[end..].copy_from_slice(&sum);
    b
}

#[cfg(any(test, feature = "picture"))]
impl Lang {
    pub const ENGLISH: Lang = Lang(ENGLISH.as_bytes());
    pub const SPANISH: Lang = Lang(SPANISH.as_bytes());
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
    pub fn add(&mut self, s: &str) -> &mut Self {
        for c in s.chars() {
            self.letter(c);
        }
        self
    }

    fn letter(&mut self, c: char) {
        let mut u = [0; 4];
        let u = c.encode_utf8(&mut u).as_bytes();
        if let Some(room) = self.b.get_mut(self.n..self.n + u.len()) {
            room.copy_from_slice(u);
            self.n += u.len();
        }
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
    pub fn with(&mut self, s: &str, n: u32) -> &mut Self {
        for c in s.chars() {
            if c == '#' {
                self.number(n, 1);
            } else {
                self.letter(c);
            }
        }
        self
    }

    /// A frequency as 146.520, 462.6625 or 446.00625: three decimals, and more if it has them. FM stations are known by one: 88.5.
    pub fn frequency(&mut self, hz: u32) -> &mut Self {
        if is_music(hz) {
            return self.number(hz / 1_000_000, 1).add(".").number(hz / 100_000 % 10, 1);
        }
        self.number(hz / 1_000_000, 1).add(".").number(hz / 1_000 % 1_000, 3);
        if hz % 1_000 != 0 {
            self.number(hz / 100 % 10, 1);
        }
        if hz % 100 != 0 {
            self.number(hz / 10 % 10, 1);
        }
        self
    }

    /// The step from hearing to talking as hams write it: -0.6 or +5. Nothing if there's none.
    pub fn shift(&mut self, hears: u32, talks: u32) -> &mut Self {
        if talks == 0 || talks == hears {
            return self;
        }
        let by = hears.abs_diff(talks) / 1_000;
        self.add(if talks > hears { "+" } else { "-" }).number(by / 1_000, 1);
        let mut rest = by % 1_000;
        if rest > 0 {
            self.add(".");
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
            Tone::Ctcss(tenths) => self.number(tenths as u32 / 10, 1).add(".").number(tenths as u32 % 10, 1).add(" Hz"),
            Tone::Dcs(code) => self.add("DCS ").octal(code),
            Tone::DcsInverted(code) => self.add("DCS ").octal(code).add("i"),
        }
    }

    /// The same without the unit, for a crowded line: T100.0, D023.
    pub fn short_tone(&mut self, t: Tone) -> &mut Self {
        match t {
            Tone::None => self,
            Tone::Ctcss(tenths) => self.add("T").number(tenths as u32 / 10, 1).add(".").number(tenths as u32 % 10, 1),
            Tone::Dcs(code) => self.add("D").octal(code),
            Tone::DcsInverted(code) => self.add("D").octal(code).add("i"),
        }
    }

    /// 10 mi NW.
    pub fn distance(&mut self, near: &Near, lang: Lang) -> &mut Self {
        let miles = near.miles();
        if miles == 0 {
            self.add("<1 mi ");
        } else {
            self.number(miles, 1).add(" mi ");
        }
        // The way-th word of a line of eight.
        let mut left = near.way & 7;
        for c in lang.text(Word::Ways).chars() {
            if c == ' ' {
                if left == 0 {
                    break;
                }
                left -= 1;
            } else if left == 0 {
                self.letter(c);
            }
        }
        self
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

    /// Letters whose wholeness was checked, without the spaces at their end.
    fn own_letters(&mut self, b: &[u8]) -> &mut Self {
        let end = b.iter().rposition(|&c| c != b' ').map_or(0, |i| i + 1).min(self.b.len() - self.n);
        self.b[self.n..self.n + end].copy_from_slice(&b[..end]);
        self.n += end;
        self
    }

    /// A word of an extra, straight from the memory chip: up to the first zero. A question mark if that isn't letters.
    #[cfg(target_arch = "arm")]
    pub fn extra(&mut self, b: &[u8]) -> &mut Self {
        let n = b.iter().position(|&c| c == 0).unwrap_or(0);
        self.own_letters(if whole_letters(&b[..n]) { &b[..n] } else { b"?" })
    }

    /// At most so many letters, for the owner's channels, which know no others than these.
    pub fn letters(&self, most: usize) -> &[u8] {
        let n = self.b[..self.n].iter().take(most).take_while(|c| c.is_ascii()).count();
        &self.b[..n]
    }

    pub fn ascii(&mut self, c: u8) {
        if let Some(room) = self.b.get_mut(self.n).filter(|_| c.is_ascii()) {
            *room = c;
            self.n += 1;
        }
    }

    /// Shortens the text until it fits: by whole words, or by letters if it's one long word.
    pub fn fit(&mut self, f: &Font, room: i16) {
        while f.width(self.as_str()) > room && self.n > 0 {
            match self.b[..self.n].iter().rposition(|&c| c == b' ') {
                Some(space) if space > 2 => self.n = space,
                _ => {
                    self.n -= 1;
                    // The first byte of a letter ends it, the others begin with 10.
                    while self.n > 0 && self.b[self.n] & 0xC0 == 0x80 {
                        self.n -= 1;
                    }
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

    pub fn as_str(&self) -> &str {
        // Only whole letters were added.
        unsafe { core::str::from_utf8_unchecked(&self.b[..self.n]) }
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
    use crate::fonts::{BODY, HEAD, NAME};

    #[test]
    fn every_word_fits_in_every_language() {
        let list = |all: &'static str| all.split_terminator('\0').collect::<Vec<_>>();
        let (english, spanish) = (list(ENGLISH), list(SPANISH));
        assert_eq!((english.len(), spanish.len()), (TABLE.len(), TABLE.len()));
        assert_eq!((Lang::ENGLISH.text(Word::Family), Lang::SPANISH.text(Word::KeyGo)), (english[0], *spanish.last().unwrap()));
        let mut bad = Vec::new();
        for (i, (id, font, room)) in TABLE.iter().enumerate() {
            for (lang, words) in [("English", &english), ("Spanish", &spanish)] {
                // The longest number each can show: codes to 121, minutes to 59.
                let text = words[i].replace('#', if id.contains("Code") { "121" } else if *id == "ChannelNo" { "22R" } else { "59" });
                let font: &Font = match *font {
                    "HEAD" => &HEAD,
                    "NAME" => &NAME,
                    _ => &BODY,
                };
                let w = font.width(&text);
                if w > *room {
                    bad.push(format!("{id} in {lang}: {text:?} takes {w} of {room}"));
                }
                if let Some(c) = text.chars().find(|&c| !font.has(c)) {
                    bad.push(format!("{id} in {lang}: the font has no {c:?}"));
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Into the memory chip and back. Whatever is wrong with the file, the radio stays with English.
    #[test]
    fn a_language_from_the_memory_chip() {
        let mut m = crate::memory::Chip::blank();
        let room = || Box::leak(Box::new([0; ROOM]));
        let f = file("Español", SPANISH);
        assert!(f.len() < SPACE as usize && SPANISH.len() <= ROOM && ENGLISH.len() <= ROOM, "{} bytes", SPANISH.len());
        let english = |m: &mut crate::memory::Chip, slot| Lang::read(m, slot, room()).0 == ENGLISH.as_bytes();
        assert!(english(&mut m, 1) && english(&mut m, 0));
        assert!(PACKED.len() + 2 * PAIRS.len() < ENGLISH.len() * 3 / 4, "{} of {}: run tools/pairs.py", PACKED.len(), ENGLISH.len());
        let at = (LANGUAGES + SPACE) as usize;
        m.bytes[at..at + f.len()].copy_from_slice(&f);
        let l = Lang::read(&mut m, 2, room());
        assert_eq!((l.text(Word::Mine), l.text(Word::KeyGo)), ("Míos", "Ir aquí"));
        for i in (0..f.len()).filter(|i| !(8..24).contains(i) && !(26..28).contains(i)) {
            m.bytes[at + i] ^= 0x10;
            assert!(english(&mut m, 2), "byte {i} is wrong and it was taken");
            m.bytes[at + i] ^= 0x10;
        }
        assert!(!whole(b"a\0b") && !whole(&[0xC3; COUNT]) && whole(&[0; COUNT]) && !whole(&[0; COUNT + 1]));
    }

    #[test]
    fn numbers_and_frequencies() {
        let f = |hz| Line::new().frequency(hz).as_str().to_string();
        assert_eq!((f(462_662_500), f(146_520_000), f(446_006_250), f(27_185_000)), ("462.6625".into(), "146.520".into(), "446.00625".into(), "27.185".into()));
        assert_eq!(Line::new().word(Word::HeardMinutes, Lang::ENGLISH, 3).as_str(), "Last heard 3 min ago");
        assert_eq!(Line::new().word(Word::Code, Lang::SPANISH, 121).as_str(), "Código 121");
        let shift = |a, b| Line::new().shift(a, b).as_str().to_string();
        assert_eq!(shift(146_910_000, 146_310_000) + &shift(462_550_000, 467_550_000) + &shift(1, 1) + &shift(146_520_000, 0), "-0.6+5");
        assert_eq!(shift(224_100_000, 222_500_000) + &shift(53_050_000, 53_000_000) + &shift(1_293_120_000, 1_273_095_000), "-1.6-0.05-20.025");
        let tone = |t| Line::new().tone(t).as_str().to_string() + " " + Line::new().short_tone(t).as_str();
        assert_eq!((tone(Tone::Ctcss(770)), tone(Tone::Dcs(0o023)), tone(Tone::DcsInverted(0o754))), ("77.0 Hz T77.0".into(), "DCS 023 D023".into(), "DCS 754i D754i".into()));
        assert_eq!(Line::new().own(b"Long Lake   ").as_str(), "Long Lake");
        // Letters of the text font are 7 dots wide.
        let fit = |s, room| {
            let mut t = Line::new();
            t.add(s).fit(&BODY, room);
            t.as_str().to_string()
        };
        assert_eq!((fit("Kenmore Air Hbr", 105), fit("Kenmore Air Hbr", 90), fit("Aeródromo", 28), fit("St Louis", 50), fit("x", 0)), ("Kenmore Air Hbr".into(), "Kenmore Air".into(), "Aeró".into(), "St Loui".into(), "".into()));
        assert_eq!(Line::new().number(0, 1).number(7, 3).as_str(), "0007");
    }
}
