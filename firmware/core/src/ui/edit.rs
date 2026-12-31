//! The owner's channels, changed on the radio itself: what they're called, their frequency and tone, whether to scan them, their order, and deleting them. It lies in the memory chip
//! (`extra.rs`), and one gets there from the list of the extras, or with "Change it" on one's own channel.
//!
//! The channels lie where the factory has them, 128 in a sector, and a sector can only be erased as a whole. So nothing may get lost when the power goes in the middle. First the sectors
//! as they'll be are written to a place of our own, `COPY`, and read again. Then a mark is set, `MARK_AT`, and from there on the change counts: they're copied over the old ones, and the mark
//! goes away. A radio that finds the mark when it's turned on finishes the work (`finish_at_start`). So it's always all of a change or nothing of it.

use super::draw::{at, bar, fill, line, pages, put, put_in, sum, BAR, DIM, MARK, PAPER, SOFT, TITLE};
use super::extras::{room, Rooms};
use super::typist::{typist, AGAIN};
use super::*;
use crate::channels::{marked, record, MARKS};
use crate::extra_words::Say;
use crate::font::font;
use crate::fonts::BODY;
use crate::keycaps::Cap;
use crate::memory::{checksum, OURS, SECTOR};
use crate::paint::{Canvas, W};
use crate::rules::usual_shift;

/// Where the new sectors wait, one for each sector with channels, and behind them the mark: a sign, the first and the last sector that's changed, and a checksum.
const COPY: u32 = OURS + 4 * SECTOR;
const SECTORS: u32 = 8;
const MARK_AT: u32 = COPY + SECTORS * SECTOR;
const SIGN: u8 = 0xC4;
const RECORD: u32 = 32;
const PER_SECTOR: u16 = (SECTOR / RECORD) as u16;

/// `Ui::extra_row` when one comes from the channel itself, and goes back there.
pub(super) const STRAIGHT: u8 = 0xFF;
/// And when only the mark of the watch list has to be written anew, on the channel `Ui::value`.
pub(super) const REMARK: u8 = 0xFE;

typist!(Naming, 12, true, ".extra3");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    List,
    Menu,
    Name,
    /// The list, but the arrows take the channel with them.
    Move,
    /// Really?
    Delete,
    /// The memory chip is at work, as soon as the display says so.
    Work,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    Name,
    /// What frequency mode is set to.
    Tune,
    Scan,
    Mark,
    Move,
    Delete,
}

#[derive(Clone)]
pub struct Editor {
    view: View,
    job: Job,
    /// The channel in hand, by its number. And the line it's moved to.
    n: u16,
    to: u16,
    /// The display says that there's work going on.
    said: bool,
    name: Naming,
}

impl Editor {
    pub const NEW: Editor = Editor { view: View::List, job: Job::Name, n: 0, to: 0, said: false, name: Naming::NEW };

    #[cfg(test)]
    pub fn view(&self) -> View {
        self.view
    }
    #[cfg(test)]
    pub fn to(&self) -> u16 {
        self.to
    }
}

room!(editor, Editor, ".extra3.room");

/// The end of a change: what's in `COPY` goes over the old sectors. Nothing happens without the mark. False: not all of it got there.
macro_rules! finish {
    ($name:ident, $section:literal) => {
        impl Ui {
            #[cfg_attr(target_arch = "arm", link_section = $section)]
            pub(super) fn $name<M: Memory>(m: &mut M) -> bool {
                let mut mark = [0; 6];
                m.read(MARK_AT, &mut mark);
                let (mut s, last) = (mark[1] as u32, mark[2] as u32);
                if mark[0] != SIGN || last >= SECTORS || checksum(&mark[..4]) != u16::from_le_bytes([mark[4], mark[5]]) {
                    return false;
                }
                let mut good = true;
                while s <= last {
                    m.erase(s * SECTOR);
                    let mut i = s * SECTOR;
                    while i < (s + 1) * SECTOR {
                        let (mut new, mut there) = ([0; RECORD as usize], [0; RECORD as usize]);
                        m.read(COPY + i, &mut new);
                        if new != [0xFF; RECORD as usize] {
                            m.write(i, &new);
                        }
                        m.read(i, &mut there);
                        good &= new == there;
                        i += RECORD;
                    }
                    s += 1;
                }
                if good {
                    m.write(MARK_AT, &[0; 6]);
                }
                good
            }
        }
    };
}
// The first one with the animation: that part is there whenever the radio is turned on.
finish!(finish_at_start, ".extra0");
finish!(finish, ".extra3");

