//! What the radio remembers while it's off.

use core::mem::offset_of;

use crate::beeps;
use crate::channels::{Group, Place, CALLING, MINE, ROAD};
use crate::codes::{NUMBERED, SORTED};
use crate::family::WITH_REPEATERS;
use crate::memory::ROOM;
use crate::rules::{is_music, usual_shift, Owner, Power, Shift};
use crate::sense::{Area, UNKNOWN};

/// In this order, because what follows the same rule stands together: `FIELDS` needs one line for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Kept {
    /// The ZIP codes of the five places, 0 where there's none.
    pub zips: [u32; 5],
    /// The family channels where the owner wants more power than the rules leave, a bit for each.
    pub loud: u32,
    /// What the weather channels are like at each place, see `sense`.
    pub areas: [Area; 5],
    /// Frequency mode.
    pub vfo: Vfo,
    /// The channel of each group, by its number. What radio sense found is gone when the radio is turned on again.
    pub at: [u16; 11],
    /// Where the blue key goes.
    pub last: Place,
    pub group: Group,
    /// The group the orange key leads back to.
    pub left: Group,
    /// How strong it talks: family radio, ham radio.
    pub power: [Power; 2],
    pub owner: Owner,
    /// What the owner uses the radio for. The other groups stay out of sight.
    pub uses: Uses,
    /// The first questions are answered, or were skipped.
    pub set_up: bool,
    /// The keys make a sound.
    pub beep: bool,
    /// While nobody talks the receiver sleeps most of the time.
    pub saver: bool,
    /// Our own beeps, see `rings`. Until 0.6.0 this byte said whether the radio watched two channels, and a 1 from then must not switch one on.
    pub beeps: u8,
    /// Looks at the weather station now and then, for its alarm.
    pub storm: bool,
    /// The code of each family channel, 0 for none.
    pub codes: [u8; WITH_REPEATERS as usize],
    /// 0 for English, or the number of a language in the memory chip, which it keeps for good.
    pub lang: u8,
    /// 0 hears everything, 9 only strong signals.
    pub squelch: u8,
    /// Which of the five places the radio is at.
    pub place: u8,
    /// How long the light stays on, which `LIGHT`.
    pub light: u8,
    /// The longest transmission, in minutes.
    pub limit: u8,
    /// A voice is as good as the talk button: 0 never, 1 only a loud one, 3 a quiet one, too.
    pub hands_free: u8,
}

/// Seconds the light stays on after a key or a voice; 0 is always.
pub const LIGHT: [u16; 5] = [5, 15, 30, 60, 0];
pub const LIMITS: u8 = 5;

/// What the owner dials by hand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Vfo {
    pub hz: u32,
    /// The tone sent along, as `codes::sorted` counts them.
    pub tone: u16,
    /// Where it talks: right there, or the band's usual step down or up.
    pub shift: Shift,
    pub power: Power,
    pub wide: bool,
    /// Which `STEPS` the arrows make.
    pub step: u8,
}

pub const STEPS: [u32; 8] = [2_500, 5_000, 6_250, 10_000, 12_500, 20_000, 25_000, 50_000];
/// What the radio chip can tune to, from and to. Between 630 and 840 MHz it's deaf (docs/HARDWARE.md). Above that it only listens: without a table of the factory's it never transmits (`memory::drive`). Left out is
/// what belongs to cell phones, up to 849 and from 869 to 894 MHz, as in every scanner that's sold in the US (47 CFR 15.121), and what airliners have beside it.
const RANGES: [(u32, u32); 3] = [(18_000_000, 620_000_000), (851_000_000, 868_987_500), (896_000_000, 960_000_000)];
pub const LOWEST: u32 = RANGES[0].0;
pub const HIGHEST: u32 = RANGES[RANGES.len() - 1].1;

/// This frequency, or where the chip doesn't go there, the next one up or down that it can tune to. Behind the last one it begins again at the other end.
pub fn reach(hz: u32, up: bool) -> u32 {
    let mut i = 0;
    while i < RANGES.len() {
        let (low, high) = RANGES[if up { i } else { RANGES.len() - 1 - i }];
        if up && hz <= high {
            return hz.max(low);
        }
        if !up && hz >= low {
            return hz.min(high);
        }
        i += 1;
    }
    if up { LOWEST } else { HIGHEST }
}

pub fn tunes(hz: u32) -> bool {
    reach(hz, true) == hz
}

impl Vfo {
    pub const NEW: Vfo = Vfo { hz: 146_520_000, shift: Shift::None, tone: 0, wide: true, power: Power::High, step: 1 };

    /// How far an arrow goes from here, in hertz: as the owner has chosen it. Two places have a step of their own. FM stations stand on every tenth of a megahertz at most. And from 851 MHz on the channels are 12.5 kHz
    /// apart: with the usual 5 every other one would be missed by 2.5, and a digital voice isn't understood any more then. Whoever has chosen another step than the usual one gets that there, too.
    pub fn by(&self) -> u32 {
        match STEPS[self.step as usize % STEPS.len()] {
            _ if is_music(self.hz) => 100_000,
            5_000 if self.hz > RANGES[0].1 => 12_500,
            step => step,
        }
    }

