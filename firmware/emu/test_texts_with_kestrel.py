"""Do short texts go back and forth between Beowulf and Kestrel?

    python firmware/emu/test_texts_with_kestrel.py [PICTURES]

Kestrel's own firmware with its own Messages, as it runs on real radios, in one emulated radio, and Beowulf in another, both on 146.520. Whatever one of them sends the other one
hears. Kestrel's program knows nothing of ours, so this also says whether the modem in radio.py is like the one it was written for. Needs Kestrel's release in
reference/UV-5RM-Kestrel; without it there's nothing to do.
"""
import binascii
import pathlib
import struct
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor

import screen_emu
from radio import PLAIN, WITH_B, Radio, Text, calibrated, unpacked, write_channel
from test_firmware import HAM, remember
from test_same_as_kestrel import RELEASE, kestrels_settings, unwrap

APPS = RELEASE.parent / "apps"
HZ, OURS, THEIRS = 146_520_000, 0x1A_0000, 0x1F_1000
STEP = 5  # milliseconds


class Theirs(Radio):
    """Kestrel fetches its apps into the working memory and runs them there. The emulator would go on with what it has translated there before. And while Kestrel waits, a millisecond is only a
    few instructions long, so it goes on in small steps, or it's far ahead of the other radio."""
    OURS = False  # its transmitter goes on while the modem still listens, and for a text that does no harm

    def run_ms(self, ms):
        self.until, clean = self.t_us + ms * 1000, self.t_us
        while self.t_us < self.until:
            self.uc.emu_start(self.pc | 1, 0xFFFF_FFFF, count=80)
            self.pc = self.uc.reg_read(screen_emu.UC_ARM_REG_PC)
            if self.t_us >= clean:
                self.uc.ctl_remove_cache(screen_emu.RAM_BASE, screen_emu.RAM_BASE + 0x4000)
                clean = self.t_us + 1_000


def kestrel():
    m = calibrated()
    write_channel(m, 1, "Simplex", HZ, HZ, (0, 0), 1, 4)
    kestrels_settings(m)
    # Its owner's call sign is among its settings.
    d = bytearray(m[0x9010:0x9010 + 168])
    d[40:48] = b"N7XYZ\0\0\0"
    m[0x9010:0x9010 + 170] = d + struct.pack("<H", binascii.crc_hqx(d, 0))
    with tempfile.NamedTemporaryFile(suffix=".bin") as image:
        image.write(unwrap(RELEASE.read_bytes()))
        image.flush()
        r = Theirs(nor=bytes(m), image=image.name, chip=WITH_B)
    for app in APPS.glob("*.app"):
        r.install_app(int(app.name.split("-")[0]), app)
    r.run_ms(2_500)
    r.press("MENU", after_ms=400)
    for _ in range(14):
        r.press("DOWN", after_ms=150)
    r.press("MENU", after_ms=1_500)
    return r


def beowulf(chip):
    m = remember(calibrated(), HAM, group=1)
    b = b"\xB3\0KJ7XQZ\0\0"
    m[OURS + 0x4000:OURS + 0x400C] = b + struct.pack("<H", binascii.crc_hqx(b, 0xFFFF))
    r = Radio(nor=bytes(m), chip=chip)
    r.run_ms(330)
    r.tap("EXIT", after_ms=100)
    r.tap("MENU", "DOWN", "DOWN", "DOWN", "DOWN", "MENU", "DOWN", "DOWN", "DOWN", "MENU")
    r.run_ms(300)
    return r