/// A frequency in a channel as CHIRP writes it: four bytes with two digits each, the last two first, in tens of hertz. 0 if there's none.
#[cfg_attr(target_arch = "arm", link_section = ".extra3")]
fn stored(b: &[u8; RECORD as usize], at: usize) -> u32 {
    let (mut hz, mut i) = (0, 4);
    while i > 0 {
        i -= 1;
        let x = b[(at + i) % RECORD as usize];
        if x == 0xFF {
            return 0;
        }
        hz = hz * 100 + (x >> 4) as u32 * 10 + (x & 15) as u32;
    }
    hz * 10
}

const fn mine(n: u16) -> Place {
    Place { group: Group::Mine, n }
}

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra3")]
    pub(super) fn edit_open<M: Memory>(&mut self, _: &mut M) {
        let n = self.kept.at[Group::Mine as usize];
        let e = self.rooms.editor();
        if self.mends != 0 {
            // From frequency mode, where the channel got its new values.
            (e.n, e.job, e.view) = (self.mends, Job::Tune, View::Work);
        } else if self.extra_row == REMARK {
            (e.n, e.job, e.view) = (self.value, Job::Mark, View::Work);
        } else if self.extra_row == STRAIGHT {
            (e.n, e.view) = (n, View::Menu);
        }
        self.row = 0;
        // The mark begins at the channel that was on last.
        self.rank = if self.book.exists(mine(n), true) { self.book.rank(mine(n)) } else { 0 };
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra3")]
    fn show(&mut self, view: View) {
        self.rooms.editor().view = view;
        self.repaint();
    }

    /// Something for the memory chip to do, after the display has said so.
    #[cfg_attr(target_arch = "arm", link_section = ".extra3")]
    fn order(&mut self, job: Job) {
        let e = self.rooms.editor();
        (e.job, e.said) = (job, false);
        self.show(View::Work);
    }

    /// The number of the channel in this line, 0 if there's none.
    #[cfg_attr(target_arch = "arm", link_section = ".extra3")]
    fn line_of_mine(&self, rank: u16) -> u16 {
        match self.book.nth(Group::Mine, rank, true) {
            Some(p) => p.n,
            None => 0,
        }
    }

    /// Which line's channel comes to this line when the one from line `from` goes to line `to`.
    #[cfg_attr(target_arch = "arm", link_section = ".extra3")]
    fn comes_from(line: u16, from: u16, to: u16) -> u16 {
        if line == to {
            from
        } else if from <= line && line < to {
            line + 1
        } else if to < line && line <= from {
            line - 1
        } else {
            line
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra3")]
    pub(super) fn edit_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        let many = self.book.mine();
        let (rank, now) = (self.rank, self.now);
        let e = self.rooms.editor();
        let (view, n, to) = (e.view, e.n, e.to);
        match (view, go) {
            (View::Work, _) => {}
            (View::List, Go::Up) if many > 0 => self.rank = if rank == 0 { many - 1 } else { rank - 1 },
            (View::List, Go::Down) if many > 0 => self.rank = if rank + 1 >= many { 0 } else { rank + 1 },
            (View::List, Go::Ok) if many > 0 => {
                let n = self.line_of_mine(rank);
                self.rooms.editor().n = n;
                self.row = 0;
                self.show(View::Menu);
            }
            (View::List, Go::Back) => self.wants = Some(Part::List),
            (View::Menu, Go::Up) => self.row = if self.row == 0 { 4 } else { self.row - 1 },
            (View::Menu, Go::Down) => self.row = if self.row >= 4 { 0 } else { self.row + 1 },
            (View::Menu, Go::Ok) => match self.row {
                0 => {
                    let mut old = [0; 12];
                    m.read((n as u32 - 1) * RECORD + 20, &mut old);
                    let mut i = 0;
                    while i < 12 && old[i] >= b' ' && old[i] <= b'~' {
                        i += 1;
                    }
                    while i > 0 && old[i - 1] == b' ' {
                        i -= 1;
                    }
                    e.name = Naming::NEW;
                    (e.name.b, e.name.n) = (old, i as u8);
                    self.show(View::Name);
                }
                1 => self.retune(n, m),
                2 => self.order(Job::Scan),
                3 => {
                    e.to = rank;
                    self.show(View::Move);
                }
                _ => self.show(View::Delete),
            },
            (View::Menu, Go::Back) if self.extra_row == STRAIGHT => self.back(),
            (View::Menu, Go::Back) => self.show(View::List),
            (View::Name, Go::Digit(d)) => e.name.digit(d, now),
            (View::Name, Go::Hash) => e.name.hash(),
            (View::Name, Go::Lime) => e.name.wipe(),
            (View::Name, Go::Ok) => self.order(Job::Name),
            (View::Move, Go::Up) => e.to = if to == 0 { many - 1 } else { to - 1 },
            (View::Move, Go::Down) => e.to = if to + 1 >= many { 0 } else { to + 1 },
            (View::Move, Go::Ok) if to != rank => self.order(Job::Move),
            (View::Delete, Go::Ok) => self.order(Job::Delete),
            (View::Failed, _) => self.home(m),
            (_, Go::Side) => self.home(m),
            (View::Name | View::Move | View::Delete, Go::Ok | Go::Back) => self.show(View::Menu),
            _ => {}
        }
    }

    /// To frequency mode with everything the channel is set to. "Keep in Mine" puts it back into its place there.
    #[cfg_attr(target_arch = "arm", link_section = ".extra3")]
    fn retune<M: Memory>(&mut self, n: u16, m: &mut M) {
        let Some(c) = self.book.at(m, mine(n), &self.kept) else { return };
        if self.kept.group != Group::Vfo {
            self.kept.left = self.kept.group;
        }
        self.kept.vfo = Vfo { hz: c.hears, shift: shift_of(c.hears, c.talks), tone: codes::place(c.sends), wide: c.wide, power: c.power, ..self.kept.vfo };
        self.go(Screen::Channel);
        self.tune(Place { group: Group::Vfo, n: 1 }, m);
        self.mends = n;
    }

    /// The display has said that it's at work, so now it is. The radio can do nothing else for half a second.
    #[cfg_attr(target_arch = "arm", link_section = ".extra3")]
    pub(super) fn edit_probe<M: Memory>(&mut self, m: &mut M) -> Option<Probe> {
        let e = self.rooms.editor();
        if e.view != View::Work || !e.said {
            return None;
        }
        let (n, to, job) = (e.n, e.to, e.job);
        let (group, last) = (self.kept.group, self.kept.last);
        // The channel the radio is on, and the one before it, wherever they'll be.
        let mut on = self.goes_to(self.kept.at[Group::Mine as usize]);
        let before = self.goes_to(last.n);
        if matches!(job, Job::Move | Job::Delete) {
            self.unplace(true, m);
            if self.left_in == Group::Mine {
                self.left_out = [0; OUT];
            }
        }
        if !self.rewrite(m) {
            self.show(View::Failed);
            return None;
        }
        self.book.look_for_mine(m);
        let many = self.book.mine();
        if on == 0 {
            // Deleted: the one after it.
            on = self.line_of_mine(self.rank.min(many.max(1) - 1));
        }
        if on == 0 && group == Group::Mine {
            // That was the last one.
            self.kept.group = Group::Family;
        }
        self.kept.at[Group::Mine as usize] = on.max(1);
        if last.group == Group::Mine {
            self.kept.last = if before == 0 { Place::FIRST } else { mine(before) };
        }
        self.look_again(m);
        // The watch list has other numbers now.
        self.settles_on(self.kept.here());
        match job {
            Job::Mark => self.back(),
            Job::Tune => {
                self.mends = 0;
                self.pick = mine(n);
                self.take(m);
            }
            Job::Scan => self.show(View::Menu),
            _ if self.extra_row == STRAIGHT => self.home(m),
            Job::Name => self.show(View::Menu),
            _ => {
                self.rank = if job == Job::Move { to } else { self.rank.min(many.max(1) - 1) };
                self.show(View::List);
            }
        }
        None
    }

    /// The number a channel has after the change. 0: it's gone.
    #[cfg_attr(target_arch = "arm", link_section = ".extra3")]
    fn goes_to(&mut self, n: u16) -> u16 {
        let e = self.rooms.editor();
        let (job, mine_, to) = (e.job, e.n, e.to);
        match job {
            Job::Delete if n == mine_ => 0,
            Job::Move if self.book.exists(mine(n), true) => {
                // The way back is the same with both ends changed.
                let line = Ui::comes_from(self.book.rank(mine(n)), to, self.book.rank(mine(mine_)));
                self.line_of_mine(line)
            }
            _ => n,
        }
    }

    /// What's in a place after the change. Behind the last channel there's something of the factory's, which stays.
    #[cfg_attr(target_arch = "arm", link_section = ".extra3")]
    fn becomes<M: Memory>(&mut self, n: u16, m: &mut M) -> [u8; RECORD as usize] {
        let e = self.rooms.editor();
        let (job, mine_, to) = (e.job, e.n, e.to);
        let mut from = n;
        if job == Job::Move && self.book.exists(mine(n), true) {
            from = self.line_of_mine(Ui::comes_from(self.book.rank(mine(n)), self.book.rank(mine(mine_)), to));
        }
        let mut b = [0xFF; RECORD as usize];
        if n == mine_ && job == Job::Delete {
            return b;
        }
        m.read((from as u32 - 1) * RECORD, &mut b);
        if n != mine_ {
            return b;
        }
        match job {
            Job::Name => {
                let name = &self.rooms.editor().name;
                let mut i = 0;
                while i < 12 {
                    b[20 + i] = if i < name.n as usize { name.b[i] } else { 0xFF };
                    i += 1;
                }
            }
            Job::Tune => {
                // Frequencies, tones, power and width. All else stays: the name, whether it's scanned, and what other programs keep there.
                let (mut c, v) = (self.here, self.kept.vfo);
                let (hears, talks) = (stored(&b, 0), stored(&b, 4));
                // Frequency mode knows only the usual distance between a ham repeater's two frequencies, or none. Any other one goes along, as on GMRS repeaters or satellites, unless the owner has chosen
                // which way it goes, and only if that leads to the same kind of frequency as before: 5 MHz above family channel 1 is another family channel, not a repeater.
                let far = (c.hears + talks).wrapping_sub(hears);
                let nameless = usual_shift(hears) == 0 && usual_shift(c.hears) == 0;
                // Further than a megahertz away it's no longer the same repeater or satellite: there the screen is right.
                let odd = c.hears.abs_diff(hears) < 1_000_000 && (nameless || v.shift == shift_of(hears, talks) && talks.abs_diff(hears) != usual_shift(hears));
                if talks == 0 {
                    // Only for listening, and that's what it stays. But on the same frequency nobody else than the owner has chosen a shift.
                    if c.hears != hears || v.shift == Shift::None {
                        c.talks = 0;
                    }
                } else if odd && rules::used_for(far) == rules::used_for(talks) {
                    c.talks = far;
                }
                let new = record(&c, &[]);
                // And it knows only the tone that's sent. On the same frequency the one that's wanted stays, or if there was one and both were the same, the new one is for both.
                let old = [b[8], b[9], b[10], b[11]];
                let was = codes::place(codes::factory(old[2] as u16 | (old[3] as u16) << 8));
                let mut i = 0;
                while i < 12 {
                    b[i] = new[i];
                    i += 1;
                }
                if c.hears == hears {
                    if v.tone == was {
                        (b[8], b[9], b[10], b[11]) = (old[0], old[1], old[2], old[3]);
                    } else if was != 0 && old[0] == old[2] && old[1] == old[3] {
                        (b[8], b[9]) = (new[10], new[11]);
                    } else {
                        (b[8], b[9]) = (old[0], old[1]);
                    }
                }
                b[14] = new[14];
                b[15] = b[15] & !0x40 | new[15] & 0x40;
            }
            Job::Scan => b[15] ^= 4,
            // All of its bits are used up. Now it has new ones.
            Job::Mark => (b[16], b[17], b[18], b[19]) = (0xFE | (marked([b[16], b[17], b[18], b[19]]) as u8), 0xFF, 0xFF, 0xFF),
            _ => {}
        }
        b
    }

    /// The change itself. False: the memory chip didn't take it, and nothing has changed.
    #[cfg_attr(target_arch = "arm", link_section = ".extra3")]
    fn rewrite<M: Memory>(&mut self, m: &mut M) -> bool {
        let e = self.rooms.editor();
        let (job, n, to) = (e.job, e.n, e.to);
        let other = if job == Job::Move { self.line_of_mine(to) } else { n };
        let (first, last) = ((n.min(other) - 1) / PER_SECTOR, (n.max(other) - 1) / PER_SECTOR);
        // Beside the old ones, and read again.
        let mut look = false;
        loop {
            let mut i = first * PER_SECTOR;
            while i < (last + 1) * PER_SECTOR {
                let to = COPY + i as u32 * RECORD;
                if !look && i % PER_SECTOR == 0 {
                    m.erase(to);
                }
                let new = self.becomes(i + 1, m);
                if look {
                    let mut b = [0; RECORD as usize];
                    m.read(to, &mut b);
                    if b != new {
                        return false;
                    }
                } else if new != [0xFF; RECORD as usize] {
                    m.write(to, &new);
                }
                i += 1;
            }
            if look {
                break;
            }
            look = true;
        }
        // From here on it counts.
        let mut mark = [SIGN, first as u8, last as u8, 0, 0, 0];
        let sum = checksum(&mark[..4]).to_le_bytes();
        (mark[4], mark[5]) = (sum[0], sum[1]);
        m.erase(MARK_AT);
        m.write(MARK_AT, &mark);
        Ui::finish(m)
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra3")]
    pub(super) fn edit_answer(&mut self, _: Answer, _: u32) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra3")]
    pub(super) fn draw_edit<C: Canvas, M: Memory>(&mut self, c: &mut C, _: &Status, m: &mut M, fresh: bool) {
        let (now, many) = (self.now, self.book.mine());
        let e = self.rooms.editor();
        let (view, n, to) = (e.view, e.n, e.to);
        let mut name = Line::new();
        if !matches!(view, View::List | View::Move) {
            if let Some(h) = self.book.at(m, mine(n), &self.kept) {
                self.name_of(&mut name, mine(n), &h);
            }
        }
        match view {
            View::List | View::Move => {
                let mark = if view == View::Move { to } else { self.rank };
                if fresh {
                    if view == View::Move {
                        self.more_keys(c, m, Cap::Menu, Say::KeyPut, Cap::Exit, Say::KeyBack);
                    } else if many == 0 {
                        self.keys(c, Cap::Exit, Word::KeyBack, Cap::None, Word::Blank);
                        put(c, Line::new().say(Say::NoneYet, m).text(), at(W / 2, 46).head().mid());
                        put(c, Line::new().say(Say::HowTo1, m).text(), at(W / 2, 70).mid().ink(SOFT));
                        put(c, Line::new().say(Say::HowTo2, m).text(), at(W / 2, 85).mid().ink(SOFT));
                    } else {
                        self.keys(c, Cap::Menu, Word::KeyChange, Cap::Exit, Word::KeyBack);
                    }
                }
                let page = mark / 5;
                if self.shown.new(TITLE, page as u32) {
                    let title = if view == View::Move { Say::MoveIt } else { Say::MyChannels };
                    bar(c, Line::new().say(title, m).text(), pages(page as u32, (many as u32 + 4) / 5).text());
                }
                let mut i = 0;
                while i < 5 && many > 0 {
                    let row = page * 5 + i;
                    let n = self.line_of_mine(if view == View::Move { Ui::comes_from(row, self.rank, to) } else { row });
                    let y = 16 + i as i16 * 19;
                    if self.shown.new(1 + i as usize, (n as u32) << 1 | (row == mark) as u32) {
                        let (mut t, mut hz) = (Line::new(), Line::new());
                        if let Some(h) = self.book.at(m, mine(n), &self.kept) {
                            self.name_of(&mut t, mine(n), &h);
                            hz.frequency(h.hears);
                            t.fit(&BODY, 138 - BODY.width(hz.text()));
                        }
                        line(c, y, 18, row == mark, 0, t.text(), hz.text());
                        // Somebody on the watch list has an edge, like the marked ones elsewhere.
                        let mut j = 0;
                        while j < MARKS {
                            if n != 0 && self.book.mark(j) == n {
                                fill(c, 0, y, 3, 18, if row == mark { PAPER } else { SOFT });
                            }
                            j += 1;
                        }
                    }
                    i += 1;
                }
            }
            View::Menu => {
                if fresh {
                    name.fit(&BODY, 148);
                    bar(c, name.text(), b"");
                    self.keys(c, Cap::Menu, Word::KeyChange, Cap::Exit, Word::KeyBack);
                }
                let mut i = 0;
                while i < 5 {
                    let chosen = i == self.row;
                    if self.shown.new(1 + i as usize, chosen as u32) {
                        let what = match i {
                            0 => Say::ItsName,
                            1 => Say::ItsTune,
                            2 => Say::ScanIt,
                            3 => Say::MoveIt,
                            _ => Say::DeleteIt,
                        };
                        let mut flags = [0];
                        m.read((n as u32 - 1) * RECORD + 15, &mut flags);
                        let value = if i != 2 { Word::Blank } else if flags[0] & 4 != 0 { Word::On } else { Word::Off };
                        line(c, 16 + i as i16 * 19, 18, chosen, 0, Line::new().say(what, m).text(), self.lang.text(value));
                    }
                    i += 1;
                }
            }
            View::Name => {
                if fresh {
                    bar(c, Line::new().say(Say::ItsName, m).text(), b"");
                    self.more_keys(c, m, Cap::Menu, Say::KeySave, Cap::Band, Say::KeyWipe);
                    fill(c, 0, 18, W, 30, BAR);
                }
                let e = self.rooms.editor();
                let (n, open, caps) = (e.name.n, e.name.open(now), e.name.caps);
                let (t, less) = (e.name.text(n), e.name.text(n.saturating_sub(1)));
                if self.shown.new(1, sum(t.text()) ^ open as u32) {
                    // Even twelve wide letters fit.
                    let f = font(1);
                    let x = 5 + f.width(t.text());
                    put_in(c, t.text(), at(5, 38).head().on(BAR), W);
                    fill(c, 0, 42, W, 2, BAR);
                    fill(c, x, 38 - f.ascent as i16, 2, f.rows as i16, if open { BAR } else { MARK });
                    if open {
                        // This letter can still change.
                        let begins = 5 + f.width(less.text());
                        fill(c, begins, 42, x - begins, 2, MARK);
                    }
                }
                if self.shown.new(2, caps as u32) {
                    self.rooms.editor().name.draw_keys(c, 63);
                }
            }
            View::Delete => {
                if fresh {
                    bar(c, Line::new().say(Say::DeleteIt, m).text(), b"");
                    self.keys(c, Cap::Menu, Word::KeyDelete, Cap::Exit, Word::KeyBack);
                    name.fit(font(1), 148);
                    put(c, name.text(), at(W / 2, 54).head().mid());
                    put(c, Line::new().say(Say::ForGood, m).text(), at(W / 2, 78).mid().ink(SOFT));
                }
            }
            View::Work | View::Failed => {
                if fresh {
                    let one = if view == View::Work { Say::Saving } else { Say::Failed1 };
                    bar(c, Line::new().say(Say::MyChannels, m).text(), b"");
                    self.keys(c, Cap::None, Word::Blank, Cap::None, Word::Blank);
                    put(c, Line::new().say(one, m).text(), at(W / 2, 62).head().mid());
                    if view == View::Failed {
                        put(c, Line::new().say(Say::Failed2, m).text(), at(W / 2, 82).mid().ink(DIM));
                    }
                    self.rooms.editor().said = true;
                }
            }
        }
    }
}
