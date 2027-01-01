#!/usr/bin/env python3
"""Tests of dump.py and rehearse.py with two simulated radios on a table: the real code of the published bootloader, published factory firmwares, the real dumpers.

  make && python3 test_dump.py [NAME ...]      needs unicorn and capstone

What a test wants to know in the end is always the same: is anything lost that shouldn't be?
"""
import pathlib
import random
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "loader")]
import at32emu as emu  # noqa: E402
import beowulf  # noqa: E402
import capture  # noqa: E402
import dump  # noqa: E402
import rehearse  # noqa: E402
import testrun  # noqa: E402
from beowulf import Trouble  # noqa: E402
from simulated import Body, Factory, Owner, factory_chip, factory_program, without_list  # noqa: E402

V13, V14 = "NRF_FD6818/5RH_NRF_V0.13_231121", "NRF_FD6818/5RH_NRF_Fangti_V0.14_231124"


class Runs:
    """Whatever is in the flash, as the processor runs it: a dumper, or a firmware that lacks something."""

    def __init__(self, body):
        self.body, self.out = body, body.chip.from_radio

    def hear(self, data):
        pass

    def run(self, ms):
        c, end = self.body.chip, self.body.chip.ms + ms
        while c.ms < end:
            before = c.ms
            c.tick(60_000)
            self.body.ms += c.ms - before


class Handset(Body):
    """One of the two radios. Its chip has a number of its own, but the calibration is the same on both, as on Kara's. `used`: what's in its list of the last
    channel, by which they can be told apart."""

    def __init__(self, number, version=V13, says="5RHNRF B V0.13", used=None, **chip):
        nor = factory_chip(used=used or [number] * 3)
        self.says = says
        super().__init__("factory", nor=nor, version=version, chip={"uid": bytes([number] * 12), **chip})
        self.run(1_500)
        self.new, self.marks = self.everything(), bytes(self.nor[0xE000:0x1_0000])

    def everything(self):
        return bytes(self.chip.flash), bytes(self.chip.info), without_list(self.nor)

    def start_program(self):
        app = bytes(self.chip.flash[0x1000:])
        if app.startswith(self.factory) and bytes(self.chip.info) == self.block or b"BEOWULF" in app:
            return super().start_program()
        self.state = Runs(self)
        self.log.append(("something else starts", 0))

    @property
    def stock(self):
        """Every byte as before, and the factory firmware runs."""
        self.run(3_000)
        return self.everything() == self.new and isinstance(self.state, Factory) and beowulf.one_radio(self.marks, bytes(self.nor[0xE000:0x1_0000]))


class Person(Owner):
    """Does what the program says, with the radio that's at the cable. `never`: what they must not be asked."""

    def __init__(self, table, **answers):
        super().__init__(table, [])
        usual = {"What do the first two lines say": lambda: table.radio.says, "Type yes": lambda: "yes", "Type same": lambda: "same", "Type go on only": lambda: "go on",
                 "What does the screen show": lambda: "channel 1" if isinstance(table.radio.state, Factory) else "dark"}
        self.table, self.answers = table, {**answers, **{k: v for k, v in usual.items() if k not in answers}}

    def say(self, text=""):
        self.heard.append(text)
        if "hold both small buttons" in text and self.obeys:
            r = self.table.radio
            r.later(3, r.turn_off)
            r.later(4, lambda: r.turn_on(buttons=True))

    def ask(self, text):
        self.heard.append(text)
        for part, answer in self.answers.items():
            if part in text:
                return answer()
        raise AssertionError(f"a question nobody expected: {text}")

    def progress(self, what, done):
        assert 0 <= done <= 1, done

    def end_line(self):
        pass


class Table:
    """The cable goes to one radio at a time. What the program wants from its port, it gets from that one."""

    def __init__(self, *radios):
        self.radio, self.radios, self.shelf = radios[0], radios, pathlib.Path(testrun.folder())

    def __getattr__(self, name):
        if name in ("write", "read", "clear", "wait", "clock", "close"):
            return getattr(self.radio, name)
        raise AttributeError(name)

    def start(self, what="go", *args, **answers):
        """The program, started once. Returns what it complained about, or None."""
        self.person = Person(self, **answers)
        try:
            getattr(dump.Dump(self, self.person, self.shelf), what)(*args)
        except Trouble as e:
            return str(e)

    def rehearsed(self, version=V13):
        folder = next(self.shelf.glob("radio-*/firmware"))
        rehearse.rehearse(folder, lambda _: None, leave_out=(version.split("/")[1],))
        (folder / "rehearsed.txt").write_text("in a test")