    pub fn talks(&self) -> u32 {
        match self.shift {
            Shift::None => self.hz,
            Shift::Down => self.hz - usual_shift(self.hz),
            Shift::Up => self.hz + usual_shift(self.hz),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Uses {
    pub family: bool,
    pub ham: bool,
    pub listen: bool,
}

impl Uses {
    pub const ALL: Uses = Uses { family: true, ham: true, listen: true };

    /// Is this group of any use to the owner? Listening is for everybody.
    pub fn has(&self, g: Group) -> bool {
        match g {
            Group::Family => self.family || !(self.ham || self.listen),
            Group::Ham => self.ham,
            _ => true,
        }
    }
}

/// Goes up when a field moves or changes its meaning.
const VERSION: u8 = 4;
pub const SQUELCH: u8 = 9;

/// `count` numbers of `size` bytes, from `at` on in `Kept`, and what they may be. In the record they stand one after the other, in this order.
struct Field {
    at: u8,
    size: u8,
    count: u8,
    least: u8,
    most: u32,
}

const fn field(at: usize, size: u8, count: u8, least: u8, most: u32) -> Field {
    assert!(at < 256);
    Field { at: at as u8, size, count, least, most }
}

const FIELDS: [Field; 24] = [
    // Switches, nine of them: what the owner may, what they use the radio for, and the three after it.
    // Not the first one: an emergency ends when the radio is turned off.
    field(offset_of!(Kept, owner.gmrs), 1, 9, 0, 1),
    field(offset_of!(Kept, beeps), 1, 1, 0, 2 * (beeps::MANY as u32 + 1).pow(2) - 1),
    field(offset_of!(Kept, storm), 1, 1, 0, 1),
    field(offset_of!(Kept, lang), 1, 1, 0, 99),
    field(offset_of!(Kept, group), 1, 1, 0, Group::Vfo as u32),
    field(offset_of!(Kept, left), 1, 1, 0, Group::Vfo as u32),
    // One byte of it is enough.
    field(offset_of!(Kept, at), 1, 1, 1, WITH_REPEATERS as u32),
    // The other groups' channels up to the owner's own, and `last.n`.
    field(offset_of!(Kept, at) + 2, 2, 8, 1, MINE as u32),
    field(offset_of!(Kept, last.n), 2, 1, 1, MINE as u32),
    field(offset_of!(Kept, last.group), 1, 1, 0, Group::Vfo as u32),
    field(offset_of!(Kept, power), 1, 2, 0, Power::High as u32),
    field(offset_of!(Kept, codes), 1, WITH_REPEATERS, 0, NUMBERED as u32),
    // Three bytes are enough.
    field(offset_of!(Kept, zips), 3, 5, 0, 99_999),
    // Seven times four bits: the highest four are zero.
    field(offset_of!(Kept, areas), 4, 5, 0, 0x0FFF_FFFF),
    field(offset_of!(Kept, vfo.hz), 4, 1, 0, HIGHEST),
    field(offset_of!(Kept, vfo.tone), 2, 1, 0, SORTED as u32),
    // Shift and power.
    field(offset_of!(Kept, vfo.shift), 1, 2, 0, 2),
    field(offset_of!(Kept, vfo.wide), 1, 1, 0, 1),
    field(offset_of!(Kept, vfo.step), 1, 1, 0, STEPS.len() as u32 - 1),
    field(offset_of!(Kept, squelch), 1, 1, 0, SQUELCH as u32),
    // And `light`, of which there are as many.
    field(offset_of!(Kept, place), 1, 2, 0, LIGHT.len() as u32 - 1),
    field(offset_of!(Kept, limit), 1, 1, 1, LIMITS as u32),
    field(offset_of!(Kept, hands_free), 1, 1, 0, 3),
    // 22 bits.
    field(offset_of!(Kept, loud), 3, 1, 0, 0x3F_FFFF),
];

impl Kept {
    pub const NEW: Kept = Kept {
        owner: Owner::NEW,
        lang: 0,
        group: Group::Family,
        // Boats begin where everybody calls, trains with their lowest number.
        at: [1, 1, 1, 1, 1, CALLING, ROAD.0, 1, 1, 1, 1],
        last: Place::FIRST,
        codes: [0; WITH_REPEATERS as usize],
        // As much as the rules leave on each channel.
        power: [Power::High, Power::High],
        loud: 0,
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
        beeps: 0,
        storm: false,
    };

    /// The ZIP code of the place the radio is at.
    pub fn zip(&self) -> Option<u32> {
        self.zips.get(self.place as usize).copied().filter(|&z| z != 0)
    }

    /// Which of our own beeps (`beeps.rs`) sounds at the beginning, and which one at the end, 0 for none.
    pub fn rings(&self) -> (u8, u8) {
        let b = self.beeps / 2;
        (b % (beeps::MANY + 1), b / (beeps::MANY + 1))
    }

    pub fn here(&self) -> Place {
        Place { group: self.group, n: self.at.get(self.group as usize).copied().unwrap_or(1) }
    }

    /// Carries every field over, into the record or out of it. What can't be right stays as it is in `self`.
    fn carry(&mut self, b: &mut [u8; ROOM], reads: bool) {
        let (kept, mut at) = ((self as *mut Kept).cast::<u8>(), 1);
        for f in &FIELDS {
            let (size, apart) = (f.size as usize, if f.size == 3 { 4 } else { f.size as usize });
            for i in 0..f.count as usize {
                let theirs = &mut b[at..at + size];
                at += size;
                let v = theirs.iter().rev().fold(0, |v, &x| v << 8 | x as u32);
                let fits = v >= f.least as u32 && v <= f.most;
                for (j, x) in theirs.iter_mut().enumerate() {
                    // The offsets are the compiler's own, and only what `FIELDS` allows gets into `Kept`.
                    let mine = unsafe { &mut *kept.add(f.at as usize + i * apart + j) };
                    if !reads {
                        *x = *mine;
                    } else if fits {
                        *mine = *x;
                    }
                }
            }
        }
    }

    pub fn write(&self) -> [u8; ROOM] {
        let (mut k, mut b) = (*self, [0xFF; ROOM]);
        b[0] = VERSION;
        k.carry(&mut b, false);
        b
    }

    /// Whatever can't be right becomes what a new radio has, one by one.
    pub fn read(b: &[u8; ROOM]) -> Kept {
        let (mut k, mut b) = (Kept::NEW, *b);
        if b[0] == VERSION {
            k.carry(&mut b, true);
            k.vfo.hz = reach(k.vfo.hz, true);
        }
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
            owner: Owner { gmrs: true, ham: false, family_talk: true, ..Owner::NEW },
            lang: 1,
            group: Group::Mine,
            at: [30, 3, 7, 25, 12, 88, 97, 5, 1_000, 1, 1],
            last: Place { group: Group::Aircraft, n: 25 },
            codes: [121; 30],
            power: [Power::Mid, Power::Low],
            loud: 0x2A_5001,
            squelch: 0,
            uses: Uses { family: false, ham: true, listen: true },
            set_up: true,
            zips: [60601, 0, 501, 99950, 0],
            place: 3,
            vfo: Vfo { hz: 446_006_250, shift: Shift::Up, tone: 260, wide: false, power: Power::Mid, step: 7 },
            left: Group::Trains,
            light: 4,
            beep: true,
            limit: 5,
            areas: [0x0123_4567, 0x0FFF_FFFF, UNKNOWN, 0, 0x000F_0000],
            saver: false,
            hands_free: 3,
            beeps: 48,
            storm: true,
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

    /// Every byte of the settings is written down, and only once: turned over in the record, each one changes something else.
    #[test]
    fn nothing_is_forgotten() {
        let used: usize = 1 + FIELDS.iter().map(|f| f.size as usize * f.count as usize).sum::<usize>();
        assert!(used <= ROOM, "{used}");
        let whole: Vec<usize> = FIELDS.iter().flat_map(|f| (0..f.count as usize).flat_map(move |i| (0..f.size as usize).map(move |j| f.at as usize + i * if f.size == 3 { 4 } else { f.size as usize } + j))).collect();
        let mut sorted = whole.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), whole.len(), "two fields share a byte");
        // The rest: the highest byte of the ZIP codes, of `loud` and of the family channel, whether there's an emergency, what frequency mode (always 1) and radio sense stood on, and the gaps of `vfo`, `last` and the end.
        let rest = core::mem::size_of::<Kept>() - whole.len();
        assert_eq!(rest, 5 + 1 + 1 + 1 + 4 + 2 + 1 + (4 - (whole.len() + 15) % 4) % 4, "a new setting has no line in FIELDS");
        for b in [Kept::NEW.write(), Kept { hands_free: 3, limit: 5, ..Kept::NEW }.write()] {
            assert!(b[used..].iter().all(|&x| x == 0xFF));
        }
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
            // The three switches that let the radio talk count only if the byte has nothing else in it.
            assert_eq!([k.owner.gmrs, k.owner.ham, k.owner.family_talk], [b[1] == 1, b[2] == 1, b[3] == 1]);
            assert!(k.squelch <= SQUELCH && k.codes.iter().all(|&c| c <= NUMBERED) && k.at.iter().all(|n| (1..=MINE).contains(n)) && k.at[0] <= 30);
            assert!(k.place < 5 && k.zips.iter().all(|&z| z < 100_000));
            assert!((LOWEST..=HIGHEST).contains(&k.vfo.hz) && (1..=LIMITS).contains(&k.limit) && k.vfo.step < 8 && k.vfo.tone <= SORTED);
            assert_eq!(Kept::read(&k.write()), k);
        }
    }
}
