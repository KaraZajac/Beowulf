//! The memory chip, and the one place in it where Beowulf keeps what the owner set.
//!
//! The chip is erased in sectors of 4 KB, to ones; writing turns ones into zeros. Records go one after the other through four sectors, the
//! newest one counts. Only a sector without the newest record is ever erased, so a power cut costs the last change at most.

pub const SECTOR: u32 = 4_096;

pub trait Memory {
    fn read(&mut self, at: u32, to: &mut [u8]);
    fn write(&mut self, at: u32, data: &[u8]);
    /// The sector that begins at `at`.
    fn erase(&mut self, at: u32);

    /// The place in the working memory gets something new now. Whoever is still at work there has to stop.
    fn clear_out(&mut self) {}
}

/// Beowulf writes from here to the end of the chip and nowhere else. Before it come the factory's channels, settings, calibration, font and
/// voice prompts.
pub const OURS: u32 = 0x14_C000;
/// With one exception, the owner's channels: 32 bytes each, before this address. A new one may go into a blank place, and whoever changes one (`ui/edit.rs`) may erase their sectors.
pub const CHANNELS: u32 = 32_000;
/// The end of those sectors. Behind the last channel there's something of the factory's, which has to be put back.
pub const CHANNELS_END: u32 = CHANNELS.next_multiple_of(SECTOR);
/// Where one of them says whether it's on the watch list: in four bytes that the factory leaves blank, and CHIRP does, too. Every change clears one of their bits, because the memory chip can do that
/// without erasing anything, and an odd number of cleared ones means that it's on it. After 32 changes it has to be written anew (`ui/edit.rs`).
pub const MARKED: u32 = 16;

/// The one thing about a channel that may change without a copy of its whole sector: its mark.
#[inline(always)]
pub fn is_mark(at: u32, long: usize) -> bool {
    long == 4 && at % 32 == MARKED && at < CHANNELS
}
pub const END: u32 = 0x20_0000;

/// What one record holds.
pub const ROOM: usize = 120;
const SLOT: u32 = ROOM as u32 + 8;
const PER_SECTOR: u32 = SECTOR / SLOT;
const SLOTS: u32 = 4 * PER_SECTOR;
/// The first byte of every record; then a byte for later, the record's number (4 bytes), what it holds, and a checksum (2 bytes).
const MARK: u8 = 0xB7;

pub struct Store {
    /// The slot the next record goes to, and its number.
    next: u32,
    number: u32,
    /// Something that isn't ours is where the records go: leave it alone.
    foreign: bool,
}

#[inline(never)]  // or the program gets it twice, once for each of its two halves
pub(crate) const fn checksum(b: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    let mut i = 0;
    while i < 8 * b.len() {
        if i % 8 == 0 {
            crc ^= (b[i / 8] as u16) << 8;
        }
        crc = if crc & 0x8000 != 0 { crc << 1 ^ 0x1021 } else { crc << 1 };
        i += 1;
    }
    crc
}

fn slot<M: Memory>(m: &mut M, n: u32) -> [u8; SLOT as usize] {
    let mut b = [0; SLOT as usize];
    m.read(OURS + n * SLOT, &mut b);
    b
}

fn blank(b: &[u8]) -> bool {
    b.iter().all(|&x| x == 0xFF)
}

fn number(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[2], b[3], b[4], b[5]])
}

fn good(b: &[u8; SLOT as usize]) -> bool {
    let end = SLOT as usize - 2;
    b[0] == MARK && checksum(&b[..end]) == u16::from_le_bytes([b[end], b[end + 1]])
}

impl Store {
    /// Finds the newest record.
    pub fn open<M: Memory>(m: &mut M) -> (Store, Option<[u8; ROOM]>) {
        let mut below = (u32::MAX, 0);
        loop {
            // The highest number under `below`. Usually the first one found is whole. A record broken off by a power cut can have the same
            // number as the good one after it, so the slot counts too.
            let mut best = None;
            for n in 0..SLOTS {
                let mut head = [0; 6];
                m.read(OURS + n * SLOT, &mut head);
                let this = (number(&head), n);
                if head[0] == MARK && this < below && best.is_none_or(|b| this > b) {
                    best = Some(this);
                }
            }
            let Some((k, n)) = best else { break };
            let b = slot(m, n);
            if good(&b) {
                let mut data = [0; ROOM];
                data.copy_from_slice(&b[6..6 + ROOM]);
                return (Store { next: (n + 1) % SLOTS, number: k + 1, foreign: false }, Some(data));
            }
            below = (k, n);
        }
        // Nothing yet. Blank, or our very first record broken off, or something that isn't ours, such as an app of Kestrel's? With our lists on the radio the loader has been here, and it copies
        // everything before it writes those. Then there's room for us.
        let mut lists = [0; 4];
        m.read(crate::lists::AT, &mut lists);
        let foreign = u32::from_le_bytes(lists) != u32::from_le_bytes(*b"BEOL") && (1..SLOTS).any(|n| !blank(&slot(m, n)));
        (Store { next: 0, number: 1, foreign }, None)
    }

