"""The emulated radio for Beowulf: Kestrel's emulator (screen_emu.py) plus what our tests need.

    from radio import Radio, Voice, calibrated
    r = Radio(on_air=[Voice(462_712_500, -75, tone=1000)])      # someone talks on family channel 7 with 100.0 Hz under the voice
    r.run_ms(2000); r.press("7"); r.save_png("seven.png")
    r.sent          # every transmission: when, how long, frequency, width, power, tone

It runs the real firmware file, build/beowulf.bin. Nothing here talks to a real radio.
"""
import binascii
import bisect
import collections
import ctypes
import dataclasses
import functools
import hashlib
import math
import os
import pathlib
import random
import re
import struct
import subprocess
import sys

from unicorn import UC_HOOK_BLOCK
from unicorn.arm_const import UC_ARM_REG_LR, UC_ARM_REG_R0, UC_ARM_REG_R1, UC_ARM_REG_R2, UC_ARM_REG_R3, UC_ARM_REG_R4, UC_ARM_REG_R5, UC_ARM_REG_R6, UC_ARM_REG_R12
from unicorn.unicorn_py3 import unicorn as binding

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import screen_emu as base  # noqa: E402

IMAGE = pathlib.Path(__file__).resolve().parents[1] / os.environ.get("BUILD", "build") / "beowulf.bin"  # or build-one
FACTORY = slice(0, 0x14_C000)          # nothing of ours belongs in here
CALIBRATION = slice(0xF000, 0x10000)
base.NOR_SIZE = 0x20_0000              # 2 MB, as in the radio
base.KEYS.update(PTT=None, POWER=None)

# Registers of the radio chip.
STATE, POWER_STAGE, SUPPLIES, ANTENNA, SUBTONE, SUBTONE_HZ, DCS, WIDTH, COUNTER = 0x30, 0x36, 0x37, 0x33, 0x51, 0x07, 0x08, 0x43, 0x32
# The two kinds of it, by what they say when they're asked. CHIP=4829 lets the tests run on the one with the B.
PLAIN, WITH_B = 0x4819, 0x4829
KIND = int(os.environ.get("CHIP", "4819"), 16)
ANY_TONE = {PLAIN: 0x0300, WITH_B: 0x0033}  # in SUBTONE: look for one, instead of checking for a certain one
COUNTS = {PLAIN: 2.0649, WITH_B: 2.038}  # what it counts for a tenth of a hertz then
# All that Baofeng's own firmware ever writes to the plain one (factory.py), the frequency counter, and what switches the frequency control off.
TOLD = {0x00, 0x07, 0x08, 0x09, *range(0x10, 0x15), 0x19, 0x1F, 0x21, 0x24, 0x26, 0x2A, 0x30, 0x31, 0x33, 0x36, 0x37, 0x38, 0x39, 0x3E, 0x3F, 0x40, 0x43, 0x44, 0x45, 0x47,
        0x48, 0x49, 0x4F, 0x50, 0x51, 0x52, 0x5C, 0x5D, 0x70, 0x71, 0x72, 0x74, 0x77, 0x78, 0x7B, 0x7D} | {COUNTER, 0x73}
# And what was tried on a real one (2026-12-27): how soon the squelch opens.
DELAYS, LIMITS = 0x4E, 0x4F
TOLD |= {DELAYS}
# And measured on a real one on 2026-12-31: below which loudness it turns a voice down.
SOFTEST = 0x28
TOLD |= {SOFTEST}
# Bits in there that are its own, and how it wakes up with them: nobody may change those.
ITS_OWN = {0x33: (0x9700, 0x8787), 0x40: (0x34D0, 0xF000)}
OSCILLATORS, FIRST, SECOND, ROUTE = 0x70, 0x71, 0x72, 0x47
# The modem. Baofeng's firmware for the plain one never uses it. But that one calls itself 4819, like the chip in Quansheng's radios, and those copy their channels with it.
CALLED, CALLS, MODEM, CONTROL, CHECKED, SIZE, FULL, WORD = 0x02, 0x3F, 0x58, 0x59, 0x5C, 0x5D, 0x5E, 0x5F
TOLD |= {CALLED, MODEM, CONTROL, FULL, WORD}
# For SSB: the way from the receiver to the sound, as the UV-K5's own firmwares switch it on the chip with this number. It wakes up with this in it.
WAY, USUAL_WAY = 0x3D, 0x2AAB
TOLD |= {WAY}
# For digital voices, tried on one of Kara's radios on 2026-12-29: which crystal it believes it has, how the squelch is held shut, and what the modem takes for a beginning.
CRYSTAL, HELD, MARK = 0x3C, 0x4D, 0x5A
TOLD |= {CRYSTAL, HELD, MARK, MARK + 1}
# What the plain one has in some of them when it wakes up, read on a real one. With the slower crystal it listens so much lower, in hertz.
WAKES_UP = {WAY: USUAL_WAY, CRYSTAL: 0x4F88, HELD: 0xA020}
SLOWER, LOWER = 0x4F08, 8_700


def touch_tone(first, second):
    """The key of a telephone that sounds like these two oscillators. A repeater's decoder takes frequencies within 1.5 percent."""
    def near(word, tones):
        return [i for i, hz in enumerate(tones) if abs(word * 100_000 / 1_032_444 / hz - 1) < 0.015]
    row, column = near(first, (697, 770, 852, 941)), near(second, (1209, 1336, 1477, 1633))
    return "123A456B789C*0#D"[row[0] * 4 + column[0]] if row and column else None


def digital(code):
    """The 23 bits a digital code is sent as: its nine bits, 100, and eleven more that let a receiver find mistakes (a Golay code).
    023 is 0x763813."""
    v = int(code[:3], 8) | 0x800
    w = v
    for _ in range(12):
        w <<= 1
        if w & 0x1000:
            w ^= 0x08EA
    return v | (w & 0xFFE) << 11


@dataclasses.dataclass
class Voice:
    """Somebody on the air. `tone`: None, tenths of a hertz, or "023" / "023i" for a digital code."""
    hz: int
    dbm: float
    tone: object = None
    every: float = 0  # seconds; 0 is all the time
    lasts: float = 0
    at: float = 0
    half: int = 6_000  # family channels are 12.5 kHz wide: heard on its own channel only
    storm: float = None  # a weather station that sends its alarm from this second on, for ten seconds
    buzz: bool = False  # nobody's voice: as strong as one, but it never gets cleaner than this (measured on a real radio on 2027-01-01, docs/HARDWARE.md)

    def alarm(self, now):
        return self.storm is not None and 0 <= now - self.storm < 10

    def on(self, now):
        return not self.every or (now - self.at) % self.every < self.lasts

    def heard(self, hz, now):
        """What of it arrives at a radio that listens there."""
        return self


@dataclasses.dataclass
class Hidden(Voice):
    """A transmitter that somebody looks for: `walk` says how strong it is at each second. Beside its frequency a filter lets a little of it through, 3 dB less for each kilohertz it's off, and no receiver
    reads more than -42 dBm. All of that is only a guess: nobody has measured it on this chip."""
    half: int = 60_000
    walk: object = None

    def heard(self, hz, now):
        beside = max(0, abs(self.hz - hz) - 3_000) / 1_000 * 3.2
        return Voice(self.hz, min(self.walk(now) - beside, -42))


@dataclasses.dataclass
class Text(Voice):
    """A short text on the air, as one chip's modem sends it to another's. `at` is when the wave goes up, in seconds."""
    words: tuple = ()
    lead: float = 0.06    # so much later the modem begins
    run_up: int = 16      # bytes, before the four that say where the words begin
    mixed: bool = True    # with the chip's fixed pattern, so that there's never a long row of zeros
    whole: bool = True    # it was heard to the end

    def begins(self):
        """When the first word does, in microseconds."""
        return (self.at + self.lead) * 1e6 + (self.run_up + 4) * 8 * Modem.BIT

    def on(self, now):
        return self.at <= now < self.begins() / 1e6 + (len(self.words) + 1) * 16 * Modem.BIT / 1e6 + 0.04


def packet(what, number, sender, text=b"", to=b"ALL"):
    """The words of a text (1), or of a receipt for the one with this number (2), as Kestrel's Messages has them. Worked out here a second time."""
    p = bytearray(94)
    text = struct.pack("<H", number) if what == 2 else text
    p[:28] = struct.pack("<4sBBBHBB8s8sB", b"GGM2", 2, what, 0, number, 1, 1, sender, to, len(text))
    p[28:28 + len(text)] = text
    p[92:] = struct.pack("<H", binascii.crc_hqx(p[:92], 0xFFFF))
    return (0xABCD, *struct.unpack("<47H", p), binascii.crc_hqx(p, 0xFFFF), 0xDCBA)


def unpacked(words):
    """And back: what it is, its number, from whom, and the text."""
    p = struct.pack("<47H", *words[1:48])
    _, _, what, _, number, _, _, sender, to, n = struct.unpack("<4sBBBHBB8s8sB", p[:28])
    assert tuple(words) == packet(what, number, sender, p[28:28 + n], to), "that isn't a packet as it should be"
    return what, number, sender.rstrip(b"\0"), p[28:28 + n]