def same(got, want, what):
    if got != want:
        raise AssertionError(f"{what}: {str(got)[:300]}, should be {str(want)[:300]}")


def said(text, what):
    assert text and what in text, f"it says {text!r}, not something with {what!r}"


def original(file, version=V13):
    """Is this complete file exactly what was in the radios?"""
    app, data = factory_program(version)
    main, block = dump.regions(file)
    same(beowulf.scrambled(main) == app.ljust(0xF000, b"\xff"), True, "the firmware in the file")
    same(block == data.ljust(0x1000, b"\xff"), True, "the data block in the file")


# --- as it should go ---

def whole_way(version, screen):
    """Two radios give their parts, and both end up exactly as they came."""
    a, b = Handset(1, version, screen), Handset(2, version, screen)
    t = Table(a, b)
    same(t.start(), None, "trouble with the first radio")
    assert "given everything it has" in t.person.text and "PROBLEM" not in t.person.text, t.person.text
    same((a.everything()[0][0x1400:], a.everything()[1:]) == (a.new[0][0x1400:], a.new[1:]), True, "the first radio has lost 1 KB and nothing else")
    t.rehearsed(version)
    t.radio = b
    same(t.start(), None, "trouble with the second radio")
    assert "COMPLETE" in t.person.text and "is back, and it runs" in t.person.text, t.person.text
    same(b.stock, True, "the second radio is as it was")
    original(t.shelf / "factory.BF", version)
    t.radio = a
    same(t.start("stock", t.shelf / "factory.BF"), None, "trouble with putting the first radio back")
    same(a.stock, True, "the first radio is as it was")


def test_the_whole_way_nrf_v013():
    whole_way(V13, "5RHNRF VER:V0.22")


def test_the_whole_way_nrf_v014():
    whole_way(V14, "5RHNRFB-YP07 Ver:V0.14")


def test_the_whole_way_bk_v012():
    whole_way("BK_BK4819/5RH_BK_Fangti_V0.12_231027", "5RHNRFB V0.12")


def test_back_to_stock_after_beowulf():
    """The first radio has had Beowulf meanwhile, with its lists where the factory has its letters."""
    from test_loader import Few
    a, b = Handset(1), Handset(2)
    t = Table(a, b)
    t.start()
    t.rehearsed()
    t.radio = b
    t.start()
    t.radio = a
    a.turn_on(buttons=True)
    a.run(1_500)
    beowulf.Loader(t, Person(t), Few(), t.shelf).install()
    a.run(3_000)
    assert a.everything()[2][0x1_0000:0x1_0004] == b"BEOL" and b"BEOWULF" in a.everything()[0], "Beowulf isn't on it"
    same(t.start("stock", t.shelf / "factory.BF"), None, "trouble")
    a.run(3_000)
    flash, info, nor = a.everything()
    same((flash == a.new[0], info == a.new[1], nor[:0x14_C000] == a.new[2][:0x14_C000], isinstance(a.state, Factory)), (True,) * 4, "firmware, data block, memory chip, and it runs")


def test_back_with_the_public_firmware():
    """No dump at all: the radio gets Beowulf, and later the older version that's public for its board, with its own copy of the memory chip."""
    from test_loader import Few
    a = Handset(1, V13, "5RHNRF VER:V0.22")
    t = Table(a)
    before = a.everything()[2]
    beowulf.Loader(t, Person(t, **{"What does the first line say": lambda: "5RHNRF", "Type yes": lambda: "yes"}), Few(), t.shelf).install()
    a.run(3_000)
    assert b"BEOWULF" in a.everything()[0], "Beowulf isn't on it"
    # From here on the stand-in for the factory firmware runs when exactly this one is on it, both parts.
    a.factory, data = factory_program(V14)
    block, at = bytearray(a.chip.info), emu.EXT - emu.INFO
    block[at:at + 0x1000] = data.ljust(0x1000, b"\xff")
    a.block = bytes(block)
    same(t.start("stock", dump.HERE.parent / f"reference/Baofeng-UV-5RM-5RH-RE/factory_firmware/{V14}.BF"), None, "trouble")
    a.run(3_000)
    same((isinstance(a.state, Factory), a.everything()[2][:0x14_C000] == before[:0x14_C000]), (True, True), "it runs, and the memory chip is as before")


