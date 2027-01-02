//! The two-way radio as the rest of the program sees it: the radio chip, the speaker, the two lights and the talk button.
//!
//! The squelch and its timing come from UV-5RM-Kestrel (GPL-3.0), where they were tuned by ear on real radios.

use at32f421_pac as pac;
use beowulf_core::beeps;
use beowulf_core::channels::MARKS;
use beowulf_core::codes::{self, Tone};
use beowulf_core::copying::{Answer, Probe};
use beowulf_core::extra::{self, Part};
use beowulf_core::p25::check::Is;
use beowulf_core::p25::GROUP;
use beowulf_core::rules::Permit;
use beowulf_core::ui::finder::{BEEP, UNCLEAN, VOICE};
use beowulf_core::ui::keying::{AIR, DOWN};
use beowulf_core::ui::{Digital, Tuning};
use cortex_m::peripheral::SYST;

use crate::board;
use crate::digital;
use crate::drivers::fd6818b::{Fd6818, Sound, AFC_DISABLE_BIT, REG_AFC_DISABLE, REG_AF_OUT, REG_BANDWIDTH, REG_IF_SEL, REG_STATE, REG_TONE_FREQ, REG_TONE_GAIN, MORSE_GAIN, STATE_TX_ON, STATE_TX_TONE};
use crate::drivers::norflash::NorFlash;
use crate::drivers::rda5807::Rda5807;
use crate::hal::adc::Adc;
use crate::hal::debounce::Debouncer;
use crate::hal::{delay, uptime};
use crate::parts;

const MICROPHONE: u8 = 0;
const BATTERY: u8 = 1;

/// How long the tone at the end of a transmission lasts, in milliseconds.
const TAIL: u32 = 300;
/// So many milliseconds the transmitter is on before the beep that says "now you can talk".
const OPENS: u32 = 150;
#[link_section = ".errand17"]
static BEEPS: [[u8; beeps::LONG]; beeps::NEWS as usize] = beeps::TUNES;
/// Polls (10 ms apart) before the speaker opens, and before it closes: a weak, fluttering signal rides through instead of cutting in and
/// out.
const OPEN: i8 = 2;
const CLOSE: i8 = 10;
/// For how many polls the speaker stays shut after a tail, or it would open again on the rest of it.
const HOLD: i8 = 20;
/// So many of `poll`'s rounds, of 10 milliseconds each, are between two looks at the tone under a voice. After so many without three that agree there's none.
const LOOKS: u16 = 16;
const PATIENCE: u16 = 10 * LOOKS;
/// Whoever is gone again after so many tenths of a millisecond may have been a crackle, and says nothing about who comes next. But if that happens twice within this time, it's somebody who comes and goes.
const CRACKLE: u32 = 6_000;
const AGAIN: u32 = 20_000;
/// After so long without a voice, somebody who begins is looked at again, wherever that is: 30 seconds.
const LONG_AGO: u32 = 300_000;
/// So much weaker it may get before its repeater counts as gone, in half decibels.
const STAYS: u16 = 12;
/// So many times in a row it has to say "ordinary" where a digital voice was heard last.
const AGREED: u8 = 3;
/// How long the check for a digital voice may take, in tenths of a millisecond: it says something after 160 ms at the latest, if anything comes at all (`p25/check.rs`).
const CHECKED: u32 = 2_200;
/// How long the chip needs to know how strong a signal is, in milliseconds: narrow channels take longer (Kestrel).
const SETTLE: u32 = 12;
const SETTLE_WIDE: u32 = 4;
/// And how long to know whether it's a voice at all. Noise alone can be stronger than this, in dBm, and then it reads so.
const CLEAN: u32 = 20;
const NOISE: i16 = -112;
/// Where it listens while it counts frequencies, below and above 300 MHz.
const FRONTS: [u32; 2] = [145_000_000, 435_000_000];
/// So long after the music chip was tuned an app is told how strong that is, in tenths of a millisecond. It climbs for half a second, and only readings at the same moment can be compared (docs/HARDWARE.md).
const CLIMBS: u32 = 1_500;
/// So many times in a row, an eighth of a second apart, a music station may be missing before it's switched off.
const FADES: u8 = 8;
/// Morse: from this number on `tone` isn't a touch tone, but the key's: up, and down. 700 Hz, as loud as one of the two in a touch tone.
const KEYED: u8 = 98;
const MORSE_TONE: u16 = 7_227;
/// Digital voices: in tenths of a millisecond, how long the speaker stays on after the last that came, and how long the radio waits for more before it listens as usual again. If nothing came at all, it
/// wasn't one: a beginning of a frame comes at least every 1,800.
const FADES_AWAY: u32 = 2_000;
const GIVES_UP: u32 = 8_000;
const NEVER_WAS: u32 = 5_000;
/// No squelch is ever at this: it's busy finding a transmitter.
const TRACING: u8 = 99;
/// For SSB: the chip's narrowest filter, 3 kHz to each side (Kestrel), and its sound mixed down directly, without a carrier.
const NARROWEST: u16 = 0x2058;
const DIRECT: u16 = 0x6540;

