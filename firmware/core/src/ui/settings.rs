//! The options of a channel, the settings, and the numbers and ticks that belong to them: one of the parts that lie in the memory chip (`crate::extra`). `Screen::house` says which screens
//! live here. The program fetches it as soon as one of them is shown or gets a key.

use super::draw::{at, bar, fill, line, pages, put, put_in, sum, ticked, DETAIL, DIM, MARK, NUMBER, PAPER, SOFT, TITLE};
use super::*;
use crate::beeps;
use crate::channels::{MARKS, MINE};
use crate::extra_words::Say;
use crate::fonts::BODY;
use crate::keycaps::Cap;
use crate::paint::{Canvas, W};

/// What a line is about. Most of it only the settings say, so it's in the memory chip. The program knows the others itself.
#[derive(Clone, Copy)]
enum About {
    Is(Word),
    Says(Say),
}

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    pub(super) fn settings_open<M: Memory>(&mut self, _: &mut M) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    pub(super) fn settings_probe<M: Memory>(&mut self, _: &mut M) -> Option<Probe> {
        None
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    pub(super) fn settings_answer(&mut self, _: Answer, _: u32) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    pub(super) fn settings_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        if self.goal & steps::LEADS != 0 {
            // What's opened from here has nothing to do with the first steps any more.
            self.goal = 0;
        }
        let row = self.row;
        let lines = match self.screen {
            Screen::Options | Screen::Settings => self.rows().1,
            Screen::Licenses => 2,
            _ => 0,
        };
        match (self.screen, go) {
            // In lists the arrows move the mark.
            (_, Go::Up | Go::Down) if lines > 0 => self.row = (row + if go == Go::Up { lines - 1 } else { 1 }) % lines,
            (Screen::Options | Screen::Settings, Go::Ok | Go::Digit(_)) => {
                let rows = self.rows().0;
                let Some(&what) = rows.get(row as usize) else { return };
                // Typing a number on a line that is a number begins with that digit.
                if go == Go::Ok || matches!(what, Row::Code | Row::Squelch | Row::Tone) {
                    self.change(what, m);
                    if go != Go::Ok {
                        self.settings_key(go, m);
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
            (Screen::Licenses, Go::Lime) if self.asking => self.done = Some(Screen::Licenses),
            // Back to the question before this one.
            (Screen::Licenses, Go::Back) if self.asking => {
                self.row = 0;
                self.go(if self.kept.zip().is_some() { Screen::Found } else { Screen::Uses });
            }

            (_, Go::Label(d)) if d >= LISTS => self.lists_it(d > LISTS, m),
            // Once this key had it watch two channels. That's what the small list and its scan are for.
            (_, Go::Label(7)) => {
                self.favorites(m);
                self.blue(Press::Tap, m);
            }
            // The mark goes there.
            (_, Go::Label(d)) => {
                let what = match d {
                    1 => Row::Step,
                    2 => Row::Power,
                    3 => Row::Saver,
                    4 => Row::Voice,
                    5 => Row::Width,
                    6 => Row::Light,
                    8 => Row::Beep,
                    _ => Row::Limit,
                };
                let (rows, n) = self.rows();
                self.row = 0;
                while self.row < n && rows[self.row as usize] != what {
                    self.row += 1;
                }
                if self.row == n {
                    // There's nothing like that to set on this channel. Where nobody can talk there's no power, and the notice says why not.
                    self.tell(match self.leave() {
                        Err(why) if what == Row::Power => Notice::NoTalking(why),
                        _ => Notice::NotHere,
                    });
                }
            }
            (Screen::Options | Screen::Settings, Go::Back) => self.home(m),
            (_, Go::Back) => self.back(),
            _ => {}
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    pub(super) fn draw_settings<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        match self.screen {
            Screen::Options | Screen::Settings => self.draw_options(c, m, fresh),
            Screen::Licenses => self.draw_licenses(c, m, fresh),
            Screen::FamilyTalk if fresh => self.draw_family_talk(c, m),
            Screen::FamilyTalk => {}
            _ => self.draw_number(c, st, m, fresh),
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    fn on_or_off(on: bool) -> Word {
        if on {
            Word::On
        } else {
            Word::Off
        }
    }

    /// The settings, or the options that make sense on this channel, from the top.
    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    pub(super) fn rows(&self) -> ([Row; ROWS], u8) {
        // Which groups a line belongs to, a bit for each kind of them. `L` are all those where there's only listening. The last bit is the settings.
        const F: u8 = 1;
        const H: u8 = 2;
        const L: u8 = 4;
        const M: u8 = 8;
        const V: u8 = 16;
        const P: u8 = 32;
        const C: u8 = 64;
        const S: u8 = 128;
        #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
        static KINDS: [u8; 11] = [F, H, L, L, P, L, L, L, M, V, C];
        #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
        static ALL: [(Row, u8); 28] = [
            (Row::Code, F),
            (Row::Shift, V),
            (Row::Tone, V),
            (Row::Width, V),
            (Row::Step, V),
            (Row::Power, F | H | V),
            (Row::Talking, F),
            (Row::License, F | H),
            (Row::Squelch, F | H | L | M | V | P | C),
            (Row::Watch, F | H | L | M | V | P | C),
            (Row::Direct, F | H | M | V | C),
            (Row::Apps, F | H | L | M | V | P | C),
            (Row::Match, F | V),
            (Row::Keep, H | L | V | P | C),
            (Row::Edit, H | L | M | P | C),
            (Row::Places, S),
            (Row::Light, S),
            (Row::Beep, S),
            (Row::Start, S),
            (Row::End, S),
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
                // A channel that's being changed isn't one yet.
                Row::Watch => self.mends == 0,
                _ => true,
            };
            if places & place != 0 && choice && n < ROWS {
                rows[n] = row;
                n += 1;
            }
        }
        (rows, n as u8)
    }

    /// What the green key does on a line. Another part never comes from in here: that's asked for with `wants`, because it would take the place of this one.
    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    pub(super) fn change<M: Memory>(&mut self, row: Row, m: &mut M) {
        if row == Row::Direct {
            return self.hear_directly(m);
        }
        (self.came, self.came_row) = (self.screen, self.row);
        // Whatever it is, it's about the channel as it really is, also while it hears the others directly.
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
                // The one that was heard here is as good as chosen: whoever wants to talk through this repeater needs it.
                self.value = if k.vfo.tone == 0 && self.under.0 == self.here.hears { self.under.1 } else { k.vfo.tone };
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
            Row::Match => self.wants = Some(Part::Match),
            Row::Apps => {
                self.extra_row = 0;
                self.wants = Some(Part::List);
            }
            // Back into its place.
            Row::Keep if self.mends != 0 => self.wants = Some(Part::Edit),
            Row::Keep => {
                let n = self.keep_here(m);
                self.tell(if n == 0 { Notice::Full } else { Notice::Kept(n) });
            }
            Row::Watch => {
                let n = self.watched(m);
                if n == 0 && self.book.marks() >= MARKS {
                    // That's what the line says.
                    return;
                }
                self.turns(n, m);
                self.repaint();
            }
            Row::Edit if k.group == Group::Mine => {
                self.extra_row = edit::STRAIGHT;
                self.wants = Some(Part::Edit);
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
            // Whoever chooses one hears it right away. And whoever wants none hears nothing.
            Row::Start | Row::End => {
                const N: u8 = beeps::MANY + 1;
                let (mut start, mut end) = k.rings();
                let mine = if row == Row::Start { &mut start } else { &mut end };
                *mine = (*mine + 1) % N;
                self.rings = if *mine == 0 { 0 } else if row == Row::Start { *mine } else { *mine + beeps::MANY };
                k.beeps = 2 * (start + N * end);
            }
            Row::Limit => k.limit = k.limit % LIMITS + 1,
            Row::Saver => k.saver = !k.saver,
            Row::Voice => k.hands_free = (k.hands_free + 1) % 4,
            Row::Storm => k.storm = !k.storm,
            Row::Direct => {}
            Row::Language => self.wants = Some(Part::Tongues),
            Row::Call => {
                self.value = asks::CALL;
                self.wants = Some(Part::Asks);
            }
            Row::Questions => {
                self.asking = true;
                self.row = 0;
                self.go(Screen::Uses);
            }
            Row::About => self.wants = Some(Part::About),
        }
        self.look_again(m);
    }

    /// Puts this channel among the owner's own. Its number there, or 0 if there's no room.
    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    fn keep_here<M: Memory>(&mut self, m: &mut M) -> u16 {
        // Those have names of 12 letters.
        let mut name = Line::new();
        match self.here.name {
            Name::Own(_) | Name::Word(..) => self.name(&mut name),
            // A family channel. Nobody is called "Channel 3" outside of that group.
            Name::Number if self.kept.group == Group::Family => {
                let n = self.kept.at[0] as u32;
                let relay = n > family::CHANNELS as u32;
                name.add(b"FRS ").number(if relay { n - 8 } else { n }, 1);
                if relay {
                    name.add(b"R");
                }
            }
            Name::Number => {}
        }
        self.book.keep(m, &self.here, name.letters(12)).unwrap_or(0)
    }

    /// The blue key, held. From a channel: it goes on the watch list. `inside` that list: the marked one is taken off, and as long as nobody has chosen one, that's the channel the radio is on.
    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    fn lists_it<M: Memory>(&mut self, inside: bool, m: &mut M) {
        self.look_again(m);
        let n = if inside && self.pick.n > 0 { self.book.real(self.pick).n } else { self.watched(m) };
        // The list says it all if this one is on it already, or if there's no room, or if one is gone from it.
        self.favorites(m);
        if n == 0 && self.book.marks() < MARKS && self.mends == 0 {
            if self.turns(0, m) && self.wants.is_none() {
                self.tell(Notice::Watched(self.book.marks()));
            }
        } else if inside && n != 0 {
            self.turns(n, m);
        }
    }

    /// Takes this one of the owner's channels off the watch list. 0: puts the one that the radio is on there. False: there's no room for it among the owner's channels.
    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    fn turns<M: Memory>(&mut self, mut n: u16, m: &mut M) -> bool {
        if n == 0 {
            n = self.same_as_here(m);
        }
        if n == 0 {
            // Only the owner's own channels stay what they are: the lists have others in the next town.
            n = self.keep_here(m);
        }
        if n == 0 {
            self.tell(Notice::Full);
            return false;
        }
        if !self.book.turn_mark(m, n) {
            (self.value, self.extra_row) = (n, edit::REMARK);
            self.wants = Some(Part::Edit);
        }
        // The lines of the list have other numbers now, so whoever was left out of its scan isn't any more.
        self.left_in = Group::Vfo;
        true
    }

    /// Is this one of the owner's channels the one that the radio is on, or one that's the same?
    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    fn is_here<M: Memory>(&self, m: &mut M, n: u16) -> bool {
        let p = Place { group: Group::Mine, n };
        if self.kept.group == Group::Mine || !self.book.exists(p, true) {
            return p == self.kept.here();
        }
        let h = &self.here;
        match self.book.at(m, p, &self.kept) {
            Some(c) => c.hears == h.hears && c.talks == h.talks && c.wants == h.wants && c.sends == h.sends,
            None => false,
        }
    }

    /// The number of the channel on the watch list that's this one, or 0.
    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    fn watched<M: Memory>(&self, m: &mut M) -> u16 {
        let mut i = 0;
        while i < self.book.marks() {
            let n = self.book.mark(i);
            if self.is_here(m, n) {
                return n;
            }
            i += 1;
        }
        0
    }

    /// The same among all of the owner's channels.
    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    fn same_as_here<M: Memory>(&self, m: &mut M) -> u16 {
        let mut n = 1;
        while n <= MINE {
            if self.is_here(m, n) {
                return n;
            }
            n += 1;
        }
        0
    }

    /// On a screen where a number is chosen: the highest one, and the largest that can be typed. Tones are typed as they're written, 770 for
    /// 77.0.
    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    fn numbers(&self) -> (u16, u16) {
        match self.screen {
            Screen::Code => (CODES as u16, CODES as u16),
            Screen::Squelch => (SQUELCH as u16, SQUELCH as u16),
            _ => (SORTED, 2_541),
        }
    }

    /// What the options or settings are of, and which page of how many.
    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    pub(super) fn title_of_options<M: Memory>(&self, n: u8, m: &mut M) -> (Line, Line) {
        let (mut t, right) = (Line::new(), pages(self.row as u32 / 5, (n as u32).div_ceil(5)));
        if self.screen == Screen::Settings {
            t.say(Say::Settings, m);
        } else {
            self.name(&mut t);
        }
        t.fit(&BODY, 145 - BODY.width(right.text()));
        (t, right)
    }

    /// The options of a channel, or the settings, five lines a page.
    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    fn draw_options<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        if fresh {
            self.keys(c, Cap::Menu, Word::KeyChange, Cap::Exit, Word::KeyBack);
            // Is it on the watch list? Asked only once: for that the memory chip has to be read.
            self.value = self.watched(m);
        }
        let (rows, n) = self.rows();
        let page = self.row / 5;
        if self.shown.new(TITLE, page as u32 | (n as u32) << 8) {
            let (t, right) = self.title_of_options(n, m);
            bar(c, t.text(), right.text());
        }
        for i in 0..5 {
            let y = 16 + i as i16 * 19;
            let k = page * 5 + i;
            if k >= n {
                // A switch above can take a line away.
                if self.shown.new(1 + i as usize, 0) {
                    fill(c, 0, y, W, 18, PAPER);
                }
                continue;
            }
            let chosen = self.row == k;
            let (kept, vfo) = (&self.kept, &self.kept.vfo);
            let mut value = Line::new();
            // What the line is about, and its value if that's a word. Numbers go straight into `value`.
            let (what, word) = match rows[k as usize] {
                Row::Code => {
                    let n = self.privacy_code();
                    if n > codes::CODES {
                        value.short_tone(codes::numbered(n));
                    } else if n > 0 {
                        value.number(n as u32, 1);
                    }
                    (About::Says(Say::OptCode), if n == 0 { Word::Nothing } else { Word::Blank })
                }
                Row::Power => {
                    let p = self.here.power.within(rules::most(self.here.talks, &kept.owner).unwrap_or(Power::Low));
                    (About::Says(Say::OptPower), [Word::Low, Word::Mid, Word::High][p as usize])
                }
                Row::Talking => (About::Says(Say::OptTalking), Ui::on_or_off(kept.owner.family_talk)),
                Row::License => (About::Says(Say::OptLicense), [Word::NoLicense, Word::Gmrs, Word::Ham, Word::Both][kept.owner.gmrs as usize + 2 * kept.owner.ham as usize]),
                Row::Squelch => {
                    value.number(kept.squelch as u32, 1);
                    (About::Says(Say::OptSquelch), Word::Blank)
                }
                Row::Shift => {
                    value.shift(vfo.hz, vfo.talks());
                    (About::Says(Say::OptShift), if vfo.shift == Shift::None { Word::Nothing } else { Word::Blank })
                }
                Row::Tone => {
                    value.tone(codes::sorted(vfo.tone));
                    (About::Says(Say::OptTone), if vfo.tone == 0 { Word::Nothing } else { Word::Blank })
                }
                Row::Width => (About::Says(Say::OptWidth), if vfo.wide { Word::Wide } else { Word::Narrow }),
                Row::Step => {
                    let step = vfo.by();
                    value.number(step / 1_000, 1);
                    if step % 1_000 > 0 {
                        value.add(b".").number(step / 10 % 100, 2).trim(b'0');
                    }
                    value.add(b" kHz");
                    (About::Is(Word::OptStep), Word::Blank)
                }
                Row::Match => (About::Says(Say::OptMatch), Word::Blank),
                Row::Apps => (About::Says(Say::OptApps), Word::Blank),
                Row::Keep => {
                    if self.mends != 0 {
                        value.number(self.mends as u32, 1);
                    }
                    (About::Says(Say::OptKeep), Word::Blank)
                }
                Row::Edit => (About::Says(Say::OptEdit), Word::Blank),
                Row::Watch if self.value != 0 => (About::Says(Say::OptWatch), Word::On),
                Row::Watch => (About::Says(Say::OptWatch), if self.book.marks() < MARKS { Word::Off } else { Word::ListFull }),
                Row::Direct => (About::Says(Say::OptDirect), Word::Blank),
                Row::Places => (About::Is(Word::Places), if kept.zip().is_some() { PLACES[kept.place as usize % 5] } else { Word::Nothing }),
                Row::Light => {
                    let s = self.light();
                    if s > 0 {
                        value.number(s as u32, 1).add(b" s");
                    }
                    (About::Says(Say::SetLight), if s == 0 { Word::Always } else { Word::Blank })
                }
                Row::Beep => (About::Says(Say::SetBeep), Ui::on_or_off(kept.beep)),
                Row::Start | Row::End => {
                    let (start, end) = kept.rings();
                    let (what, n) = if rows[k as usize] == Row::Start { (Say::SetStart, start) } else { (Say::SetEnd, end) };
                    if n > 0 {
                        value.say([Say::TuneMorse, Say::TuneHorn, Say::TuneDragon, Say::TuneSword][(n - 1) as usize % beeps::MANY as usize], m);
                    }
                    (About::Says(what), if n == 0 { Word::Off } else { Word::Blank })
                }
                Row::Limit => {
                    value.number(kept.limit as u32, 1).add(b" min");
                    (About::Says(Say::SetLimit), Word::Blank)
                }
                Row::Saver => (About::Says(Say::SetSaver), Ui::on_or_off(kept.saver)),
                Row::Storm => (About::Is(Word::SetStorm), Ui::on_or_off(kept.storm)),
                Row::Voice => (About::Says(Say::SetVoice), [Word::Off, Word::Low, Word::Mid, Word::High][kept.hands_free as usize & 3]),
                Row::Language => (About::Is(Word::SetLanguage), Word::Itself),
                Row::Call => (About::Is(Word::SetCall), Word::Blank),
                Row::Questions => (About::Says(Say::SetQuestions), Word::Blank),
                Row::About => (About::Says(Say::SetAbout), Word::Blank),
            };
            value.add(self.text(word));
            let (mut t, number) = (Line::new(), match what {
                About::Is(w) => w as u32,
                About::Says(w) => 256 + w as u32,
            });
            if self.shown.new(1 + i as usize, sum(value.text()) ^ number << 8 ^ chosen as u32 ^ (k as u32) << 20) {
                match what {
                    About::Is(w) => t.add(self.text(w)),
                    About::Says(w) => t.say(w, m),
                };
                line(c, y, 18, chosen, 0, t.text(), value.text());
            }
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    fn draw_number<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        let s = self.screen;
        if fresh {
            let mut t = Line::new();
            if s == Screen::Code {
                self.name(&mut t);
            }
            let what = match s {
                Screen::Code => Say::OptCode,
                Screen::Squelch => Say::OptSquelch,
                _ => Say::OptTone,
            };
            bar(c, Line::new().say(what, m).text(), t.text());
            self.keys(c, Cap::Menu, Word::KeyKeep, Cap::Exit, Word::KeyBack);
        }
        let mut t = Line::new();
        match (self.typing.so_far(), s) {
            (Some(n), _) => t.number(n as u32, 1).add(b"_"),
            // Tones as hams write them: 77.0, 023.
            (_, Screen::Tone) => match codes::sorted(self.value) {
                Tone::None => t.add(b"--"),
                tone => t.short_tone(tone).skip(1),
            },
            _ => t.number(self.value as u32, 1),
        };
        if self.shown.new(NUMBER, sum(t.text())) {
            // The font for numbers has no letters, and an inverted digital code ends with one.
            let f = if t.text().last() == Some(&b'i') { 2 } else { 3 };
            fill(c, 4, 20, W - 4, 48, PAPER);
            put(c, t.text(), at(W / 2, 60).font(f).mid().double());
        }
        // What the number means. While typing it still says what is heard now.
        if self.shown.new(DETAIL, self.value as u32) {
            let v = self.value;
            let (mut tone, mut says) = (Line::new(), Line::new());
            match s {
                Screen::Code => {
                    tone.tone(codes::numbered(v as u8));
                    says.say(match v {
                        0 => Say::HearsAll,
                        1..=38 => Say::SameNumber,
                        _ => Say::OtherNumber,
                    }, m)
                }
                Screen::Squelch => says.say(match v {
                    0 => Say::SquelchOpen,
                    1..=3 => Say::SquelchLow,
                    4..=6 => Say::SquelchMid,
                    _ => Say::SquelchHigh,
                }, m),
                _ => {
                    let t = codes::sorted(v);
                    tone.tone(t);
                    // The same tone on a family radio.
                    match codes::number(t) {
                        Some(n @ 1..=codes::CODES) => says.word(Word::Code, self.lang, n as u32),
                        _ => &mut says,
                    }
                }
            };
            put_in(c, tone.text(), at(20, 81).head().mid().ink(MARK), 140);
            put_in(c, says.text(), at(2, 93).mid().ink(SOFT), 158);
        }
        self.draw_signal(c, st, 106);
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    fn draw_licenses<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        if fresh {
            bar(c, self.text(Word::Licenses), b"");
            put(c, Line::new().say(Say::WhichHave, m).text(), at(W / 2, 34).head().mid());
            put(c, Line::new().say(Say::NoneEmpty, m).text(), at(W / 2, 104).mid().ink(DIM));
            let (key, word) = if self.asking { (Cap::Band, Word::KeyStart) } else { (Cap::Exit, Word::KeyDone) };
            self.keys(c, Cap::Menu, Word::KeyTick, key, word);
        }
        let o = self.kept.owner;
        for (i, (what, on)) in [(Word::Gmrs, o.gmrs), (Word::Ham, o.ham)].into_iter().enumerate() {
            let chosen = self.row == i as u8;
            if self.shown.new(i, on as u32 * 2 + chosen as u32) {
                ticked(c, 45 + i as i16 * 23, chosen, on, 1, self.text(what));
            }
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra8")]
    fn draw_family_talk<C: Canvas, M: Memory>(&self, c: &mut C, m: &mut M) {
        bar(c, Line::new().say(Say::TalkTitle, m).text(), b"");
        for (i, w) in [Say::TalkLine1, Say::TalkLine2, Say::TalkLine3, Say::TalkLine4].into_iter().enumerate() {
            put(c, Line::new().say(w, m).text(), at(6, 35 + i as i16 * 18));
        }
        self.keys(c, Cap::Menu, Word::KeySwitchOn, Cap::Exit, Word::KeyBack);
    }
}
