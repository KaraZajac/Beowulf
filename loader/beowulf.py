#!/usr/bin/env python3
"""Puts Beowulf on a Baofeng UV-5RM, through its programming cable.

  beowulf.py install             the firmware, the lists of repeaters, airports, police and fire, letters, languages, license questions. Also brings a radio up to date.
                                 Before anything changes, it copies everything that can be copied
  beowulf.py check               what's on the radio
  beowulf.py channels FILE.csv   adds channels from a CHIRP or RepeaterBook file to "Mine"
  beowulf.py save FILE.csv       writes the channels in "Mine" to such a file
  beowulf.py backup              copies everything the radio's firmware gives away, whichever it is, and changes nothing
  beowulf.py restore FILE        puts the channels, and what was where the lists are now, back from such a copy
  beowulf.py screen FILE.png     a picture of the radio's screen
  beowulf.py stock               puts Baofeng's firmware back: V0.22, or V0.07 if the radio says 5RHNRFB. The channels stay

Linux and macOS need nothing but Python 3.9 or later. Windows also needs pyserial: pip install pyserial
Only "stock" needs the internet, and only once: it gets Baofeng's three files, which aren't part of Beowulf.

This file is part of Beowulf, GPL-3.0. How the bootloader is spoken to comes from bf-5rh-firmware-open and UV-5RM-Kestrel (GPL-3.0).
"""
import argparse
import binascii
import csv
import datetime
import glob
import hashlib
import itertools
import json
import os
import pathlib
import re
import struct
import sys
import time
import zlib

HERE = pathlib.Path(__file__).resolve().parent
CHIP = 0x20_0000
SECTOR = 4_096
CHANNELS = 32_000
CALIBRATION = 0xF000
MARKS = 0xE000  # from here to 0x1_0000: what tells one radio from another
LISTS, LISTS_ROOM = 0x1_0000, 640 * 1024
# Behind the lists: the words of the apps and the large letters. The languages have a place of their own, and so do the questions of the license exams, and the apps: that's what the program
# fetches from the memory chip when somebody needs it, the settings and the first questions among them.
WORDS, WORDS_ROOM = 0xB_0000, 64 * 1024
# Behind those, since 0.9.0: police, fire, towns and counties. From here on the factory has the picture it starts with and its voice.
SAFETY, SAFETY_ROOM = 0xC_0000, 560 * 1024
LANGUAGES, LANGUAGES_ROOM = 0x16_0000, 256 * 1024
EXAMS, EXAMS_ROOM = 0x1B_0000, 224 * 1024
APPS, APPS_ROOM = 0x1E_8000, 96 * 1024
LISTS_END = SAFETY + SAFETY_ROOM
PROGRAM_ROOM = 61_440
FD6818, FD6818B = 0x4819, 0x4829  # what the radio chip says: the first one is on boards without a B
# Baofeng's firmware for both, and what it has in the memory chip where Beowulf's lists are: its letters, and the picture and the voice, which are the same on both. They're Baofeng's, so they have a place of their own.
STOCK = "https://raw.githubusercontent.com/KaraZajac/baofeng-5rhnrf-stock/main/"
STOCK_FILES = {"firmware": ("Baofeng_UV-5RM_5RHNRF_V0.22.BF", "628d194c66d4ba94fca012968664dfbe09331d48d0d2552140d134de35663eac"),
               "with_b": ("Baofeng_UV-5RM_5RHNRF-B_V0.07.BF", "d43aced4d07867ffcb65e264da992183257f2b76d040880ed760180cc6cdd893"),
               "letters": ("Baofeng_UV-5RM_5RHNRF_V0.22_letters.bin", "11a11141cbf6f4e79c2c4e795b1cf58b1f35fbf7ad6825a340c253cb916cb3a7"),
               "voices": ("Baofeng_UV-5RM_5RHNRF_V0.22_voices.bin", "8380fc0c3d777344cd26486b3fdf4b70e306d51de8c9f0725997e7ce394161be")}
ACK = b"\x06"


class Trouble(Exception):
    """Something the owner has to know, in words for them."""


class Stopped(Trouble):
    """The owner said no."""


class Gone(Trouble):
    """The cable isn't there any more."""


class Refused(Trouble):
    """The radio says no."""


class HalfPlugged(Trouble):
    def __init__(self):
        super().__init__("The computer hears only itself. Push the cable's plug all the way into the radio,\n"
                         "it takes some force, and try again.")


# --- the cable ---

class Port:
    """A serial port at 115,200 baud, with what every Linux and Mac has."""

    def __init__(self, name):
        import fcntl
        import termios
        self.termios = termios
        try:
            self.fd = os.open(name, os.O_RDWR | os.O_NOCTTY | os.O_NONBLOCK)
        except PermissionError:
            raise Trouble(f"I may not use {name}. On Linux this lets you, until the cable is unplugged:\n"
                          f"    sudo setfacl -m u:{os.environ.get('USER', 'YOU')}:rw {name}\n"
                          "To make it last, add yourself to the group dialout (Fedora, Debian,\n"
                          "Ubuntu) or uucp (Arch) and log in again.") from None
        except OSError as e:
            raise Trouble(f"{name} can't be opened: {e.strerror}. Is the cable plugged in?") from None
        try:
            fcntl.ioctl(self.fd, termios.TIOCEXCL)
            a = termios.tcgetattr(self.fd)
            a[0] = a[1] = a[3] = 0
            a[2] = termios.CS8 | termios.CREAD | termios.CLOCAL
            a[4] = a[5] = termios.B115200
            a[6][termios.VMIN] = a[6][termios.VTIME] = 0
            termios.tcsetattr(self.fd, termios.TCSANOW, a)
        except (OSError, termios.error) as e:
            raise Trouble(f"{name} isn't a serial port I can use: {e}") from None

    def write(self, data):
        import select
        data = memoryview(bytes(data))
        while data:
            select.select([], [self.fd], [], 2)
            try:
                data = data[os.write(self.fd, data):]
            except BlockingIOError:
                pass
            except OSError as e:
                raise Gone(f"The cable is gone: {e.strerror}") from None

    def read(self, n, seconds):
        """Up to n bytes, whatever has come when the time is over."""
        import select
        out, end = bytearray(), time.monotonic() + seconds
        while len(out) < n:
            left = end - time.monotonic()
            if left <= 0 or not select.select([self.fd], [], [], left)[0]:
                break
            try:
                got = os.read(self.fd, n - len(out))
            except BlockingIOError:
                continue
            except OSError as e:
                raise Gone(f"The cable is gone: {e.strerror}") from None
            if not got:
                raise Gone("The cable is gone.")
            out += got
        return bytes(out)

    def clear(self):
        try:
            self.termios.tcflush(self.fd, self.termios.TCIFLUSH)
        except self.termios.error as e:
            raise Gone(f"The cable is gone: {e.args[-1]}") from None

    def wait(self, seconds):
        time.sleep(seconds)

    def clock(self):
        return time.monotonic()

    def close(self):
        os.close(self.fd)


class WindowsPort(Port):
    def __init__(self, name):
        try:
            import serial
        except ImportError:
            raise Trouble("Windows needs pyserial for this: pip install pyserial") from None
        try:
            self.port = serial.Serial(name, 115_200, timeout=0)
        except serial.SerialException as e:
            raise Trouble(f"{name} can't be opened: {e}") from None

    def carefully(self, what, *args):
        """pyserial has its own words for a cable that's gone."""
        try:
            return what(*args)
        except OSError as e:
            raise Gone(f"The cable is gone: {e}") from None

    def write(self, data):
        self.carefully(self.port.write, data)

    def read(self, n, seconds):
        self.port.timeout = seconds
        return self.carefully(self.port.read, n)

    def clear(self):
        self.carefully(self.port.reset_input_buffer)

    def close(self):
        self.port.close()


def ports():
    """The serial ports with something plugged into USB."""
    if os.name == "nt":
        try:
            from serial.tools import list_ports
        except ImportError:
            raise Trouble("Windows needs pyserial for this: pip install pyserial") from None
        found = list(list_ports.comports())
        # A computer's own ports, and those of Bluetooth, aren't cables. If none says that it's on USB, any of them may be it.
        return [p.device for p in found if p.vid is not None] or [p.device for p in found]
    return sorted(p for pattern in ("/dev/ttyUSB*", "/dev/ttyACM*", "/dev/cu.usb*", "/dev/cu.wch*", "/dev/cu.SLAB*", "/dev/cu.PL2303*") for p in glob.glob(pattern))


def open_port(name=None):
    """The cable, if there's just one, or the one with that name."""
    if not name:
        found = ports()
        if not found:
            raise Trouble("I see no cable. Plug it into the computer. If it's in, this computer may lack a driver for it.")
        name = found[0]
        if len(found) > 1:
            raise Trouble("There's more than one cable: " + ", ".join(found) + ".\nWhich one is it? Add for example --port " + found[0])
    return (WindowsPort if os.name == "nt" else Port)(name)