@dataclasses.dataclass
class Key(Voice):
    """Somebody who sends Morse: the wave is there and not there. `wpm` words a minute; `shaky` is how much a hand differs from a machine."""
    text: str = ""
    wpm: float = 18
    shaky: float = 0

    CODE = dict(zip("ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789/=?.,", (".- -... -.-. -.. . ..-. --. .... .. .--- -.- .-.. -- -. --- .--. --.- .-. ... - ..- ...- .-- -..- -.-- --.. ----- .---- ..--- ...-- "
                                                                  "....- ..... -.... --... ---.. ----. -..-. -...- ..--.. .-.-.- --..--").split()))

    @functools.cached_property
    def signs(self):
        """When the wave goes up and down, in seconds after `at`."""
        dot, t, out, rnd = 1.2 / self.wpm, 0.0, [], random.Random(5)
        for word in self.text.split():
            for c in word:
                for s in self.CODE[c]:
                    long = dot * (3 if s == "-" else 1) * rnd.gauss(1, self.shaky)
                    out.append((t, t + long))
                    t += long + dot * rnd.gauss(1, self.shaky)
                t += 2 * dot
            t += 4 * dot
        return out

    def on(self, now):
        i = bisect.bisect(self.signs, (now - self.at, math.inf)) - 1
        return i >= 0 and now - self.at < self.signs[i][1]


