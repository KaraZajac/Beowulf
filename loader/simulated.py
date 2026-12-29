"""A whole UV-5RM for the loader's tests, from the power knob to the cable. Nothing here talks to a real radio.

Three programs take turns on the same processor flash and the same memory chip, as in the radio:

- the bootloader is the real code of the published one, run by dumper/at32emu.py;
- Beowulf is the real firmware file, run by firmware/emu/radio.py, from the flash the bootloader has written;
- the factory firmware is a stand-in that speaks its language the way CHIRP expects it, with what k5njm saw on a real 5RHNRFB-YP07
  (reference/uv-5rm-research/AUDIT.md, rows 25 and 26), and with the answers and the habits of Kara's two 5RHNRF (docs/HARDWARE.md, "Two real radios").

`Body` is the radio and the cable in one: it has the methods of the loader's `Port`, with a clock of its own.
"""
import os
import pathlib
import struct
import sys
import tempfile

PROJECT = pathlib.Path(__file__).resolve().parent.parent
sys.path[:0] = [str(PROJECT / "loader"), str(PROJECT / "firmware/emu"), str(PROJECT / "dumper")]
import at32emu  # noqa: E402
import beowulf  # noqa: E402
import radio as emulated  # noqa: E402
import screen_emu  # noqa: E402

RE = PROJECT / "reference/Baofeng-UV-5RM-5RH-RE"
# The published one, or that of a real radio: BOOTLOADER=backup/radio1/bootloader.bin python3 test_loader.py
BOOTLOADER = pathlib.Path(os.environ.get("BOOTLOADER", RE / "reverse_engineering/dumped_btldr.bin")).read_bytes()[:0x1000]
PROTECTED = b"\x00\xFF" + b"\xFF" * 510
BYTE = 10 / 115.2  # milliseconds


def factory_program(version="NRF_FD6818/5RH_NRF_V0.13_231121"):
    """A published factory firmware (for another version of the radio) and its data block, as stand-ins for the unknown one."""
    raw = (RE / f"factory_firmware/{version}.BF").read_bytes()
    _, a, b = struct.unpack_from(">BLL", raw)
    return beowulf.scrambled(raw[16:16 + a])[:a], beowulf.scrambled(raw[16 + a:16 + a + b])[:b]


