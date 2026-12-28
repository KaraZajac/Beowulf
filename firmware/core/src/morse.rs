//! Morse code, read from how strong a signal is. Whoever sends it switches the wave on and off, and the radio chip says a few hundred times a second how strong it is.
//!
//! Nobody says how fast they are, so that's worked out from the last eight signs: if some are at least twice as long as others there are both kinds among them, and the border is in the
//! middle. A sender's hand isn't exact, and noise makes a hole in a dash now and then.
//!
//! It belongs to the part for SSB and Morse (`ui/sideband.rs`), which lies in the memory chip.

/// So many letters are remembered: three lines.
pub const LINE: usize = 21;
pub const TEXT: usize = 3 * LINE;
const SIGNS: usize = 8;

#[derive(Clone)]
pub struct Morse {
    /// All levels are in dBm, 256 times as fine. The last reading, the strongest of late, and the means of the loud and of the quiet ones.
    last: i32,
    top: i32,
    loud: i32,
    quiet: i32,
    on: bool,
    /// For how long it has been like this, in milliseconds, and for how long the other way round, if that isn't certain yet.
    for_: u16,
    other: u16,
    /// The lengths of the last signs, and how long a dot is.
    signs: [u16; SIGNS],
    at: u8,
    dot: u16,
    /// The signs of this letter: a 1, and then a bit for each, 1 for a dash.
    code: u8,
    /// The pause was long enough for a space, or nothing has come yet.
    spaced: bool,
    /// What has come so far, with whole words on each line.
    pub text: [u8; TEXT],
    pub n: u8,
}

/// The letters by their signs, as in `code`. An underscore: nothing means this.
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
static LETTERS: [u8; 64] = *b"__ETIANMSURWDKGOHVF_L_PJBXCYZQ__54_3___2__+____16=/_____7___8_90";

const DB: i32 = 256;
/// A sign is at least so much stronger than the pauses.
const LEAST: i32 = 5 * DB;
/// And on average so much. Noise has loud and quiet moments, too, but they're closer to each other.
const CLEAR: i32 = 8 * DB;
/// Nobody holds a dash for so long, in milliseconds. It's some other signal, and from now on that's the floor.
const FOREVER: u16 = 2_500;

impl Morse {
    pub const NEW: Morse = Morse {
        last: -120 * DB,
        top: -120 * DB,
        loud: -120 * DB,
        quiet: -120 * DB,
        on: false,
        for_: 0,
        other: 0,
        signs: [0; SIGNS],
        at: 0,
        dot: 60,
        code: 1,
        spaced: true,
        text: [b' '; TEXT],
        n: 0,
    };

    /// How strong it is now, in dBm, and the milliseconds since the last time. If that completes a letter or a word, it's that letter, or a space. Otherwise 0.
    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    pub fn hear(&mut self, dbm: i16, ms: u16) -> u8 {
        // Two readings together: that takes the points off the noise. Not across a hole, when the radio had something else to do.
        let new = dbm as i32 * DB;
        let level = if ms > 12 { new } else { (new + self.last) / 2 };
        self.last = new;
        // It sinks by five decibels in a second: a pause between two words mustn't make it forget how strong somebody is.
        self.top = level.max(self.top - ms as i32 * 5 / 4);
        let half = ((self.top - self.quiet) / 2).max(LEAST);
        // Not the same border both ways, or it would flutter.
        let on = level > self.quiet + if self.on { half - half / 4 } else { half + half / 8 };
        let mean = if on { &mut self.loud } else { &mut self.quiet };
        *mean += (level - *mean) / 16;
        if on == self.on {
            // What was in between was too short to be anything.
            self.for_ = self.for_.saturating_add(ms).saturating_add(self.other);
            self.other = 0;
        } else {
            self.other += ms;
            if self.other >= (self.dot / 4).clamp(8, 25) {
                let long = self.for_;
                if self.on {
                    self.sign(long);
                }
                (self.on, self.for_, self.other) = (on, self.other, 0);
            }
        }
        if self.on && self.for_ >= FOREVER {
            (self.on, self.for_, self.quiet, self.top, self.code) = (false, 0, level, level, 1);
        }
        if !self.on {
            if self.for_ >= 2 * self.dot && self.code != 1 {
                let c = if self.code < 64 { LETTERS[self.code as usize] } else { long_one(self.code) };
                self.code = 1;
                if self.loud - self.quiet >= CLEAR {
                    self.add(c);
                    self.spaced = false;
                    return c;
                }
            }
            if self.for_ >= 5 * self.dot && !self.spaced {
                self.spaced = true;
                self.add(b' ');
                return b' ';
            }
        }
        0
    }

    /// A dot or a dash is over.
    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    fn sign(&mut self, long: u16) {
        self.signs[self.at as usize % SIGNS] = long;
        self.at = self.at.wrapping_add(1);
        let (mut least, mut most, mut i) = (u16::MAX, 0, 0);
        while i < SIGNS {
            let s = self.signs[i];
            if s > 0 {
                least = least.min(s);
                most = most.max(s);
            }
            i += 1;
        }
        if most >= 2 * least {
            // Both kinds. The dots' mean is the measure of everything.
            let (mut all, mut many) = (0, 0);
            i = 0;
            while i < SIGNS {
                if self.signs[i] > 0 && self.signs[i] < (least + most) / 2 {
                    all += self.signs[i];
                    many += 1;
                }
                i += 1;
            }
            self.dot = (all / many).clamp(20, 400);
        }
        if self.code < 128 {
            self.code = self.code << 1 | (long >= 2 * self.dot) as u8;
        }
    }

