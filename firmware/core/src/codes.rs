//! The 121 "privacy codes" of store-bought family radios, and the tones behind them.
//!
//! 1 to 38 are tones (CTCSS), 39 to 121 digital (DCS). The numbers are Motorola's:
//! <https://www.repeater-builder.com/motorola/pdfs/talkabout-privacy-codes.pdf>. Most brands use the same numbers for 1 to 38.

/// What a receiver listens for, or a transmitter sends, under the voice.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    None,
    /// Tenths of a hertz.
    Ctcss(u16),
    /// The usual octal number, as a value: code 023 is `0o023`.
    Dcs(u16),
    /// The same upside down, as some repeaters have it.
    DcsInverted(u16),
}

/// The alarm of a weather station. It's no tone under the voice, but 1,050 Hz, loud and clear. The radio chip finds it with the same detector, if it's
/// told a quarter of that. No tone under a voice is this high, so it can't be mistaken for one.
pub const ALARM: u16 = 2_625;

/// The touch tones, as they lie on a telephone with all sixteen keys, four in a row. A key's place there is counted from 1.
pub const TOUCH: &[u8; 16] = b"123A456B789C*0#D";
/// Every row has a tone, and every column: 697, 770, 852 and 941 Hz, and 1,209, 1,336, 1,477 and 1,633 Hz, as the radio chip counts them.
pub const ROWS: [u16; 4] = [7_196, 7_949, 8_796, 9_715];
pub const COLUMNS: [u16; 4] = [12_482, 13_793, 15_249, 16_859];

pub const CODES: u8 = 121;

const CTCSS: [u16; 38] = [
    670, 719, 744, 770, 797, 825, 854, 885, 915, 948, 974, 1000,
    1035, 1072, 1109, 1148, 1188, 1230, 1273, 1318, 1365, 1413, 1462, 1514,
    1567, 1622, 1679, 1738, 1799, 1862, 1928, 2035, 2107, 2181, 2257, 2336,
    2418, 2503,
];

/// The digital codes a radio knows, in the order the factory firmware counts them.
const DCS: [u16; 105] = [
    0o023, 0o025, 0o026, 0o031, 0o032, 0o036, 0o043, 0o047, 0o051, 0o053, 0o054, 0o065, 0o071, 0o072, 0o073,
    0o074, 0o114, 0o115, 0o116, 0o122, 0o125, 0o131, 0o132, 0o134, 0o143, 0o145, 0o152, 0o155, 0o156, 0o162,
    0o165, 0o172, 0o174, 0o205, 0o212, 0o223, 0o225, 0o226, 0o243, 0o244, 0o245, 0o246, 0o251, 0o252, 0o255,
    0o261, 0o263, 0o265, 0o266, 0o271, 0o274, 0o306, 0o311, 0o315, 0o325, 0o331, 0o332, 0o343, 0o346, 0o351,
    0o356, 0o364, 0o365, 0o371, 0o411, 0o412, 0o413, 0o423, 0o431, 0o432, 0o445, 0o446, 0o452, 0o454, 0o455,
    0o462, 0o464, 0o465, 0o466, 0o503, 0o506, 0o516, 0o523, 0o526, 0o532, 0o546, 0o565, 0o606, 0o612, 0o624,
    0o627, 0o631, 0o632, 0o645, 0o654, 0o662, 0o664, 0o703, 0o712, 0o723, 0o731, 0o732, 0o734, 0o743, 0o754,
];

/// The 22 of them that no privacy code uses.
const UNUSED: [u16; 22] = [
    0o036, 0o053, 0o122, 0o145, 0o212, 0o225, 0o246, 0o252, 0o255, 0o266, 0o274, 0o325, 0o332, 0o356, 0o446, 0o452, 0o454, 0o455, 0o462,
    0o523, 0o526, 0o645,
];

/// The place in `DCS` of codes 39 to 121, and then of the unused ones.
const DIGITAL: [u8; 105] = {
    let mut out = [0; 105];
    let (mut i, mut n, mut u) = (0, 0, 0);
    while i < DCS.len() {
        if u < UNUSED.len() && DCS[i] == UNUSED[u] {
            out[83 + u] = i as u8;
            u += 1;
        } else {
            out[n] = i as u8;
            n += 1;
        }
        i += 1;
    }
    out
};

/// The tones hams use that no privacy code has.
const MORE: [u16; 12] = [693, 1598, 1655, 1713, 1773, 1835, 1899, 1966, 1995, 2065, 2291, 2541];

/// The tone of code `n`; 0 and anything over 121 is no tone.
pub fn tone(n: u8) -> Tone {
    match n {
        1..=38 => Tone::Ctcss(CTCSS[n as usize - 1]),
        39..=121 => Tone::Dcs(DCS[DIGITAL[n as usize - 39] as usize]),
        _ => Tone::None,
    }
}

/// A tone as the lists number it: the privacy codes first, then the 12 tones and the 22 digital codes that have none.
pub fn numbered(n: u8) -> Tone {
    match n {
        0..=CODES => tone(n),
        122..=133 => Tone::Ctcss(MORE[n as usize - 122]),
        134..=155 => Tone::Dcs(DCS[DIGITAL[n as usize - 134 + 83] as usize]),
        _ => Tone::None,
    }
}

/// The highest number a tone has.
pub const NUMBERED: u8 = 155;

/// The number of a tone, if it has one. (As with everything that says so: only parts from the memory chip need it, and each one has it to itself.)
#[inline(always)]
pub fn number(t: Tone) -> Option<u8> {
    (0..=NUMBERED).find(|&n| numbered(n) == t)
}

