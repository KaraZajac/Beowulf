//! The radio chip. There are two kinds of it in radios that look the same, and the chip says which one it is:
//!
//! - **FD6818B**, a BK4829 by its registers, on boards that say `5RHNRFB`. Values and order of steps are from UV-5RM-Kestrel's driver (GPL-3.0), which runs on
//!   real radios.
//! - **FD6818**, a BK4819 by its registers, on boards that say `5RHNRF`: called the plain one here. Its values are the ones Baofeng's own firmware for that
//!   board writes (versions 0.13 and 0.14, run in the emulator: `emu/factory.py`). N8-Baofeng-K5Plus (GPL-3.0) uses them too, on real radios.
//!
//! There's one door to the transmitter: `transmit` is the only place that writes "transmitter on", and it takes a `Permit`.

use crate::digital;
use crate::hal::delay;
use beowulf_core::codes::{self, Tone};
use beowulf_core::rules::{Permit, Power};
use beowulf_core::ui::Tuning;
use cortex_m::peripheral::SYST;

const REG_FREQ_LO: u8 = 0x38;
const REG_FREQ_HI: u8 = 0x39;
pub const REG_STATE: u8 = 0x30; // REG_03H in datasheet
pub const REG_BANDWIDTH: u8 = 0x43;

/// REG 0x30 is the master block-enable word (datasheet prints it as
/// "REG_03H", but the bit layout matches these values bit-for-bit):
///
/// | bit     | field                                        |
/// |---------|----------------------------------------------|
/// | [15]    | vco_cal_en                                   |
/// | [14]    | pabias_en (voltage itself is REG_PA_BIAS)    |
/// | [13:10] | rxlink_en (LNA, MIXER, FILTER, ADC)          |
/// | [9]     | afout_en — 1 = enable AFOUT DAC              |
/// | [8:4]   | pll_en                                       |
/// | [3]     | padrv_en                                     |
/// | [2]     | micin_en — 1 = enable MICIN ADC              |
/// | [1]     | txon                                         |
/// | [0]     | rxon                                         |
const STATE_RX_ON: u16 = 0xBFF1; // 1 0 1111 1 11111 0001
pub const STATE_TX_ON: u16 = 0xC1FE; // 1 1 0000 0 11111 1110
/// The transmitter with the oscillators instead of the microphone, and with a sound output, so whoever dials hears it.
pub const STATE_TX_TONE: u16 = 0xC3FA; // 1 1 0000 1 11111 1010

const BANDWIDTH_WIDE: u16 = 0x3028;
const BANDWIDTH_NARROW: u16 = 0x4048;
/// Between the two, for a wide station with noise around it: 3.7 kHz to each side, and not 6.5. The plain chip changes over to a narrower filter by itself, but only by how strong somebody is, below -91 dBm by its
/// own count. Whoever is stronger, but only 4 to 8 dB above the noise, crackles with the wide one all the time, and with this one hardly ever (docs/HARDWARE.md).
const PLAIN_MEDIUM: u16 = 0x1028;
/// From so much noise on (`REG_NOISE`) the wide one isn't good enough any more, and below so much it is again. A loud voice reads up to 28 with the wide one and 16 with the other, and its pauses 17 and 8.
const NOISY: [u16; 2] = [32, 11];
/// The BK4829's stock AM preset (as other firmwares on it use): RF filter
/// 3.5 kHz, 3.0 kHz on weak signals, +6 dB after the demodulator. The FM
/// wide filter (7 kHz) let in noise around AM's 3 kHz audio.
const BANDWIDTH_AM: u16 = 0x345C;

const REG_SOFT_RESET: u8 = 0x00;
const REG_POWER: u8 = 0x37;
const REG_RXAGC_1: u8 = 0x13;
const REG_RXAGC_2: u8 = 0x12;
const REG_RXAGC_3: u8 = 0x11;
const REG_RXAGC_4: u8 = 0x10;
const REG_RXAGC_5: u8 = 0x14;
const REG_RXAGC_6: u8 = 0x49;

const RXAGC_5_FM: u16 = 0x0210;
const RXAGC_6_FM: u16 = 0x2AB2;
const PLAIN_AGC_5_FM: u16 = 0x0019;
const PLAIN_AGC_6_FM: u16 = 0x2A38;
// AM: the AGC acts earlier and may take the gain one step lower, so strong
// AM (airband) doesn't overload and distort; values from an airband
// scanner on this chip (Apache-2.0), and from egzumer's UV-K5 firmware for the plain one.
const RXAGC_5_AM: u16 = 0x0000;
const RXAGC_6_AM: u16 = (50 << 7) | 32;
const REG_RSSI_TABLE_LO: u8 = 0x7B;
/// PA bias output voltage: [3:0] pabias_out, 0000=1.3V .. 1111=2.8V.
const REG_PA_BIAS: u8 = 0x19;
const REG_DEVIATION: u8 = 0x40;
const REG_MIC_SENS: u8 = 0x7D;
const REG_VOLUME: u8 = 0x48;
const REG_PLL_VCO_BIAS: u8 = 0x1F;
const REG_FIXED_3E: u8 = 0x3E;
const REG_ANTI_SPUR: u8 = 0x77;
const REG_OOB_NOISE: u8 = 0x4F;
/// The squelch, too: bits 13 to 11 are how long it waits before it opens, 10 and 9 before it closes, 7 to 0 how many glitches it takes for a voice. With the chip's own
/// 5 and 3 a real FD6818 took up to a second to open, so a scan went past everybody. With 0 and 3 it takes 45 ms and stays open; with 0 and 0 it flutters (2026-12-27).
const REG_SQL_DELAY: u8 = 0x4E;
const SQL_QUICK: u16 = 0x4700;
/// What it measures: how much noise there is beside the signal, and glitches. Noise alone reads 52 to 80 and 15 to 140, however strong it is, a station 16 to 43 and 0
/// to 3, from 12 ms after tuning on.
const REG_NOISE: u8 = 0x65;
const REG_GLITCH: u8 = 0x63;
const REG_DISTORTION: u8 = 0x26;
const REG_RSSI: u8 = 0x67;

const REG_2A: u8 = 0x2A;
const REG_SCRAMBLE: u8 = 0x31;
const REG_CTCSS: u8 = 0x51;
/// "CTCSS0" tone bank (the one actually transmitted/decoded); [13]=1
/// selects a second bank always held at the fixed 55.1Hz tail-elimination
const REG_SUBAUDIO_FREQ: u8 = 0x07;
const REG_SUBAUDIO_THRESH: u8 = 0x52;
/// What the tone detector has found: a CTCSS count, or a digital code in two halves of 12 bits. Bit 15: nothing yet.
const REG_CTS_RAW: u8 = 0x68;
const REG_DCS_HI: u8 = 0x69;
const REG_DCS_LO: u8 = 0x6A;
/// The frequency counter: bit 0 starts it, bits 14 and 15 say how long it counts (0.2 s). The result is in units of 10 Hz, 27 bits in two
/// registers; bit 15 of the upper one: not ready.
const REG_FREQ_SCAN_CTRL: u8 = 0x32;
const FREQ_SCAN_BASE: u16 = 0x0244;
const REG_FREQ_SCAN_HI: u8 = 0x0D;
const REG_FREQ_SCAN_LO: u8 = 0x0E;
/// REG_52 for a CTCSS tone, by its range as stock Baofeng firmware sets it
/// on the FD6818B: up to 70 Hz (and the 55 Hz tail with no tone),
/// to 100 Hz, under 200 Hz, then the rest.
fn subaudio_thresh(tenths_hz: u16) -> u16 {
    match tenths_hz {
        0..=700 => 0x0049,
        701..=1000 => 0x014A,
        1001..=1999 => 0x01CC,
        _ => 0x028F,
    }
}
/// REG 0x78: RSSI-based squelch threshold, 0.5dB/step.
/// [15:8] rssi_sq_th_in (squelch opens), [7:0] rssi_sq_th_out (squelch closes).
const REG_SQUELCH: u8 = 0x78;
const REG_STATUS: u8 = 0x0C;
const STATUS_SQ_OPEN: u16 = 0x0002;
const STATUS_SUBAUDIO_MATCH: u16 = 0x0400;
const STATUS_TAIL_DETECTED: u16 = 0x0800;
const STATUS_DCS_MATCH_NORMAL: u16 = 0x4000;
const STATUS_DCS_MATCH_INVERTED: u16 = 0x8000;

