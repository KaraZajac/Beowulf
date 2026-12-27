"""AT32F421C8T7 model, just enough to run Baofeng's KDH bootloader, the flash dumpers and the
first steps of the factory firmware.

Follows the reference manual (RM_AT32F421 V2.04, chapter 5) where it matters here:
  - main flash is 64 sectors of 1 KB, each erased on its own
  - erasing any part of the 4 KB extension area at 0x1FFFE400 erases all of it
  - with access protection on, sectors 0-3 (the bootloader) can't be erased or written
  - a word can only be programmed if it's erased
The serial line only carries what the program sends if the pin, the clock and the
baud rate are set up right, as on the real chip.
"""
import struct

from unicorn import Uc, UcError, UC_ARCH_ARM, UC_MODE_THUMB, UC_MODE_MCLASS, UC_HOOK_CODE, UC_HOOK_MEM_READ, UC_HOOK_MEM_WRITE, UC_PROT_ALL
from unicorn.arm_const import *

FLASH, FLASH_SIZE = 0x08000000, 0x10000
INFO, EXT, EXT_SIZE, FSIZE, USD = 0x1FFFE000, 0x1FFFE400, 0x1000, 0x1FFFF7E0, 0x1FFFF800
RAM, RAM_SIZE = 0x20000000, 0x4000
TRAMP = 0x0A000000
SIDE1, SIDE2 = ("B", 6), ("A", 15)


class Stuck(Exception):
    pass