    /// Writes a new record and checks it. False: there's no room of our own, or the chip doesn't take it.
    pub fn save<M: Memory>(&mut self, m: &mut M, data: &[u8; ROOM]) -> bool {
        if self.foreign {
            return false;
        }
        let mut b = [0xFF; SLOT as usize];
        b[0] = MARK;
        b[2..6].copy_from_slice(&self.number.to_le_bytes());
        b[6..6 + ROOM].copy_from_slice(data);
        let sum = checksum(&b[..SLOT as usize - 2]);
        b[SLOT as usize - 2..].copy_from_slice(&sum.to_le_bytes());
        // A slot spoilt by a power cut is passed over. The first slot of a sector gets the whole sector erased.
        for _ in 0..=PER_SECTOR {
            let n = self.next;
            if n % PER_SECTOR == 0 {
                m.erase(OURS + n * SLOT);
            }
            self.next = (n + 1) % SLOTS;
            if blank(&slot(m, n)) {
                m.write(OURS + n * SLOT, &b);
                if slot(m, n) == b {
                    self.number += 1;
                    return true;
                }
            }
        }
        false
    }
}

/// Saves what changed, once it has stopped changing: turning past ten channels is one record, not ten.
pub struct Keeper {
    store: Store,
    saved: [u8; ROOM],
    seen: [u8; ROOM],
    calm: u8,
}

/// So many looks without a change, four a second.
const CALM: u8 = 12;

impl Keeper {
    pub fn open<M: Memory>(m: &mut M) -> (Keeper, Option<[u8; ROOM]>) {
        let (store, found) = Store::open(m);
        let saved = found.unwrap_or([0xFF; ROOM]);
        (Keeper { store, saved, seen: saved, calm: 0 }, found)
    }

    /// Call four times a second while the radio does nothing important: starting a sector can take a tenth of a second.
    pub fn look<M: Memory>(&mut self, m: &mut M, now: &[u8; ROOM]) {
        if *now != self.seen {
            self.seen = *now;
            self.calm = 0;
        } else if *now != self.saved && self.calm < CALM {
            self.calm += 1;
            if self.calm == CALM {
                self.save(m, now);
            }
        }
    }

    /// Before the power goes.
    pub fn save<M: Memory>(&mut self, m: &mut M, now: &[u8; ROOM]) {
        if *now != self.saved && self.store.save(m, now) {
            self.saved = *now;
        }
    }
}

/// A memory chip for tests, whose power can fail in the middle of anything.
#[cfg(any(test, feature = "picture"))]
#[derive(Clone)]
pub struct Chip {
    pub bytes: Vec<u8>,
    /// Steps until the power fails: a written byte or a sixteenth of an erase each.
    pub steps: Option<u32>,
    /// The power is gone: nothing changes any more.
    pub dead: bool,
    /// A computer is writing.
    pub cable: bool,
    pub erased: u32,
    noise: u32,
}

#[cfg(any(test, feature = "picture"))]
impl Chip {
    pub fn blank() -> Chip {
        Chip { bytes: vec![0xFF; END as usize], steps: None, dead: false, cable: false, erased: 0, noise: 1 }
    }

    /// Puts a small pack of lists where the loader would: what's around Seattle.
    pub fn load_lists(&mut self) {
        let pack = include_bytes!("../tests/seattle.pack");
        self.bytes[crate::lists::AT as usize..][..pack.len()].copy_from_slice(pack);
        let pack = include_bytes!("../tests/seattle-safety.pack");
        self.bytes[crate::around::AT as usize..][..pack.len()].copy_from_slice(pack);
    }

    fn step(&mut self) -> bool {
        match &mut self.steps {
            None => true,
            Some(0) => {
                self.dead = true;
                false
            }
            Some(n) => {
                *n -= 1;
                true
            }
        }
    }

    fn random(&mut self) -> u8 {
        self.noise = self.noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.noise >> 24) as u8
    }
}

#[cfg(any(test, feature = "picture"))]
impl Memory for Chip {
    fn read(&mut self, at: u32, to: &mut [u8]) {
        to.copy_from_slice(&self.bytes[at as usize..at as usize + to.len()]);
    }

    fn write(&mut self, at: u32, data: &[u8]) {
        if self.dead {
            return;
        }
        let end = at as usize + data.len();
        let channel = data.len() == 32 && at % 32 == 0 && end <= CHANNELS_END as usize && self.bytes[at as usize..end].iter().all(|&b| b == 0xFF);
        // A computer may write what it's allowed to and nothing else, as in the firmware (`Open` in src/memory.rs).
        let fine = if self.cable { crate::cable::may_erase(at) && crate::cable::may_erase(end as u32 - 1) } else { channel || is_mark(at, data.len()) || at >= OURS && end <= END as usize };
        assert!(fine, "writes outside its own part: {at:#x}");
        for (i, &d) in data.iter().enumerate() {
            if self.dead {
                return;
            }
            if !self.step() {
                // The byte being written when the power goes: some of its bits.
                let part = d | self.random();
                self.bytes[at as usize + i] &= part;
                return;
            }
            self.bytes[at as usize + i] &= d;
        }
    }