def test_the_board_a_file_is_from():
    """A factory firmware only fits the kind of board it's from, and the file doesn't say which one that is. So the program says what it sees, and asks. Until 0.8.0 it refused every radio with a B that had Beowulf, and asked nobody
    who had Kestrel."""
    from test_loader import Few
    for chip, line, sees in ((0x4819, "5RHNRF VER:V0.22", "without a B"), (0x4829, "5RHNRFB V0.07", "with a B")):
        a = Handset(1, V13, line)
        a.around["chip"] = chip
        t = Table(a)
        beowulf.Loader(t, Person(t, **{"What does the first line say": lambda line=line: line, "Type yes": lambda: "yes"}), Few(), t.shelf).install()
        a.run(3_000)
        before = a.everything()
        file = dump.HERE.parent / f"reference/Baofeng-UV-5RM-5RH-RE/factory_firmware/{V13}.BF"
        said(t.start("stock", file, **{"Type same": lambda: "no"}), "Nothing was changed")
        said(t.person.text, f"This is the board {sees}")
        same(a.everything()[0] == before[0], True, "the firmware after a no")
        a.run(5_000)
        same(t.start("stock", file), None, "trouble")
        a.run(3_000)
        same(isinstance(a.state, Factory), True, "the factory firmware runs")


# --- the wrong radio ---

def test_the_first_radio_once_more():
    a, b = Handset(1), Handset(2)
    t = Table(a, b)
    t.start()
    before = a.everything()
    said(t.start(), "This is the FIRST radio")
    same(a.everything() == before, True, "untouched")


def test_the_other_radio_after_an_interruption():
    """The first radio's part breaks off, and then the other radio is at the cable: switched on, in flash mode, or with a person who isn't sure."""
    a, b = Handset(1), Handset(2)
    t = Table(a, b)
    a.later(21, lambda: setattr(a, "unplugged", True))  # while it's sending
    said(t.start(), "cable is gone")
    a.unplugged = False
    t.radio = b
    said(t.start(), "OTHER radio")
    same(b.stock, True, "the other radio")
    b.turn_on(buttons=True)
    b.run(1_500)
    said(t.start(**{"What does the screen show": lambda: "a channel"}), "not the radio I was working on")

    def dark():
        # They say so, but turn on the wrong one.
        b.turn_off()
        b.turn_on()
        b.run(1_500)
        return "dark"
    b.turn_on(buttons=True)
    b.run(1_500)
    said(t.start(**{"What does the screen show": dark}), "OTHER one")
    same(b.stock, True, "the other radio")
    t.radio = a
    same(t.start(), None, "trouble with the right one")
    assert "given everything it has" in t.person.text


def test_the_other_radio_when_they_are_the_same_in_every_byte():
    """Two radios of one batch that were hardly ever used. After an interruption only the tape says which one is at the cable."""
    a, b = Handset(1), Handset(2, used=[1] * 3)
    same(a.marks == b.marks, True, "nothing tells them apart")
    t = Table(a, b)
    a.later(21, lambda: setattr(a, "unplugged", True))  # while it's sending
    said(t.start(), "cable is gone")
    a.unplugged = False
    t.radio = b
    said(t.start(**{"with the tape": lambda: "no"}), "may be the OTHER radio")
    same(b.stock, True, "the other radio")
    t.radio = a
    same(t.start(), None, "trouble with the right one")
    assert "given everything it has" in t.person.text


def test_the_second_one_before_the_rehearsal():
    a, b = Handset(1), Handset(2)
    t = Table(a, b)
    t.start()
    t.radio = b
    said(t.start(), "hasn't been rehearsed")
    same(b.stock, True, "the second radio")


