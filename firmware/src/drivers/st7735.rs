use crate::board;
use crate::cable::put;
use crate::drivers::norflash::NorFlash;
use crate::hal::delay;
use crate::keys;
use at32f421_pac as pac;
use cortex_m::peripheral::SYST;
use beowulf_core::font::LARGE_AT;
use beowulf_core::paint::{Canvas, Color, H, W};

pub struct St7735<'a> {
    gpiob: &'a pac::Gpiob,
    spi2: &'a pac::Spi2,
    /// Where the large letters are.
    nor: NorFlash<'a>,
}

/// While what's painted goes to the computer as well. This isn't in the display's own struct, because every call that paints would have to carry
/// it along, and that takes 900 bytes.
struct Copy {
    on: bool,
    /// So many dots of one colour haven't been sent yet.
    run: u8,
    colour: Color,
    /// Of everything that was sent.
    sum: u16,
}

static mut COPY: Copy = Copy { on: false, run: 0, colour: 0, sum: 0 };

impl<'a> St7735<'a> {
    pub fn new(gpiob: &'a pac::Gpiob, spi2: &'a pac::Spi2, nor: NorFlash<'a>) -> Self {
        St7735 { gpiob, spi2, nor }
    }

    fn spi_write_byte(&self, b: u8) {
        while self.spi2.sts().read().tdbe().bit_is_clear() {}
        self.spi2.dt().write(|w| unsafe { w.dt().bits(b as u16) });
    }

    fn spi_wait_idle(&self) {
        while self.spi2.sts().read().bf().bit_is_set() {}
    }

    fn write_command(&self, cmd: u8) {
        board::set_lcd_dc(self.gpiob, false);
        board::set_lcd_cs(self.gpiob, false);
        self.spi_write_byte(cmd);
        self.spi_wait_idle();
        board::set_lcd_cs(self.gpiob, true);
    }

    fn write_data(&self, bytes: &[u8]) {
        board::set_lcd_dc(self.gpiob, true);
        board::set_lcd_cs(self.gpiob, false);
        for &b in bytes {
            self.spi_write_byte(b);
        }
        self.spi_wait_idle();
        board::set_lcd_cs(self.gpiob, true);
    }

    fn command(&self, cmd: u8, args: &[u8]) {
        self.write_command(cmd);
        if !args.is_empty() {
            self.write_data(args);
        }
    }

    fn set_window(&self, x0: u16, y0: u16, x1: u16, y1: u16) {
        self.command(
            0x2A,
            &[(x0 >> 8) as u8, x0 as u8, (x1 >> 8) as u8, x1 as u8],
        ); // CASET
        self.command(
            0x2B,
            &[(y0 >> 8) as u8, y0 as u8, (y1 >> 8) as u8, y1 as u8],
        ); // RASET
    }

    pub fn init(&self, syst: &mut SYST) {
        board::set_lcd_reset(self.gpiob, true);
        delay::ms(syst, 10);
        board::set_lcd_reset(self.gpiob, false);
        delay::ms(syst, 10);
        board::set_lcd_reset(self.gpiob, true);
        delay::ms(syst, 120);

        self.command(0x11, &[]); // SLPOUT
        delay::ms(syst, 120);

        self.command(0xB1, &[0x05, 0x3A, 0x3A]); // FRMCTR1
        self.command(0xB2, &[0x05, 0x3A, 0x3A]); // FRMCTR2
        self.command(0xB3, &[0x05, 0x3A, 0x3A, 0x05, 0x3A, 0x3A]); // FRMCTR3
        self.command(0xB4, &[0x03]); // INVCTR
        self.command(0xC0, &[0x62, 0x02, 0x04]); // PWCTR1
        self.command(0xC1, &[0xC0]); // PWCTR2
        self.command(0xC2, &[0x0D, 0x00]); // PWCTR3
        self.command(0xC3, &[0x8D, 0x6A]); // PWCTR4
        self.command(0xC4, &[0x8D, 0xEE]); // PWCTR5
        self.command(0xC5, &[0x12]); // VMCTR1
        self.command(
            0xE0,
            &[
                0x03, 0x1B, 0x12, 0x11, 0x3F, 0x3A, 0x32, 0x34, 0x2F, 0x2B,
                0x30, 0x3A, 0x00, 0x00, 0x01, 0x05,
            ],
        ); // GMCTRP1
        self.command(
            0xE1,
            &[
                0x03, 0x1B, 0x12, 0x11, 0x32, 0x2F, 0x2A, 0x2F, 0x2E, 0x2C,
                0x35, 0x3F, 0x00, 0x00, 0x01, 0x05,
            ],
        ); // GMCTRN1
        self.command(0xFC, &[0x8C]); // vendor extension, purpose unknown
        self.command(0x36, &[0x60]); // MADCTL
        self.command(0x3A, &[0x05]); // COLMOD = RGB565
        delay::ms(syst, 10);
        self.command(0x29, &[]); // DISPON
    }
}

impl Canvas for St7735<'_> {
    fn open(&mut self, x: i16, y: i16, w: i16, h: i16) {
        debug_assert!(x >= 0 && y >= 0 && x + w <= W && y + h <= H);
        self.set_window(x as u16, y as u16, (x + w - 1) as u16, (y + h - 1) as u16);
        self.write_command(0x2C); // RAMWR
        board::set_lcd_dc(self.gpiob, true);
        board::set_lcd_cs(self.gpiob, false);
        if copy().on {
            copy().tell(&[x as u8, y as u8, w as u8, h as u8]);
        }
    }

    fn dot(&mut self, c: Color) {
        self.spi_write_byte((c >> 8) as u8);
        self.spi_write_byte(c as u8);
        if copy().on {
            copy().dot(c);
        }
    }

    fn close(&mut self) {
        self.spi_wait_idle();
        board::set_lcd_cs(self.gpiob, true);
        copy().end_run();
        // A whole screen takes a while, and a finger doesn't wait.
        keys::look();
    }

    fn letters(&mut self, at: u32, to: &mut [u8]) {
        self.nor.read_bytes(LARGE_AT + at, to);
    }

    fn wiped(&mut self) -> &mut Option<Color> {
        static mut WIPED: Option<Color> = None;
        unsafe { &mut *core::ptr::addr_of_mut!(WIPED) }
    }
}

fn copy() -> &'static mut Copy {
    // There is one thread, no interrupt, and nobody keeps what this gives.
    unsafe { &mut *core::ptr::addr_of_mut!(COPY) }
}

impl Copy {
    fn tell(&mut self, b: &[u8]) {
        for &b in b {
            put(b);
            self.sum = self.sum.wrapping_add(b as u16);
        }
    }

    fn dot(&mut self, c: Color) {
        if c != self.colour || self.run == 255 {
            self.end_run();
            self.colour = c;
        }
        self.run += 1;
    }

    fn end_run(&mut self) {
        if self.run > 0 {
            let [a, b] = self.colour.to_be_bytes();
            self.tell(&[self.run, a, b]);
            self.run = 0;
        }
    }
}

/// Everything that `paint` paints goes to the computer, too, the way `core/src/cable.rs` says.
pub fn copied(paint: impl FnOnce()) {
    (copy().on, copy().sum) = (true, 0);
    paint();
    copy().on = false;
    let [a, b] = copy().sum.to_be_bytes();
    [255, a, b].into_iter().for_each(put);
}
