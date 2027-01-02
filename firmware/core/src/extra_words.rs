//! The words of the parts in the memory chip (`extra.rs`). They're in the memory chip, too: English before the large letters, and those of any other language with that (`tongues.rs`). They're read from
//! there when they're painted. So unlike the words of `words.rs` they cost the program nothing, not even in English.

#[cfg(any(test, feature = "letters"))]
use crate::letters;
use crate::memory::Memory;
use crate::words::Line;

/// The longest one, in bytes. There they lie one after the other, each closed by a zero, and before them all two bytes for each: where it begins, from here on.
pub const WIDE: usize = 24;
/// And behind them all what the terms of the ham lingo mean (`lingo.rs`): texts of several lines.
pub const LONG: usize = 80;
/// Where the English ones lie: before the large letters (`font.rs`), with room for 20 KB.
pub const AT: u32 = 0x0B_8000;

macro_rules! extra_words {
    ($($(#[$doc:meta])* $id:ident $font:ident $room:literal $en:literal;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u16)]
        pub enum Say { $($(#[$doc])* $id),* }

        pub const COUNT: usize = [$(Say::$id),*].len();
        /// Only for the checksum: it isn't in the program.
        pub const ENGLISH: &str = concat!($($en, "\0"),*);
        /// Each word's name, font, room and English.
        #[cfg(any(test, feature = "letters"))]
        pub const TABLE: [(&str, &str, i16, &str); COUNT] = [$((stringify!($id), stringify!($font), $room, $en)),*];
    };
}

// The room is in dots, as in `words.rs`.
extra_words! {
    // the list of them. A picture stands before each name, so that has 133 dots.
    Apps         BODY 100  "Apps";
    SeeBand      BODY 133  "See the band";
    WhoWas       BODY 133  "Who was on the air";
    // who was on the air
    Nobody       HEAD 156  "Nobody so far";
    SinceOn      BODY 156  "since it was turned on";
    Now          BODY  88  "now";
    JustNow      BODY  88  "just now";
    MinutesAgo   BODY  88  "# min ago";
    HoursAgo     BODY  88  "# h ago";
    ForSeconds   BODY  72  "for # s";
    ForMinutes   BODY  72  "for # min";
    MyChannels   BODY 128  "My channels";
    // the owner's channels
    NoneYet      HEAD 156  "None yet";
    HowTo1       BODY 156  "On any channel: green,";
    HowTo2       BODY 156  "then \"Keep in Mine\"";
    ItsName      BODY 100  "Name";
    ItsTune      BODY 140  "Frequency and tone";
    ScanIt       BODY 100  "Scan it";
    MoveIt       BODY 100  "Move";
    DeleteIt     BODY 100  "Delete";
    ForGood      BODY 156  "There's no way back.";
    Saving       HEAD 156  "Saving...";
    Failed1      HEAD 156  "It didn't work.";
    Failed2      BODY 156  "Nothing has changed.";
    // short texts
    Messages     BODY 128  "Messages";
    NoTexts1     HEAD 156  "No messages yet";
    NoTexts2     BODY 156  "The other radio needs";
    NoTexts3     BODY 156  "this open, too.";
    You          BODY  42  "You";
    Sending      BODY  84  "sending";
    NotSent      BODY  84  "not sent";
    Sent         BODY  84  "sent";
    Delivered    BODY  77  "delivered";
    NoAnswer     BODY  84  "no answer";
    CallOrName   BODY 150  "Call sign or name:";
    EraseAll     HEAD 156  "Erase them all?";
    Direct1      HEAD 156  "Not over a repeater";
    Direct2      BODY 156  "Go to a channel where";
    Direct3      BODY 156  "radios talk directly.";
    Fixed1       HEAD 156  "Messages here, too?";
    Fixed2       BODY 156  "On family channels the";
    Fixed3       BODY 156  "rules want an antenna";
    Fixed4       BODY 156  "that can't come off.";
    // ready to send, in plain letters: the other radio may not know any others
    Phrase1      BODY 156  "OK";
    Phrase2      BODY 156  "Yes";
    Phrase3      BODY 156  "No";
    Phrase4      BODY 156  "On my way";
    Phrase5      BODY 156  "Where are you?";
    Phrase6      BODY 156  "Call me, please";
    Phrase7      BODY 156  "I need help";
    Phrase8      BODY 156  "Thank you";
    // SSB and Morse
    Sideband     BODY  98  "SSB and Morse";
    OfVoices     BODY  84  "voices";
    OfBeacons    BODY  84  "beacons";
    OfMorse      BODY  84  "Morse";
    OfTime       BODY  84  "the time";
    MorseHere    BODY 150  "Morse turns up here.";
    // finding a transmitter
    Finder       BODY 128  "Find a transmitter";
    Best         BODY  42  "best";
    Turn1        BODY 156  "Hold it to your chest";
    Turn2        BODY 156  "and turn around:";
    Turn3        BODY 156  "weakest is behind you.";
    KeyVoice     BODY  56  "Hear it";
    KeyBeeps     BODY  56  "Beeps";
    // a channel as a QR code
    Share        BODY 128  "Share this channel";
    // a quiet channel
    QuietOne     BODY 128  "A quiet channel";
    QuietSoFar   BODY 150  "best so far (# s)";
    QuietDone    BODY 150  "That's the quietest.";
    // hiding a radio, for others to find
    Hide         BODY 128  "Hide a radio";
    HideHow1     BODY 156  "It sends, others look.";
    HideHow2     BODY 156  "Stay in charge of it.";
    EverySecs    HEAD 156  "every # seconds";
    EveryMins    HEAD 156  "every # minutes";
    OnAir        HEAD 156  "On the air";
    NextIn       HEAD 156  "again in # s";
    Waits        HEAD 156  "The channel is busy";
    EndsIn       BODY 156  "ends in # min";
    AnyKey       BODY 156  "Any key ends it.";
    CallFirst1   HEAD 156  "Your call sign first";
    CallFirst2   BODY 156  "Hold the green key:";
    CallFirst3   BODY 156  "it's in the settings.";
    // learning Morse
    Learn        BODY 128  "Learn Morse";
    NewLetter    HEAD 156  "A new letter";
    KeyAgain     BODY  56  "Again";
    // practicing for the license
    Exam         BODY 128  "License practice";
    KeyExam      BODY  56  "Exam";
    KeyMore      BODY  56  "More";
    Passed       HEAD 156  "Passed!";
    NotPassed    HEAD 156  "Not yet";
    Enough       BODY 156  "# right ones pass.";
    AllKnown     HEAD 156  "You know them all!";
    // first steps
    Steps        BODY 100  "First steps";
    StepWeather  BODY 132  "Hear the weather";
    Weather1     BODY 156  "A voice reads it out";
    Weather2     BODY 156  "all day and all night.";
    StepMusic    BODY 132  "Play some music";
    Music1       BODY 156  "It's an FM radio, too.";
    Music2       BODY 156  "Calls still come in.";
    StepPilot    BODY 132  "Hear a pilot";
    Pilot1       BODY 156  "Planes call the tower";
    Pilot2       BODY 156  "when they come and go.";
    StepHam      BODY 132  "Hear a ham";
    Ham1         BODY 156  "They talk just for fun";
    Ham2         BODY 156  "on their own channels.";
    StepCatch    BODY 132  "Catch a voice";
    Catch1       BODY 156  "Hold an arrow key: the";
    Catch2       BODY 156  "radio finds somebody.";
    StepHelp     BODY 132  "Call for help";
    Taps1        BODY 156  "In danger: tap the key";
    Taps2        BODY 156  "for the light 5 times.";
    StepKeep     BODY 132  "Keep a channel";
    Any1         BODY 156  "Any brand: it finds";
    Any2         BODY 156  "the channel and code.";
    StepTalk     BODY 132  "Talk to a friend";
    Talk1        BODY 156  "Both on one channel.";
    Talk2        BODY 156  "Press, wait, speak.";
    StepName     BODY 132  "Who are you?";
    Name1        BODY 156  "Your call sign or name";
    Name2        BODY 156  "goes with your texts.";
    StepText     BODY 132  "Send a text";
    Text1        BODY 156  "Another Beowulf radio";
    Text2        BODY 156  "gets it in a second.";
    StepFox      BODY 132  "Go on a fox hunt";
    Fox1         BODY 156  "Somebody hides a radio";
    Fox2         BODY 156  "and you track it down.";
    StepLetters  BODY 132  "Two Morse letters";
    Letters1     BODY 156  "K and M come first.";
    Letters2     BODY 156  "Tell them by ear.";
    StepTen      BODY 132  "Ten exam questions";
    Ten1         BODY 156  "Nobody sees mistakes,";
    Ten2         BODY 156  "and they come back.";
    StepPass     BODY 132  "Practice exam";
    Pass1        BODY 156  "35 questions, like the";
    Pass2        BODY 156  "real one. 26 pass.";
    DidIt        HEAD 156  "Done!";
    DidAll1      HEAD 156  "That's all of them!";
    DidAll2      BODY 156  "Now you know it well.";
    KeyListen    BODY  56  "Listen";
    KeyGotIt     BODY  56  "Got it";
    // what one says, and how it's spelled
    What         BODY 133  "What do I say?";
    SayFirst     BODY 112  "The first call";
    First1       BODY 148  "Let go and listen.";
    First2       BODY 148  "Nobody? Try it later.";
    SayAnswer    BODY 112  "Somebody calls";
    Answer1      BODY 148  "Press, wait a second,";
    Answer2      BODY 148  "then speak.";
    SayTest      BODY 112  "Does it work?";
    Test1        BODY 148  "Somebody tells you";
    Test2        BODY 148  "how they hear you.";
    SayLoud      BODY 112  "I hear you well";
    Loud1        BODY 148  "Weak or noisy? Then";
    Loud2        BODY 148  "say that instead.";
    SayAgain     BODY 112  "I didn't get it";
    Again1       BODY 148  "Everybody says that.";
    Again2       BODY 148  "Nobody minds.";
    SayChat      BODY 112  "Small talk";
    Chat1        BODY 148  "People like to talk";
    Chat2        BODY 148  "about their radios.";
    SayBye       BODY 112  "Goodbye";
    Bye1         BODY 148  "73 means best wishes.";
    Bye2         BODY 148  "Call sign at the end.";
    Bye3         BODY 148  "Then everybody knows";
    Bye4         BODY 148  "that it's over.";
    SayJoin      BODY 112  "May I join in?";
    Join1        BODY 148  "Say it in the pause";
    Join2        BODY 148  "between two of them.";
    SaySpell     BODY 112  "Spell my name";
    Spell1       BODY 148  "On a noisy channel";
    Spell2       BODY 148  "every letter arrives.";
    SayHelp      BODY 112  "In an emergency";
    Danger1      BODY 148  "Say twice where you";
    Danger2      BODY 148  "are. Speak slowly.";
    YourName     HEAD 148  "(your name)";
    TheirCall    HEAD 148  "(their call sign)";
    /// Before all of that, where one may talk: it's no practice. The name of the channel stands behind it.
    Real         HEAD 156  "Others will hear you";
    Real1        BODY 156  "when you hold the talk";
    Real2        BODY 156  "button. It sends on:";
    Spelling     BODY 133  "Spelling alphabet";
    SpellHint    BODY 148  "Say it, then look.";
    KeyPractice  BODY  56  "Practice";
    KeyShow      BODY  56  "Show";
    // what hams say: the app's name. The terms are in `lingo.rs`.
    Lingo        BODY 128  "Ham lingo";
    // the options and the settings: what each line is about. Those that the program says elsewhere, too, are in `words.rs`.
    OptCode      BODY  80  "Code";
    OptPower     BODY  80  "Power";
    OptTalking   BODY  80  "Talking";
    OptLicense   BODY  80  "License";
    OptSquelch   BODY  80  "Squelch";
    OptMatch     BODY 100  "Match a radio";
    OptApps      BODY 100  "Apps";
    /// Whether this channel is on the watch list, and what that's called.
    OptWatch     BODY  80  "Watch it";
    OptDirect    BODY 100  "Hear directly";
    OptKeep      BODY 130  "Keep in Mine";
    OptEdit      BODY 100  "Change it";
    OptShift     BODY  80  "Shift";
    OptTone      BODY  80  "Tone";
    OptWidth     BODY  80  "Width";
    Settings     BODY  84  "Settings";
    SetLight     BODY  80  "Light";
    SetBeep      BODY  80  "Key beep";
    SetLimit     BODY  80  "Talk limit";
    SetSaver     BODY 100  "Battery saver";
    SetVoice     BODY  90  "Hands-free";
    SetQuestions BODY 130  "Set up again";
    SetAbout     BODY 100  "About";
    /// Our own beeps (`beeps.rs`): the one that says "now you can talk", the one at the end for the others, and what they're called.
    SetStart     BODY 100  "Start beep";
    SetEnd       BODY 100  "End beep";
    TuneMorse    BODY  56  "Morse";
    TuneHorn     BODY  56  "Horn";
    TuneDragon   BODY  56  "Dragon";
    TuneSword    BODY  56  "Sword";
    // the watch list
    Few1         BODY 156  "Hold the blue key on a";
    Few2         BODY 156  "channel you like.";
    FewOff       BODY 156  "Hold blue: on or off";
    KeyScan      BODY  56  "Scan";
    // the first questions, the licenses, and what the numbers in the settings mean: screens that come from the memory chip as well
    TalkTitle    BODY 120  "Talk on Family";
    TalkLine1    BODY 156  "The FCC allows only";
    TalkLine2    BODY 156  "approved radios here.";
    TalkLine3    BODY 156  "This one isn't. GMRS";
    TalkLine4    BODY 156  "also needs a license.";
    WhichHave    HEAD 150  "Which do you have?";
    NoneEmpty    BODY 156  "None? Tick nothing.";
    WhatFor      HEAD 150  "What's it for?";
    UseFamily    BODY 120  "Family & friends";
    UseHam       BODY 120  "Ham radio";
    UseListen    BODY 120  "Just listening";
    WhereAre     HEAD 150  "Where are you?";
    TypeZip      BODY 156  "Type your ZIP code";
    NoZip        BODY 156  "No such ZIP code";
    FoundZip     BODY 156  "Found it";
    NearZip      BODY 156  "The nearest one";
    HearsAll     BODY 156  "Hears everybody";
    SameNumber   BODY 156  "Same on most brands";
    OtherNumber  BODY 156  "Differs by brand";
    SquelchOpen  BODY 156  "Always open: noise";
    SquelchLow   BODY 156  "Hears weak signals";
    SquelchMid   BODY 156  "Weak ones drop out";
    SquelchHigh  BODY 156  "Only strong signals";
    // about the radio
    About        BODY 100  "About";
    Lists        BODY  77  "Lists of";
    Free         BODY 156  "Free software, GPL 3";
    // where am I?
    Position     BODY 133  "Where am I?";
    Outside1     HEAD 156  "For best results,";
    Outside2     HEAD 156  "go outside.";
    Listens1     BODY 156  "It listens to the FM";
    Listens2     BODY 156  "stations around you";
    Listens3     BODY 156  "for half a minute.";
    Listening    HEAD 156  "Listening...";
    Thinking     HEAD 156  "Comparing...";
    HowMany      BODY 156  "# stations";
    ProbablyNear BODY 156  "Probably near";
    GiveOrTake   BODY 156  "give or take # miles";
    GridSquare   BODY 120  "Grid square";
    NotSure      HEAD 156  "Not sure";
    NoWord       HEAD 156  "";
    NotSure1     BODY 156  "Go outside and try";
    NotSure2     BODY 156  "again, or type your";
    NotSure3     BODY 156  "ZIP code.";
    WhichPlace   BODY 150  "Which place is this?";
    FindMe       BODY 100  "Find me";
    // matching another radio
    MatchTitle   BODY 150  "Match a radio";
    Match1       BODY 156  "Hold down talk on it,";
    Match2       BODY 156  "close to this one.";
    Match3       BODY 156  "Keep holding:";
    Match4       BODY 156  "looking for its code";
    // Notices that only somebody with lists or channels of their own ever sees (`Notice::says`). All others are in the program: a radio whose memory chip is empty says why it can't talk, too. `Kept_` is the first one here.
    Kept_        HEAD 150  "Kept as channel #";
    Kept1        BODY 156  "Now it's in Mine.";
    Full         HEAD 150  "No room left";
    Full1        BODY 156  "Mine is full.";
    Empty        HEAD 150  "Nothing here yet";
    Empty1       BODY 156  "Load your channels";
    Empty2       BODY 156  "with CHIRP.";
    Elsewhere    HEAD 150  "Somewhere new?";
    Elsewhere1   BODY 156  "The weather stations";
    Elsewhere2   BODY 156  "aren't the usual ones.";
    BackAgain    HEAD 150  "Back again?";
    Watched      HEAD 150  "On your list: #";
    Watched1     BODY 156  "The blue key shows it";
    Watched2     BODY 156  "and scans it.";
    Strong         HEAD 150  "High power";
    Strong1        BODY 156  "More than the rules";
    Strong2        BODY 156  "allow here.";
    SayCall      HEAD 150  "Your call sign";
    SayCall1     BODY 156  "Ten minutes are over:";
    SayCall2     BODY 156  "say it once more.";
    NotHere      HEAD 150  "Not here";
    NotHere1     BODY 156  "Frequency mode has it:";
    NotHere2     BODY 156  "hold the orange key.";
    // what the keys do
    KeyBack      BODY  49  "Back";
    KeyUse       BODY  56  "Use it";
    KeyPut       BODY  56  "Put here";
    KeySave      BODY  56  "Save";
    KeyWipe      BODY  56  "Erase";
    KeyGo        BODY  56  "Go here";
    KeyZoom      BODY  49  "Zoom";
    KeyStop      BODY  56  "Stop";
    KeyWrite     BODY  56  "Write";
    KeySend      BODY  56  "Send";
    KeyPhrases   BODY  70  "Phrases";
    // who somebody is in the list of police, fire and towns (`around.rs`), in the order of `KINDS` in lists/safety.py
    AsPolice     BODY  72  "Police";
    AsSheriff    BODY  72  "Sheriff";
    AsFire       BODY  72  "Fire";
    AsMedical    BODY  72  "Medical";
    As911        BODY  72  "911";
    AsSchool     BODY  72  "School";
    AsTransport  BODY  72  "Transport";
    AsParks      BODY  72  "Parks";
    AsUtility    BODY  72  "Utility";
    AsState      BODY  72  "State";
    AsCounty     BODY  72  "County";
    AsTown       BODY  72  "Town";
    // so many channels, behind a number
    Channels     HEAD  30  "ch";
}

impl Line {
    /// Adds a word of the apps, in the language that's spoken.
    #[inline(always)]
    pub fn say<M: Memory>(&mut self, w: Say, m: &mut M) -> &mut Self {
        self.nth(w as usize, m)
    }

    /// The same by its number.
    #[inline(never)]
    pub fn nth<M: Memory>(&mut self, n: usize, m: &mut M) -> &mut Self {
        let mut b = [0; WIDE];
        fetch(n, m, &mut b);
        self.extra(&b)
    }

    /// So many channels: what a station has whose frequencies the radio looks through.
    #[inline(never)]
    pub fn channels<M: Memory>(&mut self, many: u16, m: &mut M) -> &mut Self {
        self.number(many as u32, 1).add(b" ").say(Say::Channels, m)
    }

    /// One with a number in it, in place of its `#`. Only the list of who was on the air has any (`calls.rs`), so it's in the same part.
    #[cfg_attr(target_arch = "arm", link_section = ".extra1")]
    pub fn say_with<M: Memory>(&mut self, w: Say, n: u32, m: &mut M) -> &mut Self {
        self.with(Line::new().say(w, m).text(), n)
    }
}

/// The n-th text, in the language that's spoken: as much of it as there's room for, and whatever is behind its zero.
#[cfg(not(any(test, feature = "letters")))]
#[inline(always)]
pub fn fetch<M: Memory>(n: usize, m: &mut M, to: &mut [u8]) {
    let said = crate::letters::now().said;
    m.read(said + 2 * n as u32, &mut to[..2]);
    m.read(said + u16::from_le_bytes([to[0], to[1]]) as u32, to);
}

#[cfg(any(test, feature = "letters"))]
pub fn fetch<M: Memory>(n: usize, _: &mut M, to: &mut [u8]) {
    let l = letters::now();
    let b = if l.there.is_empty() {
        if n < COUNT { TABLE[n].3.as_bytes() } else { crate::lingo::TABLE[n - COUNT].3.as_bytes() }
    } else {
        let b = &l.there[(l.said - l.from) as usize..];
        &b[u16::from_le_bytes([b[2 * n], b[2 * n + 1]]) as usize..]
    };
    let n = b.len().min(to.len());
    to[..n].copy_from_slice(&b[..n]);
}

/// One language's words as they lie in the memory chip.
#[cfg(any(test, feature = "picture"))]
pub fn table<'a>(words: impl Iterator<Item = &'a [u8]>) -> Vec<u8> {
    let words: Vec<&[u8]> = words.collect();
    let all = COUNT + crate::lingo::MANY;
    assert_eq!(words.len(), all);
    let (mut index, mut b) = (vec![], vec![]);
    for (i, w) in words.into_iter().enumerate() {
        let most = if i < COUNT { WIDE } else { LONG };
        assert!(w.len() <= most, "{:?} is too long for {most} bytes", String::from_utf8_lossy(w));
        index.extend(u16::try_from(2 * all + b.len()).unwrap().to_le_bytes());
        b.extend(w.iter().copied().chain([0]));
    }
    index.extend(b);
    index
}

/// The English ones.
#[cfg(any(test, feature = "picture"))]
pub fn pack() -> Vec<u8> {
    let b = table(TABLE.iter().chain(&crate::lingo::TABLE).map(|w| w.3.as_bytes()));
    assert!(b.len() <= (crate::font::LARGE_AT - AT) as usize, "too many words");
    b
}