class Chip:
    def __init__(self, bootloader, app, data=b"", usd=b"\x00\xFF" + b"\xFF" * 510, uid=bytes(range(1, 13)),
                 ext_erase_all=True, ext_may_read=True):
        self.uc = uc = Uc(UC_ARCH_ARM, UC_MODE_THUMB | UC_MODE_MCLASS)
        uc.ctl_set_cpu_model(UC_CPU_ARM_CORTEX_M4)
        self.flash = bytearray(b"\xFF" * FLASH_SIZE)
        self.flash[:len(bootloader)] = bootloader
        self.flash[0x1000:0x1000 + len(app)] = app
        self.info = bytearray(b"\xFF" * 0x2000)
        self.info[EXT - INFO:EXT - INFO + len(data)] = data
        self.info[FSIZE - INFO:FSIZE - INFO + 4] = struct.pack("<I", FLASH_SIZE // 1024)
        self.info[FSIZE - INFO + 8:FSIZE - INFO + 20] = uid
        self.info[USD - INFO:USD - INFO + 512] = usd
        self.protected = usd[:2] != b"\xA5\x5A"
        self.ext_erase_all = ext_erase_all
        self.ext_may_read = ext_may_read    # whether code in the data block may read a protected chip's main flash
        uc.mem_map(0, FLASH_SIZE, UC_PROT_ALL)
        uc.mem_map(FLASH, FLASH_SIZE, UC_PROT_ALL)
        uc.mem_map(INFO, 0x2000, UC_PROT_ALL)
        uc.mem_map(RAM, RAM_SIZE, UC_PROT_ALL)
        uc.mem_map(TRAMP, 0x1000, UC_PROT_ALL)
        uc.mem_write(TRAMP, b"\xFE\xE7" * 8)
        uc.mmio_map(0x40000000, 0x24000, self._rd(0x40000000), None, self._wr(0x40000000), None)
        uc.mmio_map(0x48000000, 0x2000, self._rd(0x48000000), None, self._wr(0x48000000), None)
        uc.mmio_map(0xE000E000, 0x1000, self._rd(0xE000E000), None, self._wr(0xE000E000), None)
        uc.hook_add(UC_HOOK_MEM_WRITE, self._flash_write, begin=FLASH, end=FLASH + FLASH_SIZE - 1)
        uc.hook_add(UC_HOOK_MEM_WRITE, self._flash_write, begin=INFO, end=INFO + 0x1FFF)
        if self.protected and not ext_may_read:
            uc.hook_add(UC_HOOK_MEM_READ, self._forbidden, begin=FLASH, end=FLASH + FLASH_SIZE - 1)
        self.ms = 0.0                       # virtual time
        self.log = []                       # (what, address) for every erase, and every refused operation
        self.programmed = set()             # addresses of programmed words
        self.keys = set()                   # pressed keys, as (port, pin)
        self.to_radio, self.from_radio = bytearray(), bytearray()
        self.resets = 0
        self.dropped = 0                    # bytes sent with the port set up wrong
        self.light = []                     # flashlight changes, (ms, on)
        self.faults = []                    # (where, why): each ends in the bootloader's HardFault loop
        self.data_block_entry = None        # (address, ms, caller) of the first call into the data block
        self._watch = None
        self.reset()

    # ---- power and reset
    def watch_data_block(self):
        """Note where and when the program first runs something in the data block."""
        def hit(uc, addr, size, _):
            if self.data_block_entry is None:
                self.data_block_entry = (addr, self.ms, uc.reg_read(UC_ARM_REG_LR) & ~1)
        self.data_block_entry = None
        self.uc.ctl_flush_tb()              # or code that has run before wouldn't be noticed
        self._watch = self.uc.hook_add(UC_HOOK_CODE, hit, begin=EXT, end=EXT + EXT_SIZE - 1)

    def _unwatch(self):
        if self._watch is not None and self.data_block_entry is not None:
            self.uc.hook_del(self._watch)
            self._watch = None

    def reset(self):
        self.reg = {}
        self.faults = [f for f in getattr(self, "faults", []) if "allowed" not in f[1]]
        self.sts, self.ctl_locked, self.keyseq, self.fsts = 0, True, [], 0
        self.pending, self.want_reset = [], False
        self.rdr, self.rdbf = 0, False
        self.uc.mem_write(0, bytes(self.flash))
        self.uc.mem_write(FLASH, bytes(self.flash))
        self.uc.mem_write(INFO, bytes(self.info))
        sp, pc = struct.unpack_from("<II", self.flash)
        self.uc.reg_write(UC_ARM_REG_MSP, sp)
        self.uc.reg_write(UC_ARM_REG_SP, sp)
        self.uc.reg_write(UC_ARM_REG_PRIMASK, 0)
        self.uc.reg_write(UC_ARM_REG_LR, 0xFFFFFFFF)
        self.pc = pc & ~1
        self.resets += 1

    def power_cycle(self, keys=()):
        self.keys = set(keys)
        self.uc.mem_write(RAM, b"\xA7" * RAM_SIZE)      # RAM holds rubbish after power-on
        self.to_radio.clear()
        self.reset()

    # ---- flash
    def _forbidden(self, uc, access, addr, size, value, _):
        if EXT <= uc.reg_read(UC_ARM_REG_PC) < EXT + EXT_SIZE and not self.faults:
            self.faults.append((uc.reg_read(UC_ARM_REG_PC), f"reading {addr:#x} isn't allowed from there"))
            uc.emu_stop()

    def _flash_write(self, uc, access, addr, size, value, _):
        value &= (1 << (8 * size)) - 1
        main = FLASH <= addr < FLASH + FLASH_SIZE
        mem, off = (self.flash, addr - FLASH) if main else (self.info, addr - INFO)
        old = bytes(mem[off:off + size])
        ok = not self.ctl_locked and self.reg.get(0x40022010, 0) & 1 and (main or EXT <= addr < EXT + EXT_SIZE)
        if ok and main and self.protected and off < 0x1000:
            self.fsts |= 1 << 4
            self.log.append(("refused write (protected)", addr))
            ok = False
        elif ok and old != b"\xFF" * size:
            self.fsts |= 1 << 2
            self.log.append(("refused write (not erased)", addr))
            ok = False
        elif not ok:
            self.log.append(("stray write", addr))
        if ok:
            mem[off:off + size] = value.to_bytes(size, "little")
            self.programmed.add(addr)
        self.pending.append((addr, bytes(mem[off:off + size])))

    def _settle(self):
        for addr, data in self.pending:
            self.uc.mem_write(addr, data)
            if addr >= FLASH and addr < FLASH + FLASH_SIZE:
                self.uc.mem_write(addr - FLASH, data)
        self.pending.clear()

    def _erase(self, addr):
        if FLASH <= addr < FLASH + FLASH_SIZE:
            s = (addr - FLASH) & ~0x3FF
            if self.protected and s < 0x1000:
                self.fsts |= 1 << 4
                self.log.append(("refused erase (protected)", addr))
                return
            self.flash[s:s + 0x400] = b"\xFF" * 0x400
            self.uc.mem_write(FLASH + s, b"\xFF" * 0x400)
            self.uc.mem_write(s, b"\xFF" * 0x400)
            self.log.append(("erase 1 KB", FLASH + s))
        elif EXT <= addr < EXT + EXT_SIZE:
            a, n = (EXT, EXT_SIZE) if self.ext_erase_all else (addr & ~0x3FF, 0x400)
            self.info[a - INFO:a - INFO + n] = b"\xFF" * n
            self.uc.mem_write(a, b"\xFF" * n)
            self.log.append((f"erase {n // 1024} KB data area", a))
        self.fsts |= 1 << 5

    # ---- clocks and serial port
    def sclk(self):
        cfg = self.reg.get(0x40021004, 0)
        if cfg & 3 == 0:
            f = 48_000_000 if self.reg.get(0x40021054, 0) & 1 << 9 and self.reg.get(0x40021030, 0) & 1 << 25 else 8_000_000
        elif cfg & 3 == 2:                              # PLL, from HICK / 2 or from the 16 MHz crystal
            m = (cfg >> 18 & 0xF) | (cfg >> 29 & 3) << 4
            source = 4_000_000 if not cfg & 1 << 16 else 8_000_000 if cfg & 1 << 17 else 16_000_000
            f = source * (16 if m == 15 else m + (2 if m < 15 else 1))
        else:
            f = 16_000_000
        div = lambda v, on: 1 if not v & on else 2 << (v & (on - 1))
        ahb = f // (1 if not cfg & 0x80 else [2, 4, 8, 16, 64, 128, 256, 512][cfg >> 4 & 7])
        return f, ahb, ahb // div(cfg >> 11 & 7, 4)     # core, AHB, APB2

    def uart_ok(self, tx):
        pin = 9 if tx else 10
        a = self.reg
        if not a.get(0x40021018, 0) & 1 << 14 or not a.get(0x40021014, 0) & 1 << 17:
            return "clock off"
        if a.get(0x48000000, 0x28000000) >> 2 * pin & 3 != 2 or a.get(0x48000024, 0) >> 4 * (pin - 8) & 15 != 1:
            return "pin not set up"
        c = a.get(0x4001380C, 0)
        if not c & 1 << 13 or not c & (1 << 3 if tx else 1 << 2) or c & 1 << 12 or c & 1 << 10:
            return "port off, 9 bits or parity"
        div = a.get(0x40013808, 0) & 0xFFFF
        baud = self.sclk()[2] / div if div else 0
        if abs(baud / 115200 - 1) > 0.025:
            return f"{baud:.0f} baud"
        return None

    # ---- registers
    def _rd(self, base):
        def rd(uc, off, size, _):
            a = base + off
            self._settle()
            word = self._read(a & ~3)
            return word >> 8 * (a & 3) & ((1 << 8 * size) - 1)
        return rd

    def _read(self, a):
        r = self.reg
        if a == 0x40021000:                             # CRM_CTRL: ready flags follow the enables
            v = r.get(a, 0x83) & ~0x02020002
            return v | (v & 0x01010001) << 1
        if a == 0x40021004:
            v = r.get(a, 0) & ~0xC
            return v | (v & 3) << 2
        if a == 0x4002200C:
            return self.fsts
        if a == 0x40022010:
            return r.get(a, 0) & ~0x80 | (0x80 if self.ctl_locked else 0)
        if a == 0x4002201C:                             # USD: bit 1 = access protection on
            return 0x03FFFFFC | (2 if self.protected else 0)
        if a == 0x40013800:
            return 0xC0 | (0x20 if self.rdbf else 0)
        if a == 0x40013804:
            self.rdbf = False
            return self.rdr
        if a in (0x48000010, 0x48000410):               # keys pull their pin low
            port = "A" if a == 0x48000010 else "B"
            return 0xFFFF & ~sum(1 << n for p, n in self.keys if p == port)
        if a == 0xE000ED0C:
            return r.get(a, 0) & 0x700 | 0xFA050000
        if a == 0xE000E010:                             # SysTick: it always just ran out, so delays end
            return r.get(a, 0) | (1 << 16 if r.get(a, 0) & 1 else 0)
        if a in (0x40013008, 0x40003808):               # SPI: ready, nothing to wait for
            return 3
        if a == 0x40012408:                             # ADC calibration is finished at once
            return r.get(a, 0) & ~0xC
        if a == 0x40012400:
            return 2
        return r.get(a, 0)

    def _wr(self, base):
        def wr(uc, off, size, value, _):
            a = base + off
            self._settle()
            if size != 4:
                sh = 8 * (a & 3)
                m = ((1 << 8 * size) - 1) << sh
                full = a & ~3
                keep = 0 if full in (0x40013804,) else self.reg.get(full, 0) & ~m
                value = keep | (value << sh & m)
                a = full
            self._write(a, value & 0xFFFFFFFF)
        return wr

    def _write(self, a, v):
        r = self.reg
        if a == 0x40022004:
            self.keyseq.append(v)
            if self.keyseq[-2:] == [0x45670123, 0xCDEF89AB]:
                self.ctl_locked = False
            return
        if a == 0x4002200C:
            self.fsts &= ~v
            return
        if a == 0x40022010:
            if self.ctl_locked:
                return
            if v & 0x80:
                self.ctl_locked, self.keyseq = True, []
            if v & 0x40:                                # ERSTR
                self.fsts = 0
                if v & 4:
                    self.log.append(("MASS ERASE", 0))
                    self.flash[0x1000 if self.protected else 0:] = b"\xFF" * (FLASH_SIZE - (0x1000 if self.protected else 0))
                elif v & 2:
                    self._erase(r.get(0x40022014, 0))
                v &= ~0x40
            r[a] = v & ~0x80
            return
        if a == 0x40013800:
            return                                      # flags are cleared by the data register here
        if a == 0x40013804:
            why = self.uart_ok(True)
            if why:
                self.dropped += 1
                self.why = why
                if "baud" in why:                       # a PC gets something all the same, only nothing sensible
                    self.from_radio.append((v * 37 + self.dropped * 11) & 0xFF)
            else:
                self.from_radio.append(v & 0xFF)
            self.ms += 10 / 115.2
            return
        if a in (0x48001418, 0x48001428, 0x48001414):   # port F set, clear, output
            odt = r.get(0x48001414, 0)
            new = {0x48001418: odt | v & 0xFFFF, 0x48001428: odt & ~v, 0x48001414: v & 0xFFFF}[a]
            if (new ^ odt) & 0x80:
                self.light.append((self.ms, bool(new & 0x80)))
            r[0x48001414] = new
            return
        if a == 0xE000ED0C:
            if v >> 16 == 0x05FA and v & 4:
                self.want_reset = True
            r[a] = v & 0x700
            return
        if a == 0xE000E100:
            r[a] = r.get(a, 0) | v
            return
        r[a] = v

    # ---- running
    def _irq(self, vector):
        """One interrupt: stack the registers, run the handler to its end, unstack."""
        uc = self.uc
        regs = [UC_ARM_REG_R0, UC_ARM_REG_R1, UC_ARM_REG_R2, UC_ARM_REG_R3, UC_ARM_REG_R12, UC_ARM_REG_LR]
        saved = [uc.reg_read(x) for x in regs]
        flags, sp = uc.reg_read(UC_ARM_REG_XPSR), uc.reg_read(UC_ARM_REG_SP)
        uc.reg_write(UC_ARM_REG_SP, (sp - 32) & ~7)
        uc.reg_write(UC_ARM_REG_LR, TRAMP | 1)
        vtor = self.reg.get(0xE000ED08, 0)
        h = struct.unpack("<I", uc.mem_read(vtor + 4 * vector, 4))[0]
        uc.emu_start(h | 1, TRAMP, 0, 200_000)
        if uc.reg_read(UC_ARM_REG_PC) & ~1 != TRAMP:
            if uc.reg_read(UC_ARM_REG_PRIMASK) & 1:     # it took over for good, with interrupts off
                self.pc = uc.reg_read(UC_ARM_REG_PC) & ~1
                return
            raise Stuck(f"interrupt {vector} never returned")
        uc.reg_write(UC_ARM_REG_SP, sp)
        for x, v in zip(regs, saved):
            uc.reg_write(x, v)
        uc.reg_write(UC_ARM_REG_XPSR, flags)

    def tick(self, instructions=3000):
        """About one millisecond, or longer if the program sent bytes meanwhile."""
        t0 = self.ms
        try:
            self.uc.emu_start(self.pc | 1, 0xFFFFFFFE, 0, instructions)
            self.pc = self.uc.reg_read(UC_ARM_REG_PC) & ~1
            if self.faults and "allowed" in self.faults[-1][1]:
                self.pc = struct.unpack("<I", self.uc.mem_read(self.reg.get(0xE000ED08, 0) + 12, 4))[0] & ~1
        except UcError as fault:                        # as on the chip: on to the HardFault handler
            self.faults.append((self.uc.reg_read(UC_ARM_REG_PC), str(fault)))
            vtor = self.reg.get(0xE000ED08, 0)
            self.pc = struct.unpack("<I", self.uc.mem_read(vtor + 12, 4))[0] & ~1
            self.uc.reg_write(UC_ARM_REG_SP, self.uc.reg_read(UC_ARM_REG_MSP) if RAM < self.uc.reg_read(UC_ARM_REG_MSP) <= RAM + RAM_SIZE else RAM + RAM_SIZE)
        self._settle()
        self._unwatch()
        if self.want_reset:
            self.reset()
        self.ms = max(self.ms, t0 + 1.0)
        if self.uc.reg_read(UC_ARM_REG_PRIMASK) & 1:
            return
        if self.reg.get(0xE000E010, 0) & 3 == 3:
            self._irq(15)
        for _ in range(64):
            if not self.to_radio or self.uc.reg_read(UC_ARM_REG_PRIMASK) & 1:
                break
            b = self.to_radio.pop(0)
            if self.uart_ok(False) is None:
                self.rdr, self.rdbf = b, True
                if self.reg.get(0x4001380C, 0) & 0x20 and self.reg.get(0xE000E100, 0) & 1 << 27:
                    self._irq(16 + 27)

    def run(self, ms, instructions=3000):
        end = self.ms + ms
        while self.ms < end:
            self.tick(instructions)


def fake_serial(chip, tick=3000):
    """A stand-in for pyserial, plus a clock, so the PC tools run unmodified against `chip`."""
    import types

    class Serial:
        def __init__(self, port=None, baudrate=9600, timeout=None, **_):
            assert baudrate == 115200, baudrate
            self.timeout, self.dtr, self.rts = timeout, True, True
            chip.from_radio.clear()

        def write(self, data):
            chip.to_radio += data
            return len(data)

        def read(self, n=1):
            end = chip.ms + (self.timeout or 0) * 1000
            while len(chip.from_radio) < n and chip.ms < end:
                chip.tick(tick)
            out = bytes(chip.from_radio[:n])
            del chip.from_radio[:n]
            return out

        def reset_input_buffer(self):
            chip.from_radio.clear()

        def flush(self):
            pass

        def close(self):
            pass

    m = types.ModuleType("serial")
    m.Serial, m.SerialException = Serial, OSError
    return m
