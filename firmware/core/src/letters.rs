//! Text as the radio has it, and the letters that a language brings along.
//!
//! In here text isn't UTF-8. Every letter is one byte: the plain ones as everybody has them, from 0x80 on ten more that are in all of the radio's fonts, and from 0x8A on the letters of
//! the language that's spoken. Those lie in the memory chip with its words, drawn in every size it needs. Languages with hundreds of letters have two bytes for the rarer ones: the
//! first from 0xF0 on, the second from 0x80 up to there. So Russian takes no more room than English, and the program doesn't know a single letter of either.
//! `tongues.rs` makes all this out of the files in `firmware/languages`.

/// Where the languages lie in the memory chip, and where that ends.
pub const LANGUAGES: u32 = 0x16_0000;
pub const LANGUAGES_END: u32 = 0x1A_0000;

/// Space to tilde, and then the ten that every font has: áéíóúüñ¿¡°.
pub const ASCII: usize = 95;
pub const KNOWN: usize = ASCII + 10;
#[cfg(any(test, feature = "picture"))]
pub const TEN: [char; 10] = ['á', 'é', 'í', 'ó', 'ú', 'ü', 'ñ', '¿', '¡', '°'];
/// So many letters of a language have a byte of their own.
#[cfg(any(test, feature = "picture"))]
pub const SHORT: usize = 0xF0 - 0x8A;

/// The number of the next letter of a text, and on to the one after it.
pub fn next(s: &[u8], at: &mut usize) -> Option<usize> {
    let c = *s.get(*at)? as usize;
    *at += 1;
    Some(match c {
        0..=0x7F => c.saturating_sub(0x20),
        0x80..=0xEF => c - 0x80 + ASCII,
        _ => {
            let more = s.get(*at).map_or(0, |&b| (b as usize).saturating_sub(0x80));
            *at += 1;
            0xF0 - 0x80 + ASCII + (c & 15) * 112 + more
        }
    })
}

/// The letters of the language that's spoken.
#[derive(Clone, Copy)]
pub struct Letters {
    /// For text, headings and names: where the first one is in the memory chip, and how wide they all are. 0: that's in `widths`.
    pub at: [u32; 3],
    pub wide: [u8; 3],
    /// How much wider than the font's narrowest letter each one is: in the lower half of the byte a heading's, in the upper half a name's.
    pub widths: &'static [u8],
    /// Where the words of the apps are (`extra_words.rs`).
    pub said: u32,
    /// Everywhere but on the radio there's no memory chip at hand while a picture is painted. So this is what's in it, from `from` on.
    #[cfg(any(test, feature = "letters"))]
    pub from: u32,
    #[cfg(any(test, feature = "letters"))]
    pub there: &'static [u8],
}

/// How many bytes each row of such letters has there: as few as they need, but three where they aren't all as wide as each other.
pub const fn deep(wide: u8) -> usize {
    if wide == 0 { 3 } else { wide.div_ceil(8) as usize }
}

impl Letters {
    /// English needs none.
    pub const NONE: Letters = Letters {
        at: [0; 3],
        wide: [0; 3],
        widths: &[],
        said: crate::extra_words::AT,
        #[cfg(any(test, feature = "letters"))]
        from: 0,
        #[cfg(any(test, feature = "letters"))]
        there: &[],
    };
}

#[cfg(not(any(test, feature = "letters")))]
mod now {
    use super::Letters;
    static mut NOW: Letters = Letters::NONE;

    pub fn now() -> Letters {
        // There's one thread and no interrupt that writes letters.
        unsafe { *core::ptr::addr_of!(NOW) }
    }

    pub fn speak(l: Letters) {
        unsafe { *core::ptr::addr_of_mut!(NOW) = l }
    }
}

// Tests speak many languages at a time, each in its own thread.
#[cfg(any(test, feature = "letters"))]
mod now {
    use super::Letters;
    std::thread_local! {
        static NOW: std::cell::Cell<Letters> = const { std::cell::Cell::new(Letters::NONE) };
    }

    pub fn now() -> Letters {
        NOW.get()
    }

    pub fn speak(l: Letters) {
        NOW.set(l);
    }
}
pub use now::{now, speak};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_has_its_number() {
        let all = |s: &[u8]| {
            let mut at = 0;
            std::iter::from_fn(|| next(s, &mut at)).collect::<Vec<_>>()
        };
        assert_eq!(all(b" A~"), [0, 33, 94]);
        assert_eq!(all(&[0x80, 0x89, 0x8A, 0xEF]), [95, 104, KNOWN, KNOWN + SHORT - 1]);
        // The first one with two bytes comes right after the last one with one.
        assert_eq!(all(&[0xF0, 0x80, b'x', 0xF0, 0xEF, 0xF1, 0x80, 0xFF, 0xEF]), [KNOWN + SHORT, 88, KNOWN + SHORT + 111, KNOWN + SHORT + 112, KNOWN + SHORT + 16 * 112 - 1]);
        // A letter that's cut in two is some letter, not a mistake in the program.
        assert_eq!(all(&[0xF3]).len(), 1);
    }
}