def test_another_version_on_the_screen():
    a, b = Handset(1), Handset(2, V14, "5RHNRF B V0.14")
    t = Table(a, b)
    t.start()
    t.rehearsed()
    t.radio = b
    said(t.start(), "different versions")
    same(b.stock, True, "the second radio")


def test_the_same_screen_but_another_firmware():
    """The versions differ although the screens say the same. Nothing that's unique may be lost."""
    a, b = Handset(1), Handset(2, V14, "5RHNRF B V0.13")
    t = Table(a, b)
    t.start()
    t.rehearsed()
    t.radio = b
    said(t.start(), "don't make a whole")
    assert "don't have the same firmware" in t.person.text, t.person.text
    same(b.everything()[0] == b.new[0], True, "the second radio's own firmware")
    assert not (t.shelf / "factory.BF").exists()
    parts = [dump.Dump.read(f.parent) for f in t.shelf.glob("radio-*/firmware")]
    same(sorted(p["flash"][0x1400:] in (a.new[0][0x1400:], b.new[0][0x1400:]) for p in parts), [True, True], "both parts are kept")


def test_the_second_radio_already_open_to_flashing():
    """In flash mode nobody can tell which radio it is."""
    a, b = Handset(1), Handset(2)
    t = Table(a, b)
    t.start()
    t.radio = b
    b.turn_on(buttons=True)
    b.run(1_500)
    said(t.start(), "can't tell which one")
    same(b.everything() == b.new, True, "the second radio")


def test_another_kind_of_radio():
    for screen, what in (("5RHBK V0.14", "another kind of radio"), ("5RHNRF V0.14", "public already"), ("5RHNRF VER:V0.13", "public already"), ("5RHNRF", "version is missing"), ("5RHNRFC V0.2", "another kind of radio"), ("5RHNRFB-YP07", "version is missing"), ("", "another kind of radio")):
        a = Handset(1, says=screen)
        said(Table(a).start(), what)
        same(a.stock, True, screen)


def test_no():
    a = Handset(1)
    said(Table(a).start(**{"Type yes": lambda: "no"}), "Nothing was changed")
    same(a.stock, True, "the radio")


# --- something breaks ---

def interrupted(seconds, how):
    """The first radio's part breaks off after so many seconds. The same radio again, and everything is there."""
    a = Handset(1)
    t = Table(a)
    began = a.ms
    a.later(seconds, {"power": a.cut_power, "cable": lambda: setattr(a, "unplugged", True), "off": a.turn_off}[how])
    first = t.start()
    a.unplugged = False
    if isinstance(a.state, Factory) and a.everything() == a.new:
        where = "before anything was changed"
    else:
        where = "with the small program on it, or half of it"
    if how == "off" or not first:
        a.turn_on()
    a.run(1_500)
    if first:
        same(t.start(), None, f"trouble at the second start, after: {first}")
    assert "given everything it has" in t.person.text, t.person.text
    same(a.everything()[0][0x1400:] == a.new[0][0x1400:] and a.everything()[1] == a.new[1], True, "nothing is lost but the 1 KB")
    return f"after {(a.ms - began) / 1_000:.0f} s, {where}"


def test_power_cut_while_copying():
    return interrupted(5, "power")


def test_power_cut_while_flashing():
    return interrupted(15.55, "power")


def test_power_cut_while_sending():
    return interrupted(20, "power")


def test_turned_off_while_sending():
    return interrupted(22, "off")


def test_cable_out_while_sending():
    return interrupted(19, "cable")


def test_a_chip_that_doesnt_let_the_second_dumper_read():
    """Then there's no complete file, but the second radio gets its data block back and is as it was."""
    a, b = Handset(1), Handset(2, ext_may_read=False)
    t = Table(a, b)
    t.start()
    t.rehearsed()
    t.radio = b
    same(t.start(), None, "trouble")
    assert "Nothing arrives" in t.person.text and "is back, and it runs" in t.person.text and "isn't possible this way" in t.person.text, t.person.text
    b.chip.ext_may_read = True
    same(b.stock, True, "the second radio")


