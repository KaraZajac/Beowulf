"""Baofeng's real factory firmware, running: a published one, on a simulated radio with everything it talks to: memory chip, display, radio chip, keys, battery, port.
Our own radios have another version, which nobody has published; the way it speaks over the cable is the same on a real one (k5njm's notes).

It showed what a stand-in had hidden: this firmware goes into its computer mode at the letters PR, and whatever follows had better be the rest of its greeting.
Slow: a second of its time takes seven of ours at full speed. Nothing here talks to a real radio.
"""
import pathlib
import struct
import sys

PROJECT = pathlib.Path(__file__).resolve().parent.parent
sys.path[:0] = [str(PROJECT / "dumper"), str(PROJECT / "firmware/emu"), str(PROJECT / "loader")]
import at32emu  # noqa: E402
import beowulf  # noqa: E402
import screen_emu as parts  # noqa: E402
from unicorn.arm_const import UC_ARM_REG_PRIMASK  # noqa: E402

RE = PROJECT / "reference/Baofeng-UV-5RM-5RH-RE"
BOOTLOADER = (RE / "reverse_engineering/dumped_btldr.bin").read_bytes()
PROTECTED = b"\x00\xFF" + b"\xFF" * 510
VERSIONS = {p.stem: p for p in sorted((RE / "factory_firmware").glob("*/*.BF"))}


def unpacked(path):
    """A factory file's two parts: the firmware, and the data block that goes with it."""
    raw = pathlib.Path(path).read_bytes()
    _, a, b = struct.unpack_from(">BLL", raw)
    return beowulf.scrambled(raw[16:16 + a])[:a], beowulf.scrambled(raw[16 + a:16 + a + b])[:b]


class Stock(at32emu.Chip):
    FULL, ANSWERING = 60_000, 7_000  # instructions a millisecond: as at its 104 MHz, and enough for one that only answers

    def __init__(self, version, nor, data=None, battery=2_700):
        parts.NOR_SIZE = len(nor)
        self.nor, self.lcd, self.rf, self.fm = parts.Nor(bytes(nor)), parts.Lcd(), parts.Rf(), parts.Fm()
        self.odt, self.nor_rx, self.nor_full, self.battery, self.finger, self.speed = dict.fromkeys("ABCDEF", 0), 0xFF, False, battery, None, self.FULL
        app, block = unpacked(VERSIONS[version])
        super().__init__(BOOTLOADER, app, block if data is None else data, PROTECTED)

    def sclk(self):
        c = self.reg.get(0x4002_1004, 0)
        if c & 3 == 2 and c >> 16 & 1:  # from the 16 MHz crystal
            m = c >> 18 & 0xF | (c >> 29 & 3) << 4
            return ((8e6 if c >> 17 & 1 else 16e6) * (16 if m == 15 else m + (2 if m < 15 else 1)),) * 3
        return (16e6,) * 3 if c & 3 == 1 else super().sclk()

    def pins(self, port, new):
        old, self.odt[port] = self.odt[port], new
        ch = old ^ new
        if port == "C" and ch >> 13 & 1:
            self.rf.scn(not new >> 13 & 1)
        if port == "C" and ch >> 15 & 1:
            self.fm.set_scl(new >> 15 & 1)
        if port == "A" and ch >> 3 & 1:
            self.fm.set_sda(new >> 3 & 1)
        if port == "A" and ch >> 8 & 1:
            self.nor.select(not new >> 8 & 1)
        if port == "A" and ch >> 2 & new >> 2 & 1:
            self.rf.sck_rise(new >> 3 & 1)

    def _write(self, a, v):
        r = a & 0x3FF
        if 0x4800_0000 <= a < 0x4800_1800 and r in (0x14, 0x18, 0x28):
            port = "ABCDEF"[a - 0x4800_0000 >> 10]
            now = self.odt[port]
            self.pins(port, {0x14: v, 0x18: (now | v & 0xFFFF) & ~(v >> 16), 0x28: now & ~v}[r] & 0xFFFF)
        elif a == 0x4001_300C:
            self.nor_rx, self.nor_full = self.nor.transfer(v & 0xFF), True
        elif a == 0x4000_380C:
            if not self.odt["B"] >> 2 & 1:
                (self.lcd.data if self.odt["B"] >> 14 & 1 else self.lcd.command)(v & 0xFF)
        else:
            super()._write(a, v)

    def _read(self, a):
        r = a & 0x3FF
        if 0x4800_0000 <= a < 0x4800_1800 and r in (0x10, 0x14):
            port = "ABCDEF"[a - 0x4800_0000 >> 10]
            v = self.odt[port]
            if r == 0x14:
                return v
            if port == "A":
                v |= 1 << 10 | 1 << 15
                line = self.rf.out if self.rf.phase == "r" else self.fm.drive
                v = v if line is None else v & ~8 | line << 3
            if port == "B":
                v = v & ~1 | 0x78
                k = parts.KEYS.get(self.finger)
                if k and (k[0] == 0 or not self.odt["B"] >> 7 + k[0] & 1):
                    v &= ~(1 << 3 + k[1])
            return v & ~sum(1 << n for p, n in self.keys if p == port)
        if a == 0x4001_300C:
            self.nor_full = False
        return {0x4001_3008: 2 | self.nor_full, 0x4001_300C: self.nor_rx, 0x4000_3808: 2, 0x4001_2400: 0x12,
                0x4001_244C: self.battery if self.reg.get(0x4001_2434, 0) & 31 == 1 else 0x40}.get(a) or super()._read(a)

    def tick(self, _=None):
        """A millisecond, in which at most twelve bytes come in."""
        self.rf.now_s = self.ms / 1_000
        rest, self.to_radio = self.to_radio[12:], self.to_radio[:12]
        super().tick(self.speed)
        self.to_radio += rest

    # The loader's end of the cable.

    def write(self, data):
        self.to_radio += bytes(data)

    def read(self, n, seconds):
        end = self.ms + seconds * 1_000
        while len(self.from_radio) < n and self.ms < end:
            self.tick()
        out = bytes(self.from_radio[:n])
        del self.from_radio[:n]
        return out

    def clear(self):
        self.from_radio.clear()

    def wait(self, seconds):
        self.run(seconds * 1_000)

    def clock(self):
        return self.ms / 1_000
