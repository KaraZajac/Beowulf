"""An emulated radio that hears digital voices (P25), for src/digital.rs: with a modem that runs twice as fast as it should, two interrupts, and what the speaker's pin says.

    from p25_radio import Digital, Talk
    r = Digital(nor=..., on_air=[Talk(462_712_500, -70, at=2.0, name="p25-clear.modem")])
    r.run_ms(3000); r.said()                    # 8,000 samples a second

The modem does what a real one did on 2026-12-29 (docs/P25.md), and p25_signal.py makes what it hears. The processor is interrupted between two blocks of its program, as in the ARMv7-M manual (B1.5.6): it
puts eight numbers on its stack and takes them back afterwards. Only the two interrupts that this firmware uses are here. The processor's own work takes time, counted for every instruction (`cost`).
"""
import bisect
import ctypes
import itertools
import math
import pathlib
import random
import struct
import sys

import capstone
from unicorn import UC_HOOK_BLOCK
from unicorn import arm_const as arm

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import radio as emu  # noqa: E402
import screen_emu as base  # noqa: E402

HALF, USUAL = emu.SLOWER, emu.WAKES_UP[emu.CRYSTAL]
SPEED = 0x00C9
LOOKS = 26e6 / 512          # so often a second the chip looks at the signal then
LEAD = 60                   # so many symbols come before the first frame
SLIPS = 1 / 380             # so often the chip hands out an old word
LATER = 35                  # so many microseconds after the good one; at a look 60 after that one was seen it was always there