pub struct Radio<'a> {
    pub chip: Fd6818,
    fm: Rda5807<'a>,
    /// The station the music chip plays, 0 if it's off. And since when.
    plays: u32,
    tuned: u32,
    /// Its sound is in the speaker as long as this isn't 0.
    fades: u8,
    /// The touch tone that's being sent, by its place, or 0.
    tone: u8,
    /// The alarm sounds. Meanwhile the receiver is deaf.
    sirens: bool,
    gpioa: &'a pac::Gpioa,
    gpiob: &'a pac::Gpiob,
    adc: Adc<'a>,
    button: Debouncer,
    tuning: Tuning,
    sending: bool,
    /// The speaker is on.
    voice: bool,
    /// Counts up to a change of the speaker. Below 0 it stays shut.
    voice_count: i8,
    /// Somebody is on the frequency, whatever their tone.
    signal: bool,
    signal_count: i8,
    /// The question it's busy with instead of listening.
    asked: Option<Probe>,
    /// A digital voice has begun here, or is being heard. When the last of it came, and how many pieces and heads of frames there were by then.
    digital: bool,
    came_at: u32,
    came: (u8, u8),
    /// How strong it was then. A repeater that's as strong after the last word is still there.
    strong: u16,
    /// When somebody was gone at once.
    crackled: u32,
    calls: u8,
    group: u16,
    fields: [[u32; 4]; 2],
    /// Where an ordinary voice was heard, and no digital one since, and when: the latest first. Anywhere else it's found out first which one it is (`check`), and that takes the first moment of a voice. There are as many as
    /// channels on the watch list, so its scan hears everybody there from the beginning.
    usual: [(u32, u32); MARKS as usize],
    /// The frequency where a digital voice was heard last, and no ordinary one since. What comes there without any frames is the tail of its repeater, and in the speaker that would rattle. So it takes more
    /// before somebody there counts as an ordinary voice: the check has to say so several times in a row (`agreed`).
    rattles: u32,
    agreed: u8,
    /// In frequency mode whoever is heard may have a tone that nobody knows yet. So many rounds it's still looked for, the last one that was seen, and how often in a row. What's known: `Status::network`.
    asks: u16,
    last: u16,
    agree: u8,
    pub under: u16,
    /// The modem watches for Phase 2's beginnings, not Phase 1's, or it's Phase 2 that's there (`p25::two`).
    #[cfg(feature = "two")]
    pub two: bool,
}

impl<'a> Radio<'a> {
    pub fn new(chip: Fd6818, fm: Rda5807<'a>, gpioa: &'a pac::Gpioa, gpiob: &'a pac::Gpiob, adc: &'a pac::Adc, tuning: Tuning) -> Self {
        Radio {
            chip,
            fm,
            // After a crash it could still be playing. So the first word to it is always spoken.
            plays: 1,
            tuned: 0,
            fades: 0,
            tone: 0,
            sirens: false,
            gpioa,
            gpiob,
            adc: Adc::new(adc),
            // A button already down when the radio is turned on counts only after it was let go.
            button: Debouncer::new(board::read_ptt(gpioa)),
            tuning,
            sending: false,
            voice: false,
            voice_count: 0,
            signal: false,
            signal_count: 0,
            asked: None,
            digital: false,
            came_at: 0,
            came: (0, 0),
            strong: 0,
            crackled: 0u32.wrapping_sub(AGAIN),
            calls: 0,
            group: 0,
            fields: [[0; 4]; 2],
            usual: [(0, 0); MARKS as usize],
            rattles: 0,
            agreed: 0,
            asks: 0,
            last: 0,
            agree: 0,
            under: 0,
            #[cfg(feature = "two")]
            two: false,
        }
    }

    /// Is it listening, and to this? With the modem on if there may be texts, and only then. After each text the modem is off, and so it begins anew: the speaker was silent for the text.
    pub fn listens_to(&self, t: &Tuning, texts: bool) -> bool {
        self.asked.is_none() && !self.chip.asleep && self.tuning == *t && texts == self.chip.modem && self.digital == digital::runs()
    }

    /// Did somebody here just end who had a digital voice?
    pub fn was_digital(&self, t: &Tuning) -> bool {
        self.digital && self.tuning == *t
    }

    /// The battery saver: the receiver sleeps until there's something to do. `listen` wakes it, too.
    pub fn rest(&mut self, syst: &mut SYST) {
        if !self.chip.asleep {
            if self.asked.is_some() {
                // Whatever it was busy with has to end first.
                self.listen(syst, self.tuning);
            }
            self.quiet(syst);
            self.chip.sleep(syst);
        }
    }

    pub fn rests(&self) -> bool {
        self.chip.asleep
    }

    /// It listens as usual again, from its sleep or from a digital voice: whoever wants something else from the chip begins there.
    fn wake(&mut self, syst: &mut SYST) {
        if self.chip.asleep || self.digital {
            self.listen(syst, self.tuning);
        }
    }

