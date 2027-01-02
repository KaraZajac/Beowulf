//! Beowulf: firmware for the Baofeng UV-5RM.
//!
//! What the radio shows and what its keys do is in `core/`. This program is the hardware around it: it starts the chips, feeds keys,
//! time and signals to the screens, and sets the radio chip to what the screens ask for. `board`, `device`, `drivers` and `hal` come
//! from UV-5RM-Kestrel, as does the way the chips are started below.
#![no_std]
#![no_main]
// It can't transmit, so nobody uses what's only for that.
#![cfg_attr(feature = "lab", allow(dead_code))]
#![allow(linker_messages)]

mod battery;
mod board;
mod cable;
mod digital;
#[cfg(feature = "diary")]
mod diary;
#[cfg(feature = "lab")]
mod lab;
mod drivers;
mod hal;
mod keys;
mod memory;
mod modem;
mod parts;
mod radio;
mod watchdog;

use core::ffi::c_void;
use at32f421_pac as pac;
use beowulf_core::beeps;
use beowulf_core::cable::{seal, Got, Reader, GAUGE, HELLO, KEY, SCREEN};
use beowulf_core::copying::Probe;
use beowulf_core::font;
use beowulf_core::kept::Kept;
use beowulf_core::memory::Keeper;
#[cfg_attr(feature = "lab", allow(unused_imports))]
use beowulf_core::ui::{Digital, Key, Notice, Press, Screen, Status, Ui};
use beowulf_core::words::{self, Lang};
use cortex_m_rt::{entry, exception};

use drivers::fd6818b::Fd6818;
use drivers::norflash::NorFlash;
use drivers::rda5807::Rda5807;
use drivers::st7735::{copied, St7735};
use hal::clock::{self, SCLK_HZ};
use hal::uptime;
use radio::Radio;

/// A hidden radio goes dark after so many milliseconds, even if its owner has the light on all the time.
const HIDES: u32 = 15_000;
/// One round of the main loop, in tenths of a millisecond. In between the processor sleeps.
const ROUND: u32 = 50;
/// So many rounds between two looks at the squelch (10 ms), two pictures (30 ms), two readings of the signal (120 ms) and of the battery
/// (a quarter second).
const SQUELCH: u32 = 2;
const PICTURE: u32 = 6;
const SIGNAL: u32 = 24;
/// The music chip is asked for the first time so long after it was tuned, and then again and again, in tenths of a millisecond. What it says about the strength climbs for half a second, so a search for the next station can only compare
/// what it has said at the same moment.
const MUSIC: u32 = 2_000;
const AGAIN: u32 = 1_250;
const BATTERY: u32 = 50;
/// For so many looks of 10 milliseconds a digital voice may be gone until the screen says so.
const BLINK: u8 = 12;
/// Before anything is known about a channel. The signal is below the first step of the meter.
const NOTHING: Status = Status { audio: false, signal: false, dbm: -125, battery: 4, flat: false, voice: 0, music: false, digital: Digital::None, group: 0, network: 0 };

/// The words of the language the owner chose.
static mut WORDS: [u8; words::ROOM] = [0; words::ROOM];

/// From now on the radio speaks the language with this number.
#[inline(never)]
fn speak(ui: &mut Ui, m: &mut NorFlash, number: u8) {
    // Nobody holds words of the one before: texts are put together while they're painted, and the interface lets go of them here.
    ui.speak(Lang::START);
    let lang = parts::words(ui, m, number, unsafe { &mut *core::ptr::addr_of_mut!(WORDS) });
    ui.speak(lang);
}

fn delay_ms(ms: u32) {
    cortex_m::asm::delay(ms * (SCLK_HZ / 1_000));
}

