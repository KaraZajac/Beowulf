//! What the radio remembers while it's off.

use crate::channels::{Group, Place, MINE};
use crate::codes::{NUMBERED, SORTED};
use crate::family::WITH_REPEATERS;
use crate::memory::ROOM;
use crate::rules::{usual_shift, Owner, Power, Shift};
use crate::sense::{Area, UNKNOWN};
use crate::words::SLOTS;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Kept {
    pub owner: Owner,
    /// 0 for English, or which of the languages in the memory chip.
    pub lang: u8,
    pub group: Group,
    /// The channel of each group, by its number. Only the first four are written down.
    pub at: [u16; 6],
    /// Where the blue key goes.
    pub last: Place,
    /// The code of each family channel, 0 for none.
    pub codes: [u8; WITH_REPEATERS as usize],
    /// How strong it talks: family radio, ham radio.
    pub power: [Power; 2],
    /// 0 hears everything, 9 only strong signals.
    pub squelch: u8,
    /// What the owner uses the radio for. The other groups stay out of sight.
    pub uses: Uses,
    /// The first questions are answered, or were skipped.
    pub set_up: bool,
    /// The ZIP codes of the five places, 0 where there's none, and the one the radio is at.
    pub zips: [u32; 5],
    pub place: u8,
    /// Frequency mode, and the group the orange key leads back to.
    pub vfo: Vfo,
    pub left: Group,
    /// How long the light stays on, which `LIGHT`.
    pub light: u8,
    /// The keys make a sound.
    pub beep: bool,
    /// The longest transmission, in minutes.
    pub limit: u8,
    /// What the weather channels are like at each place, see `sense`.
    pub areas: [Area; 5],
    /// While nobody talks the receiver sleeps most of the time.
    pub saver: bool,
    /// A voice is as good as the talk button: 0 never, 1 only a loud one, 3 a quiet one, too.
    pub hands_free: u8,
    /// Listens to the channel the blue key goes to, too, in turn.
    pub both: bool,
}

/// Seconds the light stays on after a key or a voice; 0 is always.
pub const LIGHT: [u16; 5] = [5, 15, 30, 60, 0];
pub const LIMITS: u8 = 5;

/// What the owner dials by hand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Vfo {
    pub hz: u32,
    /// Where it talks: right there, or the band's usual step down or up.
    pub shift: Shift,
    /// The tone sent along, as `codes::sorted` counts them.
    pub tone: u16,
    pub wide: bool,
    pub power: Power,
    /// Which `STEPS` the arrows make.
    pub step: u8,
}

pub const STEPS: [u32; 8] = [2_500, 5_000, 6_250, 10_000, 12_500, 20_000, 25_000, 50_000];
/// What the radio chip can tune to.
pub const LOWEST: u32 = 18_000_000;
pub const HIGHEST: u32 = 620_000_000;

impl Vfo {
    pub const NEW: Vfo = Vfo { hz: 146_520_000, shift: Shift::None, tone: 0, wide: true, power: Power::High, step: 1 };

    pub fn talks(&self) -> u32 {
        match self.shift {
            Shift::None => self.hz,
            Shift::Down => self.hz - usual_shift(self.hz),
            Shift::Up => self.hz + usual_shift(self.hz),
        }
    }
}

