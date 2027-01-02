//! Saves the screens as PNG files: cargo run --features picture --example screens -- FOLDER [LANGUAGE ...]
use beowulf_core::{channels::{self, write_mine}, codes, copying::{Answer, Probe}, exam, extra::Part, kept::Kept, letters::LANGUAGES, lists::Spot, memory::Chip, position, picture::Picture, tongues, ui::*};

const QUIET: Status = Status { audio: false, signal: false, dbm: -118, battery: 4, flat: false, voice: 0, music: false, digital: Digital::None, group: 0, network: 0 };
const VOICE: Status = Status { audio: true, signal: true, dbm: -79, battery: 3, flat: false, voice: 13, music: false, digital: Digital::None, group: 0, network: 0 };

/// A radio on the table: `press` its keys, `save` what it shows.
struct Radio {
    ui: Ui,
    chip: Chip,
    p: Picture,
    dir: String,
    lang: &'static str,
}

impl Radio {
    fn new(dir: &str, lang: &'static str, kept: Kept) -> Radio {
        let mut chip = Chip::blank();
        write_mine(&mut chip.bytes, 1, "Long Lake", 448_375_000, Some(443_375_000), (0, 770), 0, 4);
        write_mine(&mut chip.bytes, 7, "County Works", 155_700_000, None, (0, 0), 0, 4);
        write_mine(&mut chip.bytes, 12, "", 446_006_250, Some(446_006_250), (1, 1), 0, 4);
        chip.load_lists();
        chip.bytes[LANGUAGES as usize..][..tongues::PACK.len()].copy_from_slice(&tongues::PACK);
        chip.bytes[exam::EXAMS as usize..][..exam::pack::PACK.len()].copy_from_slice(&exam::pack::PACK);
        let mut ui = Ui::start(kept, &mut chip);
        ui.speak(tongues::lang(lang));
        ui.settle(&mut chip);
        Radio { ui, chip, p: Picture::new(), dir: dir.into(), lang }
    }

    fn press(&mut self, keys: &[Key]) -> &mut Self {
        for &k in keys {
            self.ui.key(k, Press::Tap, &mut self.chip);
        }
        self
    }

    /// The orange key, and down to an app.
    fn mark(&mut self, part: Part) -> &mut Self {
        let n = (0..).position(|n| Ui::app(n, !0).unwrap() == part).unwrap();
        self.press(&[Key::Vfo]).press(&vec![Key::Down; n])
    }

    /// And into it.
    fn app(&mut self, part: Part) -> &mut Self {
        self.mark(part).press(&[Key::Menu])
    }

    fn wait(&mut self, ms: u32, st: &Status) -> &mut Self {
        self.ui.tick(ms, st, &mut self.chip);
        self
    }

    fn talk(&mut self, st: &Status) -> &mut Self {
        self.ui.talk(true, st, &mut self.chip);
        self
    }

    fn let_go(&mut self) -> &mut Self {
        self.ui.talk(false, &QUIET, &mut self.chip);
        self
    }

    /// Another radio sends something, and nobody has to press anything for it.
    fn text(&mut self, what: u8, id: u16, from: &[u8; 8], text: &[u8]) -> &mut Self {
        texts::pack(self.ui.text_frame(), what, id, from, &texts::EVERYBODY, text);
        self.ui.text_came(&mut self.chip);
        self
    }

    /// So strong for so many milliseconds.
    fn morse(&mut self, dbm: i16, ms: u32) -> &mut Self {
        for _ in 0..ms / 5 {
            self.ui.tick(5, &QUIET, &mut self.chip);
            self.ui.answer(Answer::Level(dbm), 5, &mut self.chip);
        }
        self
    }

    /// The Morse part, for so many milliseconds, with nobody else on the air.
    fn keys_it(&mut self, ms: u32) -> &mut Self {
        for _ in 0..ms / 5 {
            self.ui.tick(5, &QUIET, &mut self.chip);
            if self.ui.probe(&mut self.chip).is_some() {
                self.ui.answer(Answer::Level(-121), 5, &mut self.chip);
            }
        }
        self
    }

