//! The serial port in the headset jack, and what the radio does while a computer works on it.
//!
//! Bytes that come in go round a ring in the memory by themselves (DMA), so none is lost while the radio is busy, and no interrupt is needed.
//! The wire they come on is the talk button's, too: a pressed button looks like one byte of zeros and then nothing, and bytes look like a button
//! that's pressed very quickly.

use at32f421_pac as pac;
use beowulf_core::cable::{self, crc32, seal, Desk, Got, Reader, FRAME, MOST};
use beowulf_core::ui::{Status, Ui};
use cortex_m::peripheral::SCB;

use crate::board;
use crate::drivers::norflash::NorFlash;
use crate::drivers::st7735::St7735;
use crate::hal::clock::SCLK_HZ;
use crate::hal::uptime;
use crate::memory::Open;
use crate::watchdog;

const SPEED: u32 = 115_200;
/// 22 ms of bytes.
const RING: usize = 256;
static mut BYTES: [u8; RING] = [0; RING];
/// The computer is done, or gone, when it has said nothing for this long, in tenths of a millisecond.
const GONE: u32 = 40_000;
/// A gap this long is the end of a frame that broke off.
const GAP: u32 = 300;

/// The program in the processor's flash, and the processor's own number.
const PROGRAM: *const u8 = 0x0800_1000 as *const u8;
const PROGRAM_KB: usize = 60;
const NUMBER: *const [u8; 12] = 0x1FFF_F7E8 as *const [u8; 12];

pub struct Port<'a> {
    usart: &'a pac::Usart1,
    dma: &'a pac::Dma1,
    /// How far the ring has been read.
    at: usize,
}

impl<'a> Port<'a> {
    pub fn new(usart: &'a pac::Usart1, dma: &'a pac::Dma1) -> Self {
        // Channel 3 is the receiver's. One byte after the other, round and round.
        dma.c3paddr().write(|w| unsafe { w.bits(usart.dt().as_ptr() as u32) });
        dma.c3maddr().write(|w| unsafe { w.bits(core::ptr::addr_of_mut!(BYTES) as u32) });
        dma.c3dtcnt().write(|w| unsafe { w.bits(RING as u32) });
        dma.c3ctrl().write(|w| w.mincm().set_bit().lm().set_bit().chen().set_bit());
        usart.baudr().write(|w| unsafe { w.bits((SCLK_HZ + SPEED / 2) / SPEED) });
        usart.ctrl3().write(|w| w.dmaren().set_bit());
        usart.ctrl1().write(|w| w.uen().set_bit().ten().set_bit().ren().set_bit());
        Port { usart, dma, at: 0 }
    }

    /// The next byte, if one has come.
    pub fn next(&mut self) -> Option<u8> {
        if (RING - self.dma.c3dtcnt().read().bits() as usize) % RING == self.at {
            return None;
        }
        let b = unsafe { core::ptr::addr_of!(BYTES).cast::<u8>().add(self.at).read_volatile() };
        self.at = (self.at + 1) % RING;
        Some(b)
    }

    pub fn send(&mut self, b: &[u8]) {
        b.iter().copied().for_each(put);
    }

    /// Until the last bit has left.
    fn flush(&mut self) {
        while self.usart.sts().read().tdc().bit_is_clear() {}
    }

    /// Who this is: which language it speaks, the program's version, the processor's number, the memory chip's, the battery's bars.
    pub fn hello(&mut self, buf: &mut [u8], chip: [u8; 3], st: &Status) {
        const VERSION: [u8; 4] = [1, number(env!("CARGO_PKG_VERSION_MAJOR")), number(env!("CARGO_PKG_VERSION_MINOR")), number(env!("CARGO_PKG_VERSION_PATCH"))];
        buf[6..10].copy_from_slice(&VERSION);
        buf[10..22].copy_from_slice(&unsafe { NUMBER.read_volatile() });
        buf[22..25].copy_from_slice(&chip);
        buf[25] = st.battery * !st.flat as u8;
        let n = seal(buf, cable::HELLO, 20);
        self.send(&buf[..n]);
    }