    /// Answers a question of the busy view or of the search for another radio's channel. In the meantime it listens to nothing;
    /// `listen` ends it.
    pub fn answer(&mut self, syst: &mut SYST, p: Probe) -> Answer {
        self.wake(syst);
        if self.asked.is_none() {
            self.quiet(syst);
        }
        let asked = self.asked.replace(p);
        match p {
            Probe::Level(t) => {
                self.chip.glance(syst, t.hears, t.wide);
                // Always at the same moment, however far away the last one was: noise reads 8 dB less then than it is, and somebody only 4 (docs/HARDWARE.md). So they stand out, and two readings can be compared.
                let settle = if t.wide { SETTLE_WIDE } else { SETTLE };
                delay::ms(syst, settle);
                self.tuning = t;
                let mut dbm = self.dbm(syst);
                // At squelch 0 it's asked how strong it is, whatever it is.
                if dbm > NOISE && t.squelch > 0 {
                    delay::ms(syst, CLEAN - settle);
                    if !self.chip.clean(syst) {
                        dbm = NOISE;
                    }
                }
                Answer::Level(dbm)
            }
            Probe::Count { high } => {
                if !matches!(asked, Some(Probe::Count { high: h }) if h == high) {
                    self.chip.glance(syst, FRONTS[high as usize], true);
                    self.chip.count(syst, true);
                }
                Answer::Count(self.chip.counted(syst))
            }
            Probe::Tone { hz, least } => {
                if !matches!(asked, Some(Probe::Tone { hz: h, .. }) if h == hz) {
                    self.chip.count(syst, false);
                    self.chip.glance(syst, hz, true);
                    self.chip.hunt_tone(syst);
                    self.tuning.hears = hz;
                    return Answer::Tone(None);
                }
                if self.dbm(syst) < least {
                    return Answer::Gone;
                }
                Answer::Tone(match self.chip.hunted(syst) {
                    0 => None,
                    n => Some(codes::sorted(n)),
                })
            }
            Probe::Sideband(what) | Probe::Trace(what) | Probe::Morse(what) => Answer::Level(parts::own(self, syst, what)),
            // `play` has tuned it. Until it's time nobody talks to it: the wire is right beside its antenna.
            Probe::Dial(_) if uptime::now32().wrapping_sub(self.tuned) < CLIMBS => Answer::Gone,
            Probe::Dial(_) => Answer::Level(self.fm.station(syst).1),
        }
    }

    /// SSB and Morse from this frequency, in the speaker all the time, and how strong it is. It's in the part of the program for that (`core/src/ui/sideband.rs`), behind its sixth door.
    /// `listen` ends it: that puts the chip's usual way back. How the chip has to be set is from Kestrel, whose USB is this.
    #[link_section = ".extra5"]
    pub fn sideband(&mut self, syst: &mut SYST, hz: u32) -> i16 {
        let first = self.chip.usual_way == 0;
        if first {
            // Whatever it was set to, AM for example: from here on it's known.
            self.chip.listen(syst, &Tuning { hears: hz, wide: false, am: false, tone: Tone::None, squelch: 1 });
            self.chip.usual_way = self.chip.read_reg(syst, REG_IF_SEL).max(1);
            self.chip.write_reg(syst, REG_IF_SEL, 0);
            // There's no carrier to follow.
            let afc = self.chip.read_reg(syst, REG_AFC_DISABLE);
            self.chip.write_reg(syst, REG_AFC_DISABLE, afc | AFC_DISABLE_BIT);
        }
        if first || self.tuning.hears != hz {
            self.tuning.hears = hz;
            self.chip.glance(syst, hz, false);
            self.chip.write_reg(syst, REG_BANDWIDTH, NARROWEST);
            self.chip.sound(syst, Sound::Voice, false);
            self.chip.write_reg(syst, REG_AF_OUT, DIRECT);
            self.speaker(true);
        }
        self.dbm(syst)
    }

    /// Finding a transmitter (`core/src/ui/finder.rs`): how strong it is on this frequency, with what's heard there in the speaker or without, and perhaps a beep first. It's in the part of the
    /// program for that, behind its sixth door. The narrow filter also holds back what's beside the frequency, and that's what it's for here.
    #[link_section = ".extra2"]
    pub fn trace(&mut self, syst: &mut SYST, what: u32) -> i16 {
        let (hz, voice, beep) = ((what & (VOICE - 1)) * 50, what & VOICE != 0, what >> BEEP);
        if beep > 0 {
            self.chip.beep(syst, 400 + 50 * beep);
            delay::ms(syst, 2);
            self.speaker(true);
            delay::ms(syst, 20);
            self.speaker(false);
            self.chip.beep_off(syst);
        }
        let here = self.tuning.squelch == TRACING && self.tuning.hears == hz;
        if !here {
            self.tuning = Tuning { hears: hz, wide: false, am: false, tone: Tone::None, squelch: TRACING };
            self.chip.glance(syst, hz, false);
        }
        if !here || beep > 0 {
            delay::ms(syst, SETTLE);
        }
        if voice != self.voice {
            self.voice = voice;
            self.chip.sound(syst, if voice { Sound::Voice } else { Sound::Mute }, false);
            self.speaker(voice);
        }
        // In many places noise alone is as strong as somebody.
        let dbm = self.dbm(syst);
        if self.chip.clean(syst) {
            dbm
        } else {
            dbm - UNCLEAN
        }
    }