    /// A transmitter so strong, for that long.
    fn finds(&mut self, dbm: i32, ms: u32) {
        for _ in 0..ms / 8 {
            let here = self.ui.tuning().hears;
            let Some(Probe::Trace(what)) = self.ui.probe(&mut self.chip) else { return };
            let beside = ((what & (finder::VOICE - 1)) * 50 - here) as i32 / 350;
            self.ui.answer(Answer::Level((dbm - beside).min(-42) as i16), 8, &mut self.chip);
            self.ui.tick(8, &QUIET, &mut self.chip);
        }
    }

    /// The radio listens to the FM stations and the weather stations of this place for so many milliseconds, or until it knows where that is. A bare table has none.
    fn dial(&mut self, at: Option<Spot>, ms: u32) -> &mut Self {
        let (dial, weather) = at.map_or(([30; 203], [-121; 7]), |at| position::heard(&mut self.chip, at));
        for _ in 0..ms / 5 {
            let level = match self.ui.probe(&mut self.chip) {
                Some(Probe::Dial(hz)) => dial[(hz - position::LOWEST) as usize / 100_000] as i16 - 107,
                Some(Probe::Level(t)) => (0..7).find(|&c| channels::weather(c) == t.hears).map_or(-121, |c| weather[c as usize] as i16),
                _ => -121,
            };
            self.ui.answer(Answer::Level(level), 5, &mut self.chip);
            self.wait(5, &QUIET);
        }
        self
    }

    fn save(&mut self, name: &str, st: &Status) -> &mut Self {
        self.ui.draw(&mut self.p, st, &mut self.chip);
        self.p.png(&format!("{}/{}-{name}.png", self.dir, self.lang), 3).unwrap();
        self
    }
}

fn codes_of(c: u8) -> &'static str {
    match c {
        b'=' => "-...-",
        b'0'..=b'9' => ["-----", ".----", "..---", "...--", "....-", ".....", "-....", "--...", "---..", "----."][c as usize - 48],
        _ => [".-", "-...", "-.-.", "-..", ".", "..-.", "--.", "....", "..", ".---", "-.-", ".-..", "--", "-.", "---", ".--.", "--.-", ".-.", "...", "-", "..-", "...-", ".--", "-..-", "-.--", "--.."][c as usize - 65],
    }
}