/// All tones in the order a ham looks for them: none, the 50 CTCSS tones from low to high, the 105 digital codes, and those upside down.
pub fn sorted(i: u16) -> Tone {
    match i {
        1..=50 => {
            // Two sorted lists, merged on the way.
            let (mut a, mut b) = (0, 0);
            for _ in 1..i {
                if b == MORE.len() || (a < CTCSS.len() && CTCSS[a] < MORE[b]) {
                    a += 1;
                } else {
                    b += 1;
                }
            }
            Tone::Ctcss(if b == MORE.len() || (a < CTCSS.len() && CTCSS[a] < MORE[b]) { CTCSS[a] } else { MORE[b] })
        }
        51..=155 => Tone::Dcs(DCS[i as usize - 51]),
        156..=260 => Tone::DcsInverted(DCS[i as usize - 156]),
        _ => Tone::None,
    }
}

pub const SORTED: u16 = 260;

/// The place of a tone in that order; 0 for one that isn't in it.
pub fn place(t: Tone) -> u16 {
    (0..=SORTED).find(|&i| sorted(i) == t).unwrap_or(0)
}

/// What somebody means who types 770, 1000, 100 or 023.
pub fn typed(n: u16) -> Option<u16> {
    let octal = |n: u16| (n / 100 % 10) << 6 | (n / 10 % 10) << 3 | n % 10;
    [Tone::Ctcss(n), Tone::Ctcss(n.saturating_mul(10)), Tone::Dcs(octal(n))].into_iter().map(place).find(|&i| i > 0).or((n == 0).then_some(0))
}

/// The other way round.
pub fn to_factory(t: Tone) -> u16 {
    match (t, place(t)) {
        (Tone::Ctcss(tenths), _) => tenths,
        (Tone::None, _) | (_, 0) => 0,
        (_, i) => i - 50,
    }
}

/// A tone as the factory firmware and CHIRP write it down.
pub fn factory(raw: u16) -> Tone {
    match raw {
        1..=105 => Tone::Dcs(DCS[raw as usize - 1]),
        106..=210 => Tone::DcsInverted(DCS[raw as usize - 106]),
        600..=2600 => Tone::Ctcss(raw),
        _ => Tone::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn well_known_codes() {
        assert_eq!(tone(1), Tone::Ctcss(670));
        assert_eq!(tone(12), Tone::Ctcss(1000));
        assert_eq!(tone(38), Tone::Ctcss(2503));
        assert_eq!(tone(39), Tone::Dcs(0o023));
        assert_eq!(tone(121), Tone::Dcs(0o754));
        assert_eq!(tone(0), Tone::None);
        assert_eq!(tone(122), Tone::None);
    }

    /// Codes 39 to 121 as they stand in Motorola's table, written out a second time.
    #[test]
    fn digital_codes_as_printed() {
        let printed = "023 025 026 031 032 043 047 051 054 065 071 072 073 074 114 115 116 125 131 132 134 143 152 155 156 162 165 172 174 205 223 226 243 244 \
                       245 251 261 263 265 271 306 311 315 331 343 346 351 364 365 371 411 412 413 423 431 432 445 464 465 466 503 506 516 532 546 565 606 612 \
                       624 627 631 632 654 662 664 703 712 723 731 732 734 743 754";
        let mut n = 39;
        for code in printed.split_whitespace() {
            assert_eq!(tone(n), Tone::Dcs(u16::from_str_radix(code, 8).unwrap()), "code {n}");
            n += 1;
        }
        assert_eq!(n, 122);
    }

    #[test]
    fn every_code_is_its_own_tone() {
        for n in 1..=CODES {
            assert_eq!(number(tone(n)), Some(n));
        }
        assert!(DCS.windows(2).all(|w| w[0] < w[1]));
        // All 50 tones and all 105 digital codes, each once.
        let all: std::collections::HashSet<_> = (1..=155).map(|n| format!("{:?}", numbered(n))).collect();
        assert_eq!((all.len(), numbered(122), numbered(134), numbered(155), numbered(156)), (155, Tone::Ctcss(693), Tone::Dcs(0o036), Tone::Dcs(0o645), Tone::None));
    }

    #[test]
    fn as_chirp_writes_them() {
        assert_eq!((factory(0), factory(0xFFFF)), (Tone::None, Tone::None));
        assert_eq!((factory(1), factory(105), factory(106), factory(210)), (Tone::Dcs(0o023), Tone::Dcs(0o754), Tone::DcsInverted(0o023), Tone::DcsInverted(0o754)));
        assert_eq!(factory(770), Tone::Ctcss(770));
        for i in 0..=SORTED {
            assert_eq!(factory(to_factory(sorted(i))), sorted(i));
        }
    }

    #[test]
    fn in_order() {
        let hz: Vec<u16> = (1..=50).map(|i| if let Tone::Ctcss(t) = sorted(i) { t } else { panic!() }).collect();
        assert!(hz.is_sorted() && hz[0] == 670 && hz[1] == 693 && hz[49] == 2541);
        for i in 0..=SORTED {
            assert_eq!(place(sorted(i)), i);
        }
        assert_eq!((sorted(typed(770).unwrap()), sorted(typed(100).unwrap()), sorted(typed(1_000).unwrap())), (Tone::Ctcss(770), Tone::Ctcss(1000), Tone::Ctcss(1000)));
        assert_eq!((sorted(typed(23).unwrap()), sorted(typed(754).unwrap()), typed(0), typed(55)), (Tone::Dcs(0o023), Tone::Dcs(0o754), Some(0), None));
    }
}