fn power(raw: u8) -> Option<Power> {
    [Power::Low, Power::Mid, Power::High].get(raw as usize).copied()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Uses {
    pub family: bool,
    pub ham: bool,
    pub listen: bool,
}

impl Uses {
    pub const ALL: Uses = Uses { family: true, ham: true, listen: true };

    /// Is this group of any use to the owner? Their own channels always are.
    pub fn has(&self, g: Group) -> bool {
        let none = !(self.family || self.ham || self.listen);
        none || match g {
            Group::Family => self.family,
            Group::Ham => self.ham,
            Group::Listen => self.listen,
            // Radio sense is for curious ears.
            Group::Caught => self.ham || self.listen,
            Group::Mine | Group::Vfo => true,
        }
    }
}

/// Goes up when a field moves or changes its meaning. New fields at the end don't need it: unwritten bytes are 0xFF.
const VERSION: u8 = 1;
/// Beside the setting that lets a voice switch the transmitter on, so that hardly any other byte passes for it.
const VOICE: u8 = 0xA0;
pub const SQUELCH: u8 = 9;

impl Kept {
    pub const NEW: Kept = Kept {
        owner: Owner::NEW,
        lang: 0,
        group: Group::Family,
        at: [1; 6],
        last: Place::FIRST,
        codes: [0; WITH_REPEATERS as usize],
        power: [Power::Low, Power::High],
        squelch: 3,
        uses: Uses { family: true, ham: false, listen: false },
        set_up: false,
        zips: [0; 5],
        place: 0,
        vfo: Vfo::NEW,
        left: Group::Family,
        light: 1,
        beep: false,
        limit: 2,
        areas: [UNKNOWN; 5],
        saver: true,
        hands_free: 0,
        both: false,
    };

    /// The ZIP code of the place the radio is at.
    pub fn zip(&self) -> Option<u32> {
        self.zips.get(self.place as usize).copied().filter(|&z| z != 0)
    }

    pub fn here(&self) -> Place {
        Place { group: self.group, n: self.at.get(self.group as usize).copied().unwrap_or(1) }
    }

    pub fn write(&self) -> [u8; ROOM] {
        let mut b = [0xFF; ROOM];
        b[0] = VERSION;
        b[1] = self.owner.gmrs as u8 | (self.owner.ham as u8) << 1 | (self.owner.family_talk as u8) << 2;
        b[2] = self.lang;
        b[3] = self.group as u8;
        for (i, n) in self.at[..4].iter().enumerate() {
            b[4 + i * 2..6 + i * 2].copy_from_slice(&n.to_le_bytes());
        }
        b[12..14].copy_from_slice(&self.last.key().to_le_bytes());
        b[14] = self.squelch;
        b[15] = self.power[0] as u8 | (self.power[1] as u8) << 2;
        b[16..46].copy_from_slice(&self.codes);
        b[46] = self.uses.family as u8 | (self.uses.ham as u8) << 1 | (self.uses.listen as u8) << 2;
        b[47] = self.set_up as u8;
        b[48] = self.place;
        for (i, z) in self.zips.iter().enumerate() {
            b[49 + i * 3..52 + i * 3].copy_from_slice(&z.to_le_bytes()[..3]);
        }
        let v = &self.vfo;
        b[64..68].copy_from_slice(&v.hz.to_le_bytes());
        b[68] = v.shift as u8 | (v.wide as u8) << 2 | v.step << 4;
        b[69] = v.power as u8;
        b[70..72].copy_from_slice(&v.tone.to_le_bytes());
        b[72] = self.left as u8;
        b[73] = self.light;
        b[74] = self.beep as u8;
        b[75] = self.limit;
        for (i, a) in self.areas.iter().enumerate() {
            b[76 + i * 4..80 + i * 4].copy_from_slice(&a.to_le_bytes());
        }
        b[96] = self.saver as u8;
        b[97] = VOICE | self.hands_free;
        b[98] = self.both as u8;
        b
    }

    /// Whatever can't be right becomes what a new radio has, one by one.
    pub fn read(b: &[u8; ROOM]) -> Kept {
        let mut k = Kept::NEW;
        if b[0] != VERSION {
            return k;
        }
        let word = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        // The three switches that let the radio talk count only if the byte has nothing else in it.
        if b[1] < 8 {
            k.owner = Owner { gmrs: b[1] & 1 != 0, ham: b[1] & 2 != 0, family_talk: b[1] & 4 != 0 };
        }
        if b[2] <= SLOTS {
            k.lang = b[2];
        }
        if let Some(&g) = Group::LASTING.get(b[3] as usize) {
            k.group = g;
        }
        for (i, n) in k.at[..4].iter_mut().enumerate() {
            let end = if i == 0 { WITH_REPEATERS as u16 } else { MINE };
            *n = Some(word(4 + i * 2)).filter(|n| (1..=end).contains(n)).unwrap_or(1);
        }
        let last = word(12);
        if let Some(&group) = Group::LASTING.get((last >> 12) as usize) {
            if (1..=MINE).contains(&(last & 0xFFF)) {
                k.last = Place { group, n: last & 0xFFF };
            }
        }
        if b[14] <= SQUELCH {
            k.squelch = b[14];
        }
        for (i, p) in k.power.iter_mut().enumerate() {
            *p = power(b[15] >> (i * 2) & 3).unwrap_or(*p);
        }
        for (to, &from) in k.codes.iter_mut().zip(&b[16..]) {
            *to = if from <= NUMBERED { from } else { 0 };
        }
        k.uses = if b[46] < 8 { Uses { family: b[46] & 1 != 0, ham: b[46] & 2 != 0, listen: b[46] & 4 != 0 } } else { Uses::ALL };
        k.set_up = b[47] == 1;
        for (i, z) in k.zips.iter_mut().enumerate() {
            *z = Some(u32::from_le_bytes([b[49 + i * 3], b[50 + i * 3], b[51 + i * 3], 0])).filter(|&z| z < 100_000).unwrap_or(0);
        }
        k.place = if b[48] < 5 { b[48] } else { 0 };
        let hz = u32::from_le_bytes([b[64], b[65], b[66], b[67]]);
        if (LOWEST..=HIGHEST).contains(&hz) && hz % 10 == 0 {
            k.vfo = Vfo {
                hz,
                shift: [Shift::None, Shift::Down, Shift::Up, Shift::None][b[68] as usize & 3],
                tone: Some(word(70)).filter(|&t| t <= SORTED).unwrap_or(0),
                wide: b[68] & 4 != 0,
                power: power(b[69]).unwrap_or(Power::Low),
                step: b[68] >> 4 & 7,
            };
        }
        k.left = Group::LASTING[..4].get(b[72] as usize).copied().unwrap_or(Group::Family);
        k.light = if b[73] < LIGHT.len() as u8 { b[73] } else { 1 };
        k.beep = b[74] == 1;
        k.limit = if (1..=LIMITS).contains(&b[75]) { b[75] } else { 2 };
        for (i, a) in k.areas.iter_mut().enumerate() {
            // Seven times four bits: the highest four are zero.
            *a = Some(u32::from_le_bytes([b[76 + i * 4], b[77 + i * 4], b[78 + i * 4], b[79 + i * 4]])).filter(|a| a >> 28 == 0).unwrap_or(UNKNOWN);
        }
        k.saver = b[96] != 0;
        k.hands_free = if b[97] & !3 == VOICE { b[97] & 3 } else { 0 };
        k.both = b[98] == 1;
        k
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codes;

    #[test]
    fn comes_back_as_it_was() {
        assert_eq!(Kept::read(&Kept::NEW.write()), Kept::NEW);
        let mut k = Kept {
            owner: Owner { gmrs: true, ham: false, family_talk: true },
            lang: 1,
            group: Group::Mine,
            at: [30, 3, 25, 1_000, 1, 1],
            last: Place { group: Group::Listen, n: 25 },
            codes: [121; 30],
            power: [Power::Mid, Power::Low],
            squelch: 0,
            uses: Uses { family: false, ham: true, listen: true },
            set_up: true,
            zips: [60601, 0, 501, 99950, 0],
            place: 3,
            vfo: Vfo { hz: 446_006_250, shift: Shift::Up, tone: 260, wide: false, power: Power::Mid, step: 7 },
            left: Group::Listen,
            light: 4,
            beep: true,
            limit: 5,
            areas: [0x0123_4567, 0x0FFF_FFFF, UNKNOWN, 0, 0x000F_0000],
            saver: false,
            hands_free: 3,
            both: true,
        };
        for i in 0..30 {
            k.codes[i] = i as u8 * 4;
        }
        assert_eq!(Kept::read(&k.write()), k);
        k.group = Group::Vfo;
        k.last = Place { group: Group::Vfo, n: 1 };
        assert_eq!((Kept::read(&k.write()), k.here()), (k, Place { group: Group::Vfo, n: 1 }));
        assert_eq!((codes::sorted(k.vfo.tone), k.vfo.talks()), (codes::Tone::DcsInverted(0o754), 451_006_250));
    }

    /// Blank memory, noise, and what another firmware left: nothing impossible, and never a radio that talks by accident.
    #[test]
    fn nonsense_does_no_harm() {
        assert_eq!(Kept::read(&[0xFF; ROOM]), Kept::NEW);
        assert_eq!(Kept::read(&[0; ROOM]), Kept::NEW);
        let mut x = 99u32;
        for _ in 0..20_000 {
            let mut b = [0u8; ROOM];
            for v in b.iter_mut() {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *v = (x >> 24) as u8;
            }
            b[0] = VERSION;
            let k = Kept::read(&b);
            assert!(b[1] < 8 || k.owner == Owner::NEW);
            assert!(k.squelch <= SQUELCH && k.codes.iter().all(|&c| c <= NUMBERED) && k.at.iter().all(|n| (1..=MINE).contains(n)) && k.at[0] <= 30);
            assert!(k.place < 5 && k.zips.iter().all(|&z| z < 100_000));
            assert!((LOWEST..=HIGHEST).contains(&k.vfo.hz) && (1..=LIMITS).contains(&k.limit) && k.vfo.step < 8 && k.vfo.tone <= SORTED);
            assert_eq!(Kept::read(&k.write()), k);
        }
    }
}
