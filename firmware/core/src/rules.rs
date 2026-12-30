//! Who may talk where. United States. The table is in docs/PLAN.md.
//!
//! The transmitter takes a `Permit` and nothing else, and only `permit` makes one. So there's no way around this file.

use crate::codes::Tone;
use crate::family;
use crate::within;

/// What the owner said about themselves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Owner {
    /// An emergency (Kara, 2026-12-27): from now on until it's turned off, the radio talks on every frequency it can, as strong as it can. The FCC lets a
    /// station in distress use "any means at its disposal" (47 CFR 97.405). It's never written down, so it can't be on by itself.
    pub anywhere: bool,
    pub gmrs: bool,
    pub ham: bool,
    /// The switch for talking on family radio. Off until the owner turns it on: this radio isn't certified for it (47 CFR 95.335).
    pub family_talk: bool,
}

impl Owner {
    pub const NEW: Owner = Owner { anywhere: false, gmrs: false, ham: false, family_talk: false };
}

/// The radio's three power levels.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum Power {
    Low,
    Mid,
    High,
    /// High, also where the rules leave less, because the owner says so (Kara, 2026-12-27). A permit never says this, it says high.
    Full,
}

impl Power {
    /// How strong it gets where the rules leave `most`.
    pub fn within(self, most: Power) -> Power {
        if self == Power::Full {
            Power::High
        } else {
            self.min(most)
        }
    }
}

/// What a frequency is for, as far as the radio has to explain itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    Family,
    /// Where GMRS repeaters listen, 5 MHz above channels 15 to 22.
    GmrsRepeater,
    Ham,
    Aircraft,
    Weather,
    Boats,
    Trains,
    /// FM stations. Another chip in the radio plays them.
    Music,
    Other,
}

/// Why not.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// The owner hasn't switched talking on.
    FamilyOff,
    NeedsGmrs,
    NeedsHam,
    /// Nobody talks here with this radio.
    OnlyListening(Use),
}

/// Leave to transmit on one channel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Permit {
    hz: u32,
    wide: bool,
    power: Power,
    tone: Tone,
}

impl Permit {
    pub fn hz(&self) -> u32 {
        self.hz
    }
    pub fn wide(&self) -> bool {
        self.wide
    }
    pub fn power(&self) -> Power {
        self.power
    }
    pub fn tone(&self) -> Tone {
        self.tone
    }
    /// The same with the least power there is.
    pub fn softly(self) -> Permit {
        Permit { power: Power::Low, ..self }
    }
}

const HAM: [(u32, u32); 3] = [(144_000_000, 148_000_000), (222_000_000, 225_000_000), (420_000_000, 450_000_000)];
/// Where hams may use voice and data: not in the lowest 100 kHz of 2 meters, those are for Morse alone (47 CFR 97.305). At both ends 10 kHz less, half of a wide signal and a little for the
/// crystal: a transmission stays inside with all of it.
const VOICE: [(u32, u32); 3] = [(144_110_000, 147_990_000), (222_010_000, 224_990_000), (420_010_000, 449_990_000)];

