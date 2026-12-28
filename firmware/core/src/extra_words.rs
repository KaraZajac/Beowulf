//! The words of the parts in the memory chip (`extra.rs`), in every language. They're in the memory chip, too, behind the parts, and are read from there when they're painted. So
//! unlike the words of `words.rs` they cost the program nothing, not even in English.

use crate::words::Line;

/// Every word has so many bytes there, filled up with zeros: then nobody has to look for it. First all English ones, then those of the languages, in the order of their places.
pub const WIDE: usize = 24;
/// Where they lie: in the last of the parts' sectors.
pub const AT: u32 = crate::extra::AT + (crate::extra::SECTORS as u32 - 1) * crate::extra::SECTOR as u32;

macro_rules! extra_words {
    ($($(#[$doc:meta])* $id:ident $font:ident $room:literal $en:literal $es:literal;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum Say { $($(#[$doc])* $id),* }

        pub const COUNT: usize = [$(Say::$id),*].len();
        #[cfg(not(target_arch = "arm"))]
        const LANGUAGES: [[&str; COUNT]; 2] = [[$($en),*], [$($es),*]];
        #[cfg(test)]
        const TABLE: [(&str, &str, i16); COUNT] = [$((stringify!($id), stringify!($font), $room)),*];
    };
}

// The room is in dots, as in `words.rs`.
extra_words! {
    // the list of them
    Extras       BODY 100  "Extras"              "Extras";
    SeeBand      BODY 140  "See the band"        "Ver la banda";
    WhoWas       BODY 128  "Who was on the air"  "Quién habló";
    // who was on the air
    Nobody       HEAD 156  "Nobody so far"       "Nadie todavía";
    SinceOn      BODY 156  "since it was turned on" "desde que se encendió";
    Now          BODY  88  "now"                 "ahora";
    JustNow      BODY  88  "just now"            "ahora mismo";
    MinutesAgo   BODY  88  "# min ago"           "hace # min";
    HoursAgo     BODY  88  "# h ago"             "hace # h";
    ForSeconds   BODY  72  "for # s"             "por # s";
    ForMinutes   BODY  72  "for # min"           "por # min";
    MyChannels   BODY 128  "My channels"         "Mis canales";
    // the owner's channels
    NoneYet      HEAD 156  "None yet"            "Todavía ninguno";
    HowTo1       BODY 156  "On any channel: green,"  "En un canal: verde,";
    HowTo2       BODY 156  "then \"Keep in Mine\"" "y \"Guardar en Míos\"";
    ItsName      BODY 100  "Name"                "Nombre";
    ItsTune      BODY 140  "Frequency and tone"  "Frecuencia y tono";
    ScanIt       BODY 100  "Scan it"             "Buscar en él";
    MoveIt       BODY 100  "Move"                "Mover";
    DeleteIt     BODY 100  "Delete"              "Borrar";
    ForGood      BODY 156  "It's gone for good." "Se borra para siempre.";
    Saving       HEAD 156  "Saving..."           "Guardando...";
    Failed1      HEAD 156  "It didn't work."     "No funcionó.";
    Failed2      BODY 156  "Nothing has changed." "Nada ha cambiado.";
    // about the radio
    About        BODY 100  "About"               "Acerca de";
    Lists        BODY  77  "Lists of"            "Listas de";
    Free         BODY 156  "Free software, GPL 3" "Software libre, GPL 3";
    // matching another radio
    MatchTitle   BODY 150  "Match a radio"       "Igualar un radio";
    Match1       BODY 156  "Hold down talk on it," "Pulsa hablar en el";
    Match2       BODY 156  "close to this one."  "otro, cerca de este.";
    Match3       BODY 156  "Keep holding:"       "No lo sueltes:";
    Match4       BODY 156  "looking for its code" "buscando su código";
    // what the keys do
    KeyBack      BODY  49  "Back"                "Atrás";
    KeyUse       BODY  56  "Use it"              "Usarlo";
    KeyPut       BODY  56  "Put here"            "Poner";
    KeySave      BODY  56  "Save"                "Guardar";
    KeyWipe      BODY  56  "Erase"               "Borrar";
    KeyGo        BODY  56  "Go here"             "Ir aquí";
    KeyZoom      BODY  49  "Zoom"                "Zoom";
}

impl Line {
    /// Adds a word of the extras. `lang` is `Kept::lang`.
    #[cfg(target_arch = "arm")]
    #[inline(never)]
    pub fn say<M: crate::memory::Memory>(&mut self, w: Say, lang: u8, m: &mut M) -> &mut Self {
        let mut b = [0; WIDE];
        m.read(AT + (lang as u32 * COUNT as u32 + w as u32) * WIDE as u32, &mut b);
        self.extra(&b)
    }

    #[cfg(not(target_arch = "arm"))]
    pub fn say<M: crate::memory::Memory>(&mut self, w: Say, lang: u8, _: &mut M) -> &mut Self {
        self.add(LANGUAGES[(lang as usize).min(LANGUAGES.len() - 1)][w as usize])
    }

    /// One with a number in it, in place of its `#`.
    #[cfg_attr(target_arch = "arm", link_section = ".extra0")]
    pub fn say_with<M: crate::memory::Memory>(&mut self, w: Say, n: u32, lang: u8, m: &mut M) -> &mut Self {
        self.with(Line::new().say(w, lang, m).as_str(), n)
    }
}

/// The words as they lie in the memory chip.
#[cfg(any(test, feature = "picture"))]
pub fn pack() -> Vec<u8> {
    let mut b = vec![];
    for w in LANGUAGES.iter().flatten() {
        assert!(w.len() <= WIDE, "{w} is too long");
        b.extend(w.bytes().chain(std::iter::repeat(0)).take(WIDE));
    }
    assert!(b.len() <= crate::extra::SECTOR, "too many words");
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::Font;
    use crate::fonts::{BODY, HEAD};

    #[test]
    fn every_word_fits_in_every_language() {
        let mut bad = vec![];
        for (i, (id, font, room)) in TABLE.iter().enumerate() {
            for (lang, words) in LANGUAGES.iter().enumerate() {
                let text = words[i].replace('#', "59");
                let font: &Font = if *font == "HEAD" { &HEAD } else { &BODY };
                if font.width(&text) > *room {
                    bad.push(format!("{id} in language {lang}: {text:?} takes {} of {room}", font.width(&text)));
                }
                if let Some(c) = text.chars().find(|&c| !font.has(c)) {
                    bad.push(format!("{id} in language {lang}: the font has no {c:?}"));
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
        assert_eq!(pack().len(), LANGUAGES.len() * COUNT * WIDE);
    }
}