class Talk(emu.Voice):
    """A call, as p25_signal.py has written it down, or p25_two.py for Phase 2 (`p25-two*`). Nothing of it is heard in the first `late` seconds, and it can't be made out from one moment to the other of `gap`,
    in seconds, too."""

    def __init__(self, hz, dbm, at, name, late=0.0, gap=(0, 0)):
        super().__init__(hz, dbm, at=at)
        self.begins, self.gap = at + late, [(at + x) * 1e6 for x in gap]
        b = (HERE / name).read_bytes()
        n, m, first = struct.unpack_from("<III", b)
        self.below = [b[12 + i // 8] >> (7 - i % 8) & 1 for i in range(n)]
        b = b[12 + (n + 7) // 8:]
        self.bits = [x >> 7 for x in b]
        looks = list(itertools.accumulate([first] + [x & 127 for x in b[1:]]))
        self.times = [at * 1e6 + x / LOOKS * 1e6 for x in looks]                      # when each bit is ready, in microseconds
        # Phase 2 has 6,000 symbols a second, and the modem has to be set to that (0x72 is the speed times 10.32444).
        baud = 6_000 if "two" in name else 4_800
        self.speed = round(baud * 10.32444)
        self.symbols = [(at + (LEAD + i + 1.5) / baud) * 1e6 for i in range(n)]       # and at the usual speed
        self.ends = at + (LEAD + n + 40) / baud

    def on(self, now):
        return self.begins <= now < self.ends


class Hum(emu.Voice):
    """An ordinary channel with nothing but a lasting tone on it, of so many hertz."""

    def __init__(self, hz, dbm, at, tone):
        super().__init__(hz, dbm, at=at)
        self.hum = tone


class Quick(emu.Modem):
    """The same modem at P25's speed: with the chip's usual one it hears the sign of each symbol, and twice as fast some two and a half bits for each. What's in the air it hears only if it's
    set to it, and noise otherwise."""

    def __init__(self, chip):
        super().__init__(chip)
        self.armed, self.found, self.fifo, self.last, self.n, self.rnd, self.till, self.begun = None, False, [], 0, 0, random.Random(3), 0, []
        self.places, self.slips, self.slipped, self.waited, self.old = [], random.Random(5), 0, 0.0, None
        self.side, self.due, self.over = 0, 0.0, 0.0
        self.full = []

    def digital(self):
        return self.chip.regs.get(emu.MODEM) == SPEED

    def quick(self):
        return self.chip.regs.get(emu.CRYSTAL, USUAL) == HALF

    def anything(self, since, now, hum):
        """An ordinary voice, noise or a carrier: that changes sides whenever it likes, and each time the modem counts anew. The first bit comes after three looks, and then one after every four (docs/HARDWARE.md). A
        tone changes them as regularly as a clock."""
        look = 1e6 / LOOKS
        run = lambda: 5e5 / hum if hum else self.rnd.randrange(3, 30) * look
        if self.over <= since:
            self.over, self.due = since + run(), since + 3 * look
        while True:
            while self.due < self.over:
                if self.due > now:
                    return
                yield self.side, self.due
                self.due += 4 * look
            if self.over > now:
                return
            self.side, self.due, self.over = self.side ^ 1, self.over + 3 * look, self.over + run()

    def stream(self, since, now):
        """Every bit that gets ready in this time."""
        chip, r = self.chip, self.chip.regs
        here = chip.listens_at()
        v = next((v for v in chip.voices if isinstance(v, Talk) and abs(v.hz - here) <= 1_800 and v.at * 1e6 <= now and since <= v.ends * 1e6), None)
        right = r.get(emu.OSCILLATORS) == 0x00E0 and r.get(emu.CHECKED, 0) & 0xFFFD == 0x5625 and r.get(emu.CALLS) == 0x3002 and r.get(emu.STATE, 0) & 1
        if self.quick():
            # An open squelch keeps it busy, so that has to be held shut.
            right = right and r.get(emu.SECOND) == 0xFFFF and r.get(emu.LIMITS) == 0 and r.get(emu.DELAYS) == 0x4700 and r.get(emu.HELD) == 0xA000
        else:
            # Phase 1's speed or Phase 2's. At the other one than the call's it hears only noise.
            right = right and r.get(emu.SECOND) in (49_557, 61_947)
            if v and r.get(emu.SECOND) != v.speed:
                v = None
        if not right:
            return
        if v:
            bits, times = (v.bits, v.times) if self.quick() else (v.below, v.symbols)
            i = bisect.bisect_right(times, since)
            while i < len(times) and times[i] <= now:
                yield self.rnd.getrandbits(1) if times[i] < v.begins * 1e6 or v.gap[0] <= times[i] < v.gap[1] else bits[i], times[i]
                i += 1
        elif self.quick():
            yield from self.anything(since, now, next((v.hum for v in chip.voices if isinstance(v, Hum) and abs(v.hz - here) <= 1_800 and v.at * 1e6 <= now), 0))
        else:
            # Noise. At the usual speed it could look like a beginning now and then; that's measured on a real radio, not here.
            step = 1e6 / (r.get(emu.SECOND) / 10.32444)
            t = since + step
            while t <= now:
                yield self.rnd.getrandbits(1), t
                t += step

    def look(self, hurry=False):
        if not self.digital():
            return super().look(hurry)
        now = self.chip.radio.t_us
        if self.old and now >= self.old:
            self.old = None
            self.fifo.append((self.places[0], 0))
            self.slipped += 1
            self.call(12)
        if self.armed is None or now <= self.till:
            return
        r, since, self.till = self.chip.regs, self.till, now
        mark, size = r.get(emu.MARK, 0), ((r.get(emu.SIZE, 0) >> 5 & 7) << 8 | r.get(emu.SIZE, 0) >> 8) + 1
        for bit, t in self.stream(max(since, self.armed), now):
            self.last = (self.last << 1 | bit) & 0xFFFF
            if not self.found:
                # It begins to look with nothing but zeros, and it knows its bits either way up. (Measured on a real radio on 2026-12-30, like all that follows about packets.)
                if self.last in (mark, mark ^ 0xFFFF):
                    self.found, self.n = True, 0
                    self.begun.append(t)
                    self.call(1)
                continue
            self.n += 1
            if self.n % 8:
                continue
            both = r[emu.CHECKED] & 2
            if both or self.n % 16 == 0:
                # Low byte first. If every byte is handed over at once, the one before is in there a second time.
                if len(self.fifo) < 8:
                    self.fifo.append(((self.last & 0xFF) << 8 | self.last >> 8, t))
                else:
                    # While what a voice needs is fetched from the memory chip nobody takes them, and that's all right.
                    self.lost += self.chip.radio.enabled
                # Only at this very number. If somebody is late and two are waiting, it never calls again.
                if len(self.fifo) == r.get(emu.FULL, 0) & 7:
                    self.call(12)
            if self.n // 8 == size:
                # Full. It looks for the next one by itself.
                self.found, self.last = False, 0
                self.full.append(now)
                self.call(13)

    def written(self, reg, was, value):
        if not self.digital():
            return super().written(reg, was, value)
        now = self.chip.radio.t_us
        if reg == emu.MODEM and value & 1 and not was & 1:
            self.on_since = now
        elif reg == emu.CALLED:
            self.fetched, self.pending = self.pending, 0
        elif reg == emu.CONTROL:
            if value & 0x4000:
                self.fifo.clear()
                self.old = None
            if value & 0x1000 and not was & 0x1000:
                self.armed, self.found, self.last = max(now, self.on_since + 5_000), False, 0
                self.till = self.armed
            elif not value & 0x1000:
                self.armed = None

    def read(self, reg):
        if not self.digital():
            return super().read(reg)
        self.look()
        if reg == emu.CALLED:
            return self.fetched
        assert self.fifo, "it fetches a word that isn't there"
        word, ready = self.fifo.pop(0)
        if self.quick() and ready:
            # How long it has waited: the radio takes the moment when it sees a word for the one when it was ready.
            self.waited = max(self.waited, self.chip.radio.t_us - ready)
        self.places = [*self.places[-7:], word] if ready else self.places
        if self.quick() and ready and len(self.places) == 8 and not self.fifo and self.slips.random() < SLIPS:
            # Once in so many times the chip hands out the word from eight places back, right behind another one. Measured on a real radio on 2026-12-30.
            # It isn't there at once: whoever looks too early finds nothing, and it lies in the way of the next one.
            self.old = self.chip.radio.t_us + LATER
        return word


MD = capstone.Cs(capstone.CS_ARCH_ARM, capstone.CS_MODE_THUMB | capstone.CS_MODE_MCLASS)
TMR, DMA, SLOW = 0x4001_2C00, 0x4002_0000, 0x4001_4800
BACK = 0x1FFF_FE00          # where an interrupt goes when it's over: a place that nothing else uses


def cost(code, at):
    """Cycles for a block of the program on a Cortex-M4, after ARM's manual: 1 for most, 2 for memory, more for several registers, a division or a jump. From the flash, with three wait states and a
    buffer of its own, at least as many as it takes to fetch it: that's counted generously, with 85 percent of two cycles for four bytes."""
    n = 0
    for i in MD.disasm(code, at):
        m = i.mnemonic.split(".")[0]
        if m.startswith(("ldrd", "strd")):
            n += 3
        elif m.startswith(("ldm", "stm", "push", "pop", "vldm")):
            n += 1 + i.op_str.count(",") + (2 if "-" in i.op_str else 1) + 3 * ("pc" in i.op_str)
        elif m.startswith(("ldr", "str")):
            n += 2
        elif m.startswith(("udiv", "sdiv")):
            n += 8
        elif m.startswith(("b", "cb", "tb")) and m not in ("bic", "bics", "bfi", "bfc", "bkpt"):
            n += 3
        else:
            n += 1
    return n if at >> 28 == 2 else max(n, len(code) / 2 * .85)


class Rest(emu.Sleep):
    """An interrupt wakes the processor, too."""

    def rest(self):
        r = self.radio
        if r.match is None or not r.enabled:
            return super().rest()
        self.look()
        if not self.call:
            r.t_us = max(r.t_us, min(r.until, r.match, self.due() * self.TICK))
            self.look()
        if self.call or r.t_us >= r.match:
            self.call = False
            return True
        return False


class Digital(emu.Radio):
    def __init__(self, **k):
        self.moving, self.enabled, self.active = {}, False, []
        self.started, self.prescale = None, 1  # timer 17
        self.round = None                      # since when the speaker's ring has been going round, and how far
        self.spoken, self.deepest, self.late = [], 0x2000_4000, 0
        self.rows = 0    # so many interrupts came in the middle of a row of conditional instructions
        self.tick = True  # one of the bootloader's own ticks is still waiting
        self.group, self.slowest = 7, 0  # who may interrupt whom, as the bootloader leaves it (nobody anybody), and the slow interrupt's place in that. The fourth real try showed it
        self.fell, self.line = 0.0, 0  # when the radio chip's clock went down the last time, and what the chip has put on its wire
        # Only the plain chip is known to hear them, so that's the one, whatever CHIP says.
        super().__init__(**{"chip": emu.PLAIN, **k})
        self.cost, self.spent = ((ctypes.c_double * emu.Shared.PLACES)() for _ in range(2))
        self.shared.cost, self.shared.spent = self.cost, self.spent
        self.loose = (ctypes.c_double * emu.Shared.LOOSE)()  # the same as `cost` for what's in the working memory now
        self.shared.loose = self.loose
        self.sleep = Rest(self)
        self.rf.modem = Quick(self.rf)
        self.uc.mem_write(BACK, b"\x00\xbf\xfe\xe7")
        self.count_time()
        # The bootloader locks all interrupts before it starts a program (`cpsid i` at 0x08000F10). The first real radio showed that: nothing came, and the emulator had known nothing about it.
        self.uc.reg_write(arm.UC_ARM_REG_PRIMASK, 1)

    # These lie where fast.c gets to them, too.
    match = property(lambda self: None if self.shared.due == math.inf else self.shared.due, lambda self, v: setattr(self.shared, "due", math.inf if v is None else v))
    flag = property(lambda self: bool(self.shared.look & 1), lambda self, v: setattr(self.shared, "look", self.shared.look & ~1 | bool(v)))
    pendsv = property(lambda self: bool(self.shared.look & 2), lambda self, v: setattr(self.shared, "look", self.shared.look & ~2 | 2 * bool(v)))

    @property
    def busy(self):
        """The cycles each interrupt has had, by its number, and 0 for the main loop."""
        return {k: v for k, v in enumerate(self.shared.busy) if v}

    @property
    def where(self):
        """In which blocks of the program the interrupts spent them."""
        return {0x0800_0000 + 2 * i: v for i, v in enumerate(self.spent) if v}

    def count_time(self):
        """`block` at the beginning of every block: by way of fast.c, if that's there."""
        c, uc = emu.in_c(), self.uc
        if not c:
            uc.hook_add(UC_HOOK_BLOCK, self.block)
            return

        def ask(at, size):
            try:
                self.block(uc, at, size, None)
            except BaseException as e:
                uc._hook_exception = uc._hook_exception or e
                uc.emu_stop()
        self.shared.ask = self.asked = emu.Shared.ASK(ask)
        hook = ctypes.c_size_t()
        status = emu.binding.uclib.uc_hook_add(uc._uch, ctypes.byref(hook), UC_HOOK_BLOCK, ctypes.cast(c.block, ctypes.c_void_p), ctypes.byref(self.shared), ctypes.c_uint64(1), ctypes.c_uint64(0))
        assert status == 0, status

    def locked(self):
        """Nobody interrupts anything until the program allows it. Then whatever is still waiting comes at once."""
        if self.uc.reg_read(arm.UC_ARM_REG_PRIMASK) & 1:
            return True
        assert not self.tick, "the bootloader's tick comes now, and nobody is there for it"
        return False

    LOW = 0.6  # microseconds, as they're counted here. On the real one 0.1 is far too little, and with what's 0.48 here every sixth word was still wrong

    def _set_odt(self, port, new):
        """The wires to the radio chip. It changes its answer when the clock goes down, and pulls only weakly: if the clock comes up again too early, a one that should become a zero is still a one. The second real
        and the third real try showed that: the strength A8 was read as FC, and most frames were lost."""
        rises, falls = (port == "A" and x & 4 for x in (new & ~self.odt[port], self.odt[port] & ~new))
        if falls:
            self.fell = self.t_us
        super()._set_odt(port, new)
        if rises and self.rf.phase == "r":
            before, self.line = self.line, self.rf.out
            if before and self.t_us - self.fell < self.LOW:
                self.rf.out = 1
        elif self.rf.phase != "r":
            self.line = 0

    def read_at_once(self):
        """Not here: while the memory chip is read, interrupts have to come through."""

    def fetched_something(self):
        ctypes.memset(self.loose, 0, ctypes.sizeof(self.loose))

    # --- time, and what interrupts it ---

    def block(self, uc, at, size, _):
        if at == BACK:
            return self.back(uc)
        place = at - 0x0800_0000 >> 1
        if 0 <= place < emu.Shared.PLACES:
            c = self.cost[place]
            if not c:
                c = self.cost[place] = cost(bytes(uc.mem_read(at, size)), at)
            if self.shared.who:
                self.spent[place] += c
        else:
            # In the working memory there may be something else the next time. fast.c remembers it until something is fetched from the memory chip.
            code = at, bytes(uc.mem_read(at, size))
            c = self.moving.get(code)
            if c is None:
                c = self.moving[code] = cost(code[1], at)
            if at >> 14 == 0x2000_0000 >> 14:
                self.loose[(at & 0x3FFF) >> 1] = c
        self.t_us += c / 120
        self.shared.busy[self.shared.who] += c
        if self.match is not None and self.t_us >= self.match:
            self.late = max(self.late, self.t_us - self.match)
            self.flag, self.match = True, self.match + 65_536 * self.prescale / 120
        if self.flag and self.enabled and self.reg(SLOW + 0x0C) & 2 and (not self.active or 38 not in self.active and self.slowest >> self.group + 1) and not self.locked():
            self.interrupt(uc, at, 38)
        elif self.pendsv and not self.active and not self.locked():
            self.pendsv = False
            self.interrupt(uc, at, 14)

    # What the last result was, and in which of a row of conditional instructions it is (the IT bits). The processor puts both away. Without the second, the interrupt's own first instructions
    # would be conditional.
    RESULT, ROW = 0xF80F_0000, 0x0600_FC00
    REGS = [arm.UC_ARM_REG_R0, arm.UC_ARM_REG_R1, arm.UC_ARM_REG_R2, arm.UC_ARM_REG_R3, arm.UC_ARM_REG_R12, arm.UC_ARM_REG_LR]

    def interrupt(self, uc, at, number):
        assert number != 38 or self.fm.scl, "the quick interrupt talks to the radio chip while the main loop talks to the music chip, on the same wire"
        sp = uc.reg_read(arm.UC_ARM_REG_SP)
        odd = sp & 4
        sp -= 32 + odd
        flags = uc.reg_read(arm.UC_ARM_REG_XPSR) & (self.RESULT | self.ROW)
        self.rows += bool(flags & self.ROW)
        uc.reg_write(arm.UC_ARM_REG_XPSR, flags & self.RESULT | 1 << 24)
        uc.mem_write(sp, struct.pack("<8I", *(uc.reg_read(r) for r in self.REGS), at | 1, flags | odd << 7))
        self.deepest = min(self.deepest, sp)
        uc.reg_write(arm.UC_ARM_REG_SP, sp)
        uc.reg_write(arm.UC_ARM_REG_LR, BACK | 1)
        self.active.append(number)
        self.shared.who = number
        self.t_us += 12 / 120
        uc.reg_write(arm.UC_ARM_REG_PC, struct.unpack_from("<I", self.image, 4 * number)[0] | 1)

    def back(self, uc):
        sp = uc.reg_read(arm.UC_ARM_REG_SP)
        *regs, pc, flags = struct.unpack("<8I", uc.mem_read(sp, 32))
        for r, v in zip(self.REGS, regs):
            uc.reg_write(r, v)
        uc.reg_write(arm.UC_ARM_REG_SP, sp + 32 + (flags >> 7 & 4))
        uc.reg_write(arm.UC_ARM_REG_XPSR, flags & (self.RESULT | self.ROW) | 1 << 24)
        self.active.pop()
        self.shared.who = self.active[-1] if self.active else 0
        self.t_us += 12 / 120
        uc.reg_write(arm.UC_ARM_REG_PC, pc | 1)

    def _scs_write(self, off, value):
        if off in (0x100, 0x180) and value & 1 << 22:
            self.enabled = off == 0x100
        if off == 0xD0C:
            assert value >> 16 == 0x05FA and not value & 7, f"{value:#x} for the register that can restart the processor"
            self.group = value >> 8 & 7
        if off == 0xD20:
            self.slowest = value >> 16 & 0xF0
        if off == 0xD04:
            self.tick = self.tick and not value >> 25 & 1
            self.pendsv = (self.pendsv or bool(value >> 28 & 1)) and not value >> 27 & 1
        super()._scs_write(off, value)

    # --- the timers and the ring ---

    def reg(self, at):
        return self.regs.get(at, 0)

    def ticks(self):
        return (self.t_us - self.started) * 120 / self.prescale

    def matches(self):
        """When timer 17 gets to the number in its first channel the next time."""
        if self.started is None:
            self.match = None
            return
        t = self.ticks()
        ahead = (self.reg(SLOW + 0x34) - t) % 65_536
        self.match = self.t_us + (ahead or 65_536) * self.prescale / 120

    def _read(self, addr):
        if addr == emu.Sleep.COUNTER:
            # Whoever only waits looks at this all the time. That goes in bigger steps here, but never past an interrupt.
            step = 30 if self.match is None or not self.enabled else max(0, min(30, self.match - self.t_us))
            self.t_us += step if self.speaker else 0
            return self.sleep.counter()
        if addr == DMA + 0x5C:
            return self.ring()
        if addr == SLOW + 0x24:
            return int(self.ticks()) & 0xFFFF if self.started is not None else 0
        return super()._read(addr)

    def _write(self, addr, value):
        if addr in (DMA + 0x58, TMR, TMR + 0x44):
            self.ring()
        super()._write(addr, value)
        if addr == SLOW:
            assert self.reg(0x4002_1018) >> 18 & 1, "timer 17 has no clock"
            on = value & 1
            self.started = self.t_us if on and self.started is None else self.started if on else None
            self.matches()
        elif addr == SLOW + 0x34:
            self.matches()
        elif addr == SLOW + 0x10:
            self.flag = self.flag and bool(value & 2)
        elif addr == SLOW + 0x14:
            self.flag = self.flag or bool(value & 2)
            if value & 1:
                self.prescale = self.reg(SLOW + 0x28) + 1
                assert self.reg(SLOW + 0x2C) == 0xFFFF

    def pulse(self):
        """How long one pulse of timer 1 is, in microseconds, or None if it doesn't run."""
        if not self.reg(0x4002_1018) >> 11 & 1 or not self.reg(TMR) & 1:
            return None
        return (self.reg(TMR + 0x2C) + 1) * (self.reg(TMR + 0x28) + 1) / 120

    def ring(self):
        """What the speaker's ring has given away until now, and how much of it is left in this round."""
        ctrl, count, where, to = (self.reg(DMA + 0x58 + 4 * i) for i in range(4))
        pulse = self.pulse()
        if not (ctrl == 0x25B1 and where == TMR + 0x40 and pulse and self.reg(TMR + 0x0C) & 0x100):
            self.round = None
            return count
        pulse *= self.reg(TMR + 0x30) + 1
        if self.round is None:
            self.round = [self.t_us, 0]
            assert base.RAM_BASE <= to < base.RAM_BASE + 0x4000 and to & 1 == 0, f"the ring lies at {to:#x}"
        since, done = self.round
        now = int((self.t_us - since) / pulse)
        assert now - done < count, "nobody has looked after the ring for a whole round"
        # Only what gets to the pin, and out of it: the pin has to be the timer's, and the fourth channel on.
        pin = self.reg(0x4800_0000) >> 22 & 3 == 2 and self.reg(0x4800_0024) >> 12 & 15 == 2 and self.reg(TMR + 0x20) & 0x3000 == 0x3000 and self.reg(TMR + 0x44) & 0x8000
        for i in range(done, now):
            v, = struct.unpack("<H", self.uc.mem_read(to + 2 * (i % count), 2))
            self.spoken.append(((since + i * pulse) / 1000, v, bool(pin and self.speaker)))
        self.round[1] = now
        return count - now % count

    def said(self):
        """What came out of the speaker: when, in milliseconds, and how far from the middle."""
        return [(t, (v - 2500) * 13 if loud else 0) for t, v, loud in self.spoken]