def write_down(nor, channel):
    """A line in the factory firmware's list of the last channel, as in the copies of Kara's two radios: 16 bytes behind the older ones, and a bit for every line
    that's over. When the sector is full, it begins anew."""
    n = sum(nor[at:at + 16] != b"\xff" * 16 for at in range(0xE020, 0xF000, 16))
    if n == 254:
        nor[0xE000:0xF000], n = b"\xff" * 0x1000, 0
    nor[0xE020 + n * 16:0xE030 + n * 16] = b"\2\0\0\0" + channel.to_bytes(2, "little") + bytes(8) + b"\xf9\x75"
    if n:
        nor[0xE000 + (n - 1) // 8] &= ~(1 << (n - 1) % 8)


def without_list(nor):
    """The memory chip without that list. Nobody but the factory firmware changes it, and that does it whenever it starts."""
    return bytes(nor[:0xE000]) + b"\xff" * 0x1000 + bytes(nor[0xF000:])


def factory_chip(full=False, used=range(1, 8)):
    """The memory chip of a radio from the shop: 22 channels, settings, a calibration, a font, voices, and blank parts. The tests that don't need
    all of the font and the voices get a little of each. `used`: the channels in its list. Everything else is the same on every radio, calibration included:
    that's how it is with Kara's two."""
    m = emulated.calibrated()
    for channel in used:
        write_down(m, channel)
    m[0xF123:0xF140] = bytes(range(0x21, 0x3E))
    for n in range(1, 23):
        emulated.write_channel(m, n, f"CH-{n:03}", 400_000_000 + n * 5_000_000, 400_000_000 + n * 5_000_000)
    m[0x8000:0x8040] = bytes(range(64))
    m[0x9000:0x9040] = bytes(range(64, 128))
    m[0xD000:0xD040] = b" " * 64
    for at, n, k in ((0x1_0000, 0x8_0000, 2_654_435_761), (0xC_0000, 0x8_C000, 40_503)):
        n = n if full else 0xA000
        m[at:at + n] = bytes((i * k >> 11) & 0xFF for i in range(n))
    return m


class Factory:
    """The factory firmware, as far as the cable sees it. The real one (stock.py) listens for the letters PR, or RO, and is in its computer mode from then on: it
    wants exactly the rest of its greeting, or two seconds of silence."""
    REST = beowulf.Factory.GREETING[2:]
    WRITES = True

    def __init__(self, body):
        self.body, self.buf, self.out, self.open, self.last, self.saying = body, bytearray(), bytearray(), False, 0.0, []
        self.before, self.listens = b"", False
        self.starts()

    def starts(self):
        """Every time, it writes down the channel it's on, twice. Baofeng's V0.14 does that in stock.py, and so do Kara's radios with V0.22."""
        if self.WRITES:
            for _ in range(2):
                write_down(self.body.nor, 904)

    def hear(self, data):
        self.last = self.body.ms + len(data) * BYTE
        while data and not self.open:
            b, data = data[:1], data[1:]
            if self.listens:
                self.buf += b
                if self.buf == self.REST:
                    self.open, self.buf = True, bytearray()
                    self.say(b"\x06")
            else:
                self.listens, self.before, self.buf = self.before + b in (b"PR", b"RO"), b, bytearray()
        self.buf += data
        if not self.open:
            return
        while self.buf:
            n = {b"F": 1, b"M": 1, b"S": 25, b"R": 4, b"W": 68}.get(bytes(self.buf[:1]))
            if n is None:
                del self.buf[0]
                continue
            if len(self.buf) < n:
                return
            words, self.buf = bytes(self.buf[:n]), self.buf[n:]
            if words[:1] in b"FM":
                self.say(b"\x01\x36\x01\x74\x04\x00\x05\x20\x02\x20\x02\x60\x01\x03\x50\x03" if words == b"F" else b"5RH     +L00000")
            elif words[:1] == b"S":
                self.say(b"\x06")
            else:
                at = int.from_bytes(words[1:3], "big")
                veil = (lambda b: b) if at >= 0xF000 else beowulf.unveiled
                if words[:1] == b"R":
                    self.say(words + veil(bytes(self.body.nor[at:at + 64])))
                else:
                    self.body.nor[at:at + 64] = veil(words[4:])
                    self.body.log.append(("factory writes", at))
                    self.say(b"\x06")

    def say(self, b):
        """The question has to arrive first, and every byte of the answer takes its time, too. A USB cable adds two milliseconds."""
        begins = max(self.last, self.saying[-1][0] if self.saying else 0) + 2
        self.saying.append((begins + len(b) * BYTE, b))

    def run(self, ms):
        self.body.ms += ms
        while self.saying and self.saying[0][0] <= self.body.ms:
            self.out += self.saying.pop(0)[1]
        if self.body.ms - self.last > 2_000:
            if self.open:
                self.starts()  # the computer is done with it, so it starts anew
            self.open, self.listens, self.buf = False, False, bytearray()


class Kestrel(Factory):
    """Kestrel's programming mode, reading only (its source: firmware/src/cps/mod.rs). It compares letter by letter, so another greeting before its own does no harm."""
    WRITES = False

    def hear(self, data):
        import binascii
        self.last = self.body.ms + len(data) * BYTE
        self.buf += data
        if not self.open:
            at = self.buf.find(b"PROGRAMBF-5RH")
            if at >= 0:
                self.open, self.buf = True, self.buf[at + 13:]
                self.say(b"\x06")
            return
        while len(self.buf) >= 8:
            if self.buf[0] != 0xA6:
                del self.buf[0]
                continue
            f, self.buf = bytes(self.buf[:8]), self.buf[8:]
            what, number, n = struct.unpack(">cHH", f[1:6])
            if what == b"D" and n == 0 and binascii.crc_hqx(f[1:6], 0) == int.from_bytes(f[6:], "big"):
                a = f[1:4] + (64).to_bytes(2, "big") + bytes(self.body.nor[number * 64:number * 64 + 64])
                self.say(b"\xA6" + a + binascii.crc_hqx(a, 0).to_bytes(2, "big"))


class Dead:
    """A program that was only half written: nothing answers."""

    def __init__(self, body):
        self.body, self.out = body, bytearray()

    def hear(self, data):
        pass

    def run(self, ms):
        self.body.ms += ms


class Boot:
    """The bootloader, and whatever it starts."""

    def __init__(self, body, buttons, power):
        self.body, self.chip, self.power = body, body.chip, power
        keys = [at32emu.SIDE1, at32emu.SIDE2] if buttons else []
        if power:
            self.chip.power_cycle(keys)
        else:
            self.chip.keys = set(keys)
            self.chip.reset()
        self.chip.from_radio.clear()
        self.letting_go = self.chip.ms + 1_500
        self.out, self.coming, self.room = self.chip.from_radio, bytearray(), 0.0

    def hear(self, data):
        if self.body.deaf_at_start and beowulf.STAY in data:
            return
        self.coming += data

    def run(self, ms):
        c = self.chip
        end = c.ms + ms
        while c.ms < end:
            before, resets = c.ms, c.resets
            n = int(self.room)
            c.to_radio += self.coming[:n]
            del self.coming[:n]
            c.tick()
            # As many bytes as fit through the wire in that time.
            self.room = min(self.room - n + (c.ms - before) / BYTE, 100.0) if self.coming else 1.0
            self.body.ms += c.ms - before
            if c.ms > self.letting_go:
                c.keys.clear()
            if c.resets != resets:
                self.body.log.append(("the bootloader restarts", 0))
            if 0x0800_1000 <= c.pc < 0x0801_0000:
                self.body.start_program()
                return


class Beowulf:
    def __init__(self, body, image):
        self.body = body
        f = tempfile.NamedTemporaryFile(suffix=".bin", delete=False)
        f.write(image)
        f.close()
        self.r = emulated.Radio(nor=bytes(body.nor), image=f.name, letters=False, **body.around)
        os.unlink(f.name)
        body.nor = self.r.nor.mem
        self.out = self.r.cable.said

    def hear(self, data):
        self.r.cable.send(data)

    def run(self, ms):
        before = self.r.t_us
        try:
            self.r.run_ms(max(ms, 0.01))  # sums of small steps never meet exactly, and a step of nothing would go on forever
        except screen_emu.PanicReset:
            self.body.log.append(("restarts", 0))
            self.body.state = Boot(self.body, False, False)
        self.body.ms += (self.r.t_us - before) / 1_000


def with_apps(nor):
    """What the program fetches from the memory chip is there, as the loader leaves it."""
    b = beowulf.Files().apps()
    return bytes(nor[:0x1E_8000]) + b + bytes(nor[0x1E_8000 + len(b):])


class Body:
    """`program`: "factory", "kestrel", "beowulf", or the bytes of a Beowulf. Without a memory chip of its own it gets the factory's, and for "beowulf" the apps are in it: a radio that runs it has them."""

    def __init__(self, program="factory", nor=None, version="NRF_FD6818/5RH_NRF_V0.13_231121", chip={}, **around):
        self.nor = bytearray(nor or (with_apps if program == "beowulf" else bytes)(factory_chip()))
        self.around, self.ms, self.log, self.plans = around, 0.0, [], []
        self.factory, data = factory_program(version)
        self.image = beowulf.Files().program()
        app = {"factory": self.factory, "kestrel": self.factory, "beowulf": self.image}.get(program, program)
        self.stand_in = Kestrel if program == "kestrel" else Factory
        self.chip = at32emu.Chip(BOOTLOADER, app, data, PROTECTED, **chip)
        self.block = bytes(self.chip.info)
        # Things that go wrong, if a test wants them to.
        self.deaf_at_start = False   # a bootloader that doesn't know the message that keeps it in flash mode
        self.half_plugged = False    # the computer hears itself
        self.slipped = False         # the same, and the radio hears nothing
        self.damage = None           # called with every piece on the wire, returns what arrives
        self.unplugged = False
        self.state, self.sent, self.out = None, 0, bytearray()
        self.turn_on()

    # The person's hands.

    def turn_off(self):
        self.log.append(("off", 0))
        self.state = Dead(self)

    def turn_on(self, buttons=False):
        self.log.append(("on with both buttons" if buttons else "on", 0))
        self.state = Boot(self, buttons, True)

    def cut_power(self):
        """The battery falls out. A moment later it's back in, and the radio is on again."""
        self.log.append(("power cut", 0))
        self.turn_on()

    def later(self, seconds, what):
        self.plans.append((self.ms + seconds * 1_000, what))

    def start_program(self):
        app = bytes(self.chip.flash[0x1000:])
        if app.startswith(self.factory):
            self.state = self.stand_in(self)
        elif b"BEOWULF" in app and self.whole(app):
            self.state = Beowulf(self, app)
        else:
            self.state = Dead(self)
        self.log.append((f"{type(self.state).__name__} starts", 0))

    def whole(self, app):
        """A Beowulf runs only if all of it is there. What follows the program in the flash is left over from the one before."""
        n = len(self.image)
        return app[:n] in (self.image, getattr(self, "old", b"-"))

    # The loader's end of the cable.

    def run(self, ms):
        end = self.ms + ms
        while self.ms < end:
            due = [p for p in self.plans if p[0] <= self.ms]
            for p in due:
                self.plans.remove(p)
                p[1]()
            state = self.state
            state.run(min(1.0, end - self.ms))
            # What it has said still arrives, even if it has restarted meanwhile.
            self.out += state.out
            state.out.clear()

    def write(self, data):
        self.sent += len(data)
        if self.unplugged:
            raise beowulf.Gone("The cable is gone.")
        data = bytes(data)
        if self.half_plugged or self.slipped:
            self.echo = getattr(self, "echo", bytearray()) + data
        if self.slipped:
            return
        if self.damage:
            data = self.damage(data)
        self.state.hear(data)

    def read(self, n, seconds):
        end, out = self.ms + seconds * 1_000, bytearray()
        while True:
            if self.unplugged:
                raise beowulf.Gone("The cable is gone.")
            if self.slipped:
                self.out.clear()
            if getattr(self, "echo", None):
                own = self.echo[:n - len(out)]
                del self.echo[:len(own)]
                out += own
            have = self.out[:n - len(out)]
            if have:
                del self.out[:len(have)]
                out += self.damage(bytes(have)) if self.damage else have
            if len(out) >= n or self.ms >= end:
                return bytes(out[:n])
            self.run(min(1.0, end - self.ms))

    def clear(self):
        self.out.clear()
        self.state.out.clear()
        if getattr(self, "echo", None):
            self.echo.clear()

    def wait(self, seconds):
        self.run(seconds * 1_000)

    def clock(self):
        return self.ms / 1_000

    def close(self):
        pass


class Owner:
    """Reads what the loader says and does it. `says`: part of a question, and the answer to it."""

    def __init__(self, body, says=(), obeys=True):
        self.body, self.says, self.obeys = body, list(says), obeys
        self.heard, self.percent = [], {}

    def say(self, text=""):
        self.heard.append(text)
        if "hold both small buttons" in text and self.obeys:
            self.body.later(3, self.body.turn_off)
            self.body.later(4, lambda: self.body.turn_on(buttons=True))

    def ask(self, text):
        self.heard.append(text)
        for part, answer in self.says:
            if part in text:
                return answer
        raise AssertionError(f"a question nobody expected: {text}")

    def progress(self, what, done):
        assert 0 <= done <= 1 and done >= self.percent.get(what, 0), f"{what} goes back to {done}"
        self.percent[what] = done

    @property
    def text(self):
        return "\n".join(self.heard)
