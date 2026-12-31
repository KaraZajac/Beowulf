use crate::board;
use crate::hal::uptime;
use crate::keys;
use at32f421_pac as pac;

const CMD_WRITE_ENABLE: u8 = 0x06;
const CMD_READ_STATUS1: u8 = 0x05;
const CMD_READ_DATA: u8 = 0x03;
const CMD_PAGE_PROGRAM: u8 = 0x02;
const CMD_ERASE_SECTOR_4K: u8 = 0x20;
const CMD_ID: u8 = 0x9F;

const STATUS_BUSY_BIT: u8 = 0x01;

pub const PAGE_SIZE: usize = 256;

/// Looks at it every tenth of a millisecond, and gives up after a second. The slowest thing is erasing a sector: 45 ms, 0.4 s in an old chip.
const BUSY_POLL_LIMIT: u32 = 10_000;

pub struct NorFlash<'a> {
    gpioa: &'a pac::Gpioa,
    spi1: &'a pac::Spi1,
}

impl<'a> NorFlash<'a> {
    pub fn new(gpioa: &'a pac::Gpioa, spi1: &'a pac::Spi1) -> Self {
        NorFlash { gpioa, spi1 }
    }

    fn transfer_byte(&mut self, byte: u8) -> u8 {
        while self.spi1.sts().read().tdbe().bit_is_clear() {}
        self.spi1
            .dt()
            .write(|w| unsafe { w.dt().bits(byte as u16) });
        while self.spi1.sts().read().rdbf().bit_is_clear() {}
        self.spi1.dt().read().dt().bits() as u8
    }

    fn send_addr24(&mut self, addr: u32) {
        self.transfer_byte((addr >> 16) as u8);
        self.transfer_byte((addr >> 8) as u8);
        self.transfer_byte(addr as u8);
    }

    pub fn read_bytes(&mut self, addr: u32, buf: &mut [u8]) {
        board::set_norflash_cs(self.gpioa, false);
        self.transfer_byte(CMD_READ_DATA);
        self.send_addr24(addr);
        for b in buf.iter_mut() {
            *b = self.transfer_byte(0x00);
        }
        board::set_norflash_cs(self.gpioa, true);
        if buf.len() > 2_048 {
            // A part of the program takes a dozen milliseconds, and then it's checked and the display wiped. A quick finger is gone by then.
            keys::look();
        }
    }

    pub fn read_status(&mut self) -> u8 {
        board::set_norflash_cs(self.gpioa, false);
        self.transfer_byte(CMD_READ_STATUS1);
        let status = self.transfer_byte(0x00);
        board::set_norflash_cs(self.gpioa, true);
        status
    }

    fn wait_until_ready(&mut self) {
        for _ in 0..BUSY_POLL_LIMIT {
            if self.read_status() & STATUS_BUSY_BIT == 0 {
                return;
            }
            uptime::sleep(1);
            keys::look();
        }
    }

    fn write_enable(&mut self) {
        board::set_norflash_cs(self.gpioa, false);
        self.transfer_byte(CMD_WRITE_ENABLE);
        board::set_norflash_cs(self.gpioa, true);
    }

    fn write_page(&mut self, addr: u32, data: &[u8]) {
        self.write_enable();
        board::set_norflash_cs(self.gpioa, false);
        self.transfer_byte(CMD_PAGE_PROGRAM);
        self.send_addr24(addr);
        for &b in data {
            self.transfer_byte(b);
        }
        board::set_norflash_cs(self.gpioa, true);
        self.wait_until_ready();
    }

    pub fn write_bytes(&mut self, addr: u32, data: &[u8]) {
        let mut addr = addr;
        let mut remaining = data;
        while !remaining.is_empty() {
            let offset_in_page = (addr % PAGE_SIZE as u32) as usize;
            let chunk_len = (PAGE_SIZE - offset_in_page).min(remaining.len());
            let (chunk, rest) = remaining.split_at(chunk_len);
            self.write_page(addr, chunk);
            addr += chunk_len as u32;
            remaining = rest;
        }
    }

    pub fn erase_sector(&mut self, addr: u32) {
        self.write_enable();
        board::set_norflash_cs(self.gpioa, false);
        self.transfer_byte(CMD_ERASE_SECTOR_4K);
        self.send_addr24(addr);
        board::set_norflash_cs(self.gpioa, true);
        self.wait_until_ready();
        // That takes up to half a second, and a channel that moves past a thousand others needs sixteen of them. The radio hasn't got stuck.
        crate::watchdog::still_here();
    }

    /// Maker, kind, and its size as a power of two.
    pub fn id(&mut self) -> [u8; 3] {
        board::set_norflash_cs(self.gpioa, false);
        self.transfer_byte(CMD_ID);
        let id = [0; 3].map(|b| self.transfer_byte(b));
        board::set_norflash_cs(self.gpioa, true);
        id
    }
}