    /// Morse, as `core/src/ui/keying.rs` wants it: a tone or none, on the air if this radio is there, or else in the speaker. In the part of the program for that, behind its sixth door. A radio that's hidden
    /// neither sounds nor shines while it sends, and its microphone is off.
    #[link_section = ".extra6"]
    pub fn key(&mut self, syst: &mut SYST, what: u32) -> i16 {
        let new = KEYED + (what & DOWN) as u8;
        if what & AIR != 0 && !self.sending || new == self.tone {
            return 0;
        }
        if self.sending {
            if self.tone < KEYED {
                board::set_tx_led(self.gpioa, false);
                self.chip.write_reg(syst, REG_TONE_FREQ, MORSE_TONE);
                self.chip.write_reg(syst, REG_STATE, STATE_TX_TONE);
            }
            self.chip.write_reg(syst, REG_TONE_GAIN, if what & DOWN != 0 { MORSE_GAIN } else { 0 });
        } else {
            if self.tone < KEYED {
                self.chip.beep(syst, 700);
            }
            self.speaker(what & DOWN != 0);
        }
        self.tone = new;
        0
    }

    /// The speaker off. Somebody may still be there.
    fn quiet(&mut self, syst: &mut SYST) {
        self.speaker(false);
        self.chip.sound(syst, Sound::Mute, self.tuning.wide);
        self.voice = false;
        board::set_rx_led(self.gpioa, false);
    }

    /// Nothing in the speaker until the next one talks. For the modem.
    #[link_section = ".extra4"]
    pub fn hush(&mut self, syst: &mut SYST) {
        self.speaker(false);
        self.chip.sound(syst, Sound::Mute, true);
    }

    pub fn is_sending(&self) -> bool {
        self.sending
    }

    /// A short text is going out. The chip hears no microphone meanwhile.
    pub fn sends_text(&self) -> bool {
        self.sending && self.chip.modem
    }

    pub fn hears_voice(&self) -> bool {
        self.voice
    }

    pub fn hears_signal(&self) -> bool {
        self.signal
    }

    /// Goes to a channel and listens.
    pub fn listen(&mut self, syst: &mut SYST, t: Tuning) {
        if matches!(self.asked, Some(Probe::Count { .. })) {
            self.chip.count(syst, false);
        }
        self.asked = None;
        self.tuning = t;
        self.quiet(syst);
        if core::mem::take(&mut self.tone) != 0 {
            // A letter in Morse that nobody waited for.
            self.chip.beep_off(syst);
        }
        self.chip.listen(syst, &t);
        (self.sending, self.digital, self.signal, self.signal_count, self.asks, self.under) = (false, false, false, 0, 0, 0);
        #[cfg(feature = "two")]
        {
            self.two = false;
        }
        self.voice_count = 0;
        board::set_tx_led(self.gpioa, false);
    }

    /// Transmits, on what the permit says. `drive` comes from the factory's power table, and `answers` is the frequency where somebody may answer: with an ordinary voice, and that's heard from the beginning on.
    pub fn send(&mut self, syst: &mut SYST, go: &Permit, drive: u8, answers: u32, red: bool) {
        self.ordinary(answers);
        // The end of the alarm sets the chip to listening, so it has to come before.
        self.siren(syst, false);
        // That ends whatever the chip was busy with: a digital voice, a question of an app, Morse in the speaker.
        self.listen(syst, self.tuning);
        self.play(syst, 0);
        board::set_tx_led(self.gpioa, red);
        self.sending = true;
        self.chip.transmit(syst, go, drive);
    }

    /// While it transmits: a touch tone instead of the voice, by its place, or the voice again for 0. Whoever dials hears it, too.
    pub fn dial(&mut self, syst: &mut SYST, place: u8) {
        if place != self.tone {
            self.tone = place;
            // A hidden radio's call has switched it off.
            board::set_tx_led(self.gpioa, true);
            self.speaker(place != 0);
            self.chip.dial(syst, place);
        }
    }

    /// Ends a transmission politely and listens again.
    pub fn stop_sending(&mut self, syst: &mut SYST) {
        // After Morse the microphone stays off to the end: nobody has asked for it.
        if self.tone < KEYED {
            self.dial(syst, 0);
        }
        // A short text that somebody breaks off just ends: with a tone behind it, it could last longer than the second it may (47 CFR 95.587).
        if !self.chip.modem {
            self.chip.tail(syst, true);
            delay::ms(syst, TAIL);
            self.chip.tail(syst, false);
        }
        self.listen(syst, self.tuning);
    }