/// REG 0x08: the encoded 23-bit DCS/CDCSS bitstream, written as two 12-bit
/// halves (low half first, high half with bit15 set as a "this is the high
/// half" flag).
const REG_DCS_DATA: u8 = 0x08;
/// Standard DCS/CDCSS Golay(23,12) FEC generator constant
const DCS_GOLAY_POLY: u16 = 0x0C75;
/// `REG_SUBAUDIO_FREQ` value for the DCS/CDCSS bitstream's fixed 134.4 bit/s
/// clock: same frequency-word formula as a CTCSS tone (`tenths_hz *
/// 206489/100000`) evaluated at 134.4Hz, i.e. the digital-squelch baud rate
/// riding on the same register bank as the analog tone would.
const DCS_BAUD_WORD: u16 = 0x0AD7;

const SUBAUDIO_TAIL_WORD: u16 = 0x01CD | 0x2000;
/// REG 0x07 **bank0** (bit13=0), same 55.1Hz tone as the bank1 constant
/// above but written to the other bank: `send_tail()` briefly overwrites
/// whatever the channel's own CTCSS tone was with this, rather than
/// running a second tone alongside it.
const SEND_TAIL_WORD: u16 = 0x0471;

#[derive(Clone, Copy)]
pub struct SquelchCal {
    /// RSSI threshold to open, indexed by squelch level 0..9 (0 = always
    /// open). REG 0x78 units, 0.5dB/step.
    pub th_in: [u8; 10],
    pub th_out: [u8; 10],
    pub off_u400: [u8; 16],
    pub off_u350: [u8; 16],
    pub off_v136: [u8; 16],
    pub off_v200: [u8; 16],
    /// REG_4F noise threshold by band class (>= 400 MHz, other, 200-300,
    /// 300-400 MHz) and the hysteresis taken off it for the close value.
    pub noise: [u8; 4],
    pub noise_hyst: u8,
}

#[derive(Clone, Copy)]
enum SqlBand {
    U400,
    U350,
    V136,
    V200,
}

impl SquelchCal {
    pub const DEFAULT: SquelchCal = SquelchCal {
        th_in: [0, 89, 91, 93, 95, 97, 99, 102, 105, 107],
        th_out: [0, 87, 89, 91, 93, 95, 97, 99, 102, 105],
        off_u400: [4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 0, 0, 0],
        off_u350: [0; 16],
        off_v136: [4, 4, 4, 4, 4, 4, 4, 4, 2, 2, 0, 0, 0, 0, 0, 0],
        off_v200: [0; 16],
        // Stock's compiled-in noise thresholds (>= 400 MHz, other, 200-300,
        // 300-400) for a sector whose values don't check out, as on this
        // radio. The old fixed 0x2F was looser: on UHF indoors the RSSI sits
        // over the open threshold and only the noise test shuts the squelch.
        noise: [0x2A, 0x2B, 0x38, 0x32],
        noise_hyst: 2,
    };

    /// Takes the calibrated noise thresholds only when they look programmed:
    /// every value in a plausible range, or the defaults stay.
    pub fn set_noise(&mut self, raw: [u8; 5]) {
        let ok = raw[..4].iter().all(|&n| (0x10..=0x60).contains(&(n & 0x7F)))
            && raw[4] <= 8;
        if ok {
            for i in 0..4 {
                self.noise[i] = raw[i] & 0x7F;
            }
            self.noise_hyst = raw[4];
        }
    }

    /// REG_4F for `freq_hz`, as stock computes it: open threshold in the high
    /// byte, close (open less the hysteresis) in the low byte.
    fn noise_reg(&self, freq_hz: u32) -> u16 {
        let class = if freq_hz >= 400_000_000 {
            0
        } else if freq_hz >= 300_000_000 {
            3
        } else if freq_hz >= 200_000_000 {
            2
        } else {
            1
        };
        let n = self.noise[class];
        (n as u16) << 8 | n.saturating_sub(self.noise_hyst) as u16
    }
}

/// REG 0x33: chip-internal GPIO. bits[15:8] = output-enable-bar (active
/// low, per bit), bits[7:0] = output value (per bit).
///
/// The stock routine is `front_end(band, mode)` with three modes, and each
/// mode touches *only one* of two independent 2-way switches:
///
/// | mode | switch driven      | low bands (<300MHz) | high bands (>=300MHz) |
/// |------|--------------------|---------------------|-----------------------|
/// | 0    | both, all released | -                   | -                     |
/// | 1 RX | GPIO5 / GPIO6      | GPIO5=1, GPIO6=0    | GPIO6=1, GPIO5=0      |
/// | 2 TX | GPIO3 / GPIO4      | GPIO3=1, GPIO4=0    | GPIO4=1, GPIO3=0      |
///
/// So GPIO5/GPIO6 is the **RX** band switch and GPIO3/GPIO4 is the **TX**
/// band switch
///
/// The band grouping is `front_end`'s own caller-side classifier
/// (`0x8006568`): `<200MHz` = 0, `200-300` = 2, `300-400` = 3, `>=400` = 1,
/// and the routine groups {0,2} against {1,3} -- i.e. a plain split at
/// 300MHz, which is exactly what `device::radio::Band::from_freq_hz` already
/// does, so `Band` maps onto this table directly.
const REG_GPIO: u8 = 0x33;
const GPIO3: u16 = 0x08; // TX switch, low bands (<300MHz)
const GPIO4: u16 = 0x10; // TX switch, high bands (>=300MHz)
const GPIO5: u16 = 0x20; // RX switch, low bands (<300MHz)
const GPIO6: u16 = 0x40; // RX switch, high bands (>=300MHz)

/// REG 0x36: PA enable/gain register. REG_28H in Datasheet.
///
/// | bits  | field                                                     |
/// |-------|-----------------------------------------------------------|
/// | [15:8]| APC target (calibrated per-radio/per-band, from flash)    |
/// | [7]   | PACTL output enable, 1 = on                               |
/// | [6]   | reserved                                                  |
/// | [5:3] | `padrv_gain`, 111 = max .. 000 = min (BK4819 numbering)   |
/// | [2:0] | `pa_gain_vreg`, 111 = max .. 000 = min (BK4819 numbering) |
///
/// The low byte here is BK4829's own fixed gain word: not varied by power
/// level, only by band. The real per-radio/per-band level control is the APC
/// target in the top byte, read from the SPI-flash TX power tables
/// (0xF000-0xF0A0).
///
/// On this board they measure at the rated 8, 5 and 2 W across the three power levels (Kestrel).
const REG_PA: u8 = 0x36;
/// PACTL disabled, gain forced to the UHF word (don't-care while gated
/// off).
const PA_OFF_VALUE: u16 = 0x0022;
/// PACTL on (bit7) + BK4829's UHF driver gain (bit[5:0] = 0x22).
const PA_GAIN_UHF: u16 = 0x00A2;
/// PACTL on (bit7) + BK4829's VHF driver gain (bit[5:0] = 0x08).
const PA_GAIN_VHF: u16 = 0x0088;
/// On the plain chip's board the drive goes by the power, and the factory measured its tables with that: all of it, or less on low, and still less in a part
/// of the lower band.
const PLAIN_PA_OFF: u16 = 0x007F;
const PLAIN_PA_FULL: u16 = 0x00FF;
const PLAIN_PA_LOW: u16 = 0x00D7;
const PLAIN_PA_LOWER: u16 = 0x00C3;

/// DTMF Goertzel-style coefficient table.
/// Same physical register (0x09) is
/// written 16 times; the coefficient's table index is packed into the top
/// 4 bits of each write and the coefficient itself into the low 12 bits.
const REG_DTMF_COEF: u8 = 0x09;

/// REG 0x72: FSK baud-rate select while in FSK work mode, or the DTMF
/// tone-2 frequency word while in DTMF work mode, same physical register,
/// meaning depends on which mode `REG_WORK_MODE` currently selects.
const REG_FSK_BAUD: u8 = 0x72;
const REG_FSK_5C: u8 = 0x5C;
const REG_FSK_5D: u8 = 0x5D;
const FSK_BAUD_1200: u16 = 0x3065; // <<1 for 2400
const FSK_5C_VALUE: u16 = 0x5665;
/// `(FSK_LEN * 2 - 1) << 8`, FSK_LEN = 8
const FSK_5D_VALUE: u16 = 0x0F00; // 0d15<<8 =0b0000_1111 << 8 = 0x0F00

/// REG 0x3F: baseband work-mode select (which special demod/mod block is
/// active). `REG_STATUS` (0x0C) bit0 is the shared "new data ready"
/// interrupt flag for whichever of these is currently selected.
const REG_WORK_MODE: u8 = 0x3F;
const WORK_MODE_DTMF: u16 = 0x0800;
const REG_DTMF_ENABLE: u8 = 0x24;
const DTMF_ENABLE_BASE: u16 = 0x807F;
const DTMF_THRESHOLD: u16 = 130; // higher to ensure acc.
const REG_AF_TX_3K: u8 = 0x74;
const REG_AF_TX_300_D1: u8 = 0x44;
const REG_AF_TX_300_D2: u8 = 0x45;
const REG_AF_RX_3K: u8 = 0x75;
const REG_AF_RX_300_D1: u8 = 0x54;
const REG_AF_RX_300_D2: u8 = 0x55;

