//! What hams say, and what it means: the words of the app "Ham lingo" (`ui/lingo.rs`). A term, how it's used on the air, and what it means.
//!
//! The first two stay English in every language, because that's what one hears. They're in the app itself. What it means lies in the memory chip behind the words of the other apps (`extra_words.rs`),
//! in the language that's spoken. The radio breaks it into lines, at the spaces. Where a language has none, a `/` says where the next line begins.
//!
//! In the order of the alphabet, numbers first: whoever has just heard one wants to find it.

macro_rules! lingo {
    ($($id:ident $term:literal $used:literal $means:literal;)*) => {
        /// A line for each: the term, and behind a `|` how it's used.
        pub const TERMS: &str = concat!($($term, "|", $used, "\n"),*);
        /// Only for the checksum: it isn't in the program.
        pub const MEANINGS: &str = concat!($($means, "\0"),*);
        pub const MANY: usize = [$($term),*].len();
        /// What they mean, in the shape of the other tables of words (`extra_words::TABLE`). The room is that of three lines.
        #[cfg(any(test, feature = "letters"))]
        pub const TABLE: [(&str, &str, i16, &str); MANY] = [$((stringify!($id), "BODY", 3 * 147, $means)),*];
    };
}

lingo! {
    M2           "2 meters"        "Let's use 2 meters."  "The ham band from 144 to 148 MHz. Most start here.";
    Five9        "59"              "You're 59 here."      "Five nine: I hear you loud and clear.";
    Cm70         "70 cm"           "It's on 70 cm."       "The ham band from 420 to 450 MHz.";
    Best73       "73"              "73, good night!"      "Best wishes. That's how hams say goodbye.";
    Love88       "88"              "88, see you soon."    "Love and kisses, for somebody close.";
    Aprs         "APRS"            "I'm on APRS."         "Radios send where they are, and a map shows it.";
    Ares         "ARES"            "I joined ARES."       "Hams who help out when disaster strikes.";
    Arrl         "ARRL"            "Ask the ARRL."        "The national club of American hams, since 1914.";
    BandPlan     "Band plan"       "See the band plan."   "Who uses which part of a band, by agreement.";
    Barefoot     "Barefoot"        "I run barefoot."      "Without an extra amplifier.";
    BoatAnchor   "Boat anchor"     "It's a boat anchor!"  "An old radio, big and very heavy.";
    Break        "Break"           "Break, please."       "I'd like to cut in. Twice or more: it's urgent.";
    CallSign     "Call sign"       "What's your call?"    "Your own name on the air, given by the FCC.";
    CheckIn      "Check in"        "Any check-ins?"       "Telling a net that you're there.";
    Clear        "Clear"           "73, I'm clear."       "I'm done here and leave the channel.";
    Copy         "Copy"            "Do you copy?"         "I hear you and I understand.";
    Courtesy     "Courtesy tone"   "Wait for the beep."   "The repeater's beep: now the next one may talk.";
    Cq           "CQ"              "CQ, CQ, this is..."   "Calling anybody who can hear me.";
    Cw           "CW"              "I like CW best."      "Morse code. It's short for continuous wave.";
    Doubling     "Doubling"        "You two doubled."     "Two talk at once, and nobody gets it.";
    DummyLoad    "Dummy load"      "On a dummy load."     "Stands in for the antenna, so tests bother nobody.";
    Dx           "DX"              "I worked some DX!"    "Somebody far away, mostly in another country.";
    Elmer        "Elmer"           "Ana was my Elmer."    "A kind ham who shows beginners how it's done.";
    Eyeball      "Eyeball"         "Nice eyeball QSO!"    "Meeting face to face.";
    FieldDay     "Field Day"       "Come to Field Day!"   "A weekend in June: hams set up radios outdoors.";
    FoxHunt      "Fox hunt"        "Who's the fox?"       "Finding a hidden radio. There's an app for it here.";
    FullQuieting "Full quieting"   "Full quieting here."  "So strong that there's no noise at all.";
    GoKit        "Go kit"          "Grab your go kit."    "A bag with all you need to talk from anywhere.";
    Grid         "Grid square"     "My grid is CN87."     "Letters and numbers for a spot on the map.";
    Hamfest      "Hamfest"         "From a hamfest."      "A flea market where hams meet.";
    Handle       "Handle"          "My handle is Kim."    "Your first name, or what friends call you.";
    Hf           "HF"              "I'm new to HF."       "Short waves. They can go around the world.";
    Homebrew     "Homebrew"        "It's homebrew."       "Not bought but built at home.";
    Ht           "HT"              "I'm on my HT."        "Handy-talkie: a radio for the hand, like this.";
    Id           "ID"              "Time to ID."          "Say your call sign: every ten minutes and at the end.";
    Kerchunk     "Kerchunk"        "Who kerchunked?"      "Opening a repeater and saying nothing. Better not.";
    Lid          "Lid"             "Don't be a lid."      "Somebody with bad manners on the air.";
    Linked       "Linked"          "Are we linked?"       "Repeaters joined up: what one hears, all send.";
    Machine      "Machine"         "Nice machine!"        "Another word for a repeater.";
    Mobile       "Mobile"          "I'm mobile."          "On the air from a car.";
    Monitoring   "Monitoring"      "KJ7XQZ monitoring."   "I'm listening, and anybody may call me.";
    Net          "Net"             "The net is at 7."     "Many hams meet on one channel at a set time.";
    NetControl   "Net control"     "Who's net control?"   "Leads the net and says whose turn it is.";
    Offset       "Offset"          "Offset is minus."     "How far apart a repeater listens and talks.";
    Om           "OM"              "Thanks, OM."          "Old man: any man on the air, even a young one.";
    Over         "Over"            "How's that? Over."    "I'm done. Now it's your turn.";
    Phone        "Phone"           "Phone or CW?"         "Talking by voice, not in Morse or data.";
    Picket       "Picket fencing"  "Picket fencing now."  "A voice that flutters, mostly from a moving car.";
    PlTone       "PL tone"         "The PL is 103.5."     "A low tone that opens the repeater. Also CTCSS.";
    Pota         "POTA"            "CQ POTA, CQ POTA!"    "Parks on the Air: hams talk from parks.";
    Ptt          "PTT"             "Hold the PTT."        "Push to talk: the big button on the side.";
    Qrm          "QRM"             "Lots of QRM here."    "Other stations are in the way.";
    Qrn          "QRN"             "QRN from a storm."    "Noise from nature, like lightning.";
    Qrp          "QRP"             "I'm QRP tonight."     "Low power: five watts or less.";
    Qrt          "QRT"             "I'm going QRT."       "I'm turning my radio off.";
    Qrx          "QRX"             "QRX one minute."      "Please wait. I'll be right back.";
    Qrz          "QRZ"             "QRZ? Once more."      "Who's calling me? Also a website with call signs.";
    Qsb          "QSB"             "You have some QSB."   "Your signal comes and goes.";
    Qsl          "QSL"             "QSL, see you at 8."   "I got it. Also a postcard that proves you talked.";
    Qso          "QSO"             "Thanks for the QSO!"  "A talk between hams.";
    Qsy          "QSY"             "Let's QSY to 52."     "Going to another frequency.";
    Qth          "QTH"             "My QTH is Seattle."   "The place where I am.";
    RagChew      "Rag chew"        "A nice rag chew!"     "A long talk about this and that.";
    Repeater     "Repeater"        "Is the repeater up?"  "A station up high that sends on what it hears.";
    Rig          "Rig"             "What's your rig?"     "Somebody's radio.";
    Roger        "Roger"           "Roger, thank you."    "I got all of it. It doesn't mean yes.";
    RubberDuck   "Rubber duck"     "On a rubber duck."    "The short, soft antenna that a handheld comes with.";
    Shack        "Shack"           "I'm in the shack."    "The room with the radios, even if it's a closet.";
    SilentKey    "Silent key"      "She's a silent key."  "A ham who has died.";
    Simplex      "Simplex"         "Let's try simplex."   "Straight from radio to radio, without a repeater.";
    Squelch      "Squelch"         "Open your squelch."   "Keeps the speaker quiet until somebody talks.";
    Ssb          "SSB"             "SSB goes farther."    "A narrow kind of voice that reaches farther.";
    Swr          "SWR"             "The SWR is 1.3."      "How well radio and antenna match. 1 is perfect.";
    Ticket       "Ticket"          "I got my ticket!"     "A ham license.";
    Traffic      "Traffic"         "I have no traffic."   "Messages to pass on. A net asks for them.";
    Ve           "VE"              "The VEs were nice."   "Volunteer examiners: the hams who give the exam.";
    Wilco        "Wilco"           "Wilco, on my way."    "I got it, and I'll do it.";
    Xyl          "XYL"             "The XYL says hi."     "An old word for a ham's wife.";
    Yl           "YL"              "Two YLs on the net."  "Young lady: any woman on the air, of any age.";
    Zulu         "Zulu"            "At 0200 Zulu."        "World time, the same for all hams. Also UTC.";
}