    /// Nothing on the air and nothing in the speaker. It doesn't come back from this: either a computer has the radio now, or it goes off.
    pub fn off(&mut self, syst: &mut SYST) {
        self.play(syst, 0);
        self.quiet(syst);
        board::set_tx_led(self.gpioa, false);
        self.chip.off(syst);
    }

    /// The alarm: a tone as loud as it gets, for as long as this says so.
    pub fn siren(&mut self, syst: &mut SYST, on: bool) {
        if on == self.sirens {
            return;
        }
        self.sirens = on;
        if on {
            if !self.digital {
                // The pauses are short. Whoever answers is heard in the next one, without waiting.
                self.ordinary(self.tuning.hears);
                self.voice_count = 0;
            }
            self.wake(syst);
            self.chip.beep(syst, 2_900);
            self.chip.shout(syst);
        }
        self.speaker(on);
        if !on {
            self.chip.beep_off(syst);
        }
    }

    /// One of our own beeps, by its number (`core/src/beeps.rs`, and `parts::ring` fetches this). Those for the end go out on the air, in place of the microphone, and whoever sends one hears it, too. All others are for
    /// the owner alone: a key was pressed, the time is up, they're choosing one, or now they can talk. For that one the microphone stays closed, and the transmitter is on for a moment before it: so whoever is far away,
    /// or a repeater, has opened by the time somebody speaks. Not while somebody is heard, and not into a text or a hidden radio's call. A key's has to stay away from two more, because nothing else happens while it sounds: when
    /// an app asks the receiver something, and while the modem waits for a text. Morse would get a gap, and a text might lose words.
    #[link_section = ".errand17"]
    pub fn our_beep(&mut self, syst: &mut SYST, n: u8) {
        let tune = match BEEPS.get(n as usize - 1) {
            Some(t) => t,
            None => return,
        };
        if self.sending {
            if self.chip.modem || self.tone >= KEYED && n > beeps::MANY || n > 2 * beeps::MANY {
                return;
            }
            self.chip.write_reg(syst, REG_TONE_GAIN, 0);
            self.chip.write_reg(syst, REG_STATE, STATE_TX_TONE);
        } else if self.voice || self.asked.is_some() || self.chip.modem {
            return;
        }
        if self.sending && n > beeps::MANY {
            self.speaker(true);
            self.chip.sound(syst, Sound::Beep, true);
            let (mut player, mut was) = (beeps::Player::NEW, 0);
            while let Some(hz) = player.next(tune) {
                if hz != was {
                    was = hz;
                    self.chip.write_reg(syst, REG_TONE_FREQ, Fd6818::tone_reg_word(hz));
                    self.chip.write_reg(syst, REG_TONE_GAIN, if hz > 0 { MORSE_GAIN } else { 0 });
                }
                delay::ms(syst, beeps::STEP);
            }
            self.speaker(false);
        } else {
            digital::our_beep_begins();
            delay::ms(syst, 3);
            self.speaker(true);
            if self.sending {
                // The speaker is on meanwhile, so its amplifier is surely awake by the first note, which may be a short one.
                delay::ms(syst, OPENS);
            }
            digital::our_beep_plays(tune);
            self.speaker(false);
            digital::our_beep_ends();
        }
        if self.sending {
            self.chip.write_reg(syst, REG_TONE_GAIN, 0);
            self.chip.sound(syst, Sound::Mute, true);
            if n <= beeps::MANY {
                // Now they can talk. Behind the other one the microphone stays closed: what's left is the end of the transmission.
                self.chip.write_reg(syst, REG_STATE, STATE_TX_ON);
            }
        }
    }

    /// Plays an FM station beside everything else, or none: 0. True if that's new.
    pub fn play(&mut self, syst: &mut SYST, hz: u32) -> bool {
        let new = hz != self.plays;
        if new {
            // Silent until it's there: no noise on the way from one to the next.
            (self.plays, self.fades, self.tuned) = (hz, 0, uptime::now32());
            self.speaker(self.speaks());
            self.fm.tune(syst, hz);
        }
        new
    }

    /// For tests: the music chip's own registers, see `Rda5807::tell`.
    #[cfg(feature = "lab")]
    pub fn tell_music(&mut self, syst: &mut SYST, words: &[u16], ms: u8) -> [u8; 12] {
        self.fm.tell(syst, words, ms)
    }

    /// Is the station there, and how strong? Eight times a second, but as seldom as possible while somebody calls in P25: that needs the wire. `heard`: if it's there, it's in the speaker. A search passes by silently.
    pub fn station(&mut self, syst: &mut SYST, heard: bool) -> (bool, i16) {
        let (there, dbm) = self.fm.station(syst);
        self.fades = if there && heard { FADES } else { self.fades.saturating_sub(1) };
        self.speaker(self.speaks());
        (self.fades > 0, dbm)
    }