    fn erase(&mut self, at: u32) {
        let ours = if self.cable { crate::cable::may_erase(at) } else { at >= OURS && at + SECTOR <= END || at < CHANNELS_END };
        assert!(ours && at % SECTOR == 0, "erases outside its own part: {at:#x}");
        self.erased += 1;
        for k in 0..16 {
            if self.dead || !self.step() {
                return;
            }
            // An erase that breaks off leaves some bits set and some not, anywhere in the sector.
            for i in 0..SECTOR as usize {
                let r = if k == 15 { 0xFF } else { self.random() & self.random() };
                self.bytes[at as usize + i] |= r;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(n: u32) -> [u8; ROOM] {
        core::array::from_fn(|i| (n as usize * 7 + i * 13) as u8)
    }

    #[test]
    fn keeps_the_newest() {
        let mut m = Chip::blank();
        assert!(Store::open(&mut m).1.is_none());
        for n in 0..1_000 {
            let (mut s, was) = Store::open(&mut m);
            assert_eq!(was, (n > 0).then(|| data(n - 1)), "before {n}");
            assert!(s.save(&mut m, &data(n)));
        }
        // 1,000 records in slots of 128 bytes: each sector was erased about 8 times.
        assert!(m.erased <= 1_000 / PER_SECTOR + 1, "{} erases", m.erased);
        let (mut s, _) = Store::open(&mut m);
        for n in 0..300 {
            assert!(s.save(&mut m, &data(n)));
        }
        assert_eq!(Store::open(&mut m).1, Some(data(299)));
    }

    /// The power goes at every single step of a write or an erase: what was set before is still there, or what is new, never anything else.
    /// And the radio goes on saving.
    #[test]
    fn a_power_cut_at_any_moment() {
        for already in [0u32, 1, 5, 31, 32, 33, 63, 64, 127, 128, 129] {
            let mut before = Chip::blank();
            let (mut s, _) = Store::open(&mut before);
            for n in 0..already {
                assert!(s.save(&mut before, &data(n)));
            }
            for cut in 0..160 {
                let mut m = Chip { bytes: before.bytes.clone(), steps: Some(cut), noise: cut * 77 + already, ..Chip::blank() };
                Store::open(&mut m).0.save(&mut m, &data(999));
                let whole = !m.dead;
                m.steps = None;
                m.dead = false;
                let (mut s, found) = Store::open(&mut m);
                let old = (already > 0).then(|| data(already - 1));
                assert!(found == Some(data(999)) || (!whole && found == old), "after {already} records, cut at {cut}");
                for n in 2_000..2_040 {
                    assert!(s.save(&mut m, &data(n)), "after {already} records, cut at {cut}: can't save any more");
                    assert!(Store::open(&mut m).1 == Some(data(n)), "after {already} records, cut at {cut}: record {n} is not the newest");
                }
            }
        }
    }

    #[test]
    fn saves_when_it_is_calm() {
        let mut m = Chip::blank();
        let (mut k, _) = Keeper::open(&mut m);
        for n in 0..50 {
            k.look(&mut m, &data(n));
        }
        assert!(Store::open(&mut m).1.is_none(), "still changing");
        for _ in 0..CALM {
            k.look(&mut m, &data(49));
        }
        assert_eq!(Store::open(&mut m).1, Some(data(49)));
        let was = m.bytes.clone();
        for _ in 0..500 {
            k.look(&mut m, &data(49));
        }
        k.save(&mut m, &data(49));
        assert!(m.bytes == was, "wrote again though nothing changed");
        k.save(&mut m, &data(50));
        assert_eq!(Store::open(&mut m).1, Some(data(50)));
    }

    #[test]
    fn leaves_alone_what_is_not_ours() {
        let mut m = Chip::blank();
        for i in 0..20_000 {
            m.bytes[OURS as usize + i] = (i * 31 >> 3) as u8;
        }
        let was = m.bytes.clone();
        let (mut s, found) = Store::open(&mut m);
        assert!(found.is_none() && !s.save(&mut m, &data(1)));
        assert!(m.bytes == was);
        // Unless the loader has been here: it has a copy of that. Then the settings are kept, from the first change on, and nothing beside them is touched.
        m.bytes[crate::lists::AT as usize..][..4].copy_from_slice(b"BEOL");
        let was = m.bytes.clone();
        for i in 0..200 {
            let (mut s, found) = Store::open(&mut m);
            assert_eq!(found, (i > 0).then(|| data(i)), "{i}");
            assert!(s.save(&mut m, &data(i + 1)), "{i}");
        }
        assert!(m.bytes[..OURS as usize] == was[..OURS as usize] && m.bytes[END as usize..] == was[END as usize..]);
    }
}
