//! The groups, the channels of a group, and who's on the air: one of the parts that lie in the memory chip (`crate::extra`). `Screen::house` says which
//! screens live here. The program fetches it as soon as one of them is shown or gets a key.

use super::draw::{at, bar, fill, line, pages, put, DIM, DIM_ON_MARK, GREEN, GREEN_DARK, INK, LINE, MARK, MARK_DARK, PAPER, SOFT, TITLE};
use super::*;
use crate::fonts::BODY;
use crate::keycaps::Cap;
use crate::paint::{Canvas, W};

impl Ui {
    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    pub(super) fn lists_open<M: Memory>(&mut self, _: &mut M) {}

    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    pub(super) fn lists_probe<M: Memory>(&mut self, m: &mut M) -> Option<Probe> {
        // Radio sense, between two finds: it lies in here.
        if self.screen == Screen::Scan {
            return self.rover.probe();
        }
        // The busy view: how strong is this one?
        let c = self.bar(self.next as u16, m)?;
        Some(Probe::Level(Tuning { hears: c.hears, wide: c.wide, am: c.am, tone: Tone::None, squelch: 1 }))
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    pub(super) fn lists_answer(&mut self, a: Answer, ms: u32) {
        if self.screen == Screen::Scan {
            return self.rover.hear(a, ms, self.book.finds());
        }
        let Answer::Level(dbm) = a else { return };
        let bars = self.bars();
        self.levels[self.next as usize % BARS] = dbm;
        self.next = (self.next + 1) % bars as u8;
        if self.follow && self.next == 0 {
            // The mark goes to the strongest, if there's somebody at all.
            let mut most = SOMEBODY + 1;
            for i in 0..bars {
                let dbm = self.levels[i as usize % BARS];
                if dbm >= most {
                    (most, self.rank) = (dbm, i);
                }
            }
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    pub(super) fn lists_key<M: Memory>(&mut self, go: Go, m: &mut M) {
        let row = self.row;
        let lines = match self.screen {
            Screen::Groups => self.groups().1 as u8,
            _ => 0,
        };
        match (self.screen, go) {
            // In lists the arrows move the mark.
            (_, Go::Up | Go::Down) if lines > 0 => self.row = (row + if go == Go::Up { lines - 1 } else { 1 }) % lines,
            (Screen::Groups, Go::Lime) => self.row = (row + 1) % lines,
            (Screen::Groups, Go::Ok) => self.enter(self.groups().0[row as usize % 10], m),
            // Each one has its own number, also one that isn't in the list. 0 is the tenth.
            (Screen::Groups, Go::Digit(d)) => self.enter(Group::ALL[(d as usize + 9) % 10], m),

            (Screen::List, Go::Up | Go::Down | Go::Hash) => self.look_at(go, m),
            (Screen::List, Go::Ok) => self.take(m),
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
            (_, Go::Back) | (Screen::Busy, Go::Side) => self.home(m),
            _ => {}
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    pub(super) fn draw_lists<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        match self.screen {
            Screen::Groups => self.draw_groups(c, fresh),
            Screen::List => self.draw_list(c, st, m, fresh),
            _ => self.draw_busy(c, m, fresh),
        }
    }

    /// Another line of the list, or another page, and into the speaker with it.
    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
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

    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    fn draw_groups<C: Canvas>(&mut self, c: &mut C, fresh: bool) {
        if fresh {
            self.keys(c, Cap::Menu, Word::KeyOpen, Cap::UpDown, Word::KeyChoose);
        }
        let (groups, count) = self.groups();
        let page = self.row as usize / 5;
        if self.shown.new(TITLE, page as u32) {
            bar(c, self.text(Word::Groups), pages(page as u32, count.div_ceil(5) as u32).text());
        }
        for i in 0..5 {
            let (k, y) = (page * 5 + i, 16 + i as i16 * 19);
            let chosen = self.row as usize == k;
            if !self.shown.new(1 + i, (k * 2 + chosen as usize) as u32) {
                continue;
            }
            let Some(&g) = groups[..count].get(k) else {
                fill(c, 0, y, W, 18, PAPER);
                continue;
            };
            let mut n = Line::new();
            match self.book.count(g, self.kept.owner.gmrs) {
                0 => n.add(self.text(Word::Nothing)),
                k => n.number(k as u32, 1),
            };
            line(c, y, 18, chosen, 1, self.text(g.word()), n.text());
        }
    }

    /// Four channels at a time, two lines each: name and distance, frequency and what it's for.
    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    fn draw_list<C: Canvas, M: Memory>(&mut self, c: &mut C, st: &Status, m: &mut M, fresh: bool) {
        if fresh {
            self.keys(c, Cap::Menu, Word::KeyGo, Cap::Exit, Word::KeyBack);
        }
        let (group, gmrs) = (self.pick.group, self.kept.owner.gmrs);
        // Which page of how many, in place of the battery.
        let (page, of) = (self.rank / 4, self.book.count(group, gmrs).div_ceil(4));
        if self.shown.new(TITLE, (page as u32) << 16 | of as u32) {
            bar(c, self.text(group.word()), pages(page as u32, of as u32).text());
        }
        for i in 0..4 {
            let y = 15 + i * 24;
            let rank = page + page * 3 + i;
            let part = 1 + i as usize;
            let Some(p) = self.book.nth(group, rank, gmrs) else {
                if self.shown.new(part, 0) {
                    fill(c, 0, y as i16, W, 24, PAPER);
                }
                continue;
            };
            let chosen = rank == self.rank;
            // A green mark: somebody was heard there in the last hour, or right now.
            let ago = self.heard.ago(self.logged(p), self.now);
            let mark = if chosen && st.audio { 2 } else { ago.is_some_and(|a| a < 60) as u32 };
            if !self.shown.new(part, (p.key() as u32) << 3 | mark << 1 | chosen as u32) {
                continue;
            }
            let Some(h) = self.book.at(m, p, &self.kept) else { continue };
            let (paper, ink, soft) = if chosen { (MARK, PAPER, DIM_ON_MARK) } else { (PAPER, INK, DIM) };
            let y = y as i16;
            fill(c, 0, y, W, 24, paper);
            if mark > 0 {
                fill(c, 0, y, 3, 24, if mark == 2 { GREEN } else { GREEN_DARK });
            }
            let mut right = Line::new();
            match h.near {
                Some(n) => {
                    right.distance(&n, self.lang);
                }
                None if group == Group::Family => {
                    let code = self.kept.codes[p.n as usize - 1];
                    if code > 0 {
                        self.code_text(&mut right, code);
                    }
                }
                None => {}
            }
            let mut t = Line::new();
            self.name_of(&mut t, p, &h);
            // The name gives way to the distance.
            t.fit(&BODY, 146 - BODY.width(right.text()));
            put(c, t.text(), at(6, y + 10).ink(ink).on(paper));
            put(c, right.text(), at(156, y + 10).right().ink(if chosen { PAPER } else { SOFT }).on(paper));
            let mut t = Line::new();
            t.frequency(h.hears).add(b" ");
            self.detail(&mut t, &h);
            put(c, t.text(), at(6, y + 21).ink(soft).on(paper));
        }
    }

    /// A bar for each channel, all of them refreshed several times a second, and a word about the marked one.
    #[cfg_attr(target_arch = "arm", link_section = ".extra9")]
    fn draw_busy<C: Canvas, M: Memory>(&mut self, c: &mut C, m: &mut M, fresh: bool) {
        const FLOOR: i16 = 76;
        const TALL: i16 = 57;
        if fresh {
            bar(c, self.text(self.kept.group.word()), b"");
            fill(c, 4, FLOOR, 152, 1, LINE);
            self.keys(c, Cap::Menu, Word::KeyGo, Cap::Exit, Word::KeyBack);
        }
        let n = self.bars() as i16;
        let wide = (152 / n).min(9);
        let left = (W - n * wide) / 2;
        for i in 0..n {
            let dbm = self.levels[i as usize];
            // From -122 to -50 dBm.
            let high = ((dbm + 122) * TALL / 72).clamp(1, TALL);
            let marked = self.rank == i as u16;
            let somebody = dbm > SOMEBODY;
            if self.shown.new(3 + i as usize, high as u32 | (marked as u32) << 8 | (somebody as u32) << 9) {
                let x = left + i * wide;
                let ink = match (marked, somebody) {
                    (true, true) => MARK,
                    (true, false) => MARK_DARK,
                    (_, true) => GREEN,
                    _ => LINE,
                };
                fill(c, x, FLOOR - TALL, wide - 1, TALL - high, PAPER);
                fill(c, x, FLOOR - high, wide - 1, high, ink);
                fill(c, x, FLOOR + 2, wide - 1, 2, if marked { MARK } else { PAPER });
            }
        }
        let somebody = self.levels[self.rank as usize % self.levels.len()] > SOMEBODY;
        if self.shown.new(1, self.rank as u32 | (somebody as u32) << 16) {
            if let Some(h) = self.bar(self.rank, m) {
                // The name has a line for itself. In frequency mode that's the frequency.
                let (mut t, mut hz) = (Line::new(), Line::new());
                hz.frequency(h.hears);
                match self.behind(self.rank).filter(|_| self.kept.group != Group::Vfo) {
                    Some(p) => self.name_of(&mut t, p, &h),
                    None => core::mem::swap(&mut t, &mut hz),
                }
                self.draw_who(c, &mut t, hz.text(), somebody);
            }
        }
    }
}