class Modem:
    """The chip's modem: 1,200 bits a second. What the registers mean is from Fudan's list for the FD6818B, and what of that has been seen on real radios is in
    reference/uv-5rm-research/HARDWARE.md. It's as unkind as those are: there's room for 8 words on the way in, and what isn't fetched in time is lost; which flag it was is only known
    after a zero was written; and it hears nothing if one setting is wrong or comes too late. That four words are waiting it says once, when the fourth one comes. Kestrel and Quansheng clear
    the flag first and then fetch the words: if it came again as long as they're there, that would never work, and on real radios it does."""
    BIT = 1e6 / 1200  # microseconds
    SETTINGS = {MODEM: 0x00C1, SECOND: 0x3065, CHECKED: 0x5665}

    def __init__(self, chip):
        self.chip, self.out, self.waiting = chip, [], []
        self.pending = self.fetched = 0
        self.on_since = self.hears_since = -1e9
        self.ends = None        # when the text that's being sent is through
        self.coming = None      # the one that's coming in: the text, and how many of its words have
        self.known, self.lost = [], 0
        self.never_ends = False  # some chips never say that a text is through (the research project saw that)
        self.hasty = False       # the next word always comes at the worst moment: right after the first of four was fetched, so that there are four again
        self.hurried = 0

    def right(self):
        r = self.chip.regs
        # What it takes for a beginning has to be the chip's own, or the other radio doesn't know it.
        own = r.get(MARK, 0x85CF) == 0x85CF and r.get(MARK + 1, 0xAB45) == 0xAB45
        return own and all(r.get(k) == v for k, v in self.SETTINGS.items()) and r.get(OSCILLATORS, 0) & 0x80 and r.get(CONTROL, 0) & 0x0028 == 0x0028

    def call(self, flag):
        if self.chip.regs.get(CALLS, 0) >> flag & 1:
            self.pending |= 1 << flag

    def look(self, hurry=False):
        """What has happened until now. `hurry`: and one word more."""
        chip, r = self.chip, self.chip.regs
        now = chip.radio.t_us
        if self.ends and now >= self.ends:
            self.ends = None
            self.call(15)
        for t in chip.voices:
            if not isinstance(t, Text) or t in self.known or now < t.begins():
                continue
            self.known.append(t)
            # It has to have been there for the last bytes before the first word, on this channel and ready.
            ready = t.begins() - 5 * 8 * self.BIT
            there = not chip.deaf and r.get(STATE, 0) & 1 and chip.since <= ready - 3_000 and abs(t.hz - chip.freq_hz()) <= t.half
            if there and self.right() and r[CONTROL] & 0x1000 and self.hears_since <= ready and bool(r[CONTROL] & 0x2000) == t.mixed:
                self.coming = [t, 0]
        if not self.coming:
            return
        t, n = self.coming
        all_of_it = (r.get(SIZE, 0) >> 8) + 1 >> 1
        while n < all_of_it and (hurry or now >= t.begins() + (n + 1) * 16 * self.BIT):
            hurry = False
            if len(self.waiting) < 8:
                self.waiting.append(t.words[n] if n < len(t.words) else 0x5A5A)
            else:
                self.lost += 1
            n += 1
            if len(self.waiting) == r.get(FULL, 0) & 7:
                self.call(12)
        self.coming[1] = n
        if n == all_of_it and now >= t.begins() + (n + 1) * 16 * self.BIT:
            self.coming = None
            if not self.never_ends:
                self.call(13)

    def written(self, reg, was, value):
        now = self.chip.radio.t_us
        if reg == MODEM and value & 1 and not was & 1:
            self.on_since = now
        elif reg == CALLED:
            self.fetched, self.pending = self.pending, 0
        elif reg == CALLS:
            self.pending &= value
        elif reg == WORD:
            assert not self.chip.regs.get(CONTROL, 0) & 0x8000, "words for a modem that's told to forget them"
            self.out.append(value)
            assert len(self.out) <= 128, "too many words at once"
        elif reg == CONTROL:
            if value & 0x8000:
                self.out.clear()
            if value & 0x4000:
                self.waiting.clear()
            if value & 0x1000 and not was & 0x1000:
                self.hears_since = max(now, self.on_since + 20_000)
            if not value & 0x1000:
                self.coming = None
            if value & 0x0800 and not was & 0x0800:
                self.go(value)
        elif reg == STATE and not value & 1:
            self.coming = None

    def go(self, value):
        chip, now, n = self.chip, self.chip.radio.t_us, (self.chip.regs.get(SIZE, 0) >> 8) + 1
        assert chip.sending, "the modem sends, but the transmitter is off"
        assert self.right() and now - self.on_since >= 20_000, "the modem sends before it's ready"
        assert len(self.out) * 2 >= n, f"{len(self.out)} words for {n} bytes"
        run_up = (value >> 4 & 15) + 1
        t = Text(chip.freq_hz(), 0, chip.subtone(), at=now / 1e6, words=tuple(self.out[:n // 2]), lead=0, run_up=run_up, mixed=bool(value & 0x2000))
        chip.sending.texts.append(t)
        del self.out[:n // 2]
        self.ends = now + (run_up + 4 + n + 2) * 8 * self.BIT

    def cut(self):
        """The transmitter goes off. The last bits take a moment longer than the chip says."""
        if self.chip.sending.texts:
            t = self.chip.sending.texts[-1]
            t.whole = self.ends is None and self.chip.radio.t_us >= t.begins() + (len(t.words) + 1) * 16 * self.BIT + 10_000
        self.ends = None

    def read(self, reg):
        self.look()
        if reg == CALLED:
            return self.fetched
        if not self.chip.regs.get(MODEM, 0) & 1 or self.chip.regs[MODEM] == 0x00C9:
            return 0  # somebody at the cable reads all registers, while it's off or waits for digital voices, and here nobody sends any (p25_radio.py has those)
        assert self.waiting, "it fetches a word that isn't there"
        word = self.waiting.pop(0)
        if self.hasty and len(self.waiting) == 3 and self.chip.radio.t_us - self.hurried > 10_000:
            self.hurried = self.chip.radio.t_us
            self.look(hurry=True)
        return word

    def calling(self):
        self.look()
        return bool(self.pending)


@dataclasses.dataclass
class Sent:
    """One transmission. `drive` is what the output stage may draw, as the factory's table has it."""
    at: float
    hz: int
    wide: bool
    drive: int
    tone: object
    path: str
    seconds: float = 0
    sounds: list = dataclasses.field(default_factory=list)  # what's in it, one after the other: a touch tone, "voice" or "modem", and for how many milliseconds
    texts: list = dataclasses.field(default_factory=list)


class Registers(dict):
    """The radio chip's registers. Tones are written to the same register twice, so the first one has to be caught here."""

    def __init__(self, chip):
        super().__init__()
        self.chip = chip

    def __setitem__(self, reg, value):
        was = self.get(reg, 0)
        if self.chip.kind == PLAIN:
            assert reg in TOLD, f"nobody knows what {value:#06x} in register {reg:#04x} does to this chip"
            now, bits = ITS_OWN.get(reg, (0, 0))
            assert (value ^ now) & bits == 0, f"{value:#06x} in register {reg:#04x} changes bits that are the chip's own"
        self.chip.modem.look()
        super().__setitem__(reg, value)
        self.chip.modem.written(reg, was, value)
        if reg == SUPPLIES:
            self.chip.power(value)
        if reg == STATE and value & 1 and not was & 1:
            self.chip.listens()
        if reg == SUBTONE_HZ and not value & 0xE000:
            self.chip.tone_word = value
        if reg == DCS:
            self.chip.dcs_word[value >> 15] = value & 0xFFF
        if reg in (STATE, POWER_STAGE, ANTENNA):
            self.chip.changed()
        if reg in (STATE, POWER_STAGE, OSCILLATORS, FIRST, SECOND, ROUTE, MODEM) and self.chip.sending:
            self.chip.mixes()
        if reg == STATE and value & 1 and self.chip.tuned[-1:] != [self.chip.freq_hz()]:
            self.chip.tuned.append(self.chip.freq_hz())
            self.chip.tuned_at.append(self.chip.radio.t_us / 1000)
        if reg == COUNTER and value & 1:
            self.chip.counts_since = self.chip.radio.t_us
        if reg == SUBTONE and value == ANY_TONE.get(self.chip.kind):
            self.chip.hunts_since = self.chip.radio.t_us


class Chip(base.Rf):
    """Kestrel's radio chip, with tones on the air and an eye on the transmitter.

    It takes its time: after it was set to a channel it knows only a moment later how strong the signal is, that somebody is there, and which tone is under the
    voice. The times fit what Kestrel's author found on real radios: a scan stays 70 ms on a channel, of which 30 are for being sure. Asleep it's deaf, and
    it stays deaf if it's told to listen before its supplies are steady again.

    The plain one has the habits of Kara's two radios, measured over the cable on 2026-12-27: how long the squelch takes depends on what it's told, noise alone can be as
    strong as a voice (`floor`), and only how much noise and how many glitches it reads says which of the two it is."""
    LEVEL, SOMEBODY, TONE = {True: 3_000, False: 11_000}, 40_000, 180_000  # microseconds
    OPENS = [48_000, 95_000, 370_000] + [1_200_000] * 5
    STEADY = 1_800

    def __init__(self, radio, on_air, kind):
        super().__init__()
        self.kind, self.floor = kind, -128
        self.radio, self.voices, self.tone_word, self.dcs_word, self.sending = radio, list(on_air), 0, [0, 0], None
        self.counts_since = self.hunts_since = 0
        self.since, self.woke, self.asleep, self.deaf, self.slept = 0, -1e9, False, False, 0
        self.opened = None  # the squelch of the plain one is open, and this is the `since` it belongs to
        self.tuned, self.tuned_at = [], []  # every frequency it has listened to, and when, in milliseconds
        self.modem = Modem(self)
        self.half = None  # since when the chip's own part of the transmitter has been on without the output stage
        self.regs = Registers(self)
        for reg, (value, _) in ITS_OWN.items() if kind == PLAIN else ():
            dict.__setitem__(self.regs, reg, value)
        self.mix = None, 0.0  # what the wave carries right now, and since when

    def mixes(self, over=False):
        """What the wave carries: the microphone, the two tones of a telephone's key, or a single one, for Morse. Whoever listens doesn't notice the moment between two registers."""
        r, now, (what, since) = self.regs, self.radio.t_us, self.mix
        on, modem = r.get(OSCILLATORS, 0), r.get(MODEM, 0) & 1
        new = None if over else (r.get(STATE, 0) >> 2 & 1, "modem" if modem else on and (on, r.get(FIRST, 0), r.get(SECOND, 0), r.get(ROUTE, 0) & 0x0F00, self.radio.speaker))
        if new == what:
            return
        if what and now - since > 1_000:
            mic, tones = what
            sound = "voice" if mic else "nothing"
            if tones == "modem":
                sound = "modem and the room" if mic else "modem"
            elif tones:
                on, first, second, route, speaker = tones
                if not on & 0x80:
                    # Only the first oscillator: a tone. Whether it's in this radio's own speaker, too, stands behind it.
                    assert on & 0x8000 and not mic and (not speaker or route == 0x0300), f"half a tone: {what}"
                    self.sending.sounds.append((f"{first / 10.32444:.0f} Hz" + ", heard" * bool(speaker), round((now - since) / 1000)))
                    self.mix = new, now
                    return
                sound = touch_tone(first, second)
                assert sound and on & 0x8080 == 0x8080 and on >> 8 == on & 0xFF, f"no key of a telephone sounds like that: {what}"
                assert not mic, "the microphone is on beside a touch tone"
                assert route == 0x0300 and speaker, "whoever dials doesn't hear it"
            self.sending.sounds.append((sound, round((now - since) / 1000)))
        self.mix = new, now

    def power(self, value):
        asleep, now = not value & 0x000F, self.radio.t_us
        if self.asleep and not asleep:
            self.woke, self.slept = now, self.slept + now - self.dozed
        elif asleep and not self.asleep:
            # Whatever is written to it while it sleeps, nobody knows whether it hears that.
            assert self.regs.get(CRYSTAL) != SLOWER, "it goes to sleep at the wrong speed"
            self.dozed, self.deaf = now, True
        self.asleep = asleep

    def listens(self):
        self.since = self.radio.t_us
        self.deaf = self.asleep or self.since - self.woke < self.STEADY

    def listens_at(self):
        """Where it really listens."""
        return self.freq_hz() + LOWER * (self.regs.get(CRYSTAL) == SLOWER)

    def hears(self, after):
        """Has it listened to this channel for so long?"""
        return not self.deaf and bool(self.regs.get(STATE, 0) & 1) and self.radio.t_us - self.since >= after

    def subtone(self):
        """What the tone generator and detector are set to."""
        kind = self.regs.get(SUBTONE, 0)
        if not kind & 0x8000:
            return None
        if kind & 0x1000:
            return round(self.tone_word * 100_000 / 206_489)
        return f"{self.dcs_word[0] & 0x1FF:03o}" + ("i" if kind & 0x2000 else "")

    def loudest(self):
        here, now = self.listens_at(), self.radio.t_us / 1e6
        near = [v.heard(here, now) for v in self.voices if v.on(now) and abs(v.hz - here) <= v.half]
        return max(near, key=lambda v: v.dbm, default=None)

    def dbm(self):
        """As the chip reads it. Below 174 MHz the plain one reads too much, more than the other one does (egzumer's and Kestrel's tables)."""
        self.reads += 1
        v, mhz = self.loudest(), self.freq_hz() / 1e6
        noise = self.floor + self.reads * 7919 % 5
        # In the first 12 ms after tuning it reads less, and not a trace of whoever was there before (measured on the plain one).
        # Noise does so twice as much as somebody: it's 8.5 dB less after 4 ms, and 1.5 after 10 (docs/HARDWARE.md).
        t = (self.radio.t_us - self.since) / 1_000
        early = round(1.5 + (10 - t) * 7 / 6 if t < 10 else max(0, (15 - t) * 0.3))
        return (max(v.dbm - early // 2, noise - early) if v else noise - early) + (0 if self.kind != PLAIN or not 108 <= mhz < 174 else 9 if mhz < 137 else 10)

    def unclean(self):
        """How much noise the plain one reads, and how many glitches. That takes it a moment, and longer if a station was there just before."""
        v, k = self.loudest(), self.reads * 7919 % 13
        over = v.dbm - max(self.floor + 2, -122) if v else 0
        if not self.hears(12_000):
            return 50, 255
        if over < 10:
            if self.regs.get(WIDTH) == 0x1028:
                # Nobody at all reads 57 with the narrower filter. How much it crackles then hasn't been measured: here it's never enough to shut the squelch.
                return 55 + k // 3, 18 + k
            return (62 + k, 40 + 5 * k) if self.hears(36_000) else (48, 17 + k)
        if v.buzz:
            return (55, 53, 56, 51, 55, 49, 58, 54, 52, 55, 56, 53, 57)[k], 2 + k * 5 % 9
        noise = max(16, round(50 - (over - 10) * 1.6))
        # A narrower filter lets in less of it: 40 is 16 then, and 17, a strong station, 8 (measured on 2026-12-31).
        return noise if self.regs.get(WIDTH) != 0x1028 else 8 + (noise - 16) * 3 // 8, max(3 * (k == 0), 18 - round(over))

    def am(self):
        """Is it set for AM? The plain one shows it only by its gain as long as nobody talks."""
        return self.regs.get(0x14) == 0 if self.kind == PLAIN else bool(self.regs.get(0x31, 0) & 1)

    def voice(self):
        """Is the way from the receiver to the speaker open, and the right one for whoever talks there? Aircraft talk in AM."""
        route, am = self.regs.get(ROUTE, 0) & 0x0F00, 108e6 <= self.freq_hz() < 137e6
        if self.kind == PLAIN:
            return route == (0x0700 if am else 0x0100)
        return route == 0x0100 and self.am() == am

    def counted(self):
        """The frequency counter: a fifth of a second after it was started it has counted the strongest signal on this side of 300 MHz, if
        that's from next door. Otherwise it has counted noise."""
        now = self.radio.t_us
        if not self.regs.get(COUNTER, 0) & 1 or now - self.counts_since < 200_000:
            return None
        high = self.freq_hz() > 300_000_000
        near = [v for v in self.voices if v.on(now / 1e6) and v.dbm > -60 and (v.hz > 300_000_000) == high]
        self.reads += 1
        if near:
            return max(near, key=lambda v: v.dbm).hz // 10 + self.reads * 7919 % 31 - 15
        return 1_000_000 + self.reads * 7_654_321 % 50_000_000

    def read(self, a):
        if a == 0x00:
            return self.kind if self.regs.get(SUPPLIES, 0) & 0x000F else 0
        if a in (0x0D, 0x0E):
            n = self.counted()
            return 0x8000 * (a == 0x0D) if n is None else n >> 16 if a == 0x0D else n & 0xFFFF
        if a in (0x68, 0x69, 0x6A):
            # The tone detector, a quarter of a second after it was told to look for any.
            v = self.loudest() if self.regs.get(SUBTONE) == ANY_TONE.get(self.kind, -1) and self.radio.t_us - self.hunts_since > 250_000 else None
            if a == 0x68:
                return round(v.tone * COUNTS[self.kind]) if v and isinstance(v.tone, int) else 0x8857
            if not v or v.tone is None:
                return 0x8AAA if a == 0x69 else 0x0AAA
            if isinstance(v.tone, int):
                # A tone looks like a digital code, too, of 24 bits: one and zero in turns. Measured on a real radio with 103.5 Hz on 2026-12-31. Until then the program took no tone if there was a code.
                return 0x4555 if a == 0x69 else 0x0555
            # The code goes round and round, so it's caught at any point. Upside down, all its bits are the other way round.
            w, turn = digital(v.tone) ^ (0x7F_FFFF if v.tone.endswith("i") else 0), v.hz // 100 % 23
            w = (w << turn | w >> (23 - turn)) & 0x7F_FFFF
            return w >> 12 if a == 0x69 else w & 0xFFF
        if a in (CALLED, WORD):
            return self.modem.read(a)
        if a in WAKES_UP and self.kind == PLAIN:
            return self.regs.get(a, WAKES_UP[a])
        if a == 0x67 and not self.hears(self.LEVEL[self.regs.get(WIDTH) == 0x3028]):
            return 0
        if self.kind == PLAIN and a in (0x07, 0x63, 0x65):
            # The first one never says what was written to it.
            return 0 if a == 0x07 else self.unclean()[a == 0x63]
        if a != 0x0C:
            return super().read(a)
        return self.squelch() | self.modem.calling()

    def squelch(self):
        """Is there somebody, and with the right tone?"""
        v = self.loudest()
        if self.kind == PLAIN:
            delays, limits, (noise, glitches) = self.regs.get(DELAYS, 0x6F08), self.regs.get(LIMITS, 0), self.unclean()
            if self.opened == self.since:
                # It takes more noise to shut it than it took to open it, and it's not the chip that knows whether somebody is there.
                shut = noise >= limits >> 8 & 0x7F
            else:
                shut = not v or noise >= limits & 0x7F or glitches >= delays & 0xFF or not self.hears(self.OPENS[delays >> 11 & 7])
            self.opened = None if shut or glitches >= self.regs.get(HELD, 0xA020) & 0xFF else self.since
            if shut:
                return 0
            assert delays >> 9 & 3 == 3, "the squelch would flutter"
            # And so much crackling shuts it again. The chip has a limit of its own for that, A020. On a real radio nothing was heard any more after the first digital voice: the limit was still at nothing.
            if glitches >= self.regs.get(HELD, 0xA020) & 0xFF:
                return 0
        elif not v or v.dbm <= -112 or not self.hears(self.SOMEBODY):
            return 0
        if not v or not self.hears(self.TONE):
            return 2
        want, match = self.subtone(), False
        if self.regs.get(SUBTONE, 0) & 0x0400:
            # Looking for a weather station's alarm: 1,050 Hz in the voice, and it has to be told a quarter of that.
            assert want is not None and abs(want - 2_625) < 5, "the alarm's frequency is set wrong"
            match = v.alarm(self.radio.t_us / 1e6)
        elif isinstance(want, int) and isinstance(v.tone, int):
            match = abs(want - v.tone) <= v.tone * 0.006
        elif isinstance(want, str):
            match = want == v.tone
        return 2 | (0x400 if isinstance(want, int) else 0x8000 if want and want[-1] == "i" else 0x4000) * match

    def changed(self):
        """Transmitting: the state says so and the output stage is on. Either going off ends it."""
        on = bool(self.regs.get(STATE, 0) & 2) and bool(self.regs.get(POWER_STAGE, 0) & 0x80)
        now, r = self.radio.t_us / 1e6, self.regs
        half = r.get(STATE, 0) & 0x0A == 0x0A and not on
        self.half = None if not half else now if self.half is None else self.half
        assert not on or not self.asleep and self.radio.t_us - self.woke >= self.STEADY, "it transmits before the chip's supplies are steady"
        assert not on or r.get(CRYSTAL, 0x4F88) == 0x4F88, "it transmits at the wrong speed"
        assert not on or not r.get(MODEM, 0) & 1 or not self.radio.OURS, "the modem is still on when it begins to transmit: that would be in everybody's voice"
        if on and not self.sending:
            self.sending = Sent(now, self.freq_hz(), r.get(WIDTH) == 0x3028, r[POWER_STAGE] >> 8, self.subtone(), "")
            self.mix = None, 0.0
            self.radio.sent.append(self.sending)
        if on:
            self.sending.path = {0x08: "VHF", 0x10: "UHF"}.get(r.get(ANTENNA, 0) & 0x18, "none")
        elif self.sending:
            self.mixes(over=True)
            self.modem.cut()
            self.sending.seconds = round(now - self.sending.at, 2)
            self.sending = None
        if r.get(STATE, 0) & 1 and self.radio.first_rx is None:
            self.radio.first_rx = self.radio.t_us / 1000


class Music(base.Fm):
    """The chip that plays FM stations, stricter than Kestrel's: it takes its time to tune, plays only when it's on, and what's on the air is what the
    test says. Off is off: then it doesn't answer. Its habits are those of a real one (measured on 2027-01-01, docs/HARDWARE.md): it says that it's there after 10 ms, but the strength climbs for half a second, and before that it's still the one
    from the frequency before. A strong station reaches over the ones beside it, too. Whether that's a station it decides once, when it's tuned, and it goes by how clean it is."""
    TUNES, READY, CLIMBS = 50_000, 10_000, 90_000  # microseconds
    BESIDE = 0, 6, 11, 15  # decibels less, for each 100 kHz, and then 4 more each time

    def __init__(self, radio):
        super().__init__()
        self.radio, self.on, self.loud, self.since, self.before = radio, None, False, 0, 0
        # Where there's nobody it reads that much without an antenna. At a computer it can be as strong as a station.
        self.noise = lambda chan: 24 + chan * 7 % 9
        self.said = []  # every word to it: when, in milliseconds, and the station, or 0 for off
        self.asked = 0  # and so many times it was asked something

    @property
    def hz(self):
        return 76_000_000 + self.chan * 100_000 if self.on else 0

    def _written(self):
        w = [self.wregs[i] << 8 | self.wregs[i + 1] for i in range(0, len(self.wregs) - 1, 2)]
        assert w and not w[0] & 0x0102, "no word, a seek or a reset: nobody has asked for that"
        self.on, self.loud = bool(w[0] & 1), bool(w[0] & 0x4000)
        if len(w) > 1:
            assert w[1] & 0x3F == 0x18, "not to a new station from 76 MHz in steps of 100 kHz"
            self.before, self.chan, self.since = self.strength(), w[1] >> 6, self.radio.t_us
        self.said.append((self.radio.t_us / 1000, self.hz))

    def station(self):
        """Who is on this frequency, once the chip has settled there."""
        now = self.radio.t_us
        if self.on and now - self.since >= self.TUNES:
            return max((v for v in self.radio.rf.voices if abs(v.hz - self.hz) <= v.half and v.on(now / 1e6)), key=lambda v: v.dbm, default=None)

    def strength(self):
        """In decibels above a microvolt, as it says it just now."""
        late = self.radio.t_us - self.since - self.READY
        if late < 0:
            return self.before
        most, now = self.noise(self.chan), self.radio.t_us / 1e6
        for v in self.radio.rf.voices:
            off = round(abs(v.hz - 76_000_000 - self.chan * 100_000) / 100_000)
            if 87_500_000 <= v.hz <= 108_000_000 and v.on(now):
                most = max(most, v.dbm + 107 - (self.BESIDE[off] if off < 4 else 3 + 4 * off))
        return most * (1 - math.exp(-late / self.CLIMBS))

    def _status(self):
        assert self.on, "asked while it's off"
        self.asked += 1
        v, ready = self.station(), self.radio.t_us - self.since >= self.READY
        a = 0x4000 * ready | self.chan
        # It calls hardly anything a station, only the cleanest.
        b = min(127, round(self.strength())) << 9 | 0x0100 * bool(v and v.dbm > -42) | 0x0080
        return [a >> 8, a & 0xFF, b >> 8, b & 0xFF, 0, 0]


def calibrated():
    """A memory chip with a factory calibration, so the radio may talk. Low, medium and high each have their own numbers, and so has each
    part of a band. The numbers are made up."""
    m = bytearray(b"\xff" * base.NOR_SIZE)
    for table, first in ((0xF080, 40), (0xF040, 100), (0xF000, 160)):
        for i in range(48):
            m[table + i] = first + i
    m[0xF0C0:0xF0CA] = bytes([0, 89, 91, 93, 95, 97, 99, 102, 105, 107])
    m[0xF0D0:0xF0DA] = bytes([0, 87, 89, 91, 93, 95, 97, 99, 102, 105])
    m[0xF0E0:0xF120] = bytes([4] * 12 + [0] * 52)
    m[0xF200:0xF206] = bytes([128, 132, 138, 148, 160, 185])
    m[0xF210:0xF21B] = bytes([20, 70, 60, 25, 25, 8, 8, 0, 0, 0, 0])
    return m


LISTS = pathlib.Path(__file__).resolve().parents[2] / "lists" / "us.pack"
SAFETY = LISTS.with_name("safety.pack")


def load_lists(memory):
    """Puts the lists of the whole country where the loader will. Without them, the small packs of the core's tests: what's around Seattle."""
    for at, whole, small in ((0x1_0000, LISTS, "seattle.pack"), (0xC_0000, SAFETY, "seattle-safety.pack")):
        pack = (whole if whole.exists() else pathlib.Path(__file__).resolve().parents[1] / "core" / "tests" / small).read_bytes()
        memory[at:at + len(pack)] = pack
    return memory


WORDS, LETTERS, END, LANGUAGES, EXAMS, APPS = 0xB_0000, 0xB_D000, 0xC_0000, 0x16_0000, 0x1B_0000, 0x1E_8000


RUNS_AT, ROOM = 0xD00, 6_400  # where the parts run in the working memory
STACK = 0x4000 - RUNS_AT - ROOM  # so much is left for the stack above them
ERRAND = 1_024                # its lowest kilobyte is the place for errands, once the radio has started
PULSES = 0x4001_2C00          # timer 1, which makes the sound in the processor's own pin


@functools.lru_cache
def parts():
    """The parts of the program that lie in the memory chip (core/src/extra.rs), as the table of contents of apps.pack has them: for each number where it begins behind APPS, and what's in it."""
    pack, out = IMAGE.with_name("apps.pack").read_bytes(), {}
    assert pack[:4] == b"BEOA" and pack[4:8] in IMAGE.read_bytes(), "this firmware doesn't belong to these parts"
    for i in range(pack[8]):
        n, _, at, long, crc = struct.unpack_from("<BBHHH", pack, 12 + 8 * i)
        assert 256 <= long <= ROOM and binascii.crc_hqx(pack[16 * at:16 * at + long], 0xFFFF) == crc
        out[n] = (16 * at, pack[16 * at:16 * at + long])
    return out


def load_apps(memory):
    """Puts the parts of the program where the loader will."""
    b = IMAGE.with_name("apps.pack").read_bytes()
    memory[APPS:APPS + len(b)] = b
    return memory


def load_letters(memory):
    """Puts the large letters where the loader will, the parts of the program with their words, all languages, and the questions of the license exams."""
    load_apps(memory)
    for at, name in ((WORDS, "words"), (LANGUAGES, "languages"), (EXAMS, "exams")):
        b = IMAGE.with_name(f"{name}.pack").read_bytes()
        memory[at:at + len(b)] = b
    return memory


def languages():
    """Every language in the pack but English, in the order of the radio's list: its number and its name."""
    b = IMAGE.with_name("languages.pack").read_bytes()
    return [(b[8 + 4 * i], name.decode()) for i, name in enumerate(b[8 + 4 * b[6]:].split(b"\0")[:b[6]])]


def write_channel(memory, n, name, hears, talks=None, tones=(0, 0), power=0, flags=4):
    """A channel of the owner's, where CHIRP puts it."""
    def bcd(hz):
        return bytes(int(f"{hz // 10:08d}"[i:i + 2], 16) for i in (6, 4, 2, 0))
    memory[(n - 1) * 32:n * 32] = (bcd(hears) + (bcd(talks) if talks else b"\xff" * 4) + tones[0].to_bytes(2, "little") + tones[1].to_bytes(2, "little")
                                   + bytes([0, 0, power, flags]) + b"\xff" * 4 + name.encode().ljust(12, b"\xff"))


class Nor(base.Nor):
    """The memory chip, stricter than Kestrel's: it wants leave before every change, takes its time, and hears nothing meanwhile (XMC 25QH16C)."""
    ERASE, WRITE = 45_000, 700  # microseconds, typical

    def __init__(self, data, radio):
        super().__init__(data)
        self.radio, self.leave, self.ready, self.ignored, self.erased = radio, False, 0, 0, 0
        self.slow = False  # every byte on its own, as on a radio

    def transfer(self, byte):
        n, r = len(self.buf), self.radio
        r.nor_bytes += 1
        r.t_us += r.byte_us
        if n > 4 and self.buf[0] == 0x03 and r.t_us >= self.ready:
            # Reading on, by far the most frequent.
            self.buf.append(byte)
            return self.mem[(self.from_here + n - 4) % base.NOR_SIZE]
        out = super().transfer(byte)
        if n == 4:
            self.from_here = self._addr()
        if self.buf[0] == 0x05:
            return 0x03 if self.radio.t_us < self.ready else 0x02 * self.leave
        if self.radio.t_us < self.ready:
            return 0xFF
        return (0x20, 0x40, 0x15)[n - 1] if self.buf[0] == 0x9F and 0 < n < 4 else out

    def _finish(self):
        c = self.buf[0] if self.buf else 0x05
        if c == 0x05:
            return
        if self.radio.t_us < self.ready or c in (0x02, 0x20) and not self.leave:
            self.ignored += 1
            return
        self.leave = c == 0x06
        if c == 0x03 and len(self.buf) > 32:
            self.radio.fetched_something()
        if c in (0x02, 0x20):
            super()._finish()
            self.erased += c == 0x20
            self.ready = self.radio.t_us + (self.WRITE if c == 0x02 else self.ERASE)


class Cable:
    """The serial port, set up as the firmware sets it up: a byte only gets through if the pins, the clocks, the speed and the memory channel are
    right, as in the manual (RM_AT32F421, chapters 4, 6, 9 and 12). Its receiving wire is the talk button's, too."""
    BYTE = 10 * 1e6 / 115_200  # microseconds
    CONTROL, COUNT, FROM, TO = 0x4002_0030, 0x4002_0034, 0x4002_0038, 0x4002_003C
    DATA = 0x4001_3804

    def __init__(self, radio):
        self.radio, self.coming, self.said, self.lost, self.last, self.size = radio, collections.deque(), bytearray(), 0, 0, 0
        self.checked = {}  # whether it works in either direction, until something about its setup changes

    def works(self, receiving):
        if receiving not in self.checked:
            self.checked[receiving] = self.set_up(receiving)
        return self.checked[receiving]

    def set_up(self, receiving):
        r = self.radio.regs
        pin, on = (10, 0x2004) if receiving else (9, 0x2008)
        speed = 120e6 / (r.get(0x4001_3808, 0) or 1)
        port = r.get(0x4001_380C, 0) & on == on and abs(speed / 115_200 - 1) < 0.02
        pins = r.get(0x4800_0000, 0) >> 2 * pin & 3 == 2 and r.get(0x4800_0024, 0) >> 4 * (pin - 8) & 15 == 1
        clocks = r.get(0x4002_1018, 0) >> 14 & 1 and r.get(0x4002_1014, 0) >> 17 & 1
        # Bytes from the port to the memory, one place after the other, round and round, and the channel is on.
        channel = r.get(0x4002_1014, 0) & 1 and r.get(0x4001_3814, 0) & 0x40 and r.get(self.CONTROL, 0) & 0x4FF1 == 0xA1 and r.get(self.FROM) == self.DATA
        return bool(port and pins and clocks and (channel or not receiving))

    def send(self, data):
        """The computer sends this now, or right after what it's still sending."""
        for b in data:
            self.last = max(self.last, self.radio.t_us) + self.BYTE
            self.coming.append((self.last, b))

    def pressed(self):
        """A talk button that goes down looks like a byte of zeros."""
        self.coming.clear()
        self.last = self.radio.t_us + self.BYTE
        self.coming.append((self.last, 0))

    def level(self):
        """What the wire is at, as the pin sees it."""
        now = self.radio.t_us
        for end, b in self.coming:
            if now < end:
                bit = int((now - end + self.BYTE) / self.BYTE * 10)
                return 1 if bit < 0 or bit == 9 else 0 if bit == 0 else b >> (bit - 1) & 1
        return 1

    def arrive(self):
        """Bytes that are here by now lie in the memory."""
        now, r = self.radio.t_us, self.radio.regs
        while self.coming and self.coming[0][0] <= now:
            b = self.coming.popleft()[1]
            if self.radio.key == "PTT" and b:
                continue  # the button holds the wire down
            if not self.works(True):
                self.lost += 1
                continue
            left = r[self.COUNT]
            self.radio.uc.mem_write(r[self.TO] + self.size - left, bytes([b]))
            r[self.COUNT] = left - 1 or self.size
        return r.get(self.COUNT, 0)

    def said_byte(self, b):
        if self.works(False):
            self.said.append(b)
        self.radio.t_us += self.BYTE


class Dots(ctypes.Structure):
    """The display, as fast.c has it."""
    _fields_ = [(n, ctypes.c_int32) for n in ("painting", "half", "x", "y", "x0", "x1")] + [("dots", ctypes.c_uint16 * (base.W * base.H))]


class Shared(ctypes.Structure):
    """What fast.c and the emulator both work with."""
    ASK, READ, WRITE = ctypes.CFUNCTYPE(None, ctypes.c_uint64, ctypes.c_uint32), binding.MMIO_READ_CFUNC, binding.MMIO_WRITE_CFUNC
    PLACES, LOOSE = 0x1_0000 // 2, 0x4000 // 2
    _fields_ = [("now", ctypes.c_double), ("due", ctypes.c_double), ("cost", ctypes.POINTER(ctypes.c_double)), ("spent", ctypes.POINTER(ctypes.c_double)), ("busy", ctypes.c_double * 64), ("who", ctypes.c_int32),
                ("look", ctypes.c_int32), ("ask", ASK), ("access", ctypes.c_double), ("dot", ctypes.c_double), ("sent", ctypes.c_double), ("display", ctypes.POINTER(Dots)), ("read", READ), ("write", WRITE),
                ("loose", ctypes.POINTER(ctypes.c_double))]


@functools.lru_cache
def in_c():
    """fast.c, made with the computer's own C compiler the first time. Without one there's none, and everything is the same, only far slower. SLOW=1 does without it, too."""
    source = pathlib.Path(__file__).with_name("fast.c")
    made = source.parent / "__pycache__" / f"fast-{hashlib.sha256(source.read_bytes()).hexdigest()[:12]}.so"
    if os.environ.get("SLOW"):
        return None
    if not made.exists():
        made.parent.mkdir(exist_ok=True)
        new = made.with_suffix(f".{os.getpid()}")
        try:
            subprocess.run(["cc", "-O2", "-shared", "-fPIC", "-o", new, source], check=True, capture_output=True)
        except (OSError, subprocess.CalledProcessError):
            return None
        os.replace(new, made)
    return ctypes.CDLL(str(made))


class Lcd(base.Lcd):
    """The display. Its dots lie where fast.c gets to them, too."""
    def __init__(self):
        self.its = Dots()
        super().__init__()

    fb = property(lambda self: list(self.its.dots), lambda self, v: None)
    x, y, x0, x1 = (property(lambda self, n=n: getattr(self.its, n), lambda self, v, n=n: setattr(self.its, n, v)) for n in ("x", "y", "x0", "x1"))
    hi = property(lambda self: None if self.its.half < 0 else self.its.half, lambda self, v: setattr(self.its, "half", -1 if v is None else v))

    def data(self, d):
        if self.cmd != 0x2C:
            return super().data(d)
        if self.hi is None:
            self.hi = d
            return
        if 0 <= self.x < base.W and 0 <= self.y < base.H:
            self.its.dots[self.y * base.W + self.x] = self.hi << 8 | d
        self.hi = None
        self.x += 1
        if self.x > self.x1:
            self.x = self.x0
            self.y += 1


base.Lcd = Lcd


def quick(*args, processor=base.Uc):
    """Unicorn hands every access to a register through four functions of its own, and the firmware makes a hundred thousand a second. This
    processor takes the short way."""
    uc = processor(*args)

    def failed(e):
        uc._hook_exception = uc._hook_exception or e
        uc.emu_stop()
        return 0

    def mmio_map(address, size, read_cb, read_ud, write_cb, write_ud):
        def read(_, off, n, key):
            try:
                return read_cb(uc, off, n, read_ud)
            except BaseException as e:
                return failed(e)

        def write(_, off, n, value, key):
            try:
                write_cb(uc, off, n, value, write_ud)
            except BaseException as e:
                failed(e)
        calls = binding.MMIO_READ_CFUNC(read), binding.MMIO_WRITE_CFUNC(write)
        to, its = calls, None
        fast, shared = getattr(read_cb, "fast", (None, None))
        if fast:
            # What fast.c doesn't do itself it hands on to these.
            shared.read, shared.write = calls
            to, its = (ctypes.cast(fast.reads, binding.MMIO_READ_CFUNC), ctypes.cast(fast.writes, binding.MMIO_WRITE_CFUNC)), ctypes.byref(shared)
        status = binding.uclib.uc_mmio_map(uc._uch, address, size, to[0], its, to[1], its)
        if status:
            raise base.UcError(status)
        uc._mmio_callbacks[address, address + size] = calls
    uc.mmio_map = mmio_map
    return uc


base.Uc = quick


class Sleep:
    """How the processor sleeps (WFE) and what wakes it, as in the manuals (RM_AT32F421 14.3, ARMv7-M B1.5.17). When timer 3 reaches its compare value it
    raises a flag; the flag asks for an interrupt; and only a *new* request wakes the processor. If the flag or the old request is cleared at the wrong moment,
    the call is lost, and the processor sleeps until the timer has gone round, 6.5 seconds."""
    TICK = 100  # microseconds
    FLAGS, COUNTER, COMPARE = 0x4000_0410, 0x4000_0424, 0x4000_0434
    CLEAR, REQUEST = 0xE000_E280, 1 << 16
    LONGEST = 100_000

    def __init__(self, radio):
        self.radio, self.seen, self.flag, self.request, self.call = radio, 0, False, False, False
        self.count, self.blind = 0, False  # what the firmware last read from the counter, and whether it has cleared something since

    def due(self):
        """The tick of the next match after the last look."""
        return self.seen + 1 + (self.radio.regs.get(self.COMPARE, 0) - self.seen - 1) % 0x1_0000

    def look(self):
        """What has happened by now."""
        now = int(self.radio.t_us // self.TICK)
        if self.due() <= now:
            self.flag = True
            self.ask()
        self.seen = now

    def ask(self):
        if self.radio.regs.get(0x4000_040C, 0) & 2 and not self.request:
            self.request = True
            self.call = bool(self.radio.regs.get(0xE000_ED10, 0) & 0x10)

    def counter(self):
        self.count, self.blind = int(self.radio.t_us // self.TICK), False
        return self.count & 0xFFFF

    def written(self, addr, value):
        self.look()
        self.blind |= addr != self.COMPARE
        if addr == self.FLAGS and not value & 2:
            self.flag = False
        if addr == self.CLEAR and value & self.REQUEST:
            # As long as the flag is up the request comes right back, and whether that counts as a new one isn't written anywhere.
            self.request = self.flag

    def rest(self):
        """The processor sleeps. False: something else has to happen first, and then it sleeps on."""
        r = self.radio
        self.look()
        if self.blind and (self.due() - self.count) % 0x1_0000 <= 1:
            raise RuntimeError("the wake-up call can get lost: the clock ticks right after it was looked at, and what the tick raised is cleared")
        if not self.call:
            until = self.due() * self.TICK
            if until - r.t_us > self.LONGEST:
                raise RuntimeError(f"the processor would sleep for {(until - r.t_us) / 1e6:.1f} s: its wake-up call was lost")
            r.t_us = min(max(r.until, r.t_us + 1), until)
            self.look()
        if self.call:
            self.call = False
            return True
        return False


class Radio(base.Radio):
    OURS = True  # Beowulf runs on it, and what must never happen there is an error

    def __init__(self, nor=None, on_air=(), battery_adc=2600, image=IMAGE, holding=None, works=False, letters=True, chip=KIND):
        """`works`: the processor's own work takes time, too, two cycles an instruction. That makes everything three times slower here, and in the radio
        it's a few percent, so it's only for the tests that need it. `letters`: the memory chip has the large letters if nothing else is in their place.
        `chip`: which of the two kinds of radio chip is inside."""
        nor = bytearray(nor or b"\xff" * base.NOR_SIZE)
        if letters and nor[LETTERS:END].count(0xFF) == END - LETTERS:
            load_letters(nor)
        nor = bytes(nor)
        self.shared = Shared(due=math.inf, access=self.ACCESS, dot=self.DOT)
        self.sent, self.first_rx, self.first_dot, self.until = [], None, None, 0
        self.fed, self.hungry = None, 0  # when the watchdog was last fed, and the longest wait between two times
        self.seen_keys, self.blind = None, 0  # when the program last looked at its keys, and the longest time it didn't
        self.mic, self.bounce, self.waiting = 0x40, 0, False
        self.thumb = False  # on the talk button, while other fingers press other keys
        self.cable = Cable(self)
        self.sleep = Sleep(self)
        self.sounds = []  # every time the speaker was on: from, to, in milliseconds
        self.flashes = []  # and the same for the light on top
        self.hums = []  # what the processor's own pin gave to the speaker without the help of a ring: when, and how far from the middle, or 0 if nobody hears it
        self.clicks = 0  # so many times that pin has come or gone while the speaker was on
        self.errands = []  # for each errand that was fetched into the lowest kilobyte of the stack: how far above it the stack was
        self.hiss = 0  # so many of them while the radio chip gave a sound of its own to the same speaker
        self.ticked, self.seen, self.rushed = None, 0, 0  # since when timer 1 runs, how many of its beats the program has taken note of, and how many it has missed
        self.mixed = 0  # for how long both chips have been in the speaker now, in microseconds
        super().__init__(str(image), nor=nor, battery_adc=battery_adc)
        self.key = holding
        self.rf, self.fm = Chip(self, on_air, chip), Music(self)
        self.uc.mem_write(base.RAM_BASE, b"\xa5" * 0x4000)
        self.uc.mem_map(0x1FFF_F000, 0x1000)
        self.uc.mem_write(0x1FFF_F7E8, bytes(range(0xB1, 0xBD)))  # the processor's own number
        plain = self.lcd.data

        def data(d):
            if self.lcd.cmd == 0x2C:
                self.first_dot = self.t_us / 1000
                del self.lcd.data
            plain(d)
        self.lcd.data = data
        self.nor, self.nor_bytes = Nor(nor, self), 0
        self.read_at_once()
        if works:
            self.work()

    def work(self):
        """From now on the processor's own work takes time, too: two cycles an instruction."""
        def work(_uc, _at, size, _):
            self.t_us += size / 2.6 * 2 / 120
        self.uc.hook_add(UC_HOOK_BLOCK, work)

    def read_at_once(self):
        """The firmware reads the memory chip byte by byte, in one small loop. It asks for the first byte itself, the rest of them come at once, with the time they take on the bus. If the compiler ever makes that loop another way,
        it isn't found, and all go one by one: that's right, too, but everything takes far longer. A test notices it (`test_the_short_way_to_the_memory_chip`)."""
        # r5 is where it goes, r6 how many it has, and r4 how many there are: cmp r4, r6; beq; movs r0, #0; bl; strb r0, [r5, r6]; adds r6, #1; b.
        loop = list(re.finditer(rb"\xb4\x42.\xd0\x00\x20....\xa8\x55\x01\x36.\xe7", self.image, re.DOTALL))
        self.short_way, self.at_once = len(loop) == 1, 0
        if not self.short_way:
            return
        nor = self.nor

        def rest(uc, *_):
            n = uc.reg_read(UC_ARM_REG_R4) - uc.reg_read(UC_ARM_REG_R6)
            if n < 2 or len(nor.buf) < 5 or nor.buf[0] != 0x03 or self.t_us < nor.ready or nor.slow:
                return
            to, at = uc.reg_read(UC_ARM_REG_R5) + uc.reg_read(UC_ARM_REG_R6), nor.from_here + len(nor.buf) - 4
            if at + n > base.NOR_SIZE:
                return
            uc.mem_write(to, bytes(nor.mem[at:at + n]))
            if to >> 28 == 2 and (to & 0x3FFF) + n > RUNS_AT and to & 0x3FFF < RUNS_AT + ROOM + ERRAND:
                # What's fetched from the memory chip to be run. A processor simply reads it; the emulator would go on with what it has translated there before.
                uc.ctl_remove_cache(base.RAM_BASE + RUNS_AT, base.RAM_BASE + RUNS_AT + ROOM + ERRAND)
                if to & 0x3FFF >= RUNS_AT + ROOM:
                    self.errands.append((uc.reg_read(base.UC_ARM_REG_SP) & 0x3FFF or 0x4000) - RUNS_AT - ROOM - ERRAND)
            nor.buf += bytes(n)
            self.nor_bytes += n
            self.at_once += n
            self.t_us += n * (self.byte_us + 4 * self.ACCESS)
            uc.reg_write(UC_ARM_REG_R6, uc.reg_read(UC_ARM_REG_R4))
        at = base.IMAGE_BASE + loop[0].start()
        self.uc.hook_add(base.UC_HOOK_CODE, rest, begin=at, end=at)

    # Kestrel's emulator runs in blocks that can be a fifth of a second long when the firmware rests. Ours stops on time.
    def hook_idle(self, addr):
        off = addr - base.IMAGE_BASE
        for_good = self.image[off:off + 2] == b"\x30\xbf"  # WFI, once the radio is turned off

        def rest(uc, a, size, _):
            if for_good:
                self.t_us += 100
            elif not self.sleep.rest():
                a -= 2  # it's still asleep
            uc.reg_write(base.UC_ARM_REG_PC, (a + 2) | 1)
            if self.t_us >= self.until:
                uc.emu_stop()
        self.uc.hook_add(base.UC_HOOK_CODE, rest, begin=addr, end=addr)

    def crash(self):
        """Was that an instruction that the processor doesn't know? A panic is one. As the ARMv7-M manual has it (B1.5.6), eight numbers go onto the stack, and it goes on where the third of its vectors says."""
        uc, at = self.uc, self.uc.reg_read(base.UC_ARM_REG_PC) & ~1
        if bytes(uc.mem_read(at, 2)) != b"\xfe\xde":
            return False
        print(f"a panic at {at:#010x}", file=sys.stderr)
        sp = uc.reg_read(base.UC_ARM_REG_SP) - 32 & ~7
        uc.mem_write(sp, struct.pack("<8I", *(uc.reg_read(r) for r in (UC_ARM_REG_R0, UC_ARM_REG_R1, UC_ARM_REG_R2, UC_ARM_REG_R3, UC_ARM_REG_R12, UC_ARM_REG_LR)), at | 1, 1 << 24))
        uc.reg_write(base.UC_ARM_REG_SP, sp)
        self.pc = struct.unpack_from("<I", self.image, 12)[0] & ~1
        return True

    def run_ms(self, ms):
        self.paints()
        self.until = self.t_us + ms * 1000
        while self.t_us < self.until:
            # With the speaker on the firmware doesn't rest, it waits by looking at the clock. Small steps, or that runs past the end.
            began = self.t_us
            try:
                self.uc.emu_start(self.pc | 1, 0xFFFF_FFFF, count=500 if self.speaker else 100_000)
            except base.UcError as e:
                if self.crash():
                    continue
                raise RuntimeError(f"stopped at {self.uc.reg_read(base.UC_ARM_REG_PC):#010x}: {e}") from None
            self.pc = self.uc.reg_read(base.UC_ARM_REG_PC)
            both = self.speaker and self.fm.loud and self.rf.regs[0x47] & 0x0F00 and self.fm.station()
            self.mixed = self.mixed + self.t_us - began if both else 0
            assert self.mixed < 30_000, "somebody's voice and music at once"
            # A little of that gets out, too, and nobody would see it.
            assert self.rf.half is None or self.t_us / 1e6 - self.rf.half < 0.05, "the radio chip transmits, only its output stage is off"
            assert not self.close(), f"something was fetched into the lowest kilobyte of the stack, and that was only {min(self.errands)} bytes above it"

    def _gpio_idt(self, port):
        # A bouncing contact: for the first `bounce` ms after a change it reads now one way, now the other.
        if self.bounce and self.t_us < self.bounce and int(self.t_us / 700) % 2:
            key, self.key = self.key, None
            v = super()._gpio_idt(port)
            self.key = key
            return v
        v = super()._gpio_idt(port)
        if port == "B" or self.key == "SIDE2":
            # All keys but one are on this port, and while that one is down nobody looks at the others.
            if self.seen_keys is not None:
                self.blind = max(self.blind, self.t_us - self.seen_keys)
            self.seen_keys = self.t_us
        if port == "A" and (self.thumb or self.cable.coming and not self.cable.level()):
            v &= ~(1 << 10)
        return v | 1 if port == "B" and self.key == "POWER" else v

    @property
    def key(self):
        return self._key

    @key.setter
    def key(self, k):
        if k == "PTT" and getattr(self, "_key", None) != "PTT":
            self.cable.pressed()
        self._key = k

    # Nearly all accesses are bytes for the display and to and from the memory chip: those come first. Each takes a moment. A byte for the display takes
    # half a microsecond on its way, at 15 million bits a second, and while one is on its way the next can wait: a whole screen is 22 ms.
    ACCESS, DOT = 0.05, 8 / 15  # microseconds

    t_us = property(lambda self: self.shared.now, lambda self, v: setattr(self.shared, "now", v))
    lcd_busy = property(lambda self: self.shared.sent, lambda self, v: setattr(self.shared, "sent", v))

    @property
    def byte_us(self):
        """So many microseconds a byte takes to or from the memory chip, by what the program has set: it divides 120 MHz by that. All three of Baofeng's firmwares, for both boards, have 13 million bits a second there. So every one of these
        radios can do that, and nobody knows about more."""
        regs = self.regs
        mhz = 60 / (1 << (regs.get(0x4001_3000, 0) >> 3 & 7 | (regs.get(0x4001_3004, 0) >> 8 & 1) << 3))
        assert mhz <= 13 or not self.OURS, f"the memory chip at {mhz} MHz"
        return 8 / mhz

    def paints(self):
        """Do dots come now? fast.c takes them, unless a test wants to see each byte."""
        pins, lcd = self.odt["B"], self.lcd
        lcd.its.painting = pins & 0x4004 == 0x4000 and lcd.cmd == 0x2C and "data" not in lcd.__dict__

    def _reader(self, base):
        read, access = self._read, self.ACCESS

        def of(_uc, off, size, _d):
            self.t_us += access
            if off == 0x3808:
                return 2
            if off == 0x1_3008:
                return 3 if self.nor_rx_full else 2
            if off == 0x1_300C:
                self.nor_rx_full = False
                return self.nor_rx
            return read(base + off)
        if base != 0x4000_0000:
            return lambda _uc, off, size, _d: read(base + off)
        self.shared.display = ctypes.pointer(self.lcd.its)
        of.fast = in_c(), self.shared
        return of

    def _writer(self, base):
        lcd, pins, write, access, dot = self.lcd, self.odt, self._write, self.ACCESS, self.DOT

        def to(_uc, off, size, value, _d):
            self.t_us += access
            if off == 0x380C:
                self.t_us = max(self.t_us, self.lcd_busy - dot)
                self.lcd_busy = max(self.t_us, self.lcd_busy) + dot
                if not pins["B"] & 4:
                    (lcd.data if pins["B"] & 0x4000 else lcd.command)(value & 0xFF)
                    self.paints()
            elif off == 0x1_300C:
                self.nor_rx, self.nor_rx_full = self.nor.transfer(value & 0xFF), True
            else:
                write(base + off, value)
        return to if base == 0x4000_0000 else lambda _uc, off, size, value, _d: write(base + off, value)

    def _read(self, addr):
        if addr == Sleep.COUNTER:
            # With the speaker on the firmware doesn't sleep, it looks at this all the time. That goes in bigger steps here.
            self.t_us += 30 * self.speaker
            return self.sleep.counter()
        if addr == Sleep.FLAGS:
            self.sleep.look()
            return 2 * self.sleep.flag
        if addr == Cable.COUNT:
            return self.cable.arrive()
        if addr == 0x4001_244C and self.regs.get(0x4001_2434, 0) & 0x1F == 0:
            return self.mic
        if addr == PULSES + 0x10 and self.ticked is not None:
            # Whoever looks at this flag waits for it. That goes in one step here.
            if self.beats() == self.seen:
                self.t_us = self.ticked + (self.seen + 1) * self.beat()
            return 1
        return super()._read(addr)

    def _write(self, addr, value):
        if addr == 0x4000_3000 and value == 0xAAAA:
            if self.fed is not None:
                self.hungry = max(self.hungry, self.t_us - self.fed)
            self.fed = self.t_us
        if addr == PULSES + 0x44 and (self.regs.get(addr, 0) ^ value) & 0x8000:
            self.clicks += self.speaker
        if addr == PULSES:
            self.ticked, self.seen = self.t_us if value & 1 else None, 0
        elif addr == PULSES + 0x10 and self.ticked is not None:
            n = self.beats()
            # The first time it has waited for nothing yet.
            self.rushed += max(0, n - self.seen - 1) if self.seen else 0
            self.seen = n
        elif addr == PULSES + 0x40 and self.ticked is not None:
            get = lambda a: self.regs.get(a, 0)
            pin = get(0x4800_0000) >> 22 & 3 == 2 and get(0x4800_0024) >> 12 & 15 == 2 and get(PULSES + 0x20) & 0x3000 == 0x3000 and get(PULSES + 0x44) & 0x8000
            self.hums.append((self.t_us / 1000, value - 2_500 if pin and self.speaker else 0))
            self.hiss += bool(self.speaker and self.rf.regs[0x47] & 0x0F00 and not self.rf.asleep)
        if addr == Cable.DATA:
            self.cable.said_byte(value & 0xFF)
        elif 0x4001_3800 <= addr < 0x4001_3820 or 0x4002_0000 <= addr < 0x4002_1020 or addr in (0x4800_0000, 0x4800_0024):
            self.cable.checked.clear()
        if addr == Cable.COUNT:
            self.cable.size = value
        if addr in (Sleep.FLAGS, Sleep.COMPARE):
            self.sleep.written(addr, value)
        super()._write(addr, value)

    def beat(self):
        """How long it is from one value to the next in timer 1, in microseconds."""
        assert self.regs.get(0x4002_1018, 0) >> 11 & 1, "timer 1 has no clock"
        return (self.regs[PULSES + 0x2C] + 1) * (self.regs.get(PULSES + 0x28, 0) + 1) * (self.regs.get(PULSES + 0x30, 0) + 1) / 120

    def beats(self):
        return int((self.t_us - self.ticked) / self.beat() + 1e-6)

    # A whole picture, never half a drawing: the one on the display while the firmware looks at its keys, which it does between two drawings.
    def _set_odt(self, port, new):
        if port == "B" and self.want_snap and (self.odt["B"] ^ new) & 0xF00:
            self.snap_fb, self.want_snap = list(self.lcd.fb), False
        for log, its in ((self.sounds, "B"), (self.flashes, "F")):
            if port == its and (self.odt[port] ^ new) & 0x80:
                if new & 0x80:
                    log.append([self.t_us / 1000, None])
                elif log:
                    log[-1][1] = self.t_us / 1000
        super()._set_odt(port, new)
        if port == "B":
            self.paints()

    def snap(self):
        self.want_snap, self.snap_fb = True, None
        end = self.t_us + 500_000
        while self.snap_fb is None and self.t_us < end:
            self.run_ms(1)
        self.want_snap = False
        return self.snap_fb or list(self.lcd.fb)

    # The processor's delay timer. Kestrel's emulator lets a period pass at every look at it, and a wait looks twice.
    def _scs_write(self, off, value):
        if off == 0x280:
            self.sleep.written(Sleep.CLEAR, value)
        if off == 0x018 or off == 0x010 and value & 1 and not self.syst_csr & 1:
            self.waiting = True
        super()._scs_write(off, value)

    def _scs_read(self, off):
        if off != 0x010 or not self.syst_csr & 1:
            return super()._scs_read(off)
        if not self.waiting:
            return self.syst_csr
        self.waiting = False
        return super()._scs_read(off)

    @property
    def nor_ms(self):
        """How long the memory chip's bus has been busy, in milliseconds."""
        return self.nor_bytes * self.byte_us / 1_000

    @property
    def speaker(self):
        return bool(self.odt["B"] >> 7 & 1)

    @property
    def powered(self):
        """The radio holds its own power on with this pin."""
        return bool(self.odt["F"] >> 6 & 1)

    @property
    def flashlight(self):
        return bool(self.odt["F"] >> 7 & 1)

    @property
    def green(self):
        """The light that says somebody is heard."""
        return bool(self.odt["A"] >> 14 & 1)

    @property
    def light(self):
        """The display's own light."""
        return bool(self.odt["A"] >> 4 & 1)

    @property
    def lights(self):
        """The red and the green one."""
        return bool(self.odt["A"] >> 13 & 1), bool(self.odt["A"] >> 14 & 1)

    @property
    def mhz(self):
        return self.rf.freq_hz() / 1e6

    def tap(self, *keys, after_ms=60):
        """Quick fingers."""
        for k in keys:
            self.press(k, ms=60, after_ms=after_ms)

    def hold(self, key, after_ms=60):
        self.press(key, ms=1150, after_ms=after_ms)

    def talk(self, ms, after_ms=500):
        self.press("PTT", ms=ms, after_ms=after_ms)

    def dial(self, *keys, ms=120, pause=100):
        """The talk button is down, and these keys are pressed meanwhile."""
        self.cable.pressed()
        self.thumb = True
        self.run_ms(500)
        for k in keys:
            self.press(k, ms=ms, after_ms=pause)
        self.run_ms(300)
        self.thumb = False
        self.run_ms(500)

    def turn_off(self):
        self.press("POWER", ms=200, after_ms=50)
        return bytes(self.nor.mem)

    def fetched_something(self):
        """From the memory chip, and that may be a part of the program."""

    def fetched(self):
        """Which part from the memory chip is in the working memory, by its number. What it remembers is at its end, and changes, or at its beginning, as Phase 2's does (`p25::two::Kit`): one half
        of it is as it was."""
        there = bytes(self.uc.mem_read(base.RAM_BASE + RUNS_AT, ROOM))
        return next((n for n, (_, p) in parts().items() if there.startswith(p[:len(p) // 2]) or there[len(p) // 2:len(p)] == p[len(p) // 2:]), None)

    def close(self):
        """An errand was fetched while the stack was almost there. What it does itself needs some of it, and so does whatever interrupts it."""
        return self.errands and min(self.errands) < 640

    def marks_anew(self):
        """From here on `stack_used` counts anew. So it says how deep the stack gets while the radio runs: nothing is as deep as its start."""
        low = base.RAM_BASE + RUNS_AT + ROOM
        self.uc.mem_write(low, b"\xa5" * (self.uc.reg_read(base.UC_ARM_REG_SP) - 64 - low & ~15))

    def loudness(self, digital=False):
        """How loud a voice is in the speaker, in decibels, wherever the knob is. 0 is an ordinary call with the factory's volume, 55. Heard by a microphone beside one of Kara's radios on 2027-01-01, in the ear, give or take 1
        (docs/HARDWARE.md). None: the speaker is off."""
        if not self.speaker:
            return None
        regs, volume = self.rf.regs, self.rf.regs.get(0x48, 0)
        if digital:
            # Out of the processor's pin, always as loud as it can. The radio chip's sound converter hangs on the same wire and holds it down.
            return -15.8 if regs[STATE] & 0x0200 else -11.5
        if self.fm.on:
            # A station, with the FM chip's own volume at the top. How much one of its steps is nobody knows yet.
            return -9.5
        steps = volume >> 4 & 63
        # The loudest ones are held down a little. The other two gains are as the chip's maker says, and nobody has measured them.
        return (-13.6 + 0.52 * (steps - 25) if steps <= 35 else -8.4 + 0.42 * (steps - 35)) - 6 * (volume >> 10 & 3) - 2 * (15 - (volume & 15))

    def stack_used(self):
        """Bytes of the 16 KB the stack has ever touched, from the marks it left untouched. Below it is the place of what's fetched from the memory chip: if one of those is there,
        and its first half is whole, the stack hasn't been in it."""
        ram = bytes(self.uc.mem_read(base.RAM_BASE, 0x4000))
        low = RUNS_AT + ROOM if self.fetched() is not None else RUNS_AT
        # An errand has been there, and is still whole: then the stack hasn't come down to it since.
        at = RUNS_AT + ROOM
        if any(n >= 17 and ram[at:at + len(p)] == p for n, (_, p) in parts().items()):
            low = at + ERRAND
        while low < 0x4000 and ram[low:low + 16] == b"\xa5" * 16:
            low += 16
        return 0x4000 - low