    /// The frame was damaged on the way.
    pub fn again(&mut self, buf: &mut [u8]) {
        buf[6] = cable::GARBLED;
        let n = seal(buf, cable::NO, 1);
        self.send(&buf[..n]);
    }
}

/// One byte to the computer.
pub fn put(b: u8) {
    let usart = unsafe { &*pac::Usart1::ptr() };
    while usart.sts().read().tdbe().bit_is_clear() {}
    usart.dt().write(|w| unsafe { w.bits(b as u32) });
}

const fn number(s: &str) -> u8 {
    let (b, mut i, mut n) = (s.as_bytes(), 0, 0);
    while i < b.len() {
        n = n * 10 + b[i] - b'0';
        i += 1;
    }
    n
}

/// The computer does what it came for, and the screen says so already. The radio is off meanwhile, and starts anew when it's done. `first`: what has come in already.
///
/// **Nothing may be fetched from the memory chip here** (`extra::fetch`): the desk has a whole sector on the stack, and that reaches down into the place of the parts. CHIRP's language was meant to be one on 2026-12-30, and the radio
/// crashed at its second word.
#[inline(never)]
pub fn serve(port: &mut Port, first: &[u8], got: Got, m: &mut NorFlash, ui: &mut Ui, lcd: &mut St7735, st: &Status, dp: &pac::Peripherals) -> ! {
    let mut desk = Desk::EMPTY;
    let mut reader = Reader::NEW;
    let mut buf = [0; FRAME];
    buf[..first.len()].copy_from_slice(first);
    let chirp = got == Got::Factory;
    let mut got = got;
    // How many bytes of a request in the factory's language are there.
    let mut n = 0;
    let mut heard = uptime::now32();
    loop {
        watchdog::feed(&dp.wdt);
        match got {
            Got::Factory => port.send(&[6]),
            Got::Garbled => port.again(&mut buf),
            Got::Frame(data) => match buf[1] {
                cable::HELLO => port.hello(&mut buf, m.id(), st),
                cable::PROGRAM => {
                    let kb = (buf[3] as usize).min(PROGRAM_KB);
                    let sum = crc32(0, unsafe { core::slice::from_raw_parts(PROGRAM, kb * 1_024) });
                    buf[6..10].copy_from_slice(&sum.to_be_bytes());
                    let n = seal(&mut buf, cable::PROGRAM, 4);
                    port.send(&buf[..n]);
                }
                cable::PERCENT => {
                    ui.cable(buf[3]);
                    let n = seal(&mut buf, cable::PERCENT, 0);
                    port.send(&buf[..n]);
                }
                what => {
                    let n = desk.answer(&mut Open(m), &mut buf, data.min(MOST));
                    port.send(&buf[..n]);
                    if what == cable::END {
                        break;
                    }
                }
            },
            Got::Nothing => {}
        }
        got = Got::Nothing;
        ui.draw(lcd, st, m);
        // Until the next one is complete.
        while got == Got::Nothing {
            let quiet = uptime::now32().wrapping_sub(heard);
            let Some(b) = port.next() else {
                if quiet > GAP {
                    (n, _) = (0, reader.silence());
                }
                if quiet > GONE {
                    break;
                }
                if board::read_power_key(&dp.gpiob) {
                    // Turned off in the middle of it. What has arrived is kept.
                    desk.flush(&mut Open(m));
                    board::set_power_latch(&dp.gpiof, false);
                }
                uptime::sleep(2);
                continue;
            };
            heard = uptime::now32();
            if !chirp {
                got = reader.feed(&mut buf, b);
                continue;
            }
            let answer;
            (n, answer) = desk.factory(&mut Open(m), &mut buf, n, b);
            if answer > 0 {
                port.send(&buf[..answer]);
                // It goes through the first half of these addresses, then three little pieces.
                ui.cable((buf[1] as u16 * 100 / 0x80) as u8);
                break;
            }
        }
        if uptime::now32().wrapping_sub(heard) > GONE {
            break;
        }
    }
    desk.flush(&mut Open(m));
    port.flush();
    SCB::sys_reset()
}