/// How far apart a ham repeater's two frequencies usually are. 0 where there are none.
pub fn usual_shift(hz: u32) -> u32 {
    match HAM.iter().position(|&(lo, hi)| within(hz, lo, hi)) {
        Some(0) => 600_000,
        Some(1) => 1_600_000,
        Some(_) => 5_000_000,
        None => 0,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Shift {
    None,
    Down,
    Up,
}

/// Which way a repeater on this frequency usually listens, by the band plans the larger radios follow too.
pub fn repeater_shift(hz: u32) -> Shift {
    match hz / 1_000 {
        145_200..=145_499 | 146_610..=146_999 | 223_850..=224_999 | 447_000..=449_999 => Shift::Down,
        147_000..=147_399 | 442_000..=444_999 => Shift::Up,
        _ => Shift::None,
    }
}

/// Which way a repeater listens.
pub fn shift_of(hears: u32, talks: u32) -> Shift {
    if talks == 0 || talks == hears {
        Shift::None
    } else if talks < hears {
        Shift::Down
    } else {
        Shift::Up
    }
}

/// The FM band.
pub fn is_music(hz: u32) -> bool {
    (87_500_000..108_000_000).contains(&hz)
}

pub fn used_for(hz: u32) -> Use {
    match hz {
        _ if is_music(hz) => Use::Music,
        108_000_000..=136_999_999 => Use::Aircraft,
        162_387_500..=162_562_500 => Use::Weather,
        156_000_000..=157_437_500 => Use::Boats,
        159_800_000..=161_575_000 => Use::Trains,
        _ if HAM.iter().any(|&(lo, hi)| within(hz, lo, hi)) => Use::Ham,
        _ => match family::on(hz) {
            Some(n) if hz == family::hears(n) => Use::Family,
            Some(_) => Use::GmrsRepeater,
            None => Use::Other,
        },
    }
}

/// May the owner transmit on exactly this frequency, and how? Width and power are cut down to what the rules leave, except that `Power::Full` is high.
pub fn permit(hz: u32, wide: bool, power: Power, tone: Tone, owner: &Owner) -> Result<Permit, Why> {
    let what = used_for(hz);
    // Aircraft only understand AM, which this radio can't send, and nobody listens for calls among the FM stations.
    if owner.anywhere && !within(hz, 87_500_000, 136_999_999) {
        return Ok(Permit { hz, wide, power: Power::High, tone });
    }
    let (may_wide, most) = match what {
        Use::Family | Use::GmrsRepeater if !owner.family_talk => return Err(Why::FamilyOff),
        Use::GmrsRepeater if !owner.gmrs => return Err(Why::NeedsGmrs),
        // Power: 47 CFR 95.567 and 95.1767. Width: 95.573 and 95.1773. The lowest level is the nearest this radio has to the half watt
        // of channels 8 to 14.
        Use::Family if !owner.gmrs => (false, Power::Low),
        Use::Family => match family::on(hz) {
            Some(1..=7) => (true, Power::Mid),
            Some(8..=14) => (false, Power::Low),
            _ => (true, Power::High),
        },
        Use::GmrsRepeater => (true, Power::High),
        Use::Ham if !owner.ham => return Err(Why::NeedsHam),
        Use::Ham if VOICE.iter().any(|&(lo, hi)| within(hz, lo, hi)) => (true, Power::High),
        _ => return Err(Why::OnlyListening(what)),
    };
    Ok(Permit { hz, wide: wide && may_wide, power: power.within(most), tone })
}

/// Short texts (`ui/texts.rs`) go out where one may talk, but not everywhere just like that.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Texting {
    Fine,
    /// On family channels the rules want a radio whose antenna can't come off, and this one's can. There, one in 30 seconds is the most (47 CFR 95.587 and 95.1787). Whether to do it is up to the
    /// owner.
    Family,
    /// Over a repeater they would hardly arrive: the modem's signal has parts that are too low for one. And where GMRS repeaters listen, nobody may send data at all.
    OnlyDirectly,
}

/// Whether one may talk here at all is `permit`'s business, and without a permit there's no transmission of any kind.
#[cfg_attr(target_arch = "arm", link_section = ".extra4")]
pub fn texts_here(hears: u32, talks: u32, owner: &Owner) -> Texting {
    if talks != hears {
        return Texting::OnlyDirectly;
    }
    match used_for(hears) {
        _ if owner.anywhere => Texting::Fine,
        Use::GmrsRepeater => Texting::OnlyDirectly,
        Use::Family => Texting::Family,
        _ => Texting::Fine,
    }
}

/// The highest power the rules leave the owner here, or why they may not talk at all.
#[cfg_attr(target_arch = "arm", link_section = ".extra8")]
pub fn most(hz: u32, owner: &Owner) -> Result<Power, Why> {
    permit(hz, true, Power::High, Tone::None, owner).map(|p| p.power)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn everybody() -> impl Iterator<Item = Owner> {
        (0..8).map(|k| Owner { gmrs: k & 1 != 0, ham: k & 2 != 0, family_talk: k & 4 != 0, ..Owner::NEW })
    }

    /// Every frequency the chip can tune, 18 to 1300 MHz in 2.5 kHz steps, for every kind of owner, against the table written out a second
    /// time, by hand.
    #[test]
    fn only_where_the_table_says() {
        // In units of 100 Hz: 1 to 7, 8 to 14, 15 to 22, and where the repeaters listen.
        let groups: [(&[u32], bool, Power); 4] = [
            (&[4625625, 4625875, 4626125, 4626375, 4626625, 4626875, 4627125], true, Power::Mid),
            (&[4675625, 4675875, 4676125, 4676375, 4676625, 4676875, 4677125], false, Power::Low),
            (&[4625500, 4625750, 4626000, 4626250, 4626500, 4626750, 4627000, 4627250], true, Power::High),
            (&[4675500, 4675750, 4676000, 4676250, 4676500, 4676750, 4677000, 4677250], true, Power::High),
        ];
        let mut allowed = [0u32; 8];
        for step in 0..=(1_300_000_000u32 - 18_000_000) / 2_500 {
            let hz = 18_000_000 + step * 2_500;
            let family = groups.iter().position(|g| g.0.contains(&(hz / 100)) && hz % 100 == 0);
            let ham = (144_110_000..=147_990_000).contains(&hz) || (222_010_000..=224_990_000).contains(&hz) || (420_010_000..=449_990_000).contains(&hz);
            for (i, o) in everybody().enumerate() {
                let got = permit(hz, true, Power::High, Tone::None, &o);
                let should = match family {
                    Some(_) if !o.family_talk => None,
                    Some(3) if !o.gmrs => None,
                    Some(g) if o.gmrs => Some((groups[g].1, groups[g].2)),
                    Some(_) => Some((false, Power::Low)),
                    None => (ham && o.ham).then_some((true, Power::High)),
                };
                assert_eq!(got.ok().map(|p| (p.wide, p.power)), should, "{hz} Hz, {o:?}");
                // Whoever wants more power gets that, and nothing else.
                let full = permit(hz, true, Power::Full, Tone::None, &o);
                assert_eq!(full.ok().map(|p| (p.wide, p.power)), should.map(|(wide, _)| (wide, Power::High)), "{hz} Hz, {o:?}");
                assert!(got.is_err() || got.unwrap().hz == hz);
                // In an emergency it's everything but aircraft and FM stations, whoever it is.
                let help = permit(hz, i % 2 == 0, Power::Low, Tone::None, &Owner { anywhere: true, ..o }).ok().map(|p| (p.hz, p.wide, p.power));
                assert_eq!(help, (!(87_500_000..137_000_000).contains(&hz)).then_some((hz, i % 2 == 0, Power::High)));
                allowed[i] += should.is_some() as u32;
            }
        }
        assert_eq!(allowed[0..2], [0, 0], "a new radio talks nowhere, and a GMRS license alone doesn't switch it on");
        assert_eq!(allowed[4..6], [22, 30], "without the license no repeaters");
        assert!(allowed[2] > 10_000 && allowed[2] == allowed[3]);
        assert_eq!(allowed[6..8], [allowed[2] + 22, allowed[2] + 30]);
    }

    /// Narrow and low stay what they are.
    #[test]
    fn never_more_than_asked_for() {
        let all = Owner { gmrs: true, ham: true, family_talk: true, ..Owner::NEW };
        for hz in [146_520_000, 446_000_000, 462_550_000, 467_550_000, 462_562_500, 467_562_500] {
            let p = permit(hz, false, Power::Low, Tone::Ctcss(1000), &all).unwrap();
            assert_eq!((p.hz(), p.wide(), p.power(), p.tone()), (hz, false, Power::Low, Tone::Ctcss(1000)));
        }
    }

    #[test]
    fn texts_are_another_matter() {
        let help = Owner { anywhere: true, ..Owner::NEW };
        for (hears, talks, may) in [
            (146_520_000, 146_520_000, Texting::Fine),
            (446_000_000, 446_000_000, Texting::Fine),
            (146_910_000, 146_310_000, Texting::OnlyDirectly),
            (462_662_500, 462_662_500, Texting::Family),
            (467_712_500, 467_712_500, Texting::Family),
            (462_550_000, 467_550_000, Texting::OnlyDirectly),
            // Where the repeaters listen, for whoever dials that by hand.
            (467_550_000, 467_550_000, Texting::OnlyDirectly),
            (467_725_000, 467_725_000, Texting::OnlyDirectly),
            (462_725_000, 462_725_000, Texting::Family),
        ] {
            assert_eq!(texts_here(hears, talks, &Owner::NEW), may, "{hears}");
            let then = if talks == hears { Texting::Fine } else { Texting::OnlyDirectly };
            assert_eq!(texts_here(hears, talks, &help), then, "{hears} in an emergency");
        }
    }

    #[test]
    fn a_new_radio_is_silent() {
        assert!(everybody().next() == Some(Owner::NEW));
    }

    #[test]
    fn it_knows_what_it_hears() {
        for (hz, u) in [
            (120_100_000, Use::Aircraft),
            (162_550_000, Use::Weather),
            (156_800_000, Use::Boats),
            (161_550_000, Use::Trains),
            (146_520_000, Use::Ham),
            (462_662_500, Use::Family),
            (467_712_500, Use::Family),
            (467_550_000, Use::GmrsRepeater),
            (154_600_000, Use::Other),
            (155_700_000, Use::Other),
        ] {
            assert_eq!(used_for(hz), u);
        }
    }

    #[test]
    fn repeaters_nearby_would_fit() {
        // Repeaters the way their club gives them.
        assert_eq!((repeater_shift(146_910_000), usual_shift(146_910_000)), (Shift::Down, 600_000));
        assert_eq!((repeater_shift(224_880_000), usual_shift(224_880_000)), (Shift::Down, 1_600_000));
        assert_eq!((repeater_shift(447_025_000), usual_shift(447_025_000)), (Shift::Down, 5_000_000));
        assert_eq!((repeater_shift(146_520_000), repeater_shift(446_000_000), usual_shift(155_000_000)), (Shift::None, Shift::None, 0));
    }

    #[test]
    fn it_says_why() {
        let new = Owner::NEW;
        let why = |hz, o: &Owner| permit(hz, true, Power::High, Tone::None, o).unwrap_err();
        assert_eq!(why(462_562_500, &new), Why::FamilyOff);
        assert_eq!(why(467_550_000, &new), Why::FamilyOff);
        assert_eq!(why(467_550_000, &Owner { family_talk: true, ..new }), Why::NeedsGmrs);
        assert_eq!(why(146_520_000, &new), Why::NeedsHam);
        assert_eq!(why(147_995_000, &Owner { ham: true, ..new }), Why::OnlyListening(Use::Ham), "too near the edge");
        assert_eq!(why(144_050_000, &Owner { ham: true, ..new }), Why::OnlyListening(Use::Ham), "only Morse");
        assert_eq!(why(121_500_000, &Owner { ham: true, gmrs: true, family_talk: true, ..Owner::NEW }), Why::OnlyListening(Use::Aircraft));
    }
}