    #[cfg_attr(target_arch = "arm", link_section = ".extra5")]
    fn add(&mut self, c: u8) {
        let mut n = self.n as usize;
        if n > 0 && n % LINE == 0 {
            if c == b' ' {
                // The next line doesn't begin with one.
                return;
            }
            // A word that doesn't fit into its line goes to the next one, as far as it has come. Not if it just filled it: then this is the next word. One that's longer than a line stays.
            let mut begins = n;
            while !self.spaced && begins > n - LINE && self.text[begins - 1] != b' ' {
                begins -= 1;
            }
            let long = if begins == n - LINE { 0 } else { n - begins };
            if n == TEXT {
                // The oldest line makes room.
                let mut i = 0;
                while i < TEXT - LINE {
                    self.text[i] = self.text[i + LINE];
                    i += 1;
                }
                n -= LINE;
                begins -= LINE;
            }
            let mut i = 0;
            while i < long {
                self.text[n + i] = self.text[begins + i];
                self.text[begins + i] = b' ';
                i += 1;
            }
            n += long;
        }
        self.text[n % TEXT] = c;
        self.n = n as u8 + 1;
    }
}

/// The ones with six signs.
#[cfg_attr(target_arch = "arm", link_section = ".extra5")]
fn long_one(code: u8) -> u8 {
    match code {
        0b1001100 => b'?',
        0b1010101 => b'.',
        0b1110011 => b',',
        0b1011010 => b'@',
        0b1100001 => b'-',
        0b1011110 => b'\'',
        _ => b'_',
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const CODE: &[(char, &str)] = &[
        ('A', ".-"), ('B', "-..."), ('C', "-.-."), ('D', "-.."), ('E', "."), ('F', "..-."), ('G', "--."), ('H', "...."), ('I', ".."), ('J', ".---"), ('K', "-.-"), ('L', ".-.."), ('M', "--"),
        ('N', "-."), ('O', "---"), ('P', ".--."), ('Q', "--.-"), ('R', ".-."), ('S', "..."), ('T', "-"), ('U', "..-"), ('V', "...-"), ('W', ".--"), ('X', "-..-"), ('Y', "-.--"), ('Z', "--.."),
        ('0', "-----"), ('1', ".----"), ('2', "..---"), ('3', "...--"), ('4', "....-"), ('5', "....."), ('6', "-...."), ('7', "--..."), ('8', "---.."), ('9', "----."),
        ('/', "-..-."), ('=', "-...-"), ('+', ".-.-."), ('?', "..--.."), ('.', ".-.-.-"), (',', "--..--"), ('-', "-....-"), ('\'', ".----."), ('@', ".--.-."),
    ];

    pub struct Dice(pub u32);
    impl Dice {
        fn next(&mut self) -> f64 {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (self.0 >> 8) as f64 / (1u32 << 24) as f64
        }
        /// Around 0, mostly within so much.
        fn bell(&mut self, by: f64) -> f64 {
            ((0..6).map(|_| self.next()).sum::<f64>() - 3.0) * by / 0.707
        }
    }

    /// What the radio reads while somebody sends this, every five milliseconds or so.
    pub fn sent(text: &str, wpm: f64, dbm: f64, noise: f64, hand: f64, d: &mut Dice) -> Vec<(i16, u16)> {
        let dot = 1_200.0 / wpm;
        // On or off, and for how long.
        let mut keys = vec![(false, 700.0)];
        for word in text.split(' ') {
            for c in word.chars() {
                for s in CODE.iter().find(|x| x.0 == c).unwrap().1.chars() {
                    keys.push((true, dot * if s == '-' { 3.0 } else { 1.0 } * (1.0 + d.bell(hand))));
                    keys.push((false, dot * (1.0 + d.bell(hand))));
                }
                keys.last_mut().unwrap().1 += 2.0 * dot * (1.0 + d.bell(hand));
            }
            keys.last_mut().unwrap().1 += 4.0 * dot;
        }
        keys.push((false, 2_000.0));
        let (mut out, mut level, mut t) = (vec![], -122.0f64, 0.0);
        for (on, long) in keys {
            t += long;
            while t > 0.0 {
                let ms = if d.next() < 0.03 { 30 } else { 5 };
                // The chip's reading needs some milliseconds to follow.
                let there = if on { dbm } else { -122.0 };
                level += (there - level) * (1.0 - (-(ms as f64) / 6.0).exp());
                out.push(((level + d.bell(noise)).round() as i16, ms));
                t -= ms as f64;
            }
        }
        out
    }

    fn heard(levels: &[(i16, u16)]) -> String {
        let mut m = Morse::NEW;
        levels.iter().map(|&(dbm, ms)| m.hear(dbm, ms)).filter(|&c| c != 0).map(|c| c as char).collect()
    }

    /// How many letters have to be changed, added or taken away to get from one to the other.
    fn wrong(a: &str, b: &str) -> usize {
        let (a, b): (Vec<_>, Vec<_>) = (a.chars().collect(), b.chars().collect());
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for i in 1..=a.len() {
            let mut last = std::mem::replace(&mut row[0], i);
            for k in 1..=b.len() {
                let new = (last + (a[i - 1] != b[k - 1]) as usize).min(row[k] + 1).min(row[k - 1] + 1);
                last = std::mem::replace(&mut row[k], new);
            }
        }
        row[b.len()]
    }

    #[test]
    fn every_letter() {
        let all: String = CODE.iter().map(|c| c.0).collect();
        for c in CODE {
            let k = c.1.chars().fold(1u8, |k, s| k << 1 | (s == '-') as u8);
            let got = if k < 64 { LETTERS[k as usize] } else { long_one(k) };
            assert_eq!(got as char, c.0, "{}", c.1);
        }
        let got = heard(&sent(&format!("CQ CQ {all}"), 20.0, -90.0, 0.8, 0.0, &mut Dice(1)));
        assert!(got.ends_with(&format!("{all} ")), "{got}");
    }

    /// Thirty senders of each kind: how fast, how strong, how much noise, how shaky, and so many letters of a hundred may be wrong on average.
    #[test]
    fn all_kinds_of_senders() {
        let text = "VVV VVV CQ CQ CQ DE W1XQZ W1XQZ K = THE QUICK BROWN FOX JUMPS OVER 13 LAZY DOGS. WX IS 72F, SUNNY";
        for (wpm, dbm, noise, hand, most) in [
            (5.0, -90.0, 1.0, 0.0, 5.0),
            (13.0, -90.0, 1.0, 0.0, 1.0),
            (20.0, -90.0, 1.0, 0.0, 1.0),
            (30.0, -90.0, 1.0, 0.0, 4.0),
            (20.0, -90.0, 1.5, 0.08, 1.5),
            (15.0, -60.0, 1.5, 0.10, 2.0),
            (20.0, -108.0, 1.5, 0.05, 1.5),
            (12.0, -106.0, 2.0, 0.08, 2.0),
            (25.0, -100.0, 2.0, 0.06, 3.5),
        ] {
            let all: usize = (1..=30).map(|seed| wrong(text, heard(&sent(text, wpm, dbm, noise, hand, &mut Dice(seed * 7_919))).trim_end())).sum();
            let mean = all as f64 / 30.0 * 100.0 / text.len() as f64;
            assert!(mean <= most, "{wpm} words a minute, {dbm} dBm, noise {noise}, hand {hand}: {mean:.1} of 100 are wrong");
        }
    }

    /// What's on the lines are the last words, whole ones, each of them once. Only one that's longer than a line is broken.
    #[test]
    fn whole_words() {
        let mut d = Dice(11);
        for round in 0..400 {
            let mut m = Morse::NEW;
            let mut words: Vec<String> = vec![];
            for _ in 0..60 {
                // Now and then one that's just as long as what's left of the line.
                let left = LINE - m.n as usize % LINE;
                let long = if d.next() < 0.3 { left } else { 1 + (d.next() * 12.0) as usize };
                let word: String = (0..long).map(|i| (b'A' + ((words.len() + i) % 26) as u8) as char).collect();
                for c in word.bytes() {
                    m.add(c);
                    m.spaced = false;
                }
                words.push(word);
                m.spaced = true;
                m.add(b' ');
                let there: Vec<&str> = m.text[..m.n as usize].chunks(LINE).flat_map(|l| std::str::from_utf8(l).unwrap().split_whitespace()).collect();
                let last = &words[words.len() - there.len()..];
                assert_eq!(there, last, "round {round}");
                assert!(there.len() == words.len() || m.n as usize > TEXT - LINE, "a line went too early");
            }
        }
        let mut m = Morse::NEW;
        for _ in 0..50 {
            m.add(b'E');
            m.spaced = false;
        }
        assert_eq!((&m.text[..50], m.n), (&[b'E'; 50][..], 50));
    }

    /// A steady wave for a minute, and then somebody with Morse, weaker than that.
    #[test]
    fn after_a_steady_wave() {
        let mut d = Dice(9);
        let mut levels: Vec<(i16, u16)> = (0..12_000).map(|_| ((-70.0 + d.bell(1.0)).round() as i16, 5)).collect();
        levels.extend(sent("VVV DE W1XQZ TEST", 18.0, -95.0, 1.0, 0.03, &mut d));
        assert!(heard(&levels).ends_with("DE W1XQZ TEST "));
    }

    /// Ten minutes of it, however much.
    #[test]
    fn noise_is_nobody() {
        for noise in [0.5, 1.0, 2.0, 3.0] {
            let mut d = Dice(5);
            let levels: Vec<_> = (0..120_000).map(|_| ((-120.0 + d.bell(noise)).round() as i16, 5)).collect();
            assert_eq!(heard(&levels), "", "noise {noise}");
        }
    }
}