/// REG 0x2B: AF filter enables. RX path lives in the high bits, TX path in
/// the low bits; every bit is "1 = disable that filter":
///
/// | bit | filter                  |
/// |-----|-------------------------|
/// | 10  | AF Rx 300 Hz high-pass  |
/// |  9  | AF Rx 3 kHz low-pass    |
/// |  8  | AF Rx de-emphasis       |
/// |  2  | AF Tx 300 Hz high-pass  |
/// |  1  | AF Tx LPF1              |
/// |  0  | AF Tx pre-emphasis      |
const REG_AF_FILTER: u8 = 0x2B;

/// 0x0000 = stock (all filters + de-emphasis on)
/// 0x0300 = disable Rx de-emphasis + Rx 3kHz LPF
/// 0x0500 = disable Rx de-emphasis + Rx 300Hz HPF
/// 0x0400 = disable Rx 300Hz HPF only
/// FM and USB: all on, as other firmwares on this chip receive. The
/// 0x0300 this had before left FM without de-emphasis or the 3 kHz
/// low-pass: harsh, hissy audio.
const AF_FILTER_RX_VALUE: u16 = 0x0000;
/// AM: the 300 Hz high-pass and de-emphasis off, the 3 kHz low-pass on.
const AF_FILTER_DATA_VALUE: u16 = 0x0500;

/// REG 0x47: audio-out routing. Base value 0x6040 ORed with one of the
/// state bitfields below -- confirmed against the *stock* K6/5RH firmware's
/// own `Rfic_SetAfout()` (`src/Driver/DevFD6818.c`), same base, same state
/// table. `REG_VOLUME` (0x48) is switched alongside it.
pub const REG_AF_OUT: u8 = 0x47;
const AF_OUT_BASE: u16 = 0x6040;
const AF_STATE_MUTE: u16 = 0x0000;
const AF_STATE_RX_AUDIO: u16 = 0x0100;
const AF_STATE_BEEP: u16 = 0x0300;
/// Aircraft on the plain chip: another way out of it, with a volume of its own.
const PLAIN_AF_AM: u16 = 0x0700;
const PLAIN_AM_VOLUME: u16 = 0xB3AA;
/// Beep tone volume is independent of the calibrated wideband/narrowband
/// levels: fixed digital gain 10, analog gain 2.
const AF_OUT_BEEP_VOLUME: u16 = 0xB800 | (10 << 4) | 2;
pub const REG_IF_SEL: u8 = 0x3D;
const IF_SEL_8K46: u16 = 0x2AAB;

pub const REG_AFC_DISABLE: u8 = 0x73;
pub const AFC_DISABLE_BIT: u16 = 0x0010;

/// REG 0x71: single-tone oscillator frequency (shared by the UI key-beep,
/// the 1750Hz repeater tone, and the roger beep).
/// REG 0x70: its gain/enable.
pub const REG_TONE_FREQ: u8 = 0x71;
pub const REG_TONE_GAIN: u8 = 0x70;
const TONE_GAIN_MASK: u16 = 0x70FF;
/// Fixed tone gain (60) plus the enable bit; only bits outside the mask
/// above are forced, the rest of whatever REG 0x70 already held survives.
const TONE_GAIN_ON_BITS: u16 = 0x8000 | (60 << 8);

/// Both oscillators at once, as strong as Baofeng's own source for a sister of this radio sends touch tones.
const TOUCH_GAIN: u16 = 0xE0E0;

/// A tone in place of the microphone, as loud as one of the two in a touch tone: for Morse, and for our own beeps.
pub const MORSE_GAIN: u16 = 0xE000;

/// REG_STATE for a tone on the speaker: the oscillator and the audio output, nothing of the transmitter.
const STATE_TONE: u16 = 0x0302;

/// What the audio output carries.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Mute,
    Voice,
    Beep,
}

/// 26 MHz xtal calibration table
/// The index is derived from the XTAL_ADJUST byte in spi flash
/// Entry 8 corresponds to the nominal frequency (no correction)
const XTAL_ADJUST_TABLE: [u32; 17] = [
    40, 35, 30, 25, 20, 15, 10, 5, 0, 5, 10, 15, 20, 25, 30, 35, 40,
];
const XTAL_ADJUST_ZERO_POINT: u8 = 8;

/// BK4829's init-time REG_37 words. Both bit15+bit4 set relative to
/// BK4819's `0x1D0F`/`0x1F0F`.
const POWER_UP_VALUE: u16 = 0x9D1F;
const POWER_RX_VALUE: u16 = 0x9F1F;
/// Asleep: the signal processor and all supplies off, the registers kept. Beken says 0.03 mA then, and 49 mA while it listens (Kestrel).
const POWER_SLEEP_VALUE: u16 = 0x1D00;
/// The supplies take a moment to go and to come back, in milliseconds. Without it there's a click in the speaker (Kestrel).
const DOZE: u32 = 1;
const WAKE: u32 = 2;
const DEVIATION_VALUE: u16 = 0x3516;
/// Low 7 bits at 127: the loudest and clearest of the levels compared by ear
/// on a real radio. They don't act as a simple volume: 63 was quieter than 40.
const MIC_SENS_VALUE: u16 = 0xE97F;
/// The plain chip takes what the factory measured, in the lowest bits.
const PLAIN_MIC_SENS: u16 = 0xE940;
const PLAIN_DEVIATION: u16 = 0x04E0;
const PLAIN_POWER_UP: u16 = 0x1D0F;
const PLAIN_POWER_RX: u16 = 0x1F0F;

/// What the two kinds say when they're asked.
const FD6818B: u16 = 0x4829;
const FD6818: u16 = 0x4819;
const DAC_GAIN: u16 = 15;

/// The antenna's two paths part at 300 MHz. From 840 MHz on, where the radio only listens, the lower one is the better way in: everything's some 25 dB stronger there, and stands out by up to 5 dB more (measured on a
/// real radio, 2026-12-30).
fn is_uhf(hz: u32) -> bool {
    hz.wrapping_sub(300_000_000) < 540_000_000
}

/// The plain chip's automatic frequency control. It only follows an ordinary voice that's in the speaker, quickly, and by 3 kHz at the most: somebody whose radio is 2 kHz beside the channel would crackle between
/// two words, the more the weaker they are. While nobody is there it stays in the middle, where a digital voice begins. Baofeng leaves the chip's own setting, `4682`, which takes 20 seconds for that, and then it can go
/// as far as the next channel (measured on a real radio, docs/HARDWARE.md).
const PLAIN_STAYS: u16 = 0x4691;
const PLAIN_FOLLOWS: u16 = 0x5E81;
/// What the plain chip is told at the start, as Baofeng does it. Left out: the filters that listen for dialing tones, which nobody here needs. Its own idea: the
/// automatic frequency control is off (REG_73) until somebody talks.
static PLAIN_START: [[u8; 3]; 27] = [
    set(REG_PA, PLAIN_PA_OFF),
    set(REG_RXAGC_1, 0x03BE),
    set(REG_RXAGC_2, 0x037B),
    set(REG_RXAGC_3, 0x027B),
    set(REG_RXAGC_4, 0x007A),
    set(REG_RXAGC_5, PLAIN_AGC_5_FM),
    set(REG_RXAGC_6, PLAIN_AGC_6_FM),
    set(REG_RSSI_TABLE_LO, 0x8420),
    set(REG_PA_BIAS, 0x1041),
    set(REG_2A, 0x4F18),
    set(0x21, 0x06D8),
    set(REG_FSK_BAUD, FSK_BAUD_1200),
    set(REG_FSK_5C, FSK_5C_VALUE),
    set(REG_FSK_5D, FSK_5D_VALUE),
    // How a voice sounds that's sent: as in V0.22, the firmware these radios come with. V0.14 has FA02, 8F88 and 3201.
    set(REG_AF_TX_3K, 0xFEF0),
    set(REG_AF_TX_300_D1, 0x935A),
    set(REG_AF_TX_300_D2, 0x2EFF),
    set(REG_PLL_VCO_BIAS, 0x5454),
    set(REG_FIXED_3E, 0xA037),
    set(REG_ANTI_SPUR, 0x88EF),
    set(REG_OOB_NOISE, 0x3732),
    set(REG_SQL_DELAY, SQL_QUICK | 8),
    set(REG_DISTORTION, 0x13A0),
    set(REG_AFC_DISABLE, PLAIN_STAYS),
    // By itself the chip turns down whatever is softer than 57 dB, by up to 23, anew every 40 ms. That's where the noise behind somebody's voice is, so it sputtered between two words. This is without that.
    set(0x28, 0x6B00),
    set(REG_SUBAUDIO_THRESH, 0x0292),
    set(0x50, 0x3B18), // the way from the microphone to the transmitter
];