    /// Opens and closes the speaker. Every 10 ms. True if a digital voice has just begun on this channel, and from then on it's quiet.
    pub fn poll(&mut self, syst: &mut SYST, wonders: bool) -> bool {
        if self.sirens {
            return false;
        }
        if self.digital {
            return self.follow(syst);
        }
        // For counting how many of them are noticed, each call is the first one here.
        #[cfg(feature = "lab")]
        if !self.signal {
            self.unsure();
        }
        let status = self.chip.status(syst);
        if self.chip.watches {
            if status & 1 != 0 && self.chip.begins(syst) {
                #[cfg(feature = "lab")]
                crate::lab::noticed();
                return true;
            }
        } else if self.chip.plain() && !self.chip.modem && !self.tuning.am {
            self.chip.watch(syst, #[cfg(feature = "two")] self.two);
        }
        if (self.voice || self.voice_count < 0) && Fd6818::tail_in(status) {
            self.quiet(syst);
            self.voice_count = -HOLD;
            return false;
        }
        let signal = Fd6818::sq_open_in(status);
        let mut gone = false;
        if signal == self.signal {
            self.signal_count = 0;
        } else {
            self.signal_count += 1;
            // A scan mustn't go on at the first gap of somebody who comes and goes.
            if self.signal_count >= if signal { OPEN } else { CLOSE } {
                self.signal = signal;
                self.signal_count = 0;
                gone = !signal;
                let now = uptime::now32();
                if !signal && now.wrapping_sub(self.came_at) < CRACKLE {
                    if now.wrapping_sub(self.crackled) > AGAIN {
                        self.unsure();
                    }
                    self.crackled = now;
                }
            }
        }
        // At 0 the squelch never closes, whatever the chip thinks: it also listens for noise, and that would shut it.
        let voice = (signal || self.tuning.squelch == 0) && self.chip.tone_in(status);
        if voice == self.voice {
            self.voice_count = 0;
        } else {
            self.voice_count += 1;
            if self.voice_count >= if voice { OPEN } else { CLOSE } {
                if voice && self.doubts() {
                    self.check(syst);
                    return false;
                }
                self.voice = voice;
                self.voice_count = 0;
                // At the end, too: so it's remembered from then on.
                if voice || self.usually_ordinary(self.tuning.hears) {
                    self.ordinary(self.tuning.hears);
                }
                if voice && wonders && self.tuning.tone == Tone::None && !self.tuning.am {
                    (self.asks, self.last, self.under) = (PATIENCE, 0, 1);
                    self.chip.hunt_tone(syst);
                } else if self.asks > 0 {
                    // They're gone before anybody knew.
                    self.asked(syst);
                }
                let voice = self.speaks();
                self.chip.sound(syst, if voice { Sound::Voice } else { Sound::Mute }, self.tuning.wide);
                self.speaker(voice);
            }
        }
        if gone {
            self.chip.forget(syst);
        }
        if self.asks > 0 {
            self.asks -= 1;
            if self.asks % LOOKS == 0 {
                let tone = self.chip.hunted(syst);
                self.agree = if tone == self.last { self.agree + 1 } else { 0 };
                self.last = tone;
                if tone > 0 && self.agree == 2 || self.asks == 0 {
                    if self.agree >= 2 {
                        self.under = tone + 1;
                    }
                    self.asked(syst);
                }
            }
        }
        board::set_rx_led(self.gpioa, self.voice);
        false
    }

    /// The chip doesn't look for any tone longer than it takes: meanwhile it doesn't notice the one that ends a transmission silently.
    fn asked(&mut self, syst: &mut SYST) {
        self.asks = 0;
        self.chip.want(syst, Tone::None);
    }

    /// Whoever begins there next has an ordinary voice, and is heard at once.
    fn ordinary(&mut self, hz: u32) {
        let mut newest = (hz, uptime::now32());
        for u in &mut self.usual {
            // The others move on by one, up to where this one was before. If it's new, the oldest falls out.
            newest = core::mem::replace(u, newest);
            if newest.0 == hz {
                break;
            }
        }
        if self.rattles == hz {
            self.rattles = 0;
        }
    }

    /// Nobody knows any more what's on this channel.
    fn unsure(&mut self) {
        for u in &mut self.usual {
            if u.0 == self.tuning.hears {
                u.0 = 0;
            }
        }
    }

    /// Has an ordinary voice been heard there lately, and no digital one since?
    fn usually_ordinary(&self, hz: u32) -> bool {
        let now = uptime::now32();
        self.usual.iter().any(|&(at, when)| at == hz && now.wrapping_sub(when) <= LONG_AGO)
    }

    /// May somebody who begins now be a digital voice? Not where none is allowed, on the weather channels and on the family channels (FRS and GMRS), nor where a tone is wanted: it has none. With an open squelch everything is
    /// heard at once.
    fn doubts(&self) -> bool {
        let hz = self.tuning.hears;
        let never = hz.wrapping_sub(162_400_000) <= 150_000 || hz.wrapping_sub(462_550_000) <= 175_000 || hz.wrapping_sub(467_550_000) <= 175_000;
        #[cfg(feature = "lab")]
        let (hz, never) = if crate::lab::all() { (1, false) } else { (hz, never) };
        !never && !self.usually_ordinary(hz) && self.chip.watches && self.tuning.tone == Tone::None && self.tuning.squelch != 0
    }

    /// The chip listens at its double speed for a moment, to find out what it is. It's quiet meanwhile, and `follow` asks for the answer.
    fn check(&mut self, syst: &mut SYST) {
        let strong = self.chip.get_rssi(syst);
        #[cfg(feature = "lab")]
        let began = uptime::now32();
        self.chip.hurry(syst, self.tuning.hears);
        #[cfg(feature = "lab")]
        crate::lab::hurried(uptime::now32().wrapping_sub(began));
        digital::check(strong);
        (self.digital, self.came_at, self.voice_count, self.agreed) = (true, uptime::now32(), 0, 0);
    }

    /// After the check, at its usual speed again. Somebody is there all the same.
    fn usually(&mut self, syst: &mut SYST) {
        let t = self.tuning;
        self.chip.listen(syst, &t);
        self.digital = false;
    }

    /// Hears it (`digital.rs`), if there's `room` in the working memory: then what it needs is there already. The rest goes by itself, and `listen` ends it. Without room it stays silent, and
    /// soon it's looked at again.
    pub fn hear_digital(&mut self, syst: &mut SYST, room: bool) {
        self.unsure();
        if !room {
            if self.digital {
                self.usually(syst);
            }
            self.quiet(syst);
            return;
        }
        // After the check the chip has its double speed already.
        let mut strong = digital::strength();
        if !self.chip.quick {
            self.quiet(syst);
            strong = self.chip.get_rssi(syst);
            self.chip.hurry(syst, self.tuning.hears);
        }
        digital::start(strong, #[cfg(feature = "two")] self.two);
        #[cfg(feature = "lab")]
        crate::lab::followed();
        // `calls` can't be right yet, so `group` begins with forgetting who was called before.
        (self.digital, self.signal, self.came, self.calls, self.came_at) = (true, true, (0, 0), u8::MAX, uptime::now32());
    }

    /// Is a digital voice heard?
    pub fn digital(&self) -> Digital {
        if !digital::runs() || digital::checks() || !self.signal {
            // Between two looks at a repeater's tail.
            return if self.signal && !self.voice && self.rattles == self.tuning.hears { Digital::Begins } else { Digital::None };
        }
        #[cfg(feature = "two")]
        if digital::two() {
            return digital::phase_two().open;
        }
        digital::kit().open
    }

    /// The number of its network (NAC), or 0 if that isn't certain yet.
    pub fn network(&self) -> u16 {
        #[cfg(feature = "two")]
        if digital::two() {
            return 0;
        }
        if !digital::runs() || digital::checks() || !digital::kit().frames.sure {
            return 0;
        }
        digital::kit().frames.net
    }

    /// Which group it's for, if that has just been said, and it's certain. 0 if somebody else may be calling now. On its own, so that the table is only on the stack for so long.
    #[inline(never)]
    pub fn group(&mut self, m: &mut NorFlash) -> Option<u16> {
        #[cfg(feature = "two")]
        if digital::two() {
            return None;
        }
        // During a check the kit isn't there, but perhaps the settings, or an app: whoever asked then would jump into the middle of it.
        if !digital::runs() || digital::checks() || digital::kit().calls == self.calls {
            return None;
        }
        self.calls = digital::kit().calls;
        if self.calls == 0 {
            (self.fields, self.group) = ([[0; 4]; 2], 0);
            return Some(0);
        }
        let now = digital::kit().frames.field;
        let [a, b] = self.fields;
        self.fields = [now, a];
        // The table that says it lies in the memory chip, for both.
        let mut table = [0; GROUP.len()];
        if !extra::look_up(m, Part::Group, &mut table) {
            return None;
        }
        let (mut g, mut sure) = crate::parts::group(&table, &now);
        if g == 0 {
            // It's said again and again. So the last three have a vote on each sign.
            let mut most = now;
            for i in 0..4 {
                most[i] = now[i] & (a[i] | b[i]) | a[i] & b[i];
            }
            (g, sure) = crate::parts::group(&table, &most);
        }
        sure |= core::mem::replace(&mut self.group, g) == g;
        (g != 0 && sure).then_some(g)
    }

    /// Who's there, as the digital voice has it. If nobody is any more, it ends, and the main loop listens as usual again. While it's still being found out whether it's one: true if it is.
    fn follow(&mut self, syst: &mut SYST) -> bool {
        if !digital::runs() {
            return false;
        }
        let now = uptime::now32();
        if digital::checks() {
            let Some(is) = digital::says(now.wrapping_sub(self.came_at) > CHECKED) else { return false };
            #[cfg(feature = "lab")]
            crate::lab::checked(is as u32);
            if is == Is::Ordinary {
                self.agreed += 1;
                if self.rattles == self.tuning.hears && self.agreed < AGREED {
                    digital::halt();
                    digital::check(digital::strength());
                    self.came_at = now;
                    return false;
                }
                self.ordinary(self.tuning.hears);
                // If it's a digital voice after all, its next beginning shows it: the chip watches for Phase 1's, and Phase 2 is hardly ever missed here.
                #[cfg(feature = "two")]
                {
                    self.two = false;
                }
                self.usually(syst);
                return false;
            }
            #[cfg(feature = "two")]
            {
                self.two = is == Is::Two;
            }
            digital::halt();
            #[cfg(feature = "lab")]
            crate::lab::noticed();
            return true;
        }
        let d = digital::kit();
        #[cfg(feature = "two")]
        let (came, open, had) = if digital::two() {
            let t = digital::phase_two();
            ((t.pieces, t.heads), t.open, t.had)
        } else {
            ((d.pieces, d.frames.heads), d.open, d.had)
        };
        #[cfg(not(feature = "two"))]
        let (came, open, had) = ((d.pieces, d.frames.heads), d.open, d.had);
        if came != self.came {
            (self.came, self.came_at, self.strong) = (came, now, digital::strength() & 0x1FF);
        }
        let ago = now.wrapping_sub(self.came_at);
        let nothing = self.came == (0, 0);
        self.signal = nothing || ago < if digital::strength() & 0x1FF > self.strong.saturating_sub(STAYS) { GIVES_UP } else { FADES_AWAY };
        // Until all of it has been said: when it ends, some 40 milliseconds are still on their way to the speaker.
        self.voice = ago < FADES_AWAY && (open == Digital::Clear || had >= 80);
        self.speaker(self.voice);
        board::set_rx_led(self.gpioa, self.voice);
        if !nothing {
            self.rattles = self.tuning.hears;
        }
        if ago > if nothing { NEVER_WAS } else { GIVES_UP } {
            if self.rattles != self.tuning.hears {
                // It only looked like one. Right after a real one it's still its repeater, and stays silent for as long as that's there.
                self.ordinary(self.tuning.hears);
            }
            digital::halt();
        }
        false
    }

    /// The signal in dBm: the chip's reading with a correction for each band, from Kestrel, and for the plain chip from egzumer's UV-K5 firmware.
    pub fn dbm(&mut self, syst: &mut SYST) -> i16 {
        const BANDS: [(u16, i8, i8); 7] = [(108, -15, -15), (137, -16, -25), (174, -10, -20), (350, -4, -4), (400, -7, -7), (470, -6, -6), (u16::MAX, -1, -1)];
        let mhz = (self.tuning.hears / 1_000_000) as u16;
        let fix = BANDS.iter().find(|b| mhz < b.0).map_or(0, |b| if self.chip.plain() { b.2 } else { b.1 });
        // During a digital voice the chip can't be asked, but it has been.
        let raw = if digital::runs() { digital::strength() } else { self.chip.get_rssi(syst) };
        (raw & 0x01FF) as i16 / 2 + fix as i16 - 160
    }

    /// The same for the meter, and the filter follows whoever is in the speaker.
    pub fn meter(&mut self, syst: &mut SYST) -> i16 {
        if self.speaks() && !digital::runs() {
            self.chip.fits(syst);
        }
        self.dbm(syst)
    }

    /// Is this a radio chip that Beowulf knows? No other one gets to transmit.
    pub fn known(&self) -> bool {
        self.chip.known()
    }

    /// How loud the microphone is, 0 to 255. Speech reads some 50 to 180 (from Kestrel's voice switch). Only while the speaker is off: it would hear that.
    pub fn microphone(&mut self) -> u8 {
        (self.adc.read_channel(MICROPHONE) >> 4) as u8
    }

    pub fn register(&mut self, syst: &mut SYST, r: u8) -> u16 {
        self.chip.read_reg(syst, r)
    }

    /// For a computer that tries something while the chip is at work.
    #[cfg(feature = "lab")]
    pub fn put(&mut self, syst: &mut SYST, r: u8, v: u16) {
        self.chip.tell(syst, &[[r, (v >> 8) as u8, v as u8]]);
    }

    pub fn battery(&mut self) -> u16 {
        self.adc.read_channel(BATTERY)
    }

    /// The talk button: Some when it has just gone down or up. Not while bytes come in on its wire.
    pub fn button(&mut self, bytes: bool) -> Option<bool> {
        self.button.sample(board::read_ptt(self.gpioa) && !bytes)
    }

    /// A voice belongs in the speaker. A look at the weather station stays silent until it's certain that this is its alarm.
    fn speaks(&self) -> bool {
        self.voice && self.tuning.tone != Tone::Ctcss(codes::ALARM)
    }

    fn speaker(&mut self, on: bool) {
        let on = on || self.fades > 0;
        #[cfg(feature = "lab")]
        let on = on && crate::lab::loud();
        board::set_speaker_switch(self.gpiob, on);
    }
}