# --- talking to Beowulf ---

class Hello:
    """What a radio with Beowulf says about itself."""

    def __init__(self, b):
        self.language, self.version = b[0], ".".join(map(str, b[1:4]))
        self.number, self.chip, self.battery = b[4:16].hex().upper(), b[16:19], b[19]


class Beowulf:
    """The radio while Beowulf runs on it. The frames are described in firmware/core/src/cable.rs."""
    # Their answers never look like the question. If one does, the plug has slipped half out, and the computer hears itself.
    ECHOES = b"RWCFG"
    WHY = {2: "The radio refused that. If you have just broken something off, it still waits for the rest of it: try again in five seconds.", 3: "The radio's memory chip doesn't take what is written to it. It may be worn out."}

    def __init__(self, port):
        self.port = port

    def hear(self, seconds, said=None):
        """The next whole frame that isn't `said`: what, number, data. None: nothing came, or it was damaged."""
        end = self.port.clock() + seconds
        while (left := end - self.port.clock()) > 0:
            if self.port.read(1, left) != b"\xA6":
                continue
            head = self.port.read(5, 0.3)
            if len(head) < 5:
                return None
            what, number, n = struct.unpack(">cHH", head)
            rest = self.port.read(n + 2, 0.3 + n / 8_000)
            if len(rest) < n + 2 or binascii.crc_hqx(head + rest[:-2], 0xFFFF) != int.from_bytes(rest[-2:], "big"):
                return None
            if (got := (what, number, rest[:-2])) != said:
                return got
        return None

    def ask(self, what, number=0, data=b"", seconds=1.0, times=12):
        """`times`: how often it's asked while no answer comes. When the radio says that the question arrived damaged, it's always asked again.
        After four seconds without a word the radio starts anew, and then it takes nothing long, such as a block to write. That's good: what it hadn't written yet may be lost, for example if the
        power was gone. So the work begins again, and compares what's there."""
        body = struct.pack(">cHH", what, number, len(data)) + data
        frame = b"\xA6" + body + binascii.crc_hqx(body, 0xFFFF).to_bytes(2, "big")
        for _ in range(12):
            self.port.clear()
            self.port.write(frame)
            got = self.hear(seconds, (what, number, data) if what in self.ECHOES else None)
            if not got:
                times -= 1
                if times == 0:
                    break
                continue
            if got[0] == b"!" and got[2] == b"\x01":
                continue
            if got[0] == b"!":
                raise Refused(self.WHY.get(got[2][0], f"The radio says no ({got[2].hex()})."))
            if got[:2] == (what, number):
                return got[2]
        raise Trouble("The radio doesn't answer any more. Is it still on, and the plug all the way in?\n"
                      "Nothing is lost: just start this program again.")

    def hello(self, times=2):
        try:
            got = self.ask(b"H", seconds=0.4, times=times)
        except Gone:
            raise
        except Trouble:
            return None
        if not got:
            raise HalfPlugged  # that's what we asked, not an answer
        return Hello(got)

    def read(self, at, n):
        return self.ask(b"R", at // 64, struct.pack(">H", n))

    def sums(self, at, sectors, moves=lambda done: None):
        """CRC-32 of each sector from `at` on. `moves` hears how much of it is done."""
        out = []
        while len(out) < sectors:
            n = min(64, sectors - len(out))
            got = self.ask(b"C", (at + len(out) * SECTOR) // 64, struct.pack(">H", n), seconds=2)
            out += struct.unpack(f">{n}I", got)
            moves(len(out) / sectors)
        return out

    def write(self, at, data):
        self.ask(b"W", at // 64, data, seconds=2)

    def takes(self, at):
        """Would it let anybody write there? It gets what it has already, so nothing changes. Until 0.8.1 no Beowulf did where the factory has its picture and its voice."""
        try:
            self.write(at, self.read(at, 64))
        except Refused:
            return False
        return True

    def percent(self, n):
        self.ask(b"P", int(n))

    def program(self, kb):
        """CRC-32 of the first so many KB of the program."""
        return int.from_bytes(self.ask(b"F", kb), "big")

    def key(self, name, held=False):
        """Presses a key: a digit, or one of * # MENU EXIT UP DOWN VFO AB BAND SIDE1 SIDE2."""
        names = [*"0123456789", "*", "#", "MENU", "EXIT", "UP", "DOWN", "VFO", "AB", "BAND", "SIDE1", "SIDE2"]
        self.ask(b"K", names.index(name) | held << 8, times=1)

    def picture(self):
        """What's on the radio's screen: 160 times 128 dots, five bits red, six green, five blue. None if something got lost on the way."""
        self.ask(b"S")
        dots, total = [None] * 160 * 128, 0
        while True:
            b = self.port.read(1, 1.0)
            if not b:
                return None
            if b == b"\xff":
                return dots if self.port.read(2, 0.5) == (total & 0xFFFF).to_bytes(2, "big") and None not in dots else None
            b += self.port.read(3, 0.5)
            if len(b) < 4 or not b[2] or not b[3] or b[0] + b[2] > 160 or b[1] + b[3] > 128:
                return None
            total += sum(b)
            x, y, w, h = b
            n = 0
            while n < w * h:
                run = self.port.read(3, 0.5)
                if len(run) < 3 or n + run[0] > w * h or not run[0]:
                    return None
                total += sum(run)
                for _ in range(run[0]):
                    dots[(y + n // w) * 160 + x + n % w] = run[1] << 8 | run[2]
                    n += 1

    def gauges(self):
        """All 128 registers of the radio chip, and the battery as it's measured. Only 0x5F is always 0 here: it hands out what the modem has heard, and whoever asks for it takes that away from a message."""
        *registers, battery = (0 if n == 0x5F else int.from_bytes(self.ask(b"G", n), "big") for n in range(129))
        return registers, battery

    def inside(self):
        """What the radio chip says it is. While the radio saves its battery the chip sleeps and says nothing, but it wakes up twice a second."""
        for _ in range(40):
            if n := int.from_bytes(self.ask(b"G", 0), "big"):
                return n
            self.port.wait(0.05)
        return 0

    def restart(self):
        try:
            self.ask(b"E", seconds=2, times=2)
        except Trouble:
            pass  # it has restarted already


# --- talking to the bootloader ---

def packet(command, argument=0, data=b""):
    body = bytes([command, argument]) + len(data).to_bytes(2, "big") + data
    return b"\xAA" + body + binascii.crc_hqx(body, 0).to_bytes(2, "big") + b"\xEF"


# Sent in the first moments after the power comes on, it keeps the radio in flash mode.
STAY = packet(0x42)


def scrambled(image):
    """The bootloader takes the file in blocks of 1 KB. The first two and last two are plain, of the others two in three have a simple veil."""
    n, out = -(-len(image) // 1024), bytearray()
    for i in range(n):
        block = image[i * 1024:(i + 1) * 1024].ljust(1024, b"\0")
        if 2 <= i < n - 2 and i % 3:
            key = b"KDHT" if i % 3 == 1 else b"RBGI"
            block = bytes(b if b in (0, 255, key[j % 4], key[j % 4] ^ 255) else b ^ key[j % 4] for j, b in enumerate(block))
        out += block
    return bytes(out)


class Bootloader:
    # Its answer has the command again, and then how it went. This is how the published bootloader's own code does it; E3 was never seen.
    DONE, DAMAGED, ORDER, FAILED, UNEXPECTED = 6, 0xE1, 0xE2, 0xE3, 0xE5
    ERRORS = {ORDER: "a block was out of order", FAILED: "the processor's memory didn't take a block", UNEXPECTED: "it didn't expect that"}

    def __init__(self, port):
        self.port = port

    def ask(self, command, argument=0, data=b"", seconds=2.0, times=5):
        """True: done. False: no answer, `times` times. As long as the radio says that something arrived damaged, it gets it again."""
        heard = lost = False
        said = packet(command, argument, data)
        for _ in range(30):
            self.port.clear()
            self.port.write(said)
            answer, end = None, self.port.clock() + seconds
            while answer is None and (left := end - self.port.clock()) > 0:
                if self.port.read(1, left) != b"\xAA":
                    continue
                got = self.port.read(7, 0.3)
                if got == said[1:8]:
                    self.port.read(len(said) - 8, 0.3)  # the plug has slipped half out, and the computer hears itself
                    continue
                if len(got) < 7 or binascii.crc_hqx(got[:4], 0) != int.from_bytes(got[4:6], "big"):
                    break
                if got[0] == command:
                    answer = got[1]
            # When an answer got lost, the same thing once more is out of order: it has been done already.
            if answer == self.DONE or lost and answer in (self.ORDER, self.UNEXPECTED):
                return True
            heard, lost = heard or answer is not None, lost or answer is None
            if answer not in (None, self.DAMAGED):
                raise Trouble(f"The radio's bootloader says no: {self.ERRORS.get(answer, hex(answer))}.")
            times -= answer is None
            if times == 0:
                break
        if heard:
            raise Trouble("What I send arrives damaged at the radio, again and again. Is the plug all the way in?")
        return False

    def there(self, seconds=0.4, times=1):
        try:
            return self.ask(1, 0, b"BOOTLOADER", seconds, times)
        except Gone:
            raise
        except Trouble:
            return False


# --- talking to the factory firmware, and to Kestrel ---

class Factory:
    """The factory firmware's own language, the way CHIRP speaks it."""
    GREETING = b"PROGRAMBFNORMALU"
    THEN = [(b"F", 16), (b"M", 15), (b"SEND!\x05\x0D\x01\x01\x01\x04\x11\x08\x05\x0D\x0D\x01\x11\x0F\x09\x12\x09\x10\x04\x00", 1)]

    def __init__(self, port):
        self.port, self.about = port, []

    def there(self):
        """Does somebody answer the greeting, and the first question behind it?"""
        self.port.clear()
        self.port.write(self.GREETING)
        got = self.port.read(1, 0.6)
        if got == b"P":
            raise HalfPlugged
        if got != ACK:
            return False
        words, n = self.THEN[0]
        self.port.write(words)
        self.about = [self.port.read(n, 0.6)]
        return len(self.about[0]) == n

    def is_beowulf(self):
        """Beowulf speaks this language, too, for CHIRP. Its answer to the first question is its name."""
        return self.about[0].startswith(b"Beowulf")

    def open(self):
        for words, n in self.THEN[1:]:
            self.port.write(words)
            got = self.port.read(n, 0.6)
            if len(got) < n:
                raise Trouble("The radio stopped answering in the middle. Turn it off and on, push the plug all the way in, and try again.")
            self.about.append(got)

    def read(self, at):
        """64 bytes as they come over the cable. Channels and settings wear a veil, the calibration doesn't."""
        for _ in range(4):
            self.port.clear()
            self.port.write(struct.pack(">cHB", b"R", at, 64))
            got = self.port.read(68, 1.0)
            if len(got) == 68 and got[1:4] == struct.pack(">HB", at, 64):
                return got[4:]
        raise Trouble("The radio stopped answering in the middle. Turn it off and on, push the plug all the way in, and try again.")


def unveiled(b):
    return bytes(x if k == 32 or x in (0, 255, k, k ^ 255) else x ^ k for x, k in zip(b, b"CO 7" * (len(b) // 4 + 1)))


class Kestrel:
    """Kestrel and Radio-Mod can read their memory chip out in pieces of 64 bytes."""

    def __init__(self, port):
        self.port = port

    def there(self):
        """Does it answer, and really as Kestrel does? It could be a late answer to somebody else's greeting. `heard`: whether anybody has said anything."""
        self.port.clear()
        self.port.write(b"PROGRAMBF-5RH")
        got = self.port.read(1, 0.6)
        self.heard = bool(got)
        if got != ACK:
            return False
        try:
            return bool(self.read(0, 2))
        except Gone:
            raise
        except Trouble:
            return False

    def read(self, at, times=5):
        body = struct.pack(">cHH", b"D", at // 64, 0)
        for _ in range(times):
            self.port.clear()
            self.port.write(b"\xA6" + body + binascii.crc_hqx(body, 0).to_bytes(2, "big"))
            got = self.port.read(72, 1.0)
            if len(got) == 72 and binascii.crc_hqx(got[1:70], 0) == int.from_bytes(got[70:], "big"):
                return got[6:70]
        raise Trouble("The radio stopped answering in the middle.")


# --- the person in front of the radio ---

class Person:
    """Tells and asks in the terminal."""

    def __init__(self):
        self.last, self.began = None, 0

    def say(self, text=""):
        self.end_line()
        print(text, flush=True)

    def ask(self, text):
        self.end_line()
        try:
            return input(text + " ").strip()
        except EOFError:
            raise Stopped("Nobody there to answer. Nothing was changed.") from None

    def progress(self, what, done):
        """`done` from 0 to 1."""
        now = time.monotonic()
        if self.last is None or self.last[0] != what:
            self.began = now
        if self.last == (what, round(done * 100)):
            return
        self.last = what, round(done * 100)
        left = (now - self.began) * (1 - done) / done if done > 0.03 else None
        more = "" if left is None or done >= 1 else f"  {left // 60 + 1:.0f} min left" if left > 90 else f"  {left:.0f} s left"
        full, empty = "█·" if "utf" in (sys.stdout.encoding or "").lower() else "#."
        n = round(done * 20)
        print("\r" + f"  {what:42} {full * n}{empty * (20 - n)} {done:4.0%}{more}".ljust(84), end="" if done < 1 else "\n", flush=True)
        if done >= 1:
            self.last = None

    def end_line(self):
        if self.last is not None:
            print(flush=True)
            self.last = None


# --- channels ---

def bcd(hz):
    s = f"{hz // 10:08d}"
    return bytes(int(s[i:i + 2], 16) for i in (6, 4, 2, 0))


def from_bcd(b):
    s = b[::-1].hex()
    return int(s) * 10 if s.isdigit() else None


def tone_word(kind, value, inverted):
    """How the factory keeps a tone: tenths of a hertz, or the place of the digital code in its list, and further on for an inverted one."""
    if kind == "Tone":
        tenths = round(number(value) * 10)
        if not 600 <= tenths <= 3_000:
            raise ValueError(f"{value} Hz isn't a tone that radios use")
        return tenths
    if kind == "DTCS":
        if not value.isdigit() or int(value) not in DIGITAL:
            raise ValueError(f"no radio has the digital code {value}")
        return DIGITAL.index(int(value)) + 1 + (len(DIGITAL) if inverted else 0)
    return 0


def number(text):
    """Some computers write 146,94 for 146.94."""
    try:
        return float(text.replace(",", "."))
    except ValueError:
        raise ValueError(f"{text!r} isn't a number" if text else "a number is missing") from None


# The digital codes in the order in which the factory numbers them.
DIGITAL = [23, 25, 26, 31, 32, 36, 43, 47, 51, 53, 54, 65, 71, 72, 73, 74, 114, 115, 116, 122, 125, 131, 132, 134, 143, 145, 152, 155, 156, 162, 165, 172, 174, 205, 212, 223,
           225, 226, 243, 244, 245, 246, 251, 252, 255, 261, 263, 265, 266, 271, 274, 306, 311, 315, 325, 331, 332, 343, 346, 351, 356, 364, 365, 371, 411, 412, 413, 423, 431,
           432, 445, 446, 452, 454, 455, 462, 464, 465, 466, 503, 506, 516, 523, 526, 532, 546, 565, 606, 612, 624, 627, 631, 632, 645, 654, 662, 664, 703, 712, 723, 731, 732,
           734, 743, 754]


def tone_of(word):
    """The other way round: kind, value, inverted."""
    if word in (0, 0xFFFF):
        return "", None, False
    if word >= 600:
        return "Tone", word / 10, False
    if 1 <= word <= 2 * len(DIGITAL):
        return "DTCS", DIGITAL[(word - 1) % len(DIGITAL)], word > len(DIGITAL)
    return "", None, False


def tunes(hz):
    """Can the radio tune to this? Above 620 MHz it only listens, and there are gaps (RANGES in firmware/core/src/kept.rs)."""
    return any(a <= hz <= b for a, b in ((18_000_000, 620_000_000), (851_000_000, 868_987_500), (896_000_000, 960_000_000)))


def from_row(row):
    """A line of a CHIRP file as the radio keeps it, 32 bytes. Raises ValueError with the reason if it can't be."""
    get = lambda name, usual="": (row.get(name) or "").strip() or usual

    def first(*names):
        """What's in the first of these columns that isn't empty. A guess would be worse than nothing: with a wrong tone a repeater stays silent, and nobody knows why."""
        for name in names:
            if get(name):
                return get(name)
        raise ValueError(f"it has a tone, and the file doesn't say which one: {names[0]} is empty")
    hears = round(number(get("Frequency")) * 1_000_000)
    # On one frequency, or only to listen, everything goes that the radio can tune to and keeps in Mine by itself. Repeaters only where there are any.
    usual = any(a <= hears < b for a, b in ((108_000_000, 174_000_000), (200_000_000, 260_000_000), (350_000_000, 390_000_000), (400_000_000, 520_000_000)))
    if not (usual or tunes(hears) and get("Duplex").lower() in ("", "off")):
        raise ValueError(f"{hears / 1e6:.4f} MHz is out of this radio's range")
    mode = get("Mode", "FM").upper()
    if mode not in ("FM", "NFM", "AM", "NAM", "AUTO"):
        raise ValueError(f"{mode} is digital, or something else this radio can't do")
    duplex, offset = get("Duplex"), round(number(get("Offset", "0")) * 1_000_000)
    talks = {"": hears, "+": hears + offset, "-": hears - offset, "split": offset, "off": 0}.get(duplex.lower())
    if talks is None:
        raise ValueError(f"I don't know the duplex {duplex!r}")
    if talks and not 18_000_000 <= talks <= 620_000_000:
        raise ValueError(f"it would talk on {talks / 1e6:.4f} MHz. The offset {get('Offset')} has to be in megahertz")
    polarity = get("DtcsPolarity", "NN").upper().ljust(2, "N")
    none = "", None, False
    kind = get("Tone")
    if kind == "Cross":
        out, _, back = get("CrossMode", "Tone->Tone").partition("->")
    else:
        # What's sent, and what it takes to be heard here. Some radios can do more than these, and what they write has other names.
        out, back = {"": ("", ""), "NONE": ("", ""), "TONE": ("Tone", ""), "TSQL": ("Tone", "Tone"), "DTCS": ("DTCS", "DTCS")}.get(kind.upper(), (kind, ""))
    if not {out, back} <= {"", "Tone", "DTCS"}:
        raise ValueError(f"this radio can't do a tone of the kind {get('CrossMode') if kind == 'Cross' else kind!r}")
    both = kind.upper() == "TSQL"
    sends = {"": lambda: none, "Tone": lambda: ("Tone", first(*(("cToneFreq", "rToneFreq") if both else ("rToneFreq",))), False), "DTCS": lambda: ("DTCS", first("DtcsCode"), polarity[0] == "R")}[out]()
    wants = {"": lambda: none, "Tone": lambda: ("Tone", first("cToneFreq", "rToneFreq"), False),
             "DTCS": lambda: ("DTCS", first(*(("RxDtcsCode", "DtcsCode") if kind == "Cross" else ("DtcsCode",))), polarity[1] == "R")}[back]()
    words = [tone_word(*t) for t in (wants, sends)]
    watts = "".join(c for c in get("Power").replace(",", ".") if c.isdigit() or c == ".").strip(".")
    level = 0 if not watts else 1 if float(watts) <= 2 else 2 if float(watts) <= 5 else 0
    name = "".join(c if 32 <= ord(c) < 127 else "?" for c in get("Name"))[:12]
    flags = (mode == "NFM") << 6 | ("S" not in get("Skip").upper()) << 2
    return (bcd(hears) + (bcd(talks) if talks else b"\xff" * 4) + struct.pack("<HH", *words) + bytes([0, 0, level, flags]) + b"\xff" * 4
            + name.encode().ljust(12, b"\xff"))


def to_row(number, b):
    """A channel of the radio as a line of a CHIRP file, or None if the place is empty."""
    hears, talks = from_bcd(b[:4]), from_bcd(b[4:8])
    if not hears or not tunes(hears):
        return None
    if not talks or b[15] & 0x80:
        duplex, offset = "off", 0
    elif talks == hears:
        duplex, offset = "", 0
    elif abs(talks - hears) <= 70e6:
        duplex, offset = "+" if talks > hears else "-", abs(talks - hears)
    else:
        duplex, offset = "split", talks
    wants, sends = (tone_of(int.from_bytes(b[i:i + 2], "little")) for i in (8, 10))
    row = dict(Location=number, Name=b[20:32].split(b"\xff")[0].split(b"\0")[0].decode("ascii", "replace").strip(), Frequency=f"{hears / 1e6:.6f}", Duplex=duplex,
               Offset=f"{offset / 1e6:.6f}", Tone="", rToneFreq="88.5", cToneFreq="88.5", DtcsCode="023", DtcsPolarity="NN", RxDtcsCode="023", CrossMode="Tone->Tone",
               Mode="AM" if 108e6 <= hears < 137e6 else "NFM" if b[15] & 0x40 else "FM", TStep="5.00", Skip="" if b[15] & 4 else "S",
               Power={1: "1.0W", 2: "5.0W"}.get(b[14], "8.0W"), Comment="")
    for (kind, value, inverted), tone, code, place in ((sends, "rToneFreq", "DtcsCode", 0), (wants, "cToneFreq", "RxDtcsCode", 1)):
        if kind == "Tone":
            row[tone] = f"{value:.1f}"
        elif kind == "DTCS":
            row[code] = f"{value:03d}"
            row["DtcsPolarity"] = row["DtcsPolarity"][:place] + "NR"[inverted] + row["DtcsPolarity"][place + 1:]
    if (sends[0], wants[0]) == ("Tone", ""):
        row["Tone"] = "Tone"
    elif sends[0] == wants[0] == "Tone" and sends[1] == wants[1]:
        row["Tone"], row["rToneFreq"] = "TSQL", row["cToneFreq"]
    elif sends[0] == wants[0] == "DTCS" and sends[1] == wants[1]:
        row["Tone"] = "DTCS"
    elif sends[0] or wants[0]:
        row["Tone"], row["CrossMode"] = "Cross", f"{sends[0]}->{wants[0]}"
    return row


def read_file(path):
    """The lines of a CHIRP file as the radio keeps them, and a list of those that don't fit: name and reason."""
    import io
    raw = pathlib.Path(path).read_bytes()
    # Excel saves in several ways. The names of the channels have only the letters of English in the end.
    if raw[:2] in (b"\xff\xfe", b"\xfe\xff"):
        text = raw.decode("utf-16", "replace")
    else:
        try:
            text = raw.decode("utf-8-sig")
        except UnicodeDecodeError:
            text = raw.decode("cp1252", "replace")
    # CHIRP itself puts remarks on top of some files.
    while text[:1] and text[0] in "#\r\n":
        text = text.partition("\n")[2]
    top = text.partition("\n")[0]
    rows = list(csv.DictReader(io.StringIO(text, newline=""), delimiter=max(",;\t", key=top.count)))
    if not rows or "Frequency" not in rows[0]:
        raise Trouble(f"{path} isn't a CHIRP file: it has no column named Frequency.\nIn RepeaterBook choose the export for CHIRP; in CHIRP use File, Export, to a .csv file.")
    good, bad = [], []
    for i, row in enumerate(rows, 2):
        try:
            good.append(from_row(row))
        except (ValueError, TypeError) as e:
            bad.append((row.get("Name") or f"line {i}", str(e)))
    return good, bad


# --- the work ---

def regions(raw):
    """The two parts of one of Baofeng's own files, as they go over the wire: the firmware, and the block of data that belongs to it. The bootloader wants whole
    kilobytes, so they're filled up with what blank memory holds."""
    n, a, b = struct.unpack_from(">BLL", raw) if len(raw) > 16 else (0, 0, 0)
    if n != 2 or len(raw) != 16 + a + b or not 56 * 1024 < a <= PROGRAM_ROOM or not 0 < b <= SECTOR:
        raise Trouble("That isn't a complete factory firmware. Nothing was changed.")
    return [part.ljust(-(-len(part) // 1024) * 1024, b"\xff") for part in (raw[16:16 + a], raw[16 + a:])]


def crc(b):
    return zlib.crc32(b)


def sectors(b):
    return [b[i:i + SECTOR] for i in range(0, len(b), SECTOR)]


def lines(marks):
    """The factory firmware writes down the channel it's on whenever it starts: 16 bytes, twice, always behind the older ones, until the sector is full and it
    begins anew. The first 32 bytes say which lines are over."""
    n = SECTOR - 32
    while n and marks[16 + n:32 + n] == b"\xff" * 16:
        n -= 16
    return marks[32:32 + n]


def one_radio(a, b):
    """Can these be the marks of one radio, once earlier and once later? The calibration has to be the same. That isn't enough: Kara's two radios have the same
    one, byte for byte. So one list has to go on where the other one stops, too. No firmware but the factory's writes there."""
    x, y = sorted((lines(a), lines(b)), key=len)
    return a[SECTOR:] == b[SECTOR:] and y.startswith(x) and bool(x) == bool(y)


class Files:
    """What goes on the radio: beside this program in a release, in their own folders in the project."""

    def __init__(self, folder=None):
        self.folder = pathlib.Path(folder) if folder else None

    def find(self, name, *elsewhere):
        places = [self.folder / name] if self.folder else [HERE / name, *(HERE.parent / e for e in elsewhere)]
        for p in places:
            if p.exists():
                return p.read_bytes()
        raise Trouble(f"{name} is missing. It should be in {places[0].parent}.")

    def image(self):
        return self.find("beowulf.bin", "firmware/build/beowulf.bin")

    def program(self):
        b = self.image()
        stack, start = struct.unpack("<II", b[:8])
        if not (b"BEOWULF" in b and len(b) <= PROGRAM_ROOM and 0x2000_0000 < stack <= 0x2000_4000 and 0x0800_1000 < start < 0x0801_0000 and start & 1):
            raise Trouble("beowulf.bin isn't Beowulf's firmware. Nothing was changed.")
        return b.ljust(-(-len(b) // 1024) * 1024, b"\0")

    def lists(self):
        b = self.find("us.pack", "lists/us.pack")
        if b[:5] != b"BEOL\x03" or len(b) > LISTS_ROOM or int.from_bytes(b[28:32], "little") != len(b) or int.from_bytes(b[32:36], "little") != crc(b[64:]):
            raise Trouble("us.pack is damaged. Nothing was changed.")
        return b.ljust(-(-len(b) // SECTOR) * SECTOR, b"\xff")

    def safety(self):
        """Police, fire, towns and counties of the whole country (lists/safety.py)."""
        b = self.find("safety.pack", "lists/safety.pack")
        if b[:5] != b"BEOP\x01" or len(b) > SAFETY_ROOM or int.from_bytes(b[20:24], "little") != len(b) or int.from_bytes(b[24:28], "little") != crc(b[64:]):
            raise Trouble("safety.pack is damaged. Nothing was changed.")
        return b.ljust(-(-len(b) // SECTOR) * SECTOR, b"\xff")

    def words(self):
        """The words of the apps and the large letters, and at the end a checksum."""
        b = self.find("words.pack", "firmware/build/words.pack")
        if len(b) != WORDS_ROOM or binascii.crc_hqx(b, 0xFFFF):
            raise Trouble("words.pack is damaged. Nothing was changed.")
        return b

    def languages(self):
        """All languages with their letters, whole sectors, and at the end a checksum."""
        b = self.find("languages.pack", "firmware/build/languages.pack")
        if b[:4] != b"BEOT" or len(b) % SECTOR or len(b) > LANGUAGES_ROOM or binascii.crc_hqx(b, 0xFFFF):
            raise Trouble("languages.pack is damaged. Nothing was changed.")
        return b

    def exams(self):
        """The questions of the license exams, whole sectors, and at the end a checksum."""
        b = self.find("exams.pack", "firmware/build/exams.pack")
        if b[:5] != b"BEOX\x01" or len(b) % SECTOR or len(b) > EXAMS_ROOM or binascii.crc_hqx(b, 0xFFFF):
            raise Trouble("exams.pack is damaged. Nothing was changed.")
        return b

    def apps(self):
        """What the program fetches from the memory chip, whole sectors, and at the end a checksum. The radio only takes those that were made with its very program."""
        b = self.find("apps.pack", "firmware/build/apps.pack")
        if b[:4] != b"BEOA" or len(b) % SECTOR or len(b) > APPS_ROOM or binascii.crc_hqx(b, 0xFFFF):
            raise Trouble("apps.pack is damaged. Nothing was changed.")
        # Both have the same stamp, and that's the checksum of the program as it was before it got the stamp.
        program, stamp = self.image(), b[4:8]
        at = [i for i in range(len(program)) if program.startswith(stamp, i)]
        if not at:
            raise Trouble("apps.pack belongs to another version than beowulf.bin. Nothing was changed.")
        if all(crc(program[:i] + b"\xff" * 4 + program[i + 4:]) != int.from_bytes(stamp, "little") for i in at):
            raise Trouble("beowulf.bin is damaged. Nothing was changed.")
        return b

    def stock(self, keep, say):
        """Baofeng's firmware for a board without a B and for one with it, its letters, and its picture and voice: from the folder `keep`, or from the internet, and then they're kept there."""
        out = []
        for name, sum_ in STOCK_FILES.values():
            places = [f / name for f in (self.folder, keep) if f]
            b = next((p.read_bytes() for p in places if p.exists()), None)
            if b is None:
                import urllib.request
                say(f"Getting {name}")
                try:
                    with urllib.request.urlopen(STOCK + name, timeout=30) as r:
                        b = r.read(CHIP)
                except OSError as e:
                    raise Trouble(f"I can't get it: {e}. Is this computer on the internet? Nothing was changed.\nWithout it: put {name} into {keep}") from None
            if hashlib.sha256(b).hexdigest() != sum_:
                raise Trouble(f"{name} isn't what it should be. Nothing was changed. If it's in {keep}, delete it there and start again.")
            if not places[-1].exists():
                Loader.keep(places[-1], b)
            out.append(b)
        return out


class Loader:
    def __init__(self, port, person, files, backups):
        self.port, self.person, self.files, self.backups = port, person, files, pathlib.Path(backups)
        self.radio, self.boot = Beowulf(port), Bootloader(port)

    # What's there?

    def who(self):
        """beowulf, flash (the bootloader), kestrel, factory or nobody."""
        for first in (True, False):
            self.hello = self.radio.hello()
            if self.hello:
                return "beowulf"
            if self.boot.there():
                return "flash"
            # The factory firmware goes into its computer mode at the letters PR and then wants the rest of its own greeting, or two seconds of silence. So
            # Kestrel, whose greeting begins the same way, comes last. Kestrel doesn't mind.
            self.factory = Factory(self.port)
            if self.factory.there():
                if not self.factory.is_beowulf():
                    return "factory"
                # It was still starting when it was asked for Beowulf. Now it speaks CHIRP's language until it has heard nothing for four seconds, and then it starts anew.
                self.port.wait(4.5)
                self.hello = self.radio.hello(12)
                return "beowulf" if self.hello else "nobody"
            if first:
                self.port.wait(0.1)
                kestrel = Kestrel(self.port)
                if kestrel.there():
                    return "kestrel"
                # It may have been starting, or have heard something else just before. After the silence it listens again. Whoever has said something is Beowulf, still in CHIRP's language because it
                # was slow to answer: that takes more silence.
                self.port.wait(4.5 if kestrel.heard else 2.3)
        return "nobody"

    NOBODY = ("The radio doesn't answer. Three things to check:\n"
              "  - It's on, and shows its normal screen. If that stays dark, because something interrupted an\n"
              "    update: hold both small buttons on its left side while you turn it on.\n"
              "  - The plug is all the way in. It takes some force, and there must be no gap.\n"
              "  - It's a programming cable for Baofeng. If the radio starts sending (red light)\n"
              "    when you plug it in, unplug it: that's a cable for another radio.")

    # Copies.

    def folder(self, marks):
        """One for each radio, named after what the factory measured on it. Of radios with the same calibration, the second one's name ends in -2. A radio whose
        list has begun anew gets another folder, too. That does no harm; taking two radios for one could."""
        name = f"radio-{hashlib.sha256(marks[SECTOR:]).hexdigest()[:8]}"
        for n in itertools.count(1):
            f = self.backups / (f"{name}-{n}" if n > 1 else name)
            known = self.marks_in(f)
            if not known or any(one_radio(marks, k) for k in known):
                f.mkdir(parents=True, exist_ok=True)
                return f

    @staticmethod
    def marks_in(folder):
        """The marks in the copies that are there."""
        out = []
        for p in (*folder.glob("factory-*.bin"), *folder.glob("memory-chip-*.bin")):
            with open(p, "rb") as f:
                f.seek(MARKS)
                b = f.read(0x1_0000 - MARKS)
            if len(b) == 0x1_0000 - MARKS:
                # What came over the factory's cable wears its veil, all but the calibration.
                out.append(b if p.stat().st_size == CHIP else unveiled(b[:SECTOR]) + b[SECTOR:])
        return out

    @staticmethod
    def keep(path, data):
        """Writes a file whole or not at all, and never over another one."""
        path.parent.mkdir(parents=True, exist_ok=True)
        n, to = 1, path
        while to.exists():
            if to.read_bytes() == data:
                return to
            n += 1
            to = path.with_name(f"{path.stem}-{n}{path.suffix}")
        part = to.with_name(to.name + ".part")
        with open(part, "wb") as f:
            f.write(data)
            f.flush()
            os.fsync(f.fileno())
        part.rename(to)
        return to

    @staticmethod
    def today():
        return datetime.date.today().isoformat()

    def check_calibration(self, b):
        # How much current the transmitter may draw: three tables, high, medium and low, each with a byte for every part of 400 to 520 and 136 to 174 MHz.
        used = [b[table + i] for table in (0, 0x40, 0x80) for i in (*range(12), *range(0x12, 0x1E))]
        if sum(x in (0, 0xFF) for x in used) > len(used) // 4:
            raise Trouble("What the factory measured on this radio, its calibration, doesn't look right in the\n"
                          "copy. Without it the radio couldn't transmit.\n"
                          "Try once more; if it says so again, please report it with the copy.")

    def copy_factory(self):
        """Everything the factory firmware gives away: channels, settings and the calibration, 64 KB."""
        f = self.factory  # `who` has greeted it just now
        f.open()
        wire = bytearray()
        for at in range(0, 0x1_0000, 64):
            wire += f.read(at)
            self.person.progress("Copying channels, settings and calibration", len(wire) / 0x1_0000)
        marks = unveiled(bytes(wire[MARKS:CALIBRATION])) + bytes(wire[CALIBRATION:])
        self.check_calibration(marks[SECTOR:])
        folder = self.folder(marks)
        self.keep(folder / f"factory-{self.today()}.bin", bytes(wire))
        about = {"date": self.today(), "answers": [a.hex() for a in f.about], "texts": ["".join(chr(c) if 32 <= c < 127 else "." for c in a) for a in f.about],
                 "note": "As it came over the cable: addresses below 0xF000 wear the factory's veil, see unveiled() in beowulf.py"}
        self.keep(folder / f"factory-{self.today()}.json", json.dumps(about, indent=1).encode())
        self.person.say(f"  Kept in {folder}")
        return marks

    def copy_kestrel(self):
        """Kestrel gives away the whole memory chip. It takes some minutes."""
        k, b = Kestrel(self.port), bytearray()
        while len(b) < CHIP:
            b += k.read(len(b))
            self.person.progress("Copying the memory chip", len(b) / CHIP)
        marks = bytes(b[MARKS:0x1_0000])
        self.check_calibration(marks[SECTOR:])
        path = self.keep(self.folder(marks) / f"memory-chip-{self.today()}.bin", bytes(b))
        self.person.say(f"  Kept in {path}")
        return marks

    def copy_chip(self, known=None):
        """The whole memory chip. The radio's own sum of each sector says which are as in `known`, or blank, and whether the others have arrived well."""
        self.radio.percent(0)
        b = bytearray(known or b"\xff" * CHIP)
        # The radio takes some ten seconds to add it all up. That's a tenth of the whole.
        sums = self.radio.sums(0, CHIP // SECTOR, lambda done: self.person.progress("Copying the memory chip", done / 10))
        full = [i for i, s in enumerate(sums) if s != crc(b[i * SECTOR:(i + 1) * SECTOR])]
        for n, i in enumerate(full):
            for _ in range(3):
                s = b"".join(self.radio.read(i * SECTOR + k, 1024) for k in range(0, SECTOR, 1024))
                if crc(s) == sums[i]:
                    break
            else:
                raise Trouble("The copy of the memory chip doesn't match the radio. Is the plug all the way in?")
            b[i * SECTOR:(i + 1) * SECTOR] = s
            self.person.progress("Copying the memory chip", 0.1 + 0.9 * ((n + 1) / len(full)))
            if n % 4 == 0:
                self.radio.percent((n + 1) * 100 // len(full))
        return bytes(b)

    def marks(self):
        return b"".join(self.radio.read(at, 1024) for at in range(MARKS, 0x1_0000, 1024))

    def have_copy(self):
        """Is there a whole copy of this radio's memory chip from before the lists? If not, it's made now."""
        folder = self.folder(self.marks())
        if any(p.stat().st_size == CHIP for p in folder.glob("memory-chip-*.bin")):
            return folder
        self.person.say("Now a copy of the whole memory chip. That takes about two minutes.")
        b = self.copy_chip()
        self.check_calibration(b[CALIBRATION:])
        path = self.keep(folder / f"memory-chip-{self.today()}.bin", b)
        self.person.say(f"  Kept in {path}")
        return folder

    # The firmware.

    BOARD = ("Beowulf fits two of the radios sold under this name. To see which one you have:\n"
             "  1. Turn the radio off.\n"
             "  2. Hold the key 8 and turn it on. A few lines of text come up.\n"
             "What does the first line say?")

    def ask_board(self):
        """Beowulf knows two boards: 5RHNRFB, and 5RHNRF without a B. True: that one."""
        said = self.person.ask(self.BOARD).upper().replace(" ", "")
        if not re.match("5RHNRF(B|V|$)", said):
            raise Stopped(f"{said or 'That'} is another radio inside. Beowulf would start on it, but neither hear nor talk,\n"
                          "and there's no way back. Nothing was changed.\n"
                          "It has to be 5RHNRF, or 5RHNRFB, sometimes with a space before the B or with -YP07 after it.")
        return not said.startswith("5RHNRFB")

    REPLACE = ("Now the factory firmware is replaced.\n"
               "  You can have Baofeng's {} back whenever you like: beowulf.py stock\n"
               "  If it's interrupted, nothing is lost: just start this program again.\n"
               "Type yes to go on:")

    UNSEEN = ("The radio is in flash mode, where I can't see which one it is, and nothing can be copied from it.\n"
              "  - Did it have Beowulf before, or was it just getting it? Then type go on: its channels and\n"
              "    settings stay where they are.\n"
              "  - Is the factory firmware still on it? Then turn it off and on normally, and start this program\n"
              "    again. I look whether Beowulf fits then, and copy what can be copied.\n"
              "Type go on only if it was Beowulf:")

    HOLD = ("Turn the radio off. Then hold both small buttons on its left side, the orange one above\n"
            "the big talk button and the black one below it, and turn the radio on.\n"
            "The screen stays dark: that's right. Now let go.\n"
            "I'm waiting for it...")

    def flash_mode(self, from_beowulf):
        if from_beowulf:
            # It restarts, and in the first moments the bootloader listens. A message has to stand alone, so there's a pause after each.
            self.radio.restart()
            end = self.port.clock() + 1.5
            while self.port.clock() < end:
                self.port.write(STAY)
                self.port.wait(0.015)
            if self.boot.there(times=3):
                return
        elif self.boot.there():
            return  # it's there already, so nobody has to touch it
        self.person.say(self.HOLD)
        end = self.port.clock() + 300
        while self.port.clock() < end:
            if self.boot.there():
                return
            self.port.wait(0.3)
        raise Trouble("The radio didn't come up in flash mode. Its firmware is what it was: turn it off and on, and start again.")

    def send(self, what, *parts):
        """The bootloader is there. It gets the firmware, and the block of data that belongs to it if there's one, both as they go over the wire. Then it
        starts them."""
        lost = ("The radio stopped answering while its firmware was being replaced. That's no harm:\n"
                "its bootloader is untouched. If its screen stays dark, hold both small buttons on its left\n"
                "side while you turn it on. Then start this program again.")
        sent = 0
        try:
            for command, part in zip((4, 5), parts):
                if not self.boot.ask(command, 0, bytes([len(part) // 1024])):
                    raise Trouble(lost)
                for i in range(0, len(part), 1024):
                    if not self.boot.ask(3, i // 1024, part[i:i + 1024]):
                        raise Trouble(lost)
                    sent += 1024
                    self.person.progress(what, sent / sum(map(len, parts)))
            self.boot.ask(0x45, times=2)
        except Gone:
            # The plug at the computer has come out. What helps is the same.
            raise Trouble(lost) from None

    def flash(self, program):
        """The bootloader is there. Sends the program and waits until it runs."""
        self.send("Installing the firmware", scrambled(program))
        for _ in range(20):
            self.port.wait(0.3)
            self.hello = self.radio.hello(times=1)
            if self.hello:
                break
        else:
            raise Trouble("The firmware is on the radio, but it doesn't say hello. Turn the radio off and on,\n"
                          "and start this program again.")
        if self.radio.program(len(program) // 1024) != crc(program):
            raise Trouble("The firmware on the radio isn't what I sent. Please start this program again.")

    # The memory chip.

    def fill(self, what, at, data, first_last=False):
        """Writes the sectors that differ and checks them. `first_last`: the first one says that the rest is good, so it goes away first and comes last."""
        new, old = sectors(data), self.radio.sums(at, len(data) // SECTOR)
        todo = [i for i, s in enumerate(new) if crc(s) != old[i]]
        if not todo:
            return False
        if first_last:
            if todo != [0]:
                self.radio.write(at, b"\xff" * 64)
            todo = [i for i in todo if i] + [0]
        for n, i in enumerate(todo):
            for k in range(0, SECTOR, 1024):
                self.radio.write(at + i * SECTOR + k, new[i][k:k + 1024])
            self.person.progress(what, (n + 1) / len(todo))
            if n % 4 == 0:
                self.radio.percent((n + 1) * 100 // len(todo))
        now = self.radio.sums(at, len(new))
        if any(crc(s) != n for s, n in zip(new, now)):
            raise Trouble("What I wrote isn't what the radio has now. Please start this program again.")
        return True

    def without_apps(self):
        """Their words go away in a moment. Without their table of contents the radio says that it has none, instead of showing rubbish."""
        self.radio.write(APPS, b"\xff" * 64)

    # What the owner can ask for.

    def install(self):
        say = self.person.say
        program, lists, safety, words = self.files.program(), self.files.lists(), self.files.safety(), self.files.words()
        languages, exams, apps = self.files.languages(), self.files.exams(), self.files.apps()
        who = self.who()
        if who == "nobody":
            raise Trouble(self.NOBODY)
        if who == "beowulf" and self.radio.program(len(program) // 1024) == crc(program):
            say(f"The radio has this Beowulf already ({self.hello.version}).")
        else:
            before = None
            if who == "beowulf":
                if self.hello.battery == 0:
                    raise Trouble("The radio's battery is too low for this. Charge it first.")
                say("The radio has another Beowulf. This one goes on it now. Your settings and channels stay.")
                before = self.marks()
            elif who == "flash":
                # A copy of some radio says nothing about this one.
                if self.person.ask(self.UNSEEN).lower() != "go on":
                    raise Stopped("Nothing was changed.")
            else:
                say("The radio runs " + ("Kestrel or Radio-Mod." if who == "kestrel" else "the factory firmware.") + "\nFirst I copy what can be copied. Nothing is changed by that.")
                before = self.copy_kestrel() if who == "kestrel" else self.copy_factory()
                if who == "factory":
                    say()
                    plain = self.ask_board()
                    say()
                    if self.person.ask(self.REPLACE.format("V0.22" if plain else "V0.07")).lower() != "yes":
                        raise Stopped("Nothing was changed.")
            if who != "flash":
                self.flash_mode(who == "beowulf")
            self.flash(program)
            say(f"  Beowulf {self.hello.version} is on the radio.")
            if before and self.marks()[SECTOR:] != before[SECTOR:]:
                raise Trouble("The radio's calibration isn't what it was. Please don't transmit with it, and report\n"
                              "this with the copies.")
        self.have_copy()
        self.radio.percent(0)
        # The settings are among the apps, and their words are with the letters: so those two come first, and never the settings without their words.
        news = self.fill("Writing the letters", WORDS, words)
        news |= self.fill("Writing the apps", APPS, apps, first_last=True)
        news |= self.fill("Writing the lists", LISTS, lists, first_last=True)
        news |= self.fill("Writing police and fire", SAFETY, safety, first_last=True)
        news |= self.fill("Writing the languages", LANGUAGES, languages)
        news |= self.fill("Writing the license questions", EXAMS, exams, first_last=True)
        if not news:
            say("Its lists and languages are up to date, too.")
        self.radio.restart()
        say("Done. The radio is ready.")

    BACK = ("Baofeng's {} goes on the radio now, and Beowulf goes off. Your channels stay.\n"
            "You can put Beowulf on again whenever you like.\n"
            "Type yes to go on:")
    HALFWAY = ("The radio is in flash mode, where I can't see which one it is. If it was on its way back to\n"
               "the factory firmware and something interrupted that, I can go on from here.\n"
               "Only then, type the first line of its screen, 5RHNRF or 5RHNRFB. It had a B at the end? Then the B\n"
               "has to be there, because each of the two has a firmware of its own:")

    def stock(self, firmware, with_b, letters, voices):
        """Back to the factory firmware. First its letters, its picture and its voice, because only Beowulf can write there, then the firmware and its block of data. There are
        two: `with_b` is for boards that say 5RHNRFB, with the other radio chip."""
        say, parts = self.person.say, {"V0.22": regions(firmware), "V0.07": regions(with_b)}
        room = SAFETY - LISTS
        if not 0 < len(letters) <= room or len(voices) != SAFETY_ROOM:
            raise Trouble("The factory's letters or its voice aren't what they should be. Nothing was changed.")
        who, before = self.who(), None
        if who == "nobody":
            raise Trouble(self.NOBODY)
        if who == "factory":
            raise Trouble("This radio has its factory firmware already. Nothing was changed.")
        if who == "kestrel":
            raise Trouble("This radio has Kestrel or Radio-Mod. Put Beowulf on it first, beowulf.py install: then I know what's\n"
                          "in it, and can put Baofeng's firmware back. Nothing was changed.")
        if who == "beowulf":
            # Before anything else: once a computer reads the memory chip, the radio chip is off.
            inside = self.radio.inside()
            if self.hello.battery == 0:
                raise Trouble("The radio's battery is too low for this. Charge it first.")
            version = {FD6818: "V0.22", FD6818B: "V0.07"}.get(inside)
            if not version:
                raise Trouble(f"I don't know the radio chip in there ({inside:#06x}), nor which firmware fits. Nothing was changed.")
            say("The radio has Beowulf." if version == "V0.22" else "The radio has Beowulf, and it's a board with a B.")
            if self.person.ask(self.BACK.format(version)).lower() != "yes":
                raise Stopped("Nothing was changed.")
            if not self.radio.takes(SAFETY + 64) and self.radio.sums(SAFETY, SAFETY_ROOM // SECTOR) != [crc(s) for s in sectors(voices)]:
                raise Trouble("Where the factory has its voice are the lists of a newer Beowulf, and the one that's on the radio\n"
                              "can't write there. So bring it up to date first: beowulf.py install. Nothing was changed.")
            before = self.marks()
            self.radio.percent(0)
            self.without_apps()
            self.fill("Putting the factory's letters back", LISTS, letters.ljust(room, b"\xff"), first_last=True)
            self.fill("Putting the factory's voice back", SAFETY, voices, first_last=True)
        else:
            board = re.match("5RHNRF(B?)(V|-|$)", self.person.ask(self.HALFWAY).upper().replace(" ", ""))
            if not board:
                raise Stopped("Nothing was changed.")
            version = "V0.07" if board[1] else "V0.22"
        self.flash_mode(who == "beowulf")
        self.send("Installing the factory firmware", *parts[version])
        say("It starts...")
        self.port.wait(3)
        for _ in range(6):
            if self.who() == "factory":
                break
        else:
            raise Trouble("The factory firmware is on the radio, but it doesn't answer. Turn the radio off and on.\n"
                          "If its screen stays dark, start this program again.")
        if before and self.copy_factory()[SECTOR:] != before[SECTOR:]:
            raise Trouble("The radio's calibration isn't what it was. Please don't transmit with it, and report\n"
                          "this with the copies.")
        say("Done. The factory firmware is back, and it runs.")

    def need_beowulf(self):
        who = self.who()
        if who != "beowulf":
            raise Trouble(self.NOBODY if who == "nobody" else "Beowulf isn't on this radio yet. First: beowulf.py install")

    def check(self):
        who = self.who()
        if who == "nobody":
            raise Trouble(self.NOBODY)
        if who != "beowulf":
            self.person.say({"factory": "A Baofeng with its factory firmware, or something that behaves like it.", "kestrel": "A Baofeng with Kestrel or Radio-Mod.",
                             "flash": "A radio in flash mode, waiting for a firmware."}[who])
            return
        h = self.hello
        # Before anything else: once a computer reads the memory chip, the radio chip is off.
        inside = self.radio.inside()
        head, near = self.radio.read(LISTS, 64), self.radio.read(SAFETY, 64)
        day = lambda n: f"{n // 10000}-{n // 100 % 100:02}-{n % 100:02}"
        tongues = self.radio.read(LANGUAGES, 512)
        names = [n.decode("utf-8", "replace") for n in tongues[8 + 4 * tongues[6]:].split(b"\0")[:tongues[6]]] if tongues[:4] == b"BEOT" else []
        exams = self.radio.read(EXAMS, 512)
        heads = exams[8:8 + 40 * exams[5]] if exams[:5] == b"BEOX\x01" and exams[5] <= 3 else b""
        if binascii.crc_hqx(heads, 0xFFFF) != int.from_bytes(exams[6:8], "little"):
            heads = b""
        asked = [heads[i + 10:i + 22].split(b"\0")[0].decode("ascii", "replace") for i in range(0, len(heads), 40)]
        if h.version == "0.4.0" and tongues[:4] == b"BEOT" and 0 < tongues[7] < 64:
            asked = ["Technician"]  # it had only this one, behind the languages
        channels = sum(to_row(0, b) is not None for b in self.channels())
        self.person.say(f"Beowulf {h.version}\n  battery    {h.battery} of 4\n  lists      " + (f"{head[8:24].decode('ascii', 'replace').strip()}, {day(int.from_bytes(head[24:28], 'little'))}"
                        if head[:5] == b"BEOL\x03" else "none") + "\n  police     " + (f"and fire, towns, {day(int.from_bytes(near[16:20], 'little'))}" if near[:5] == b"BEOP\x01" else "none") + f"\n  languages  {', '.join(['English', *names])}\n  exams      {', '.join(asked) or 'none'}\n  Mine       {channels} channels"
                        f"\n  radio chip {({0x4819: 'FD6818', 0x4829: 'FD6818B'}.get(inside, 'unknown'))} ({inside:#06x})\n  processor  {h.number}")
        self.radio.restart()

    def channels(self):
        b = b"".join(self.radio.read(at, min(1024, CHANNELS - at)) for at in range(0, CHANNELS, 1024))
        return [b[i:i + 32] for i in range(0, CHANNELS, 32)]

    def keep_channels(self, now):
        """The channels as they are now into the folder of this radio, before any of them is written over."""
        if self.hello.battery == 0:
            raise Trouble("The radio's battery is too low for this. Charge it first. Nothing was changed.")
        rows = [to_row(i + 1, b) for i, b in enumerate(now)]
        if any(rows):
            path = self.keep(self.folder(self.marks()) / f"channels-{self.today()}.csv", table(rows).encode())
            self.person.say(f"  The channels from before are kept in {path}")

    def put_channels(self, whole):
        """Writes the sectors of the channels that aren't on the radio like this yet. Should the power go in the middle, 128 of them may be missing: then the ones from before are in the file."""
        old = self.radio.sums(0, 8)
        for i, s in enumerate(sectors(whole)):
            if crc(s) != old[i]:
                for k in range(0, min(SECTOR, CHANNELS - i * SECTOR), 256):
                    self.radio.write(i * SECTOR + k, s[k:k + 256])
        if [crc(s) for s in sectors(whole)] != self.radio.sums(0, 8):
            raise Trouble("What I wrote isn't what the radio has now. Please start this program again.")

    def add_channels(self, path):
        new, bad = read_file(path)
        for name, why in bad:
            self.person.say(f"  left out: {name}: {why}")
        self.need_beowulf()
        now = self.channels()
        # The same name, frequencies and tones: that's the same channel, however its record is filled up. What the owner has set otherwise since then stays.
        ways = "Power", "Mode", "Skip"
        same = lambda b: tuple(v for k, v in to_row(0, b).items() if k not in ways)
        way = lambda b: tuple(to_row(0, b)[k] for k in ways)
        have = {}
        for b in now:
            if to_row(0, b):
                have.setdefault(same(b), []).append(way(b))
        free = [i for i, b in enumerate(now) if to_row(0, b) is None]
        fresh = [b for b in new if same(b) not in have]
        other = sum(same(b) in have and way(b) not in have[same(b)] for b in new)
        if len(fresh) > len(free):
            raise Trouble(f"There's room for {len(free)} more channels, and this file has {len(fresh)}. Nothing was changed.")
        if fresh:
            self.keep_channels(now)
            for i, b in zip(free, fresh):
                now[i] = b
            # The end of the last sector isn't channels: it stays as it is.
            rest = b"".join(self.radio.read(at, 256) for at in range(CHANNELS, 0x8000, 256))
            self.put_channels(b"".join(now) + rest)
        self.radio.restart()
        there = len(new) - len(fresh)
        self.person.say(f"{len(fresh)} channels added to Mine" + (f", {there} were there already" if there else "") + "." +
                        (f"\n  {other} of those have another power, width or skip on the radio than in the file. They stay as they are on the radio." if other else ""))

    def save_channels(self, path):
        if pathlib.Path(path).exists():
            raise Trouble(f"There's a file {path} already, and this would replace it. Choose another name.\nTo add the channels of that file to the radio: beowulf.py channels {path}")
        self.need_beowulf()
        rows = [to_row(i + 1, b) for i, b in enumerate(self.channels())]
        pathlib.Path(path).write_bytes(table(rows).encode())
        self.radio.restart()
        self.person.say(f"{sum(r is not None for r in rows)} channels written to {path}")

    def backup(self):
        who = self.who()
        if who in ("factory", "kestrel"):
            self.copy_factory() if who == "factory" else self.copy_kestrel()
            return
        if who == "flash":
            raise Trouble("The radio is in flash mode, where nothing can be copied from it. Turn it off and on normally.")
        self.need_beowulf()
        b = self.copy_chip()
        path = self.keep(self.folder(b[MARKS:0x1_0000]) / f"memory-chip-{self.today()}.bin", b)
        self.radio.restart()
        self.person.say(f"Kept in {path}")

    def restore(self, path):
        b = pathlib.Path(path).read_bytes()
        if len(b) != CHIP:
            raise Trouble(f"{path} isn't a copy of a memory chip: it should be {CHIP:,} bytes long.")
        self.need_beowulf()
        here, there = self.marks(), b[MARKS:0x1_0000]
        if here[SECTOR:] != there[SECTOR:]:
            raise Trouble("That copy is from another radio. Nothing was changed.")
        if not one_radio(here, there) and self.person.ask("That copy looks like another radio's, one with the same calibration.\n"
                                                          "Type sure if you know that it's from this one:").lower() != "sure":
            raise Stopped("Nothing was changed.")
        self.person.say("This puts back the channels of that day, and what the factory had where the lists are now.\n"
                        "Beowulf goes on without lists, apps and settings until the next install. The channels of today are\n"
                        "kept in a file first.")
        if self.person.ask("Type yes to go on:").lower() != "yes":
            raise Stopped("Nothing was changed.")
        self.radio.percent(0)
        now = self.channels()
        if b"".join(now) != b[:CHANNELS]:
            self.keep_channels(now)
            # The end of the channels' last sector may not be written, and nothing of ours is there.
            self.put_channels(b[:CHANNELS] + b"".join(self.radio.read(at, 256) for at in range(CHANNELS, 0x8000, 256)))
        self.without_apps()
        self.fill("Putting it back", LISTS, b[LISTS:LISTS_END])
        self.radio.restart()
        self.person.say("Done.")

    def screen(self, path):
        self.need_beowulf()
        for _ in range(5):
            dots = self.radio.picture()
            if dots:
                break
            self.port.wait(0.2)
        else:
            raise Trouble("The picture never arrived whole. Is the plug all the way in?")
        pathlib.Path(path).write_bytes(png(dots))
        self.person.say(f"Written to {path}")


def png(dots, width=160, scale=4):
    """A picture file of the screen, every dot `scale` times as large."""
    colour = lambda p: bytes(((p >> 11) * 255 // 31, (p >> 5 & 63) * 255 // 63, (p & 31) * 255 // 31))
    rows = [b"\0" + b"".join(colour(p) * scale for p in dots[at:at + width]) for at in range(0, len(dots), width) for _ in range(scale)]
    part = lambda name, b: len(b).to_bytes(4, "big") + name + b + crc(name + b).to_bytes(4, "big")
    return (b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", width * scale, len(rows), 8, 2, 0, 0, 0))
            + part(b"IDAT", zlib.compress(b"".join(rows), 9)) + part(b"IEND", b""))


COLUMNS = ["Location", "Name", "Frequency", "Duplex", "Offset", "Tone", "rToneFreq", "cToneFreq", "DtcsCode", "DtcsPolarity", "RxDtcsCode", "CrossMode", "Mode", "TStep", "Skip",
           "Power", "Comment"]


def table(rows):
    import io
    out = io.StringIO()
    w = csv.DictWriter(out, COLUMNS, lineterminator="\n")
    w.writeheader()
    w.writerows(r for r in rows if r)
    return out.getvalue()


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("what", choices=["install", "check", "channels", "save", "backup", "restore", "screen", "stock"])
    p.add_argument("file", nargs="?")
    p.add_argument("--port", help="the cable, if there's more than one")
    p.add_argument("--backups", default=str(pathlib.Path.home() / "beowulf-backup"), metavar="FOLDER", help="where copies go (%(default)s)")
    p.add_argument("--files", metavar="FOLDER", help="where beowulf.bin, apps.pack, us.pack, safety.pack, words.pack, languages.pack and exams.pack are")
    a = p.parse_args()
    if (a.what in ("channels", "save", "restore", "screen")) != bool(a.file):
        p.error(f"{a.what} needs a file" if not a.file else f"{a.what} takes no file")
    person = Person()
    port = None
    try:
        port = open_port(a.port)
        loader = Loader(port, person, Files(a.files), a.backups)
        {"install": loader.install, "check": loader.check, "backup": loader.backup, "channels": lambda: loader.add_channels(a.file),
         "save": lambda: loader.save_channels(a.file), "restore": lambda: loader.restore(a.file), "screen": lambda: loader.screen(a.file),
         "stock": lambda: loader.stock(*loader.files.stock(loader.backups, person.say))}[a.what]()
    except Trouble as e:
        person.say(str(e))
        return 1
    except KeyboardInterrupt:
        person.say("Stopped. If the firmware was just being replaced, start this program again.")
        return 1
    except OSError as e:
        # A file or a folder. What concerns the cable has its own words.
        person.say(f"{e.filename or 'A file'}: {e.strerror or e}")
        return 1
    finally:
        if port:
            port.close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