/// What the FD6818B is told at the start, in this order, from Kestrel.
static START: [[u8; 3]; 53] = [
    set(REG_POWER, POWER_UP_VALUE),
    set(REG_PA, PA_OFF_VALUE), // the output stage stays off
    set(REG_RXAGC_1, 0x03DF),
    set(REG_RXAGC_2, 0x03DB),
    set(REG_RXAGC_3, 0x033A),
    set(REG_RXAGC_4, 0x0318),
    set(REG_RXAGC_5, RXAGC_5_FM),
    set(REG_RXAGC_6, RXAGC_6_FM),
    set(REG_RSSI_TABLE_LO, 0x73DC),
    set(REG_PA_BIAS, 0x1041), // about 1.4 V
    set(REG_2A, 0x6600),
    set(REG_DTMF_COEF, 0x006F),  // the filters that listen for dialing tones
    set(REG_DTMF_COEF, 0x106B),
    set(REG_DTMF_COEF, 0x2067),
    set(REG_DTMF_COEF, 0x3062),
    set(REG_DTMF_COEF, 0x4050),
    set(REG_DTMF_COEF, 0x5047),
    set(REG_DTMF_COEF, 0x603A),
    set(REG_DTMF_COEF, 0x702C),
    set(REG_DTMF_COEF, 0x8041),
    set(REG_DTMF_COEF, 0x9037),
    set(REG_DTMF_COEF, 0xA025),
    set(REG_DTMF_COEF, 0xB017),
    set(REG_DTMF_COEF, 0xC0E4),
    set(REG_DTMF_COEF, 0xD0CB),
    set(REG_DTMF_COEF, 0xE0B5),
    set(REG_DTMF_COEF, 0xF09F),
    set(REG_FSK_BAUD, FSK_BAUD_1200),
    set(REG_FSK_5C, FSK_5C_VALUE),
    set(REG_FSK_5D, FSK_5D_VALUE),
    set(REG_DEVIATION, DEVIATION_VALUE),
    set(REG_MIC_SENS, MIC_SENS_VALUE),
    set(REG_VOLUME, 0x33A8),
    set(REG_PLL_VCO_BIAS, 0xC65A),
    set(REG_FIXED_3E, 0x94C6),
    set(REG_ANTI_SPUR, 0x88EF),
    set(REG_OOB_NOISE, 0x2F2E), // not verified for this chip (Kestrel)
    set(REG_DISTORTION, 0x13A0), // not verified for this chip (Kestrel)
    set(REG_AFC_DISABLE, 0x4691),
    set(0x1C, 0x07C0),
    set(0x1D, 0xE555),
    set(0x1E, 0x4C58),
    set(0x28, 0x0B40),
    set(0x29, 0xAA00),
    set(0x2C, 0x1822),
    set(0x2F, 0x9890),
    set(0x53, 0x2028),
    set(0x7E, 0x303E),
    set(0x46, 0x600A),
    set(0x4A, 0x5430),
    set(REG_SUBAUDIO_FREQ, 0x61CE),
    set(REG_GPIO, 0x9000),
    set(REG_WORK_MODE, 0x0000),
];
/// Which crystal the chip has: 26 MHz, and what makes it believe in half of that.
const REG_CRYSTAL: u8 = 0x3C;
const CRYSTAL: u16 = 0x4F88;
const CRYSTAL_HALF: u16 = 0x4F08;
/// What it goes back to: its own speed, and its own limit for the crackling that shuts the squelch. Nothing else ever touches that one, so nobody else would put it back (read on a real radio after it was
/// turned on). With the limit at nothing the squelch never opens.
static USUAL: [[u8; 3]; 2] = [set(REG_CRYSTAL, CRYSTAL), set(0x4D, 0xA020)];
/// So much lower it listens then, on every band.
const LOWER: u32 = 8_700;
/// The modem's flags, one of them, and its words.
const REG_CALLED: u8 = 0x02;
const WORDS_WAIT: u16 = 1 << 12;
const REG_WORD: u8 = 0x5F;
/// 4,800 symbols a second, the beginning of every P25 frame, and a call for every word behind it.
static WATCH: [[u8; 3]; 14] = [
    set(0x59, 0), set(0x58, 0), set(REG_TONE_GAIN, 0x00E0), set(0x72, 49_557), set(0x5A, 0x04CF), set(0x5B, 0x04CF), set(0x5C, 0x5625), set(0x5D, 0x0700), set(0x5E, 0x3201), set(REG_WORK_MODE, 0x3002), set(0x58, 0x00C9),
    set(0x59, 0x4000), set(REG_CALLED, 0), set(0x59, 0x1000),
];
/// Where in there it begins to look for the next one.
const AGAIN: usize = 11;
/// The same for Phase 2 (`p25::two`): 6,000 symbols a second, and the first sixteen of the twenty that begin six of its twelve slots. Behind them come four that are always below the middle (`begins`).
#[cfg(feature = "two")]
static WATCH_TWO: [[u8; 3]; 14] = [
    set(0x59, 0), set(0x58, 0), set(REG_TONE_GAIN, 0x00E0), set(0x72, 61_947), set(0x5A, 0x121D), set(0x5B, 0x121D), set(0x5C, 0x5625), set(0x5D, 0x0700), set(0x5E, 0x3201), set(REG_WORK_MODE, 0x3002), set(0x58, 0x00C9),
    set(0x59, 0x4000), set(REG_CALLED, 0), set(0x59, 0x1000),
];
/// As fast as the modem gets, a call for every byte, packets as long as they can be. The squelch shut, and the narrowest filter. Before a packet, the chip looks for sixteen bits that it knows, and it begins that
/// with nothing but zeros. So with fifteen zeros and a one it's always there at once (docs/HARDWARE.md).
static HURRY: [[u8; 3]; 16] = [
    set(0x59, 0), set(0x58, 0), set(REG_TONE_GAIN, 0x00E0), set(0x72, 0xFFFF), set(0x5A, 0x0001), set(0x5B, 0x0001), set(0x5C, 0x5627), set(0x5E, 0x3201), set(REG_WORK_MODE, 0x3002), set(REG_CALLED, 0),
    set(0x4F, 0), set(0x4E, 0x4700), set(0x4D, 0xA000), set(REG_BANDWIDTH, 0x0048), set(0x58, 0x00C9), set(0x5D, 0xFFE0),
];
/// The modem off again, for digital voices and for short texts (`src/modem.rs`): nothing calls, nothing is received or sent, and its oscillator is silent. It would be in every voice otherwise.
const MODEM_OFF: [[u8; 3]; 4] = [set(REG_WORK_MODE, 0), set(0x59, 0), set(0x58, 0), set(REG_TONE_GAIN, 0)];

/// A register and its value, in three bytes.
pub const fn set(reg: u8, value: u16) -> [u8; 3] {
    [reg, (value >> 8) as u8, value as u8]
}

pub struct Fd6818 {
    /// What it says it is.
    id: u16,
    xtal_adjust: u8,
    vol_wideband: u8,
    vol_narrowband: u8,
    mic: u8,
    cts_mod_depth: u8,
    dcs_mod_depth: u8,
    /// The bit of REG_STATUS that says the wanted tone is there: CTCSS and the two kinds of DCS each have their own. 0: no tone is wanted.
    pub wanted: u16,
    current_wide: bool,
    /// `PLAIN_MEDIUM` is on.
    medium: bool,
    am: bool,
    /// REG_42 and REG_2A as they were before AM was switched on.
    fm_42_2a: (u16, u16),
    band_uhf: bool,
    squelch_cal: SquelchCal,
    /// It hears nothing, and only `listen` wakes it.
    pub asleep: bool,
    /// The modem is on.
    pub modem: bool,
    /// It is, too, but only to notice digital voices. Phase 2's beginnings, not Phase 1's.
    pub watches: bool,
    #[cfg(feature = "two")]
    two: bool,
    /// It runs twice as fast as it should.
    pub quick: bool,
    /// The way from the receiver to the sound that it had before SSB took it over (`Radio::sideband`), or 0.
    pub usual_way: u16,
}

impl Fd6818 {
    pub fn new() -> Self {
        Fd6818 {
            id: 0,
            xtal_adjust: XTAL_ADJUST_ZERO_POINT,
            vol_wideband: 25,
            vol_narrowband: 25,
            mic: 18,
            cts_mod_depth: 0,
            dcs_mod_depth: 0,
            wanted: 0,
            squelch_cal: SquelchCal::DEFAULT,
            current_wide: true,
            medium: false,
            am: false,
            fm_42_2a: (0, 0),
            band_uhf: true,
            asleep: false,
            modem: false,
            watches: false,
            #[cfg(feature = "two")]
            two: false,
            quick: false,
            usual_way: 0,
        }
    }