def test_the_cable_comes_out_of_the_second_radio():
    """In the middle of its part. The next start gives the data block back, and then it can begin anew."""
    a, b = Handset(1), Handset(2)
    t = Table(a, b)
    t.start()
    t.rehearsed()
    t.radio = b
    b.later(19, lambda: setattr(b, "unplugged", True))
    t.start()
    b.unplugged = False
    for _ in range(3):
        if (t.shelf / "factory.BF").exists() and b.stock:
            break
        t.start()
    same(b.stock, True, "the second radio")
    original(t.shelf / "factory.BF")


def wider(extra_kb, data_too=False):
    """A first radio whose bootloader erases more than the published one."""
    a = Handset(1)
    plain = a.chip._erase

    def erase(addr):
        plain(addr)
        if addr == 0x0800_1000:
            wipe(a.chip, 0x0800_1400, extra_kb * 1024)
            if data_too:
                wipe(a.chip, emu.EXT, 4096)
    a.chip._erase = erase
    return a


def wipe(c, at, n):
    main = at < 0x1000_0000
    (c.flash if main else c.info)[at - (emu.FLASH if main else emu.INFO):][:0] = b""
    mem, base = (c.flash, emu.FLASH) if main else (c.info, emu.INFO)
    mem[at - base:at - base + n] = b"\xff" * n
    if n:
        c.uc.mem_write(at, b"\xff" * n)
        if main:
            c.uc.mem_write(at - emu.FLASH, b"\xff" * n)


def erases_more(what, *args):
    a, b = wider(*args), Handset(2)
    t = Table(a, b)
    t.start()
    assert "STOP HERE" in t.person.text and what in t.person.text, t.person.text
    t.radio = b
    said(t.start(), "Something is wrong with the first radio's dump")
    same(b.stock, True, "the second radio")


def test_a_bootloader_that_erases_4_kb():
    erases_more("3 KB in the middle of the firmware are empty", 3)


def test_a_bootloader_that_erases_half():
    erases_more("in the middle of the firmware are empty", 30)


def test_a_bootloader_that_erases_everything():
    erases_more("the factory area is blank", 59)


def test_a_bootloader_that_erases_the_data_block():
    erases_more("the data block is blank", 0, True)


def test_a_noisy_cable():
    """One byte in 3,000 wrong, one in 9,000 missing, all the time."""
    a, b = Handset(1), Handset(2)
    t = Table(a, b)
    rnd, hurt = random.Random(4), [0]

    def damage(data):
        out = bytearray()
        for x in data:
            k = rnd.random()
            hurt[0] += k < 1 / 2_250
            if k >= 1 / 9_000:
                out.append(x ^ 1 << rnd.randrange(8) if k < 1 / 2_250 else x)
        return bytes(out)
    a.damage = lambda d: damage(d) if not isinstance(a.state, Factory) else d
    b.damage = lambda d: damage(d) if not isinstance(b.state, Factory) else d
    same(t.start(), None, "trouble with the first radio")
    t.rehearsed()
    t.radio = b
    same(t.start(), None, "trouble with the second radio")
    original(t.shelf / "factory.BF")
    b.damage = None
    same(b.stock, True, "the second radio")
    return f"{hurt[0]} disturbed bytes"


def test_the_marks_fit_all_published_versions():
    """No false alarm: a perfect first dump of each published firmware."""
    for path in sorted((dump.HERE.parent / "reference/Baofeng-UV-5RM-5RH-RE/factory_firmware").glob("*/*.BF")):
        app, data = factory_program(f"{path.parent.name}/{path.stem}")
        own = dump.regions(HERE / "dumper.BF")[0]
        parts = {"flash": (bytes(0x1000) + own + app[1024:]).ljust(0x1_0000, b"\xff"), "datablock": data.ljust(0x1000, b"\xff"), "options": b"\0\xff" * 256, "chipinfo": bytes(20)}
        same(capture.examine(parts)[0], [], path.stem)
        assert re.search(r"used in [345]\d places", " ".join(capture.examine(parts)[1]))


if __name__ == "__main__":
    testrun.main(globals(), __file__, ("the_whole", "a_noisy", "back_to", "the_cable", "a_chip"))
