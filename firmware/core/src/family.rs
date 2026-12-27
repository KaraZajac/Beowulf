//! Family radio: the 22 FRS and GMRS channels, and the 8 pairs for GMRS repeaters.
//! Frequencies and widths: 47 CFR 95.563 and 95.1763.

/// Channels 1 to 22 as printed on every family radio, then 23 to 30 for the repeater pairs 15R to 22R.
pub const CHANNELS: u8 = 22;
pub const WITH_REPEATERS: u8 = 30;

/// Where channel `n` listens, in hertz.
pub const fn hears(n: u8) -> u32 {
    let n = n as u32;
    match n {
        1..=7 => 462_562_500 + (n - 1) * 25_000,
        8..=14 => 467_562_500 + (n - 8) * 25_000,
        15..=22 => 462_550_000 + (n - 15) * 25_000,
        23..=30 => 462_550_000 + (n - 23) * 25_000,
        _ => 462_562_500,
    }
}

/// Where channel `n` would talk: the same frequency, or 5 MHz up for a repeater pair.
pub const fn talks(n: u8) -> u32 {
    hears(n) + if n > CHANNELS { 5_000_000 } else { 0 }
}

/// 1 to 14 are narrow. 15 to 22 are shared with GMRS, which may be wide: a wide receiver hears both.
pub const fn wide(n: u8) -> bool {
    n > 14
}

/// 8 to 14 belong to FRS alone.
pub const fn frs_only(n: u8) -> bool {
    n >= 8 && n <= 14
}

/// The channel on this exact frequency, repeater inputs included.
pub fn on(hz: u32) -> Option<u8> {
    (1..=WITH_REPEATERS).find(|&n| hears(n) == hz || talks(n) == hz)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_printed_on_the_box() {
        for (n, hz) in [(1, 462_562_500), (5, 462_662_500), (7, 462_712_500), (8, 467_562_500), (14, 467_712_500), (15, 462_550_000), (20, 462_675_000), (22, 462_725_000)] {
            assert_eq!(hears(n), hz, "channel {n}");
            assert_eq!(talks(n), hz, "channel {n}");
            assert_eq!(on(hz), Some(n));
        }
        assert_eq!((hears(23), talks(23)), (462_550_000, 467_550_000));
        assert_eq!((hears(30), talks(30)), (462_725_000, 467_725_000));
        assert_eq!(on(467_550_000), Some(23));
        assert_eq!(on(462_551_000), None);
    }

    #[test]
    fn no_two_channels_share_a_frequency() {
        for a in 1..=CHANNELS {
            for b in a + 1..=CHANNELS {
                assert_ne!(hears(a), hears(b));
            }
        }
    }
}