class Both:
    """Two radios next to each other. Each was turned on at another time, but from now on they go by the same clock."""

    def __init__(self, a, b):
        self.radios, self.passed, self.log = (a, b), [0, 0], []
        self.began, self.now = [a.t_us, b.t_us], 0

    def run_ms(self, ms):
        for _ in range(ms // STEP):
            self.now += STEP * 1_000
            for r, began in zip(self.radios, self.began):
                left = (began + self.now - r.t_us) / 1_000
                if left > 0:
                    r.run_ms(left)
            for i, (r, other) in enumerate((self.radios, self.radios[::-1])):
                all_of_them = [(s, t) for s in r.sent for t in s.texts]
                for s, t in all_of_them[self.passed[i]:]:
                    at = s.at + (self.began[1 - i] - self.began[i]) / 1e6
                    other.rf.voices.append(Text(s.hz, -60, s.tone, at=at, words=t.words, lead=t.at - s.at, run_up=t.run_up, mixed=t.mixed))
                    self.log.append((i, round(t.at - s.at, 3), unpacked(t.words)))
                self.passed[i] = len(all_of_them)

    def press(self, i, key, after_ms=150):
        self.radios[i].key = key
        self.run_ms(80)
        self.radios[i].key = None
        self.run_ms(after_ms)


def kept(r, at, theirs):
    """The texts in a radio's memory, the oldest first: went out, what has become of it, whose it is, who has it, and the text."""
    out = []
    for i in range(256):
        b = bytes(r.nor.mem[at + 64 * i:at + 64 * i + 64])
        name = lambda x: x.split(b"\0")[0].split(b"\xff")[0]
        if theirs and b[56:58] == b"Ms":
            out.append((struct.unpack_from("<H", b, 0)[0], (b[2] == 2, b[3], name(b[12:20]), name(b[12:20]), b[20:20 + b[7]])))
        if not theirs and b[0] == 0xB3:
            out.append((struct.unpack_from("<H", b, 4)[0], (b[1] == 2, b[2], name(b[12:20]), name(b[20:28]), b[28:28 + b[3]])))
    return [x for _, x in sorted(out)]


def same(got, want, what):
    assert got == want, f"{what}: {got!r}, should be {want!r}"


def between(chip):
    us, them = beowulf(chip), kestrel()
    both = Both(us, them)
    both.run_ms(300)
    pictures = []

    def look(name):
        pictures.append((name, us.snap(), them.snap()))
    # From us: a phrase. Kestrel shows it and sends its receipt.
    for k in ("MENU", "DOWN", "DOWN", "DOWN", "DOWN", "MENU"):
        both.press(0, k)
    both.run_ms(6_000)
    look("from us")
    same(kept(them, THEIRS, True), [(False, 0xFF, b"KJ7XQZ", b"KJ7XQZ", b"On my way")], "what Kestrel has")
    same(kept(us, OURS, False), [(True, 0, b"KJ7XQZ", b"N7XYZ", b"On my way")], "what we make of its receipt")
    # From Kestrel: "Good", letter by letter. It sends a packet to wake others up first, which we don't need.
    both.press(1, "MENU", after_ms=300)
    for keys in ("4", "666", "666", "3"):
        for k in keys:
            both.press(1, k, after_ms=80)
        both.run_ms(1_100)
    both.press(1, "MENU")
    both.run_ms(7_000)
    look("from Kestrel")
    ours, its = kept(us, OURS, False), kept(them, THEIRS, True)
    text = its[1][4]
    assert text.upper() == b"GOOD", text
    same(ours[1], (False, 0xFF, b"N7XYZ", b"", text), "what we have")
    same(its[1][:3], (True, 0, b"KJ7XQZ"), "what Kestrel makes of our receipt")
    # Nothing went out twice: ours, its receipt, its two, and our receipt.
    same([(i, p[0]) for i, _, p in both.log], [(0, 1), (1, 2), (1, 5), (1, 1), (0, 2)], "what was on the air")
    assert all(t.whole for r in both.radios for s in r.sent for t in s.texts), "one of them was cut off"
    same((us.rf.modem.lost, them.rf.modem.lost), (0, 0), "words that nobody fetched in time")
    longest = max(s.seconds for s in us.sent)
    assert longest <= 1, f"{longest} s on the air"
    if len(sys.argv) > 1:
        pathlib.Path(sys.argv[1], f"with-kestrel-{chip:x}.raw").write_bytes(b"".join(struct.pack("<20480H", *p) for _, a, b in pictures for p in (a, b)))
    return f"{longest} s on the air each"


if __name__ == "__main__":
    if not RELEASE.exists():
        print("skipped: Kestrel's release isn't here")
        sys.exit()
    bad = 0
    with ProcessPoolExecutor(2) as pool:
        for name, job in [(name, pool.submit(between, chip)) for chip, name in ((PLAIN, "FD6818"), (WITH_B, "FD6818B"))]:
            try:
                print(f"ok    Beowulf with an {name} and Kestrel  ({job.result()})")
            except AssertionError as e:
                bad += 1
                print(f"FAIL  Beowulf with an {name} and Kestrel: {e}")
    print("texts go both ways" if not bad else f"{bad} failed")
    sys.exit(bool(bad))