/// What the emulated radio shows on channel 5 with nobody on the air, as raw dots, for emu/test_firmware.py.
fn for_the_emulator(path: &str, lang: &'static str) {
    let mut r = Radio::new(".", lang, Kept { set_up: true, ..Kept::NEW });
    r.press(&[Key::Digit(5)]);
    r.ui.draw(&mut r.p, &Status { dbm: -130, ..QUIET }, &mut r.chip);
    std::fs::write(path, r.p.dots.iter().flat_map(|d| d.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or(".".into());
    if dir == "--raw" {
        // One for each language, by its number.
        let folder = std::env::args().nth(2).unwrap();
        for id in tongues::ids() {
            for_the_emulator(&format!("{folder}/channel5-{}.raw", tongues::ALL.iter().find(|t| t.id == id).map_or(0, |t| t.number)), id);
        }
        return;
    }
    let d = |n| Key::Digit(n);
    use Key::*;
    let some: Vec<String> = std::env::args().skip(2).collect();
    for lang in tongues::ids().into_iter().filter(|id| some.is_empty() || some.iter().any(|s| s == id)) {
        // The first start.
        let mut r = Radio::new(&dir, lang, Kept::NEW);
        for page in 0..tongues::ids().len().div_ceil(5) {
            r.press(if page == 0 { &[Menu] } else { &[Down; 5] }).save(&format!("40-languages-{}", page + 1), &QUIET);
        }
        r.press(&[Menu]).ui.speak(tongues::lang(lang));
        r.save("50-uses", &QUIET).press(&[Down, Menu, Down, Menu]).save("51-uses-all", &QUIET).press(&[Band]).save("52-zip", &QUIET);
        r.press(&[d(9), d(8), d(1)]).save("53-zip-typing", &QUIET).press(&[d(0), d(1)]).save("54-zip-found", &QUIET);
        r.press(&[d(9), d(8), d(0), d(0), d(0)]).save("55-zip-nearest", &QUIET).press(&[d(2), d(2), d(0), d(3), d(0)]).save("56-zip-unknown", &QUIET);
        r.press(&[d(9), d(8), d(1), d(0), d(1), Menu]).save("57-found", &QUIET).press(&[Menu]).save("58-licenses", &QUIET).press(&[Down, Menu, Band]).save("5a-call", &QUIET).press(&[Menu]).save("59-start", &QUIET);
        r.press(&[Band, d(2)]).save("60-repeater", &QUIET).wait(100, &VOICE).save("61-repeater-heard", &VOICE).press(&[Hash]).save("62-near-me", &QUIET);
        r.press(&[Down, Down]).wait(10, &VOICE).save("63-near-me-hearing", &VOICE).press(&[Down, Down, Down]).save("64-near-me-page", &QUIET).press(&[Menu]).talk(&QUIET);
        r.save("65-repeater-talking", &VOICE).let_go().press(&[Star]).save("66-weather", &QUIET).press(&[Hash, Hash]).save("67-listen-list", &QUIET).press(&[Down, Menu]).save("68-aircraft", &QUIET);
        r.press(&[Band, d(1), Hash]).save("69-family-list", &QUIET).press(&[Exit]);
        r.ui.key(Band, Press::Hold, &mut r.chip);
        r.save("70-places", &QUIET).press(&[Down, d(9)]).save("71-place-zip", &QUIET).press(&[Exit, Exit, Exit]);
        r.ui.refuse(Notice::NoLists);
        r.save("72-no-lists", &QUIET);
        // Every day.
        let me = beowulf_core::rules::Owner { gmrs: true, ham: true, family_talk: true, ..beowulf_core::rules::Owner::NEW };
        let mut r = Radio::new(&dir, lang, Kept { set_up: true, uses: beowulf_core::kept::Uses::ALL, owner: me, zips: [98101, 0, 0, 0, 0], ..Kept::NEW });
        let hold = |r: &mut Radio, k| r.ui.key(k, Press::Hold, &mut r.chip);
        // A ham who hasn't told it a call sign yet: that's the first question.
        r.press(&[Exit, Menu, Exit]);
        r.ui.key(Vfo, Press::Hold, &mut r.chip);
        r.save("80-frequency", &QUIET).press(&[d(1), d(4), d(6), d(9)]).save("81-typing", &QUIET).press(&[d(6), d(0)]).save("82-known", &VOICE);
        r.press(&[Menu]).save("83-options", &QUIET).press(&[Down, Menu]).save("84-tone", &QUIET).press(&[d(8), d(8), d(5), Menu]);
        r.press(&[Menu, Down, Down, Down, Down, Down]).save("85-options-2", &QUIET).press(&[Down, Down, Menu]).save("86-kept", &QUIET).press(&[Exit]);
        r.press(&[d(1), d(2), d(0), d(1), d(0), d(0)]).save("87-air", &QUIET).press(&[Band, d(1), d(7)]);
        // The busy view: somebody on 7 and 15, and a little on 20.
        r.press(&[Side1]);
        for i in 0..44 {
            let on = |n: usize| i % 22 == n - 1;
            r.ui.probe(&mut r.chip);
            r.ui.answer(Answer::Level(if on(7) { -62 } else if on(15) { -91 } else if on(20) { -108 } else { -126 + (i as i16 * 7 % 5) }), 12, &mut r.chip);
        }
        r.save("88-busy", &QUIET).press(&[Down]).save("89-busy-moved", &QUIET).press(&[Exit]);
        hold(&mut r, Up);
        r.save("90-scanning", &QUIET).wait(100, &QUIET).wait(10, &VOICE).save("91-stopped", &VOICE).press(&[Menu]);
        // Matching a radio on channel 5 with code 12.
        r.press(&[d(5), Menu, Up, Menu]).save("92-match", &QUIET);
        for _ in 0..3 {
            r.ui.answer(Answer::Count(Some(462_662_700)), 200, &mut r.chip);
        }
        r.save("93-match-tone", &QUIET);
        for _ in 0..3 {
            r.ui.answer(Answer::Tone(Some(codes::Tone::Ctcss(1000))), 10, &mut r.chip);
        }
        r.save("94-matched", &QUIET).press(&[Menu]).save("95-using-it", &VOICE);
        hold(&mut r, Menu);
        r.save("96-settings", &QUIET).press(&[Up; 3]).save("9a-settings-2", &QUIET).press(&[Down, Down, Menu]).save("97-about", &QUIET).press(&[Exit, Exit]);
        // The extras.
        r.press(&[Menu, Up, Up, Menu]).save("b0-apps", &QUIET).press(&[Exit, Exit]).app(Part::Calls).save("b1-calls", &QUIET).press(&[Exit, Down, Menu]).save("b2-mine", &QUIET);
        r.press(&[Menu]).save("b3-one-of-them", &QUIET).press(&[Menu]).save("b4-its-name", &QUIET).press(&[Exit, Up, Menu]).save("b5-delete", &QUIET).press(&[Exit, Exit, Exit, Exit, Exit]);
        hold(&mut r, Star);
        r.save("98-locked", &QUIET);
        hold(&mut r, Star);
        hold(&mut r, Side1);
        r.save("99-open", &VOICE);
        // For help.
        hold(&mut r, Side1);
        r.press(&[Band]).save("a0-groups", &QUIET).press(&[d(8), Hash]).save("a1-help-list", &QUIET).press(&[Band]).save("a2-help-page", &QUIET);
        r.press(&[Exit, Up, Up]).save("a3-boats-16", &VOICE).wait(3_000, &QUIET);
        r.press(&[Side2; 5]).save("a4-emergency", &QUIET).press(&[Menu]).save("a5-calling", &QUIET).press(&[Up]).talk(&QUIET).wait(4_000, &VOICE).save("a6-to-rescuers", &VOICE).let_go();
        r.press(&[Menu]).save("a7-options", &QUIET).press(&[Exit, d(8)]).save("a8-anywhere", &QUIET);
        // Short texts, on the ham calling channel first.
        let me = beowulf_core::rules::Owner { gmrs: true, ham: true, family_talk: true, ..beowulf_core::rules::Owner::NEW };
        let mut r = Radio::new(&dir, lang, Kept { set_up: true, group: beowulf_core::channels::Group::Ham, uses: beowulf_core::kept::Uses::ALL, owner: me, ..Kept::NEW });
        r.press(&[Exit]).mark(Part::Texts).save("c0-apps", &QUIET).press(&[Menu]).save("c1-who", &QUIET);
        // KJ7XQZ, letter by letter.
        for (key, times) in [(5, 2), (5, 1), (7, 5), (9, 2), (7, 2), (9, 4)] {
            for _ in 0..times {
                r.press(&[d(key)]);
            }
            r.wait(1_100, &QUIET);
        }
        r.save("c2-name", &QUIET).press(&[Menu]).save("c3-none", &QUIET).press(&[Menu]).save("c4-write", &QUIET);
        r.press(&[Down; 5]).save("c5-phrase", &QUIET).press(&[Menu]).wait(20, &QUIET).save("c6-sending", &QUIET);
        r.ui.text_round(false, false, &mut r.chip);
        let (_, id) = texts::what(r.ui.text_frame());
        r.ui.text_sent(&mut r.chip);
        r.save("c7-sent", &QUIET).text(texts::RECEIPT, id, b"KJ7XYZ\0\0", &id.to_le_bytes()).save("c8-delivered", &QUIET);
        r.text(texts::TEXT, 1, b"KJ7XYZ\0\0", b"At the trailhead in ten minutes. OK?").wait(200_000, &QUIET).text(texts::TEXT, 2, b"KG7QRS\0\0", b"Bring water!");
        r.save("c9-list", &QUIET).press(&[Band]).save("d0-erase", &QUIET).press(&[Exit]);
        r.ui.key(Exit, Press::Hold, &mut r.chip);
        r.press(&[Band, d(1), d(5)]).app(Part::Texts).press(&[Menu]).save("d1-family", &QUIET);
        r.ui.key(Exit, Press::Hold, &mut r.chip);
        // "Long Lake" is a repeater.
        r.press(&[Band, d(9), Menu]).app(Part::Texts).press(&[Menu]).save("d2-repeater", &QUIET);
        r.ui.key(Exit, Press::Hold, &mut r.chip);
        // SSB and Morse: a beacon.
        r.press(&[Band, d(2), d(1)]).app(Part::Sideband).save("e0-ssb", &QUIET).press(&[Menu]);
        for c in "VVV DE W1XQZ BEACON SEATTLE = 10 WATTS".split(' ').map(str::as_bytes) {
            for &c in c {
                let k = codes_of(c);
                for s in k.chars() {
                    r.morse(-88, if s == '-' { 180 } else { 60 }).morse(-122, 60);
                }
                r.morse(-122, 120);
            }
            r.morse(-122, 240);
        }
        r.save("e1-morse", &QUIET).press(&[d(4), d(3), d(2), d(1)]).save("e2-typing", &QUIET);
        // Whoever has a call sign sees it when the radio starts. After ten minutes of talking it's time to say it.
        let mut again = Radio { ui: Ui::start(r.ui.kept, &mut r.chip), chip: r.chip.clone(), p: Picture::new(), dir: r.dir.clone(), lang };
        again.ui.speak(tongues::lang(lang));
        again.save("e3-start", &QUIET).wait(1_000, &QUIET).save("e4-start", &QUIET).press(&[Exit]).ui.refuse(Notice::CallSign);
        again.save("e5-ten-minutes", &QUIET);
        // Finding a transmitter: somebody turns around, and then they come closer.
        r.ui.key(Exit, Press::Hold, &mut r.chip);
        r.press(&[Band, d(2), d(1)]).mark(Part::Finder).save("e6-apps-3", &QUIET).press(&[Menu]).save("e7-finder", &QUIET);
        for i in 0..300i32 {
            let behind = 16 - (i - 200).abs().min(60) * 16 / 60;
            r.finds(-84 - behind, 40);
        }
        r.save("e8-turning", &QUIET);
        for i in 0..240 {
            r.finds(-84 + i / 4, 40);
        }
        r.save("e9-closer", &QUIET);
        // Hiding a radio: before it's started, while it sends, and while it waits. Then a repeater's channel, where nobody may.
        r.ui.key(Exit, Press::Hold, &mut r.chip);
        r.press(&[Band, d(2), d(1)]).app(Part::Hide).save("f0-hide", &QUIET).press(&[Menu]);
        r.keys_it(3_000).save("f1-on-air", &QUIET).keys_it(14_000).save("f2-waits", &QUIET).press(&[Exit]);
        r.ui.key(Exit, Press::Hold, &mut r.chip);
        r.press(&[Band, d(9), Menu]).app(Part::Hide).save("f3-repeater", &QUIET);
        r.ui.key(Exit, Press::Hold, &mut r.chip);
        // Learning Morse: a new letter, a question, a wrong answer, a right one.
        r.press(&[Band, d(2), d(1)]).mark(Part::Learn).save("f4-apps-1", &QUIET).press(&[Menu]);
        r.keys_it(400).save("f5-new-letter", &QUIET).keys_it(8_000);
        r.save("f6-question", &QUIET);
        for i in 0..200 {
            r.press(&[d(1 + i % 2)]);
            if i < 4 {
                r.save(&format!("f7-answer{i}"), &QUIET);
            }
            r.keys_it(3_500);
        }
        r.save("f8-later", &QUIET);
        // Practicing for the license: which exam, questions, answers, and an exam.
        r.ui.key(Exit, Press::Hold, &mut r.chip);
        r.press(&[Band, d(2), d(1)]).app(Part::Exam).save("g-exams", &QUIET);
        for (i, name) in ["technician", "general", "extra"].into_iter().enumerate() {
            r.press(&[Menu]).save(&format!("g-{name}"), &QUIET).press(&[Exit, Down]).save(&format!("g-exams{}", i + 1), &QUIET);
        }
        r.press(&[Menu]);
        for i in 0..6 {
            r.save(&format!("g{i}-question"), &QUIET).press(&[d(1 + i % 4)]).save(&format!("g{i}-right"), &QUIET).press(&[Menu]);
        }
        r.press(&[Band]).save("g7-exam", &QUIET);
        for i in 0..35 {
            r.press(&[d(1 + i % 4), Menu]);
        }
        r.save("g8-over", &QUIET);
        r.press(&[Menu, Exit]).save("g9-exams", &QUIET);
        // A quiet channel, for a ham and for a family, and two channels as QR codes.
        for (n, keys) in [(1, [Band, d(2), d(1)]), (2, [Band, d(1), d(5)])] {
            r.ui.key(Exit, Press::Hold, &mut r.chip);
            r.press(&keys).press(if n == 1 { &[Menu, Up, Up, Up, Menu, Up, Up, Menu] } else { &[Menu, Up, Up, Menu, Up, Up, Menu] });
            let mut dice = 5u32;
            for i in 0..5_000 {
                if let Some(Probe::Level(t)) = r.ui.probe(&mut r.chip) {
                    dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let on = (dice >> 12) % 100 < t.hears / 5_000 % 11 * 8;
                    r.ui.answer(Answer::Level(if on { -80 } else { -119 }), 14, &mut r.chip);
                }
                r.ui.tick(14, &QUIET, &mut r.chip);
                if i == 2_000 {
                    r.save(&format!("h{n}-quiet"), &QUIET);
                }
            }
            r.save(&format!("h{n}-quietest"), &QUIET);
        }
        // Where am I? Once in the middle of Tacoma, and once in a cellar.
        r.ui.key(Exit, Press::Hold, &mut r.chip);
        r.app(Part::Position).save("q1-position", &QUIET).press(&[Menu]).dial(Some(Spot { y: 7_750, x: 14_987 }), 20_000).save("q2-position", &QUIET);
        r.dial(Some(Spot { y: 7_750, x: 14_987 }), 90_000).save("q3-position", &QUIET).press(&[Menu]).save("q4-places", &QUIET);
        r.ui.key(Exit, Press::Hold, &mut r.chip);
        r.app(Part::Position).press(&[Menu]).dial(None, 90_000).save("q5-position", &QUIET);
        r.ui.key(Exit, Press::Hold, &mut r.chip);
        r.press(&[Band, d(1), d(5)]).app(Part::Share).save("h3-share", &QUIET);
        r.ui.key(Exit, Press::Hold, &mut r.chip);
        // "Long Lake", with an offset and a tone.
        r.press(&[Band, d(9), Menu]).app(Part::Share).save("h4-share", &QUIET).press(&[Exit]).save("h5-apps-3", &QUIET);
        // The first steps: the list, what one of them is about, and what it looks like when the radio has heard somebody.
        let mut r = Radio::new(&dir, lang, Kept { set_up: true, zips: [98101, 0, 0, 0, 0], uses: beowulf_core::kept::Uses::ALL, ..Kept::NEW });
        r.press(&[d(1), Menu, Up, Up, Menu]).save("i0-apps", &QUIET).press(&[Menu]).save("i1-steps", &QUIET).press(&[Menu]).save("i2-weather", &QUIET);
        for i in 2..16 {
            r.press(&[Down]).save(&format!("i2-{i:02}"), &QUIET);
        }
        r.press(&[Down, Menu]);
        for _ in 0..30 {
            r.wait(100, &VOICE);
        }
        r.save("i3-done", &VOICE).press(&[Menu]).save("i4-next", &QUIET).press(&[Exit]).save("i5-steps", &QUIET);
        r.press(&[Down, Down, Down]).save("i6-steps", &QUIET);
        // And when all of them are done.
        r.chip.bytes[0x1A_A000..][..4].copy_from_slice(&[0x5E, 0xA1, 0x20, 0x80]);
        r.press(&[Exit, Menu]).save("i7-last-one", &QUIET).press(&[Menu, Menu]).save("i8-all", &QUIET);
        // What one says: the list, each page on a family channel, and for hams, directly and through a repeater. And while the button is down.
        for (kind, keys) in [[d(1), d(5)], [d(2), d(1)], [d(2), d(4)]].into_iter().enumerate() {
            let mut r = Radio::new(&dir, lang, Kept { set_up: true, zips: [98101, 0, 0, 0, 0], uses: beowulf_core::kept::Uses::ALL, owner: me, ..Kept::NEW });
            let (at, me) = beowulf_core::ui::texts::named(b"KJ7XQZ\0\0");
            r.chip.bytes[at..][..me.len()].copy_from_slice(&me);
            // When it was turned on it didn't know the name yet, so the question is still there.
            r.press(&[Exit, Exit, Band, keys[0], keys[1]]).wait(1_000, &QUIET).press(&[Menu, Up, Up]);
            if kind > 0 {
                r.press(&[Up]);
            }
            r.press(&[Menu, Down]).save(&format!("j{kind}-apps"), &QUIET).press(&[Menu]).save(&format!("j{kind}-list"), &QUIET).press(&[Menu]);
            for i in 0..10 {
                r.save(&format!("j{kind}-{i}"), &QUIET).talk(&QUIET);
                r.wait(7_000, &QUIET).save(&format!("j{kind}-{i}-talking"), &QUIET).let_go().press(&[Menu]);
            }
            // And the spelling alphabet.
            r.press(&[Exit, Exit, Vfo]).app(Part::Spell).save(&format!("k{kind}-name"), &QUIET).press(&[d(5), d(5)]).save(&format!("k{kind}-typing"), &QUIET);
            r.wait(1_100, &QUIET).press(&[d(2)]).wait(1_100, &QUIET).press(&[d(7), d(7), d(7)]).wait(1_100, &QUIET).press(&[d(2)]).wait(1_100, &QUIET).save(&format!("k{kind}-kara"), &QUIET);
            r.press(&[Band, Band, Band, Band]).save(&format!("k{kind}-empty"), &QUIET).press(&[Menu]).save(&format!("k{kind}-asks"), &QUIET).press(&[Menu]).save(&format!("k{kind}-told"), &QUIET);
        }
        // The watch list: empty, then one channel after the other with the blue key held, the list itself, its scan, and "Mine", which begins with it. And how red leads back from the weather.
        let mut r = Radio::new(&dir, lang, Kept { set_up: true, zips: [98101, 0, 0, 0, 0], uses: beowulf_core::kept::Uses::ALL, owner: me, ..Kept::NEW });
        r.press(&[Exit, Exit, Ab]).save("l0-empty", &QUIET).press(&[Exit]);
        for (n, keys) in [&[Band, d(1), d(5)][..], &[Band, d(2), d(1)], &[Band, d(2), d(4)], &[Band, d(2), d(6)], &[Star], &[Band, d(5)], &[Band, d(1), d(7)], &[Band, d(2), d(9)]].into_iter().enumerate() {
            r.press(keys).wait(1_000, &QUIET).wait(2_100, &QUIET);
            r.ui.key(Ab, Press::Hold, &mut r.chip);
            r.save(&format!("l1-{}", n + 1), &QUIET).wait(2_600, &QUIET);
            if n == 2 || n == 5 {
                r.press(&[Ab]).save(&format!("l2-list-{}", n + 1), &QUIET).press(&[Down]).save(&format!("l2-next-{}", n + 1), &VOICE).press(&[Exit]);
            }
        }
        r.press(&[Ab]).save("l3-full", &QUIET).press(&[Down, Down]).save("l3-heard", &VOICE).press(&[Ab]).save("l4-scan", &QUIET).wait(120, &QUIET).wait(120, &QUIET).save("l4-scan-2", &QUIET);
        r.wait(300, &VOICE).save("l4-stops", &VOICE).press(&[Exit]);
        r.press(&[Band, d(9)]).save("l5-mine", &QUIET).press(&[Hash]).save("l5-mine-2", &QUIET).press(&[Hash]).save("l5-mine-3", &QUIET).press(&[Exit]);
        r.press(&[Band, d(1), d(5)]).wait(1_000, &QUIET).wait(3_100, &QUIET).press(&[Star]).save("l6-weather", &VOICE).press(&[Vfo]).save("l7-apps", &QUIET);
        // The tone under a voice in frequency mode, on a repeater from the lists and where nobody is known.
        r.press(&[Exit, Exit]);
        r.ui.key(Vfo, Press::Hold, &mut r.chip);
        let toned = Status { network: codes::place(codes::Tone::Ctcss(1035)) + 1, ..VOICE };
        r.press(&[d(4), d(4), d(4), d(5), d(5)]).wait(2_500, &QUIET).save("o0-repeater", &VOICE).wait(50, &toned).save("o1-tone", &toned).wait(50, &QUIET).save("o2-after", &QUIET);
        r.press(&[d(1), d(4), d(6), d(5), d(8)]).wait(2_500, &QUIET).wait(50, &Status { network: codes::place(codes::Tone::Dcs(0o23)) + 1, ..VOICE }).save("o3-code", &VOICE);
        r.press(&[Menu]).save("o4-options", &QUIET).press(&[Down, Menu]).save("o5-choose", &QUIET).press(&[Exit, Exit]);
        r.ui.key(Vfo, Press::Hold, &mut r.chip);
        // What hams say: the list, a jump to Q, and every page.
        r.press(&[Exit, Exit]).app(Part::Lingo).save("m0-lingo", &QUIET).press(&[d(7), d(7)]).save("m1-jump", &QUIET).press(&[d(1), d(1), d(1), d(1), d(1), Menu]);
        for n in 0..beowulf_core::lingo::MANY {
            r.save(&format!("m2-{n:02}"), &QUIET).press(&[Down]);
        }
        r.press(&[Exit, Exit, Exit]).press(&[Vfo]).save("n0-apps", &QUIET).press(&[Down; 7]).save("n1-apps", &QUIET).press(&[Down; 5]).save("n2-apps", &QUIET);
        let mut r = Radio::new(&dir, lang, Kept { set_up: true, uses: beowulf_core::kept::Uses::ALL, ..Kept::NEW });
        for i in 0..5 {
            r.save(&format!("00-start{i}"), &QUIET).wait(230, &QUIET);
        }
        r.press(&[d(5)]).save("01-channel", &QUIET);
        r.talk(&QUIET).save("02-talk-off", &QUIET).let_go();
        r.press(&[Menu]).save("03-family-talk", &QUIET).press(&[Menu]);
        r.press(&[Menu]).save("04-options", &QUIET);
        r.press(&[Menu, d(1)]).save("05-code-typing", &QUIET).press(&[d(2)]).wait(1_000, &QUIET).save("06-code", &VOICE);
        r.press(&[Menu]).wait(100, &VOICE).save("07-hearing", &VOICE);
        r.talk(&QUIET).wait(7_000, &VOICE).save("08-talking", &VOICE).wait(105_500, &VOICE).save("09-talking-end", &VOICE);
        r.wait(8_000, &VOICE).save("10-times-up", &QUIET).let_go().press(&[Exit]);
        r.press(&[d(2), d(1)]).save("11-two-digits", &Status { audio: false, ..VOICE });
        r.press(&[Menu, Menu, d(1), d(2), d(1)]).save("12-code-digital", &QUIET).press(&[Menu]).save("13-digital", &QUIET);
        r.press(&[Band]).save("14-groups", &QUIET).press(&[d(2)]).save("15-ham", &QUIET);
        r.talk(&QUIET).save("16-needs-ham", &QUIET).let_go().press(&[Menu, Down, Menu]).save("17-licenses", &QUIET);
        r.press(&[Exit]).talk(&QUIET).wait(65_000, &VOICE).save("18-ham-talking", &VOICE).let_go();
        // Somebody talks in P25: first nobody knows if it's for everybody, then it's in the speaker, or it's encrypted.
        let p25 = Status { signal: true, dbm: -84, digital: Digital::Begins, ..QUIET };
        r.save("18-p25-begins", &p25).save("18-p25-clear", &Status { audio: true, digital: Digital::Clear, group: 1_234, ..p25 }).save("18-p25-secret", &Status { digital: Digital::Secret, ..p25 });
        r.press(&[Menu]).save("19-ham-options", &QUIET).press(&[Down, Down, Menu, d(7)]).save("20-squelch", &QUIET).press(&[Menu]);
        r.press(&[Band, d(3)]).save("21-weather", &VOICE);
        for i in 0..7 {
            r.press(&[Up]);
            if i == 6 {
                r.save("22-aircraft", &QUIET).talk(&QUIET).save("23-aircraft-talk", &QUIET).let_go();
            }
        }
        r.press(&[Exit, Band, d(4)]).save("24-mine", &QUIET).press(&[Up, Up]).save("25-mine-no-name", &QUIET);
        r.press(&[d(1)]).save("26-mine-typing", &QUIET).wait(1_000, &QUIET).talk(&Status { flat: true, ..QUIET }).save("27-flat", &Status { battery: 0, ..QUIET }).let_go();
        r.press(&[Exit, Band, d(1), Band, Up, Up]).save("28-groups-again", &QUIET).press(&[Exit]);
        r.press(&[Menu, Down, Down, Menu, Menu, Exit]).save("29-options-gmrs", &QUIET).press(&[Exit, d(2), d(9)]).save("30-repeater", &QUIET);
        r.talk(&QUIET).wait(3_000, &VOICE).save("31-repeater-talking", &VOICE).let_go();
        r.ui.refuse(Notice::NoPowerTable);
        r.save("32-no-table", &QUIET);
        r.ui.refuse(Notice::Empty);
        r.save("33-empty", &QUIET);
        r.ui.refuse(Notice::NotHere);
        r.save("34-not-here", &QUIET);
    }
}