#[entry]
fn main() -> ! {
    let dp = unsafe { pac::Peripherals::steal() };
    let mut cp = cortex_m::Peripherals::take().unwrap();
    start_chips(&dp, &mut cp);
    #[cfg(feature = "lab")]
    lab::begin();
    let syst = &mut cp.SYST;

    let mut lcd = St7735::new(&dp.gpiob, &dp.spi2, NorFlash::new(&dp.gpioa, &dp.spi1));
    lcd.init(syst);

    // Resets the radio chip first of all: after a crash its transmitter could still be on.
    let mut chip = Fd6818::new();
    chip.init(syst);
    let mut nor = NorFlash::new(&dp.gpioa, &dp.spi1);
    memory::calibrate(&mut nor, &mut chip);

    let held = keys::start();
    let (mut keeper, kept) = Keeper::open(&mut nor);
    // Turned on with the red key held: all settings are new again. For somebody who can't read the language it's set to, for example.
    let kept = kept.filter(|_| held != Some(Key::Exit));
    // In two steps, so that it's in the working memory only once.
    let mut ui = Ui::new(kept.map_or(Kept::NEW, |b| Kept::read(&b)));
    ui.wake(&mut nor);

    let mut radio = Radio::new(chip, Rda5807 { gpioa: &dp.gpioa, gpioc: &dp.gpioc }, &dp.gpioa, &dp.gpiob, &dp.adc, ui.tuning());
    // The radio listens from here on, before the first picture.
    radio.listen(syst, ui.tuning());
    font::look(&mut nor);
    let lang = ui.kept.lang;
    speak(&mut ui, &mut nor, lang);
    ui.settle(&mut nor);

    let mut battery = battery::Battery::new(memory::battery(&mut nor), radio.battery());
    let mut status = Status { battery: battery.bars(), flat: battery.flat(), ..NOTHING };
    ui.draw(&mut lcd, &status, &mut nor);
    board::set_lcd_backlight(&dp.gpioa, true, 0);
    board::init_flashlight_pin(&dp.gpiof);
    let mut port = cable::Port::new(&dp.usart1, &dp.dma1);
    let (mut reader, mut frame, mut silent) = (Reader::NEW, [0; 32], 0u8);
    watchdog::start(&dp.wdt);

    let mut last = uptime::now32();
    let mut left = 0; // tenths of a millisecond not yet handed on
    // The light stays on for as long as the owner likes after the last key or voice.
    let light = |ui: &Ui| if ui.light() > 0 { ui.light() as u32 * 1_000 } else { HIDES };
    let mut dark = light(&ui);
    let mut round: u32 = 0;
    // When the music chip is asked next.
    let mut plays = 0;
    // When the last question was answered.
    let (mut told, mut blinks) = (last, 0);
    #[cfg(feature = "diary")]
    let mut diary = diary::Diary::NEW;
    loop {
        watchdog::feed(&dp.wdt);
        if board::read_power_key(&dp.gpiob) {
            delay_ms(50);
            if board::read_power_key(&dp.gpiob) {
                radio.off(syst);
                // This ends a scan: frequency mode is as it was before.
                ui.cable(0);
                keeper.save(&mut nor, &ui.kept.write());
                board::set_power_latch(&dp.gpiof, false);
                loop {
                    cortex_m::asm::wfi();
                }
            }
        }

        // Time first: `status` still belongs to the channel the radio is on. After a key it may not.
        let now = uptime::now32();
        left += now.wrapping_sub(last);
        last = now;
        let ms = left / 10;
        left %= 10;
        ui.tick(ms, &status, &mut nor);

        // What a computer says. Looking at the radio and pressing its keys goes on beside everything else, the rest takes the radio over.
        let mut bytes = false;
        while let Some(b) = port.next() {
            bytes = true;
            let got = reader.feed(&mut frame, b);
            match got {
                Got::Nothing => {}
                Got::Garbled => port.again(&mut frame),
                Got::Frame(_) if frame[1] == HELLO => port.hello(&mut frame, nor.id(), &status),
                // Not now: the button is looked at once in a round, and whoever lets go of it would stay on the air. The computer asks again.
                Got::Frame(_) if frame[1] == SCREEN && radio.is_sending() => {}
                Got::Frame(_) if matches!(frame[1], KEY | SCREEN | GAUGE) => {
                    let what = frame[1];
                    let mut data = 0;
                    if what == KEY {
                        ui.key(keys::key(frame[3]), if frame[2] == 0 { Press::Tap } else { Press::Hold }, &mut nor);
                        dark = light(&ui);
                    }
                    #[cfg(feature = "lab")]
                    if what == GAUGE && frame[3] == 255 {
                        // Asking the radio chip would end a digital voice. This doesn't.
                        let at = u32::from_be_bytes([frame[6], frame[7], frame[8], frame[9]]);
                        for i in 0..24 {
                            frame[6 + i as usize] = unsafe { ((at + i) as *const u8).read_volatile() };
                        }
                        data = 24;
                    }
                    #[cfg(feature = "lab")]
                    if what == GAUGE && frame[3] == 254 {
                        lab::set(frame[6] as usize, u32::from_be_bytes([frame[7], frame[8], frame[9], frame[10]]));
                        data = 2;
                    }
                    #[cfg(feature = "lab")]
                    if what == GAUGE && frame[3] == 253 {
                        radio.put(syst, frame[6], u16::from_be_bytes([frame[7], frame[8]]));
                        data = 2;
                    }
                    #[cfg(feature = "lab")]
                    if what == GAUGE && frame[3] == 251 {
                        // The FM chip: words for its registers from 2 on, if there are any, and after how many milliseconds it's asked what it has found.
                        let (mut words, n) = ([0; 8], (frame[5] as usize / 2).min(8));
                        for (i, w) in words[..n].iter_mut().enumerate() {
                            *w = u16::from_be_bytes([frame[7 + 2 * i], frame[8 + 2 * i]]);
                        }
                        let said = radio.tell_music(syst, &words[..n], frame[6]);
                        frame[6..18].copy_from_slice(&said);
                        data = 12;
                    }
                    if what == GAUGE && data == 0 {
                        let v = if frame[3] < 128 { radio.register(syst, frame[3]) } else { radio.battery() };
                        frame[6..8].copy_from_slice(&v.to_be_bytes());
                        data = 2;
                    }
                    let n = seal(&mut frame, what, data);
                    port.send(&frame[..n]);
                    if what == SCREEN {
                        ui.repaint();
                        copied(|| ui.draw(&mut lcd, &status, &mut nor));
                        // One in a round: it takes half a second, and everything else waits.
                        break;
                    }
                }
                _ => {
                    radio.off(syst);
                    ui.cable(0);
                    keeper.save(&mut nor, &ui.kept.write());
                    board::set_lcd_backlight(&dp.gpioa, true, 0);
                    cable::serve(&mut port, &frame, got, &mut nor, &mut ui, &mut lcd, &status, &dp)
                }
            }
        }
        #[cfg(feature = "lab")]
        lab::sample();
        silent = if bytes { 0 } else { silent.saturating_add(1) };
        if silent == 6 {
            reader.silence();
        }
        if let Some(down) = radio.button(bytes) {
            dark = light(&ui);
            ui.talk(down, &status, &mut nor);
        }
        // The keys come after the button: whoever presses both means the channel that's on the screen. (Until 0.8.0 it could happen that a key changed the channel, and the radio went on sending on the old one.)
        keys::look();
        while let Some((key, press)) = keys::next() {
            dark = light(&ui);
            ui.key(key, press, &mut nor);
            if ui.kept.beep && press == Press::Tap {
                parts::ring(&mut radio, syst, &mut nor, beeps::KEY);
            }
        }
        if ui.wants_words() {
            let lang = ui.kept.lang;
            speak(&mut ui, &mut nor, lang);
        }

        // Hands-free. While somebody is in the speaker the microphone would hear them. (The version for tests has no room for it.)
        #[cfg(not(feature = "lab"))]
        if ui.kept.hands_free > 0 && round % SQUELCH == 0 && !status.audio {
            ui.voice(radio.microphone(), &status, &mut nor);
        }

        // The transmitter follows the permit: on with it, off without it, in every round of this loop.
        // A text that somebody talks into ends first: with its modem on, the chip doesn't hear the microphone.
        let mut elsewhere = false;
        // The version for tests can't: it may lie beside a receiver that a transmission would break, with nobody there.
        #[cfg(not(feature = "lab"))]
        let go = if radio.sends_text() && !ui.texts() { None } else { ui.permit() };
        #[cfg(not(feature = "lab"))]
        match (go, radio.is_sending()) {
            (Some(go), false) => {
                // With an empty battery nobody gets here but in an emergency. Then softly: a strong transmission could switch the radio off, and the leave to talk would be gone.
                let go = if status.flat { go.softly() } else { go };
                match memory::drive(&mut nor, go.hz(), go.power()).filter(|_| radio.known()) {
                    Some(drive) => {
                        radio.send(syst, &go, drive, ui.tuning().hears, !ui.hides());
                        elsewhere = true;
                    }
                    None => ui.refuse(Notice::NoPowerTable),
                }
            }
            (None, true) => {
                let (_, end) = ui.kept.rings();
                parts::ring(&mut radio, syst, &mut nor, if end > 0 { end + beeps::MANY } else { 0 });
                radio.stop_sending(syst);
                if matches!(ui.notice(), Some(Notice::TimesUp)) {
                    parts::ring(&mut radio, syst, &mut nor, beeps::TIME);
                }
                elsewhere = true;
            }
            _ => {}
        }
        // Now they can talk, or that's how the one sounds that they've just chosen. Whoever talks into a text hears it once that has ended, and not before the transmitter is on for them.
        if ui.permit().is_some() == radio.is_sending() {
            parts::ring(&mut radio, syst, &mut nor, core::mem::take(&mut ui.rings));
        }
        // The keys and the time may have moved to another channel: follow, and forget what was heard on the old one.
        // Unless somebody has a question for the receiver first.
        let asked = if radio.is_sending() && !ui.hides() { None } else { ui.probe(&mut nor) };
        // Music, but a call goes first, whatever is on the screen. So does what an app puts into the speaker by itself, and that comes right after this.
        // Or an app has the music chip for itself.
        let music = match asked {
            Some(Probe::Dial(hz)) => hz,
            Some(Probe::Sideband(_) | Probe::Trace(_) | Probe::Morse(_)) => 0,
            _ if radio.is_sending() || status.audio => 0,
            _ => ui.music(),
        };
        if radio.play(syst, music) {
            status.music = false;
            plays = uptime::now32().wrapping_add(MUSIC);
        }
        if let Some(p) = asked {
            let a = radio.answer(syst, p);
            #[cfg(feature = "diary")]
            if ui.positions() {
                diary.hears(&mut nor, p, a);
            }
            ui.answer(a, uptime::now32().wrapping_sub(told) / 10, &mut nor);
            told = uptime::now32();
            // Radio sense also looks for where it is, now and then, and that's nobody's business.
            if ui.screen() != Screen::Channel && !ui.hides() {
                dark = light(&ui);
            }
            elsewhere = true;
        } else {
            told = now;
            let wanted = ui.tuning();
            if ui.naps() {
                // Asleep it hears nothing, not even whoever was there a moment ago.
                elsewhere |= !radio.rests();
                radio.rest(syst);
            } else if !radio.is_sending() && !radio.listens_to(&wanted, ui.texts()) {
                // After a digital voice it only listens to the same channel anew, and that's nobody's business.
                elsewhere |= !radio.was_digital(&wanted);
                radio.listen(syst, wanted);
            }
        }
        if ui.texts() {
            // The part for short texts has the modem to itself, beside everything else.
            parts::modem(&mut radio, syst, &mut ui, &status, &mut nor);
        }
        if elsewhere {
            // The other chip's station stays where it is.
            status = Status { battery: status.battery, flat: status.flat, music: status.music, dbm: if status.music { status.dbm } else { NOTHING.dbm }, ..NOTHING };
        }
        // The light on top, and the alarm. That's silent while somebody answers.
        board::set_flashlight(&dp.gpiof, ui.lamp());
        radio.siren(syst, ui.blinks() && !status.audio);
        if ui.blinks() {
            dark = light(&ui);
        }

        if radio.is_sending() {
            // A text and a hidden radio's call have no use for any of this, and a touch tone would spoil them.
            if ui.screen() == Screen::Talking {
                dark = light(&ui);
                let finger = if ui.dials() { keys::dialing() } else { keys::NONE };
                radio.dial(syst, ui.touch(finger));
                if round % 12 == 0 {
                    // In 24 steps.
                    status.voice = (radio.microphone().saturating_sub(24) / 7).min(24);
                }
            }
        } else if asked.is_none() && !radio.rests() && round % SQUELCH == 0 {
            if radio.poll(syst, ui.wonders()) {
                let room = ui.lends(&mut nor, #[cfg(feature = "two")] radio.two);
                radio.hear_digital(syst, room);
            }
            status.audio = radio.hears_voice();
            status.signal = radio.hears_signal();
            // Between two looks at a repeater's tail nobody seems to be there for a moment.
            let digital = radio.digital();
            blinks = if digital == Digital::None && status.digital != digital { blinks + 1 } else { 0 };
            if blinks == 0 || blinks > BLINK {
                status.digital = digital;
            }
            if status.digital == Digital::None {
                (status.group, status.network) = (0, radio.under);
            } else {
                if let Some(g) = radio.group(&mut nor) {
                    status.group = g;
                }
                // As long as its repeater is there, it says whose that is.
                let network = radio.network();
                if network != 0 {
                    status.network = network;
                }
            }
            if status.somebody() {
                dark = light(&ui);
            }
            // Eight times a second is plenty for the meter, and every change of the screen can be heard a little. So a weak station doesn't make it flicker between two of its steps: they're 3 dB wide.
            if round % SIGNAL == 0 && music == 0 {
                let dbm = radio.meter(syst);
                if dbm.abs_diff(status.dbm) > 2 {
                    status.dbm = dbm;
                }
            }
        }
        // Beside a digital voice only until it's there: each question takes the wire away from the voice for a moment.
        if music != 0 && !(status.music && digital::runs()) && uptime::now32().wrapping_sub(plays) < 1 << 31 {
            plays = uptime::now32().wrapping_add(AGAIN);
            (status.music, status.dbm) = radio.station(syst, !ui.seeks());
            ui.finds(status.dbm, &mut nor);
        }
        if round % BATTERY == 0 {
            battery.reading(radio.battery(), radio.is_sending(), now);
            status.battery = battery.bars();
            status.flat = battery.flat();
            // Not into somebody's words. But where somebody talks all the time it can't wait for a pause.
            if !radio.is_sending() && (!status.somebody() || ui.never_quiet()) {
                keeper.look(&mut nor, &ui.kept.write());
            }
        }
        if round % PICTURE == 0 {
            ui.draw(&mut lcd, &status, &mut nor);
        }
        dark = dark.saturating_sub(ms);
        board::set_lcd_backlight(&dp.gpioa, dark > 0 || ui.light() == 0 && !ui.hides(), 0);

        round = round.wrapping_add(1);
        uptime::sleep(ROUND.saturating_sub(uptime::now32().wrapping_sub(now)).max(1) as u16);
    }
}

/// Clocks, pins and buses, in Kestrel's order.
fn start_chips(dp: &pac::Peripherals, cp: &mut cortex_m::Peripherals) {
    cp.SYST.disable_interrupt();
    cp.SYST.disable_counter();
    // Whatever the bootloader left switched on.
    let nvic = unsafe { &*cortex_m::peripheral::NVIC::PTR };
    for r in nvic.icer.iter().chain(nvic.icpr.iter()) {
        unsafe { r.write(0xFFFF_FFFF) };
    }
    unsafe {
        cp.SCB.vtor.write(0x0800_1000);
        // And off: it starts us with all interrupts locked, and one of its own ticks may still be waiting behind that door. Nor may any of them interrupt another. Digital voices need both (`digital.rs`),
        // nobody else does.
        cp.SCB.aircr.write(0x05FA_0000);
        cp.SCB.icsr.write(1 << 25);
        cortex_m::interrupt::enable();
    }

    // First of all the radio keeps its own power on.
    dp.crm.ahben().modify(|_, w| w.gpiofen().set_bit());
    let _ = dp.crm.ahben().read();
    board::init_power_latch_pin(&dp.gpiof);
    board::set_power_latch(&dp.gpiof, true);

    clock::configure_system_clock(&dp.crm, &dp.flash);
    dp.crm.ahben().modify(|_, w| w.gpioaen().set_bit().gpioben().set_bit().gpiocen().set_bit());
    dp.crm.apb2en().modify(|_, w| w.usart1en().set_bit().spi1en().set_bit().adcen().set_bit());
    dp.crm.apb1en().modify(|_, w| w.spi2en().set_bit().tmr14en().set_bit().tmr3en().set_bit());
    dp.crm.ahben().modify(|_, w| w.dmaen().set_bit());
    let _ = dp.crm.ahben().read();

    // Microphone level and battery voltage.
    dp.gpioa.cfgr().modify(|_, w| unsafe { w.iomc0().bits(0b11).iomc1().bits(0b11) });
    dp.gpioa.pull().modify(|_, w| unsafe { w.pull0().bits(0b00).pull1().bits(0b00) });

    uptime::init();
    board::init_backlight_pwm(&dp.gpioa);
    board::init_power_key_pin(&dp.gpiob);
    board::init_ptt_rxd_pin(&dp.gpioa);
    board::init_txd_pin(&dp.gpioa);
    board::init_tx_rx_led_pins(&dp.gpioa);
    board::set_tx_led(&dp.gpioa, false);
    board::set_rx_led(&dp.gpioa, false);
    board::init_speaker_switch_pin(&dp.gpiob);
    board::set_speaker_switch(&dp.gpiob, false);
    board::init_fd6818_pins(&dp.gpioa, &dp.gpioc);
    // The FM chip shares a wire with the radio chip and has to let go of it.
    board::init_rda5807_scl_pin(&dp.gpioc);

    // The memory chip: 7.5 MHz. All three of Baofeng's own firmwares for these boards have 13 there, in the emulator, so that's slow enough for any of them. (Until 0.9.0 it was half of this.)
    board::init_norflash_pins(&dp.gpioa);
    dp.spi1.ctrl2().write(|w| w.mdiv3().clear_bit());
    dp.spi1.ctrl1().write(|w| unsafe {
        w.msten().set_bit().clkpha().clear_bit().clkpol().clear_bit().mdiv2_0().bits(0b011).ltf().clear_bit().swcsen().set_bit().swcsil().set_bit().fbn().clear_bit().spien().set_bit()
    });

    // The display.
    board::init_lcd_control_pins(&dp.gpiob);
    board::init_lcd_backlight_pin(&dp.gpioa);
    dp.spi2.ctrl1().write(|w| unsafe { w.msten().set_bit().mdiv2_0().bits(2).swcsen().set_bit().swcsil().set_bit() });
    dp.spi2.ctrl1().modify(|_, w| w.spien().set_bit());

    board::init_keypad_pins(&dp.gpiob);
    board::init_side_key2_pin(&dp.gpioa);
}

// Plain copies, clears and fills instead of the compiler's fast ones: 1.4 KB less, and ours are small (from Kestrel). Volatile, so the
// compiler doesn't turn the loops back into calls to themselves.
#[no_mangle]
unsafe extern "C" fn __aeabi_memcpy(d: *mut u8, s: *const u8, n: usize) {
    for i in 0..n {
        core::ptr::write_volatile(d.add(i), core::ptr::read_volatile(s.add(i)));
    }
}

#[no_mangle]
unsafe extern "C" fn __aeabi_memcpy4(d: *mut u8, s: *const u8, n: usize) {
    __aeabi_memcpy(d, s, n)
}

#[no_mangle]
unsafe extern "C" fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> i32 {
    let (a, b) = (a.cast::<u8>(), b.cast::<u8>());
    for i in 0..n {
        let (x, y) = (core::ptr::read_volatile(a.add(i)), core::ptr::read_volatile(b.add(i)));
        if x != y {
            return x as i32 - y as i32;
        }
    }
    0
}

#[no_mangle]
unsafe extern "C" fn __aeabi_memset(d: *mut u8, n: usize, c: i32) {
    for i in 0..n {
        core::ptr::write_volatile(d.add(i), c as u8);
    }
}

#[no_mangle]
unsafe extern "C" fn __aeabi_memset4(d: *mut u8, n: usize, c: i32) {
    __aeabi_memset(d, n, c)
}

#[no_mangle]
unsafe extern "C" fn __aeabi_memclr(d: *mut u8, n: usize) {
    __aeabi_memset(d, n, 0)
}

#[no_mangle]
unsafe extern "C" fn __aeabi_memclr4(d: *mut u8, n: usize) {
    __aeabi_memset(d, n, 0)
}

#[no_mangle]
unsafe extern "C" fn __aeabi_memclr8(d: *mut u8, n: usize) {
    __aeabi_memset(d, n, 0)
}

#[no_mangle]
unsafe extern "C" fn __aeabi_memcpy8(d: *mut u8, s: *const u8, n: usize) {
    __aeabi_memcpy(d, s, n)
}

/// The two may overlap: from the end that isn't written over first.
#[no_mangle]
unsafe extern "C" fn __aeabi_memmove(d: *mut u8, s: *const u8, n: usize) {
    if (d as usize) <= s as usize {
        return __aeabi_memcpy(d, s, n);
    }
    for i in (0..n).rev() {
        core::ptr::write_volatile(d.add(i), core::ptr::read_volatile(s.add(i)));
    }
}

#[no_mangle]
unsafe extern "C" fn __aeabi_memmove4(d: *mut u8, s: *const u8, n: usize) {
    __aeabi_memmove(d, s, n)
}

#[no_mangle]
unsafe extern "C" fn __aeabi_memmove8(d: *mut u8, s: *const u8, n: usize) {
    __aeabi_memmove(d, s, n)
}

/// A crash restarts the radio. Standing still could leave a transmitter on with nobody to switch it off; the restart switches it off. A panic is an instruction that the processor doesn't know (`build.sh`), and that ends
/// here, as does everything else that can't go on.
#[exception(trampoline = false)]
unsafe fn HardFault() -> ! {
    cortex_m::peripheral::SCB::sys_reset()
}

/// Rust wants one, but nobody calls it.
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    cortex_m::peripheral::SCB::sys_reset()
}