    /// xtal calibration byte in flash (0xF210+6)
    pub fn set_xtal_adjust(&mut self, value: u8) {
        self.xtal_adjust = value;
    }

    fn set_gpio_bit(&mut self, syst: &mut SYST, gpiox: u16, high: bool) {
        let mut val = self.read_reg(syst, REG_GPIO);
        val &= !(gpiox << 8); // clear enable-bar: enable this GPIO's output
        if high {
            val |= gpiox;
        } else {
            val &= !gpiox;
        }
        self.write_reg(syst, REG_GPIO, val);
    }

    fn select_band(&mut self, syst: &mut SYST) {
        let uhf = self.band_uhf;
        self.set_gpio_bit(syst, GPIO5, !uhf);
        self.set_gpio_bit(syst, GPIO6, uhf);
    }

    /// Lets go of the antenna switches.
    fn set_tx_band_off(&mut self, syst: &mut SYST) {
        self.set_gpio_bit(syst, GPIO3, false);
        self.set_gpio_bit(syst, GPIO4, false);
        self.set_gpio_bit(syst, GPIO5, false);
        self.set_gpio_bit(syst, GPIO6, false);
    }

    /// The FD6818. Anything but the FD6818B is treated like it, but only the two known ones may transmit.
    pub fn plain(&self) -> bool {
        self.id != FD6818B
    }

    pub fn known(&self) -> bool {
        matches!(self.id, FD6818 | FD6818B)
    }

    /// The first value for the FD6818B, the second for the plain one.
    fn pick(&self, b: u16, plain: u16) -> u16 {
        if self.plain() {
            plain
        } else {
            b
        }
    }

    fn pa_off(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_PA, self.pick(PA_OFF_VALUE, PLAIN_PA_OFF));
    }

    /// Everything off that makes a sound or a wave: the chip's own part of the transmitter, the output stage, and its antenna switch.
    pub fn off(&mut self, syst: &mut SYST) {
        self.sound(syst, Sound::Mute, true);
        self.idle(syst);
        self.pa_off(syst);
        self.set_tx_band_off(syst);
    }

    /// From the factory's block at 0xF210: the microphone, how strong the two kinds of tone are sent, and the volume for wide and for narrow channels. The
    /// first one is for the plain chip only: on the FD6818B it's too quiet (Kestrel).
    pub fn set_audio_calibration(&mut self, mic: u8, cts_mod_depth: u8, dcs_mod_depth: u8, vol_wideband: u8, vol_narrowband: u8) {
        self.mic = mic & 31;
        self.cts_mod_depth = cts_mod_depth;
        self.dcs_mod_depth = dcs_mod_depth;
        self.vol_wideband = vol_wideband;
        self.vol_narrowband = vol_narrowband;
    }

    // --- the two things this chip does ---

    /// Listens, muted at first.
    pub fn listen(&mut self, syst: &mut SYST, t: &Tuning) {
        self.off(syst);
        self.write_reg(syst, REG_POWER, self.pick(POWER_RX_VALUE, PLAIN_POWER_RX));
        if core::mem::take(&mut self.asleep) {
            delay::ms(syst, WAKE);
        }
        self.scramble_off(syst);
        self.set_frequency_hz(syst, t.hears);
        self.set_wide_bandwidth(syst, t.wide);
        self.set_squelch_level(syst, t.hears, t.squelch);
        self.want(syst, t.tone);
        self.apply_modulation(syst, t.am);
        self.band_uhf = is_uhf(t.hears);
        self.select_band(syst);
        self.rx_on(syst);
        self.sound(syst, Sound::Mute, t.wide);
        if !self.plain() {
            self.write_reg(syst, REG_DTMF_ENABLE, DTMF_ENABLE_BASE | (DTMF_THRESHOLD << 7));
            self.write_reg(syst, REG_WORK_MODE, WORK_MODE_DTMF);
        }
    }

    /// Hears nothing, and takes next to no current. Everything's as usual before that, its speed above all: nobody knows whether it hears what it's told while it's asleep.
    pub fn sleep(&mut self, syst: &mut SYST) {
        self.idle(syst);
        delay::ms(syst, DOZE);
        self.write_reg(syst, REG_POWER, POWER_SLEEP_VALUE);
        self.asleep = true;
    }

    /// Transmits what the microphone hears, on what the permit says. `drive` is how much the output stage may draw, from the factory's
    /// table for this very radio.
    pub fn transmit(&mut self, syst: &mut SYST, go: &Permit, drive: u8) {
        self.look(syst);
        self.off(syst);
        self.write_reg(syst, REG_POWER, self.pick(POWER_UP_VALUE, PLAIN_POWER_UP));
        if self.am {
            self.set_am_demod(syst, false);
        }
        self.set_frequency_hz(syst, go.hz());
        self.set_wide_bandwidth(syst, go.wide());
        self.send(syst, go.tone());
        self.scramble_off(syst);
        self.write_reg(syst, REG_MIC_SENS, self.pick(MIC_SENS_VALUE, PLAIN_MIC_SENS | self.mic as u16));
        let prefix = self.state_on_prefix();
        self.write_reg(syst, REG_STATE, prefix);
        self.write_reg(syst, REG_STATE, STATE_TX_ON);
        self.band_uhf = is_uhf(go.hz());
        let gain = match go.power() {
            _ if !self.plain() => if self.band_uhf { PA_GAIN_UHF } else { PA_GAIN_VHF },
            Power::Low if (155_000_000..175_000_000).contains(&go.hz()) => PLAIN_PA_LOWER,
            Power::Low => PLAIN_PA_LOW,
            _ => PLAIN_PA_FULL,
        };
        self.write_reg(syst, REG_PA, (drive as u16) << 8 | gain);
        self.set_gpio_bit(syst, GPIO3, !self.band_uhf);
        self.set_gpio_bit(syst, GPIO4, self.band_uhf);
    }

    /// The tone other radios close their squelch on, so they don't hear the noise after a transmission. On, wait, off.
    pub fn tail(&mut self, syst: &mut SYST, on: bool) {
        if on {
            self.write_reg(syst, REG_CTCSS, 0x9000 | (self.cts_mod_depth & 0x7F) as u16);
            self.write_reg(syst, REG_SUBAUDIO_FREQ, SEND_TAIL_WORD);
        } else {
            self.write_reg(syst, REG_CTCSS, 0x0000);
        }
    }

    /// While transmitting: a touch tone instead of the voice, by its place, or the voice again for 0. The wave stays on the air meanwhile.
    pub fn dial(&mut self, syst: &mut SYST, place: u8) {
        let i = place.wrapping_sub(1) as usize;
        let (mut gain, mut state, mut sound) = (0, STATE_TX_ON, Sound::Mute);
        if place > 0 {
            (gain, state, sound) = (TOUCH_GAIN, STATE_TX_TONE, Sound::Beep);
            self.write_reg(syst, REG_TONE_FREQ, codes::ROWS[i / 4 & 3]);
            self.write_reg(syst, REG_FSK_BAUD, codes::COLUMNS[i & 3]);
        }
        self.write_reg(syst, REG_TONE_GAIN, gain);
        self.write_reg(syst, REG_STATE, state);
        self.sound(syst, sound, true);
    }

    /// A tone on the speaker. The transmitter stays off. `beep_off` goes back to listening.
    pub fn beep(&mut self, syst: &mut SYST, hz: u32) {
        self.idle(syst);
        let gain = self.read_reg(syst, REG_TONE_GAIN);
        self.write_reg(syst, REG_TONE_GAIN, (gain & TONE_GAIN_MASK) | TONE_GAIN_ON_BITS);
        self.write_reg(syst, REG_STATE, STATE_TONE);
        self.sound(syst, Sound::Beep, true);
        self.write_reg(syst, REG_TONE_FREQ, Self::tone_reg_word(hz));
    }

    /// The tone that's on the speaker as loud as the chip can: every one of its gains at the most.
    pub fn shout(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_TONE_GAIN, 0x8000 | 127 << 8);
        self.write_reg(syst, REG_VOLUME, 0xB000 | 63 << 4 | 15);
    }

    pub fn beep_off(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_TONE_FREQ, 0);
        self.write_reg(syst, REG_TONE_GAIN, 0x0000);
        self.rx_on(syst);
        self.scramble_off(syst);
        self.sound(syst, Sound::Mute, self.current_wide);
    }

    /// Is the wanted tone in this status? Yes if none is wanted.
    pub fn tone_in(&self, status: u16) -> bool {
        self.wanted == 0 || status & self.wanted != 0
    }

    // --- tones under the voice ---

    /// REG_51: bit 15 on, bit 13 upside down, bit 12 CTCSS (else DCS), low 7 bits how strong.
    fn dcs(&mut self, syst: &mut SYST, code: u16, inverted: bool) {
        let kind = if inverted { 0xA000 } else { 0x8000 };
        self.write_reg(syst, REG_CTCSS, kind | (self.dcs_mod_depth & 0x7F) as u16);
        self.write_reg(syst, REG_SUBAUDIO_FREQ, DCS_BAUD_WORD);
        self.write_dcs_codeword(syst, code);
    }

    fn ctcss(&mut self, syst: &mut SYST, tenths_hz: u16) {
        // For a weather station's alarm the detector looks at the voice itself (BK4819's register table, as UV-K5 firmware uses it).
        let alarm = if tenths_hz == codes::ALARM { 0x0400 } else { 0 };
        self.write_reg(syst, REG_CTCSS, 0x9000 | alarm | (self.cts_mod_depth & 0x7F) as u16);
        self.write_reg(syst, REG_SUBAUDIO_FREQ, Self::subaudio_reg_word(tenths_hz) & 0x1FFF);
        self.write_reg(syst, REG_SUBAUDIO_FREQ, SUBAUDIO_TAIL_WORD);
        if !self.plain() {
            self.write_reg(syst, REG_SUBAUDIO_THRESH, subaudio_thresh(tenths_hz));
        }
    }

    /// The tone sent along with the voice.
    fn send(&mut self, syst: &mut SYST, tone: Tone) {
        match tone {
            Tone::None => self.write_reg(syst, REG_CTCSS, 0x0000),
            Tone::Ctcss(tenths) => self.ctcss(syst, tenths),
            Tone::Dcs(code) => self.dcs(syst, code, false),
            Tone::DcsInverted(code) => self.dcs(syst, code, true),
        }
    }

    /// The tone a voice needs to be heard. Without one the chip still looks for the 55 Hz that end a transmission.
    pub fn want(&mut self, syst: &mut SYST, tone: Tone) {
        self.wanted = match tone {
            Tone::None => 0,
            Tone::Ctcss(_) => STATUS_SUBAUDIO_MATCH,
            Tone::Dcs(_) => STATUS_DCS_MATCH_NORMAL,
            Tone::DcsInverted(_) => STATUS_DCS_MATCH_INVERTED,
        };
        self.send(syst, if tone == Tone::None { Tone::Ctcss(551) } else { tone });
    }

    /// And the voice as wide as it belongs: the plain chip keeps its own four bits above that.
    fn scramble_off(&mut self, syst: &mut SYST) {
        self.set_reg_bit(syst, REG_SCRAMBLE, 0x0002, false);
        if self.plain() {
            let its_own = self.read_reg(syst, REG_DEVIATION) & 0xF000;
            self.write_reg(syst, REG_DEVIATION, its_own | PLAIN_DEVIATION);
        }
    }

    /// What the audio output carries, and how loud.
    pub fn sound(&mut self, syst: &mut SYST, s: Sound, wide: bool) {
        let volume = if wide { self.vol_wideband } else { self.vol_narrowband };
        let volume = 0x8000 | ((volume & 0x3F) as u16) << 4 | DAC_GAIN;
        let (state, volume) = match s {
            Sound::Mute => (AF_STATE_MUTE, volume),
            Sound::Voice if self.am && self.plain() => (PLAIN_AF_AM, PLAIN_AM_VOLUME),
            Sound::Voice => (AF_STATE_RX_AUDIO, volume),
            Sound::Beep => (AF_STATE_BEEP, AF_OUT_BEEP_VOLUME),
        };
        self.write_reg(syst, REG_AF_OUT, AF_OUT_BASE | state);
        self.write_reg(syst, REG_VOLUME, volume);
        if self.plain() {
            let follows = matches!(s, Sound::Voice) && !self.am && self.usual_way == 0;
            self.write_reg(syst, REG_AFC_DISABLE, if follows { PLAIN_FOLLOWS } else { PLAIN_STAYS });
            if !follows {
                // What noise the usual filter lets in is what the squelch goes by.
                self.filter(syst, false);
            }
        }
    }

    fn apply_modulation(&mut self, syst: &mut SYST, am: bool) {
        if !self.plain() {
            self.write_reg(syst, REG_IF_SEL, IF_SEL_8K46);
            self.set_reg_bit(syst, REG_AFC_DISABLE, AFC_DISABLE_BIT, am);
        }
        let (agc5, agc6) = if am { (RXAGC_5_AM, RXAGC_6_AM) } else { (self.pick(RXAGC_5_FM, PLAIN_AGC_5_FM), self.pick(RXAGC_6_FM, PLAIN_AGC_6_FM)) };
        self.write_reg(syst, REG_RXAGC_5, agc5);
        self.write_reg(syst, REG_RXAGC_6, agc6);
        if am != self.am {
            self.set_am_demod(syst, am);
        }
        self.set_wide_bandwidth(syst, self.current_wide);
    }

    // --- finding out about another radio ---

    /// A quick change of frequency while listening, without anything the ears would need. Good enough to measure.
    pub fn glance(&mut self, syst: &mut SYST, hz: u32, wide: bool) {
        self.band_uhf = is_uhf(hz);
        self.select_band(syst);
        self.set_frequency_hz(syst, hz);
        self.set_wide_bandwidth(syst, wide);
        self.rx_on(syst);
    }

    /// Starts counting the frequency of the strongest signal; `false` ends it.
    pub fn count(&mut self, syst: &mut SYST, on: bool) {
        self.write_reg(syst, REG_FREQ_SCAN_CTRL, FREQ_SCAN_BASE);
        if on {
            self.write_reg(syst, REG_FREQ_SCAN_CTRL, FREQ_SCAN_BASE | 1);
        }
    }

    /// A finished count, in hertz, set right by the crystal's error as `set_frequency_hz` does the other way. Then it counts again.
    pub fn counted(&mut self, syst: &mut SYST) -> Option<u32> {
        let high = self.read_reg(syst, REG_FREQ_SCAN_HI);
        if high & 0x8000 != 0 {
            return None;
        }
        let word = ((high & 0x07FF) as u32) << 16 | self.read_reg(syst, REG_FREQ_SCAN_LO) as u32;
        self.count(syst, true);
        Some((2 * word).saturating_sub(self.word_of(word)) * 10)
    }

    /// Listens for any tone instead of one certain tone.
    pub fn hunt_tone(&mut self, syst: &mut SYST) {
        // With filters that find their width themselves, or, as UV-K5 firmware does it on the plain one, without.
        self.write_reg(syst, REG_CTCSS, self.pick(0x0033, 0x0300));
        // At the bit rate of the digital codes, so those are found too.
        self.write_reg(syst, REG_SUBAUDIO_FREQ, DCS_BAUD_WORD);
    }

    /// The tone it has found, if it's one that radios use: its place in `codes::sorted`, or 0.
    #[inline(never)]
    pub fn hunted(&mut self, syst: &mut SYST) -> u16 {
        let high = self.read_reg(syst, REG_DCS_HI);
        // 23 bits that repeat for ever: which one is first is anybody's guess. Nothing but ones or zeros is no code.
        let raw = (((high & 0x0FFF) as u32) << 12 | (self.read_reg(syst, REG_DCS_LO) & 0x0FFF) as u32) & 0x7F_FFFF;
        let count = self.read_reg(syst, REG_CTS_RAW);
        // The counter runs at 20.38 for each hertz (Kestrel), on the plain one at 20.65 (egzumer's UV-K5 firmware). Within 0.9 Hz it's the usual tone.
        let hertz = self.pick(20_380, 20_649) as u32;
        let tenths = (((count & 0x1FFF) as u32 * 10_000 + hertz / 2) / hertz) as u16;
        // From the lowest on: some codes are others' twins, and the lower one is what everybody writes. To the chip a tone looks like a code, too, one that nobody uses (0x555555 at 103.5 Hz, on a real
        // radio on 2026-12-31). So the tone counts if there's no real code.
        let (mut n, mut tone) = (1, 0);
        while n <= 155 {
            match codes::sorted(n) {
                Tone::Dcs(code) if high & 0x8000 == 0 => {
                    let mut w = Self::dcs_encode(code) & 0x7F_FFFF;
                    for _ in 0..23 {
                        w = (w << 1 | w >> 22) & 0x7F_FFFF;
                        if w == raw {
                            return n;
                        }
                    }
                }
                Tone::Ctcss(x) if count & 0x8000 == 0 && x.abs_diff(tenths) < 10 => tone = n,
                _ => {}
            }
            n += 1;
        }
        tone
    }

    // --- numbers for the registers ---

    /// `REG_TONE_FREQ`/`REG_FSK_BAUD`'s frequency-word encoding when used as
    /// the single-tone oscillator or DTMF's dual-tone generator: `hz *
    /// 1032444 / 100000`, `hz` in whole Hz
    pub fn tone_reg_word(hz: u32) -> u16 {
        (hz * 1_032_444 / 100_000) as u16
    }

    /// `REG_SUBAUDIO_FREQ`'s frequency-word encoding for an analog CTCSS
    /// tone or the DCS/CDCSS bitstream's fixed baud clock: `tenths_hz *
    /// 206489 / 100000`.
    fn subaudio_reg_word(tenths_hz: u16) -> u16 {
        ((tenths_hz as u32 * 206_489) / 100_000) as u16
    }

    /// Standard DCS/CDCSS Golay(23,12) forward-error-correction encode.
    /// `code` is the plain-binary DCS tone value (bits 0-8ish, e.g. from
    /// `DCS_TABLE`); bit 11 is the format's fixed "always high" framing bit.
    /// Returns the 23-bit codeword the chip expects on `REG_DCS_DATA`.
    fn dcs_encode(code: u16) -> u32 {
        let source = code | 0x0800;
        let mut remainder: u16 = 0;
        let mut bit: u16 = 1;
        for _ in 0..12 {
            let source_bit = source & bit != 0;
            let remainder_bit = remainder & 0x0002 != 0;
            let feedback = if source_bit == remainder_bit {
                0
            } else {
                DCS_GOLAY_POLY
            };
            bit <<= 1;
            remainder >>= 1;
            remainder ^= feedback;
        }
        (source as u32) | ((remainder as u32) << 11)
    }

    fn write_dcs_codeword(&mut self, syst: &mut SYST, code: u16) {
        let word = Self::dcs_encode(code);
        self.write_reg(syst, REG_DCS_DATA, (word & 0x0FFF) as u16);
        self.write_reg(
            syst,
            REG_DCS_DATA,
            (((word >> 12) & 0x0FFF) as u16) | 0x8000,
        );
    }

    /// The BK4829's own AM demodulator, as stock firmwares
    /// on this chip switch it: REG_31 bit 0, REG_42 0x6F5C, REG_2A 0x7434 and
    /// the RX high-pass / de-emphasis off (REG_2B, see `write_af_filter`). The
    /// audio route stays the FM one. The FM values are put back as they were.
    fn set_am_demod(&mut self, syst: &mut SYST, on: bool) {
        self.am = on;
        if self.plain() {
            // There it's a matter of the way out: `sound`.
            return;
        }
        if on {
            self.fm_42_2a = (self.read_reg(syst, 0x42), self.read_reg(syst, REG_2A));
            self.write_reg(syst, 0x42, 0x6F5C);
            self.write_reg(syst, REG_2A, 0x7434);
        } else {
            self.write_reg(syst, 0x42, self.fm_42_2a.0);
            self.write_reg(syst, REG_2A, self.fm_42_2a.1);
        }
        self.set_reg_bit(syst, REG_SCRAMBLE, 0x0001, on);
        self.write_af_filter(syst);
    }

    /// Is that a voice, or only strong noise? Known 20 ms after tuning.
    #[inline(always)]
    pub fn clean(&mut self, syst: &mut SYST) -> bool {
        !self.plain() || self.read_reg(syst, REG_NOISE) & 0x7F < 50 && self.read_reg(syst, REG_GLITCH) & 0xFF < 10
    }

    /// REG_STATUS, read once per squelch poll: the tail, squelch, tone and
    /// DTMF bits all come from this one read (each bus transaction is heard
    /// faintly while the speaker is on).
    pub fn status(&mut self, syst: &mut SYST) -> u16 {
        self.read_reg(syst, REG_STATUS)
    }

    pub fn tail_in(status: u16) -> bool {
        status & STATUS_TAIL_DETECTED != 0
    }

    pub fn sq_open_in(status: u16) -> bool {
        status & STATUS_SQ_OPEN != 0
    }

    pub fn set_squelch_cal(&mut self, cal: SquelchCal) {
        self.squelch_cal = cal;
    }

    fn set_squelch_level(
        &mut self,
        syst: &mut SYST,
        freq_hz: u32,
        level: u8,
    ) {
        let cal = &self.squelch_cal;
        let level = (level as usize).min(cal.th_in.len() - 1);
        let (th_in, th_out) = match Self::squelch_band_offset(freq_hz) {
            Some((table, idx)) => {
                let offset = match table {
                    SqlBand::U400 => cal.off_u400[idx],
                    SqlBand::U350 => cal.off_u350[idx],
                    SqlBand::V136 => cal.off_v136[idx],
                    SqlBand::V200 => cal.off_v200[idx],
                };
                if cal.th_in[level] > offset {
                    (
                        cal.th_in[level] - offset,
                        cal.th_out[level].saturating_sub(offset),
                    )
                } else {
                    (cal.th_in[level], cal.th_out[level])
                }
            }
            None => {
                let th = cal.th_in[9].saturating_sub(cal.off_v136[0]);
                (th, th.saturating_sub(3))
            }
        };
        let rssi = ((th_in as u16) << 8) | th_out as u16;
        self.write_reg(syst, REG_SQUELCH, rssi);
        let noise = if self.plain() {
            // In many places noise alone is stronger than all of the factory's limits, and then its levels do nothing. So here they say how clean it has to be. The third
            // is Baofeng's for all of them.
            self.write_reg(syst, REG_SQL_DELAY, SQL_QUICK | 11 - level as u16);
            (67 - 4 * level as u16) << 8 | 62 - 4 * level as u16
        } else {
            self.squelch_cal.noise_reg(freq_hz)
        };
        self.write_reg(syst, REG_OOB_NOISE, noise);
    }

    fn squelch_band_offset(freq_hz: u32) -> Option<(SqlBand, usize)> {
        let mhz = freq_hz / 1_000_000;
        if freq_hz >= 400_000_000 {
            Some((SqlBand::U400, (((mhz - 400) / 10) as usize).min(15)))
        } else if freq_hz >= 350_000_000 {
            Some((SqlBand::U350, (((mhz - 350) / 5) as usize).min(15)))
        } else if (130_000_000..180_000_000).contains(&freq_hz) {
            Some((SqlBand::V136, (((mhz - 130) / 5) as usize).min(9)))
        } else if freq_hz >= 200_000_000 {
            Some((SqlBand::V200, (((mhz - 200) / 5) as usize).min(15)))
        } else {
            None
        }
    }

    /// (d1, d2) register payload for one AF response trim step.
    /// `db` is a per-radio calibration byte: 0 = default, 1..4 = +1..+4dB,
    /// 5..7 = -1..-3dB. `d2` is unused (0) for the 3kHz corner, which is a
    /// single-register trim.
    fn af_response_coeffs(f3k: bool, db: u8) -> (u16, u16) {
        if f3k {
            let d1 = match db {
                1 => 0xE61C,
                2 => 0xDF22,
                3 => 0xD42D,
                4 => 0xCC35,
                5 => 0xFA02,
                6 => 0xFCFA,
                7 => 0xFEF0,
                _ => 0xF50B,
            };
            (d1, 0)
        } else {
            match db {
                1 => (0x8F90, 0x31F3),
                2 => (0x8F46, 0x31E7),
                3 => (0x8ED8, 0x3232),
                4 => (0x8D8F, 0x3359),
                5 => (0x91C1, 0x3040),
                6 => (0x920B, 0x3010),
                7 => (0x935A, 0x2EFF),
                _ => (0x9009, 0x31A9),
            }
        }
    }

    /// `tx`=true for the transmit path, false for receive;
    /// `f3k`=true for the 3kHz corner, false for the 300Hz corner.
    fn set_af_response(
        &mut self,
        syst: &mut SYST,
        tx: bool,
        f3k: bool,
        db: u8,
    ) {
        let (d1, d2) = Self::af_response_coeffs(f3k, db);
        match (tx, f3k) {
            (true, true) => self.write_reg(syst, REG_AF_TX_3K, d1),
            (true, false) => {
                self.write_reg(syst, REG_AF_TX_300_D1, d1);
                self.write_reg(syst, REG_AF_TX_300_D2, d2);
            }
            (false, true) => self.write_reg(syst, REG_AF_RX_3K, d1),
            (false, false) => {
                self.write_reg(syst, REG_AF_RX_300_D1, d1);
                self.write_reg(syst, REG_AF_RX_300_D2, d2);
            }
        }
    }

    /// This radio's calibration has nothing about the audio filters, so all four get the driver's own flat setting (Kestrel). The plain chip has its own from
    /// the start.
    pub fn set_audio_response(&mut self, syst: &mut SYST) {
        if self.plain() {
            return;
        }
        for (tx, f3k) in [(false, false), (false, true), (true, false), (true, true)] {
            self.set_af_response(syst, tx, f3k, 0);
        }
    }

    // --- bus primitives ---

    /// Writes a register. Digital voices have the chip to themselves, or not at all.
    pub fn write_reg(&mut self, _: &mut SYST, addr: u8, value: u16) {
        digital::halt();
        digital::put(addr as u32, value as u32, true);
    }

    /// Reads one.
    pub fn read_reg(&mut self, _: &mut SYST, addr: u8) -> u16 {
        digital::halt();
        digital::ask(addr as u32, 17)
    }

    /// What the frequency registers take for a frequency, in units of 10 Hz: the crystal's error is taken into account, some millionths that
    /// the factory measured.
    fn word_of(&self, word: u32) -> u32 {
        let i = if self.xtal_adjust > 16 { XTAL_ADJUST_ZERO_POINT } else { self.xtal_adjust };
        let by = word * XTAL_ADJUST_TABLE[i as usize] / 10_000_000;
        if i > XTAL_ADJUST_ZERO_POINT {
            word + by
        } else {
            word - by
        }
    }

    fn set_frequency_hz(&mut self, syst: &mut SYST, freq_hz: u32) {
        let word = self.word_of(freq_hz / 10);
        self.write_reg(syst, REG_FREQ_LO, word as u16);
        self.write_reg(syst, REG_FREQ_HI, (word >> 16) as u16);
    }

    /// REG 0x67[8:1]：RSSI
    pub fn get_rssi(&mut self, syst: &mut SYST) -> u16 {
        self.read_reg(syst, REG_RSSI)
    }

    fn set_wide_bandwidth(&mut self, syst: &mut SYST, wide: bool) {
        let value = if self.am && !self.plain() {
            BANDWIDTH_AM
        } else if wide {
            BANDWIDTH_WIDE
        } else {
            BANDWIDTH_NARROW
        };
        self.write_reg(syst, REG_BANDWIDTH, value);
        self.current_wide = wide;
        self.medium = false;
    }

    /// While an ordinary voice is in the speaker: the filter that fits the noise around it.
    pub fn fits(&mut self, syst: &mut SYST) {
        if self.current_wide && self.plain() && !self.am && !self.modem && self.usual_way == 0 {
            let noise = self.read_reg(syst, REG_NOISE) & 0x7F;
            self.filter(syst, noise >= NOISY[self.medium as usize]);
        }
    }

    fn filter(&mut self, syst: &mut SYST, medium: bool) {
        if medium != self.medium {
            self.medium = medium;
            self.write_reg(syst, REG_BANDWIDTH, if medium { PLAIN_MEDIUM } else { BANDWIDTH_WIDE });
        }
    }

    const STATE_PREFIX_NARROW: u16 = 0x0000;
    const STATE_PREFIX_WIDE: u16 = 0x0200;

    fn state_on_prefix(&self) -> u16 {
        if self.current_wide {
            Self::STATE_PREFIX_WIDE
        } else {
            Self::STATE_PREFIX_NARROW
        }
    }

    fn rx_on(&mut self, syst: &mut SYST) {
        let prefix = self.state_on_prefix();
        self.write_reg(syst, REG_STATE, prefix);
        self.write_reg(syst, REG_STATE, STATE_RX_ON);
        self.write_af_filter(syst);
        self.select_band(syst);
    }

    fn write_af_filter(&mut self, syst: &mut SYST) {
        if !self.plain() {
            let v = if self.am { AF_FILTER_DATA_VALUE } else { AF_FILTER_RX_VALUE };
            self.write_reg(syst, REG_AF_FILTER, v);
        }
    }

    fn set_reg_bit(&mut self, syst: &mut SYST, reg: u8, bit: u16, on: bool) {
        let v = self.read_reg(syst, reg);
        self.write_reg(syst, reg, if on { v | bit } else { v & !bit });
    }

    /// Whoever talked is gone. How far beside the channel they were, the frequency control only forgets when the receiver begins anew, or it would look for the next one there.
    pub fn forget(&mut self, syst: &mut SYST) {
        if self.plain() && !self.modem {
            self.rx_on(syst);
            if self.watches {
                self.watch(syst, #[cfg(feature = "two")] self.two);
            }
        }
    }

    /// Neither hears nor sends, and what the apps have changed is as before.
    pub fn idle(&mut self, syst: &mut SYST) {
        self.write_reg(syst, REG_STATE, Self::STATE_PREFIX_NARROW);
        let way = core::mem::take(&mut self.usual_way);
        if way != 0 {
            self.write_reg(syst, REG_IF_SEL, way);
        }
        let quick = core::mem::take(&mut self.quick);
        if core::mem::take(&mut self.modem) | core::mem::take(&mut self.watches) | quick {
            self.tell(syst, &MODEM_OFF);
        }
        if quick {
            // Before it does anything else.
            self.tell(syst, &USUAL);
            delay::ms(syst, 2);
        }
    }

    /// Beside everything else: does somebody begin the way digital voices do (P25)? The modem at their speed, and it knows the first sixteen of their symbols, either way up. Phase 2's with `two`.
    pub fn watch(&mut self, syst: &mut SYST, #[cfg(feature = "two")] two: bool) {
        #[cfg(feature = "two")]
        {
            self.tell(syst, if two { &WATCH_TWO } else { &WATCH });
            self.two = two;
        }
        #[cfg(not(feature = "two"))]
        self.tell(syst, &WATCH);
        #[cfg(feature = "lab")]
        for (reg, v) in crate::lab::instead(true) {
            self.write_reg(syst, reg, v);
            self.tell(syst, &WATCH[AGAIN..]);
        }
        self.watches = true;
    }

    /// The modem has called while it watches. True if the next eight symbols are right, too.
    pub fn begins(&mut self, syst: &mut SYST) -> bool {
        self.write_reg(syst, REG_CALLED, 0);
        if self.read_reg(syst, REG_CALLED) & WORDS_WAIT == 0 {
            return false;
        }
        let w = self.read_reg(syst, REG_WORD) as u8;
        // And again from the beginning.
        self.tell(syst, &WATCH[AGAIN..]);
        #[cfg(feature = "two")]
        if self.two {
            return w >> 4 == 0xF || w >> 4 == 0;
        }
        w == 0x5F || w == 0xA0
    }

    /// Listens twice as fast as it's made for: it's told that its crystal is a slower one. Then the modem is quick enough for digital voices, and everything lies a little lower. `idle` ends it, and so
    /// does everything that listens or transmits. Its squelch stays shut: an open one keeps the modem busy.
    pub fn hurry(&mut self, syst: &mut SYST, hz: u32) {
        self.idle(syst);
        self.write_reg(syst, REG_CRYSTAL, CRYSTAL_HALF);
        self.listen(syst, &Tuning { hears: hz - LOWER, wide: false, am: false, tone: Tone::None, squelch: 1 });
        self.quick = true;
        self.tell(syst, &HURRY);
        #[cfg(feature = "lab")]
        for (reg, v) in crate::lab::instead(false) {
            self.write_reg(syst, reg, v);
        }
    }

    /// Does it really have its usual speed? The program may have begun anew in the middle of a digital voice, and then only the chip itself knows. If not, `idle` puts it right.
    #[inline(never)]
    fn look(&mut self, syst: &mut SYST) {
        self.quick |= self.plain() && self.read_reg(syst, REG_CRYSTAL) & (CRYSTAL & !CRYSTAL_HALF) == 0;
    }

    /// Many registers, one after the other.
    #[inline(never)]
    pub fn tell(&mut self, syst: &mut SYST, all: &[[u8; 3]]) {
        for &[reg, high, low] in all {
            self.write_reg(syst, reg, (high as u16) << 8 | low as u16);
        }
    }

    pub fn init(&mut self, syst: &mut SYST) {
        // Afresh, and awake: this much wakes either kind. It may take a moment until it knows its name.
        self.write_reg(syst, REG_SOFT_RESET, 0x8000);
        self.write_reg(syst, REG_SOFT_RESET, 0x0000);
        self.write_reg(syst, REG_POWER, PLAIN_POWER_UP);
        for _ in 0..20 {
            self.id = self.read_reg(syst, REG_SOFT_RESET);
            if self.known() {
                break;
            }
            delay::ms(syst, 1);
        }
        self.look(syst);
        #[cfg(feature = "lab")]
        crate::lab::fresh(|r| self.read_reg(syst, r));
        self.tell(syst, if self.plain() { &PLAIN_START } else { &START });
        self.scramble_off(syst);
    }
}
