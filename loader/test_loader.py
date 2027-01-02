#!/usr/bin/env python3
"""Tests of the loader with a whole simulated radio (simulated.py): the real bootloader's code and the real firmware file.

  python3 test_loader.py [NAME ...]        needs unicorn (pip install unicorn), and firmware/build and lists/us.pack

Every test runs in a process of its own. CHIRP=/path/to/its/source also tries CHIRP itself on a radio with Beowulf.
"""
import binascii
import hashlib
import json
import os
import pathlib
import random
import re
import struct
import subprocess
import sys
import time

import beowulf
import testrun
from simulated import PROJECT, RE, Beowulf, Body, Boot, Dead, Factory, Owner, at32emu, emulated, factory_chip, factory_program, with_apps, without_list

CALIBRATION, MARKS = slice(0xF000, 0x1_0000), slice(0xE000, 0x1_0000)
OURS = 0x14_C000  # from here on Beowulf keeps what the owner set
beowulf_loader = beowulf.Loader  # the installer's tests put the page's own in its place
SMALL, AROUND = (PROJECT / f"firmware/core/tests/{name}.pack" for name in ("seattle", "seattle-safety"))
YES = [("What does the first line say", "5RHNRF"), ("Type yes", "yes")]
V14 = "NRF_FD6818/5RH_NRF_Fangti_V0.14_231124"  # Baofeng's public one for this board, in the place of V0.22, which isn't in reference/
V13 = "NRF_FD6818/5RH_NRF_V0.13_231121"  # and another one in the place of V0.07, for the board with a B. Which one it is only matters to the tests: nothing of it runs here
WITH_B = 0x4829  # what the radio chip says there


class Few(beowulf.Files):
    """The same files with a small list, so most tests take seconds."""

    def lists(self):
        b = SMALL.read_bytes()
        return b.ljust(-(-len(b) // 4096) * 4096, b"\xff")

    def safety(self):
        b = AROUND.read_bytes()
        return b.ljust(-(-len(b) // 4096) * 4096, b"\xff")

    def languages(self):
        """Only the first one."""
        b = super().languages()
        begins, ends = (int.from_bytes(b[8 + 4 * i + 2:][:2], "little") * 64 for i in (0, 1))
        few = b[:6] + b"\1" + b[7:12] + b[8 + 4 * b[6]:].split(b"\0")[0] + b"\0"
        few = (few.ljust(begins, b"\xff") + b[begins:ends]).ljust(-(-(ends + 2) // 4096) * 4096 - 2, b"\xff")
        return few + binascii.crc_hqx(few, 0xFFFF).to_bytes(2, "big")


class Table:
    """A radio on a table, a cable, the loader and its owner. The next evening everything's still there but the loader."""

    def __init__(self, program="factory", says=YES, files=None, obeys=True, **body):
        self.body = Body(program, **body)
        self.body.run(1_500)
        self.backups = pathlib.Path(testrun.folder())
        self.files, self.says, self.obeys = files or Few(), says, obeys
        self.before = bytes(self.body.nor)
        self.again()

    def again(self):
        self.owner = Owner(self.body, self.says, self.obeys)
        self.loader = beowulf.Loader(self.body, self.owner, self.files, self.backups)
        return self.loader

    def trouble(self, what):
        try:
            what()
        except beowulf.Trouble as e:
            return str(e)
        raise AssertionError("it says everything went well\n" + self.owner.text)

    def copies(self, pattern):
        return sorted(self.backups.glob(f"radio-*/{pattern}"))


def same(got, want, what):
    if got != want:
        raise AssertionError(f"{what}: {str(got)[:300]}, should be {str(want)[:300]}")


def list_goes_on(t):
    """The factory firmware's list of the last channel: longer perhaps, but nobody else has written there."""
    same(beowulf.one_radio(t.before[MARKS], bytes(t.body.nor[MARKS])), True, "the list of the last channel, and the calibration")


def installed(t, lists=None):
    """Everything is where it belongs, nothing else has changed, and the radio works."""
    b, image = t.body, t.files.program()
    b.run(3_000)
    nor, flash = bytes(b.nor), bytes(b.chip.flash)
    same(flash[0x1000:0x1000 + len(image)] == image, True, "the firmware in the flash")
    same(flash[:0x1000] == Body_bootloader(), True, "the bootloader, untouched")
    same(bytes(b.chip.info) == b.block, True, "the factory's data block, untouched")
    lists = lists or t.files.lists()
    same(nor[0x1_0000:0x1_0000 + len(lists)] == lists, True, "the lists")
    same(nor[0xB_0000:0xC_0000] == t.files.words(), True, "the words of the apps and the letters")
    apps = t.files.apps()
    same(nor[0x1E_8000:0x1E_8000 + len(apps)] == apps, True, "the apps")
    tongues = t.files.languages()
    same(nor[0x16_0000:0x16_0000 + len(tongues)] == tongues, True, "the languages")
    exams = t.files.exams()
    same(nor[0x1B_0000:0x1B_0000 + len(exams)] == exams, True, "the questions of the license exams")
    same(without_list(nor)[:0x1_0000] == without_list(t.before)[:0x1_0000], True, "channels, settings and calibration, untouched")
    list_goes_on(t)
    safety = t.files.safety()
    same(nor[0xC_0000:0xC_0000 + len(safety)] == safety, True, "police and fire")
    same(nor[0xC_0000 + len(safety):0x14_C000] == t.before[0xC_0000 + len(safety):0x14_C000], True, "what's behind them, untouched")
    assert isinstance(b.state, Beowulf), "Beowulf doesn't run"
    r = b.state.r
    ready(r)
    r.tap("5")
    same(round(r.mhz, 4), 462.6625, "channel 5")
    assert r.stack_used() < 0x4000 - 0x1000 - 256, f"the stack used {r.stack_used()} bytes"


def Body_bootloader():
    from simulated import BOOTLOADER
    return BOOTLOADER.ljust(0x1000, b"\xff")


def ready(r):
    """Past the animation and the first questions, to a channel. Family radio and the owner's own channels are the two groups then."""
    r.tap("EXIT")
    r.hold("EXIT")


# --- the way it should go ---

def test_from_the_shop():
    """A radio from the shop: everything is copied, then replaced, and nothing is written before the copy is complete."""
    t = Table(nor=factory_chip(full=True))
    t.loader.install()
    installed(t)
    raw, = t.copies("factory-*.bin")
    wire = raw.read_bytes()
    same(len(wire), 0x1_0000, "bytes copied from the factory firmware")
    same(beowulf.unveiled(wire[:0xF000]) + wire[0xF000:] == t.before[:0x1_0000], True, "that copy")
    about, = t.copies("factory-*.json")
    assert "5RH" in json.loads(about.read_text())["texts"][1]
    whole, = t.copies("memory-chip-*.bin")
    same(without_list(whole.read_bytes())[:OURS] == without_list(t.before)[:OURS], True, "the copy of the memory chip")
    same(raw.parent, whole.parent, "one folder for one radio")
    # In this order: the copy, the board, the warning, the buttons.
    text = t.owner.text
    order = [text.index(x) for x in ("copy what can be copied", "Kept in", "What does the first line say", "factory firmware is replaced", "hold both small buttons", "is on the radio", "Done.")]
    assert order == sorted(order), text
    return f"{t.body.ms / 60_000:.1f} minutes on a real radio"


def test_the_whole_country():
    """With the real lists, 412 KB."""
    t = Table("beowulf", files=beowulf.Files())
    began = t.body.ms
    t.loader.install()
    took = t.body.ms - began
    installed(t)
    return f"{took / 60_000:.1f} minutes on a real radio, most of it for the copy"


def test_again_changes_nothing():
    t = Table()
    t.loader.install()
    t.body.run(2_000)
    t.body.log.clear()
    before = bytes(t.body.nor)
    t.again().install()
    assert "has this Beowulf already" in t.owner.text and "up to date" in t.owner.text, t.owner.text
    same(bytes(t.body.nor) == before, True, "the memory chip")
    assert not any("both" in what for what, _ in t.body.log), "it wanted flash mode"
    same(len(t.copies("*")), 3, "copies")


def test_two_radios_with_the_same_calibration():
    """Kara's two radios have the same one, byte for byte. Each gets a folder of its own, finds it again, and has its own whole copy before the lists go on."""
    one, two = Table(), Table(nor=factory_chip(used=(1, 2, 9, 4)))
    two.backups = one.backups
    same(one.before[CALIBRATION] == two.before[CALIBRATION], True, "one calibration")
    for what in ("backup", "backup", "install"):
        for t in (one, two):
            t.body.run(4_000)
            getattr(t.again(), what)()
    folders = sorted(one.backups.glob("radio-*"))
    same([f.name[14:] for f in folders], ["", "-2"], "a folder for each radio")
    for t, f in zip((one, two), folders):
        installed(t)
        same([sorted(p.name.split("-2")[0] for p in f.glob(e)) for e in ("factory-*.bin", "memory-chip-*.bin")], [["factory"] * 3, ["memory-chip"]], "the copies in it")
        same(all(beowulf.one_radio(m, t.before[MARKS]) for m in beowulf_loader.marks_in(f)), True, "they are from this radio")


def older():
    """Another Beowulf: the same one with another number on it."""
    b = beowulf.Files().program()
    now = re.search(r'^version = "(.+)"', (PROJECT / "firmware/Cargo.toml").read_text(), re.M)[1].encode()
    assert b.count(now) == 1 and len(now) == 5
    return b.replace(now, b"0.0.9")


def test_update_without_buttons():
    """From one Beowulf to the next: no buttons to hold, and what the owner set stays."""
    t = Table(older(), says=[], obeys=False)
    t.body.old = older()
    t.body.turn_on()
    t.body.run(1_500)
    r = t.body.state.r
    ready(r)
    r.tap("7")
    r.run_ms(5_000)
    kept = bytes(t.body.nor[0x14_C000:0x15_0000])
    assert kept.strip(b"\xff"), "nothing saved"
    t.loader.install()
    assert "both small buttons" not in t.owner.text, t.owner.text
    installed(t)
    same(bytes(t.body.nor[0x14_C000:0x14_C080]) == kept[:128], True, "what the owner set")


def test_update_with_buttons():
    """A bootloader that doesn't know the message for that: the owner is asked to hold the buttons."""
    t = Table(older(), says=[])
    t.body.old, t.body.deaf_at_start = older(), True
    t.body.turn_on()
    t.body.run(1_500)
    t.loader.install()
    assert "both small buttons" in t.owner.text
    installed(t)


def test_from_kestrel():
    t = Table("kestrel", says=[])
    t.loader.install()
    installed(t)
    same(any(c.read_bytes() == t.before for c in t.copies("memory-chip-*.bin")), True, "the copy of the memory chip")


# --- the owner says no, or has the wrong radio ---

def nothing_changed(t):
    t.body.run(3_000)
    same(without_list(t.body.nor) == without_list(t.before), True, "the memory chip")
    list_goes_on(t)
    same(bytes(t.body.chip.flash[0x1000:0x1000 + len(t.body.factory)]) == t.body.factory, True, "the factory firmware")
    assert isinstance(t.body.state, Factory), "the factory firmware doesn't run"


def test_what_is_on_it():
    """A few lines about the radio, and it goes on as before."""
    t = Table("beowulf")
    t.loader.check()
    chip = {0x4819: "FD6818", 0x4829: "FD6818B"}[emulated.KIND]
    for line in (f"radio chip {chip} ({emulated.KIND:#06x})", "lists      none", "languages  English", "exams      none", "Mine       22 channels"):
        assert line in t.owner.text, f"{line}: {t.owner.text}"
    t.body.run(3_000)
    same(bytes(t.body.nor[:OURS]) == t.before[:OURS], True, "the factory's part of the memory chip")
    assert isinstance(t.body.state, Beowulf), "Beowulf doesn't run"
    # The license exams, as far as the radio itself believes in them: not if the power went while the first sector was written, and not what 0.4.0 had behind the languages, where the eighth byte says so.
    pack, behind = t.files.exams(), b"BEOT\x05\0\0\x2c"
    for at, b, says in ((0x16_0000, behind, "none"), (0x1B_0000, pack, "Technician, General, Extra"), (0x1B_0000, pack[:70].ljust(4096, b"\xff"), "none")):
        t.body.nor[at:at + len(b)] = b
        t.again()
        t.loader.check()
        assert f"exams      {says}\n" in t.owner.text, f"{says}: {t.owner.text}"
    # The same radio, if it says that it has 0.4.0.
    t.body.nor[0x1B_0000:0x1B_0100] = b"\xff" * 256
    t.again()
    hello = t.loader.radio.hello

    def older_one(**how):
        h = hello(**how)
        if h:
            h.version = "0.4.0"
        return h
    t.loader.radio.hello = older_one
    t.loader.check()
    assert "Beowulf 0.4.0\n" in t.owner.text and "exams      Technician\n" in t.owner.text, t.owner.text


def starts_late(*delays):
    """Whoever begins on the computer first and turns the radio on then: Beowulf answers the factory's greeting, too, for CHIRP, but it's never taken for the factory firmware. What's copied is right, and
    under the right name."""
    said = []
    for late in delays:
        t = Table(older(), says=[], obeys=False)
        t.body.old = older()
        t.body.turn_off()
        t.body.later(late, t.body.turn_on)
        began = t.body.ms
        who = t.loader.who()
        if who == "nobody" and late > 4:
            # Too late for this time. It's asked to start again, and then it's there.
            who = t.loader.who()
        same(who, "beowulf", f"turned on after {late} s")
        said.append(f"{(t.body.ms - began) / 1000 - late:.0f}")
        if late in (0.5, 1.1, 2.0, 3.0):
            # The radio is off and on once more, and everything goes on by itself.
            t.body.turn_off()
            t.body.later(late, t.body.turn_on)
            t.loader.install()
            installed(t)
            whole, = t.copies("memory-chip-*.bin")
            same(whole.read_bytes()[CALIBRATION] == t.before[CALIBRATION], True, "the calibration in the copy")
            same(whole.parent.name, "radio-" + hashlib.sha256(t.before[CALIBRATION]).hexdigest()[:8], "the name of its folder")
            same(t.copies("factory-*"), [], "copies in the factory's language")
    return f"found {', '.join(said)} s after it was turned on"


def test_a_radio_that_starts_late_a():
    return starts_late(0.0, 0.2, 0.5, 0.8)


def test_a_radio_that_starts_late_b():
    return starts_late(1.1, 1.4, 1.7)


def test_a_radio_that_starts_late_c():
    return starts_late(2.0, 2.5, 4.0)


def test_a_radio_that_starts_late_d():
    return starts_late(3.0, 5.0, 6.0)


class Slow(Body):
    """Its first answer to a greeting takes longer than anybody waits, and comes when somebody else has just been greeted."""
    held = False

    def read(self, n, seconds):
        began, out = self.ms, super().read(n, seconds)
        if out != b"\x06" or self.held:
            return out
        self.held = True
        self.run(seconds * 1_000 - (self.ms - began))
        self.later(0.2, lambda: self.out.extend(out))
        return b""


def test_a_late_answer_is_not_kestrels():
    """Beowulf has just been turned on, and its answer to the factory's greeting comes when Kestrel has been asked. It's neither of the two."""
    t = Table(older(), says=[], obeys=False)
    t.body.old = older()
    t.body.__class__ = Slow
    t.body.turn_off()
    t.body.later(0.75, t.body.turn_on)
    same((t.loader.who(), t.body.held), ("beowulf", True), "who is there, and whether the answer was late")


def test_the_factory_firmware_that_starts_late():
    """The same with a radio from the shop."""
    for late in (0.0, 0.7, 1.5, 3.0, 5.0):
        t = Table(says=[])
        t.body.turn_off()
        t.body.later(late, t.body.turn_on)
        who = t.loader.who()
        same(t.loader.who() if who == "nobody" and late > 2 else who, "factory", f"turned on after {late} s")
        t.loader.copy_factory()
        raw, = t.copies("factory-*.bin")
        wire = raw.read_bytes()
        # It writes down at every start which channel is on.
        same(without_list(beowulf.unveiled(wire[:0xF000]) + wire[0xF000:]) == without_list(t.before[:0x1_0000]), True, "the copy")


def test_no():
    t = Table(says=[YES[0], ("Type yes", "no")])
    assert "Nothing was changed" in t.trouble(t.loader.install)
    nothing_changed(t)
    same(len(t.copies("factory-*.bin")), 1, "the copy is there anyway")


def test_the_boards_it_fits():
    for said, plain in (("5RHNRF", True), ("5rhnrf ver:v0.22", True), ("5RHNRF V0.13", True), ("5RHNRF B", False), ("5RHNRFB-YP07", False), ("5RH NRF B V0.07", False)):
        t = Table(says=[("What does the first line say", said), ("Type yes", "no")])
        assert "Nothing was changed" in t.trouble(t.loader.install), said
        same(("have Baofeng's V0.22 back" in t.owner.text, "have Baofeng's V0.07 back" in t.owner.text), (plain, not plain), said)
        nothing_changed(t)


def test_another_radio_inside():
    for said in ("5RHBK", "5RHNRFC", "5RHN", "UV-5R", ""):
        t = Table(says=[("What does the first line say", said), ("Type yes", "yes")])
        assert "Nothing was changed" in t.trouble(t.loader.install), said
        nothing_changed(t)


def test_no_calibration():
    """A radio whose calibration can't be read stays as it is."""
    m = factory_chip()
    m[CALIBRATION] = b"\xff" * 0x1000
    t = Table(nor=m)
    assert "calibration" in t.trouble(t.loader.install)
    nothing_changed(t)


def test_buttons_never_held():
    t = Table(obeys=False)
    assert "didn't come up in flash mode" in t.trouble(t.loader.install)
    nothing_changed(t)


def test_nobody_there():
    t = Table()
    t.body.turn_off()
    assert "doesn't answer" in t.trouble(t.loader.install)
    t.body.turn_on()
    t.body.run(1_500)
    nothing_changed(t)


def test_plug_not_all_the_way_in():
    t = Table()
    t.body.half_plugged = True
    assert "all the way into the radio" in t.trouble(t.loader.install)
    t.body.half_plugged = False
    nothing_changed(t)


def slips(what, share, older_one=False, seconds=3.0):
    """The plug slips half out when `share` of a part of the work is done: the computer hears only itself. If it's pushed in again after a few seconds, nobody notices. If not, the loader says so,
    and nothing it has heard itself say has become part of a copy or counts as done."""
    for back in (True, False):
        t = Table(older(), says=[]) if older_one else Table()
        if older_one:
            t.body.old = older()
            t.body.turn_on()
            t.body.run(1_500)

        def progress(name, done, plain=t.owner.progress):
            plain(name, done)
            if name.startswith(what) and done >= share and not t.cut:
                t.cut = t.body.slipped = True
                if back:
                    t.body.later(seconds, lambda: setattr(t.body, "slipped", False))
        t.cut, t.owner.progress = False, progress
        if back:
            t.loader.install()
        else:
            said = t.trouble(t.loader.install)
            assert "the plug all the way in" in said or "its firmware was being replaced" in said, said
            t.body.slipped = False
            if isinstance(t.body.state, Boot):
                t.body.turn_on(buttons=True)
            t.body.run(4_000)
            t.again()
            t.owner.says = YES + [("go on", "go on")]
            t.loader.install()
        assert t.cut, "it never came to that"
        installed(t)
        if copies := t.copies("memory-chip-*.bin"):
            same([without_list(c.read_bytes())[:OURS] == without_list(t.before)[:OURS] for c in copies], [True], "the copy of the memory chip")


def test_the_plug_slips_out_while_copying_channels():
    slips("Copying channels", 0.5, seconds=0.8)


def test_the_plug_slips_out_while_flashing():
    slips("Installing", 0.4)


def test_the_plug_slips_out_while_copying_the_chip():
    slips("Copying the memory chip", 0.3, older_one=True)


def test_the_plug_slips_out_in_the_lists():
    slips("Writing the lists", 0.5, older_one=True, seconds=1.5)


def test_flash_mode_always_asks():
    """In flash mode nobody can see which radio it is, and nothing can be copied from it. So the loader asks each time: when it has no copy, when it has just refused this very board, when its owner has just said no, and
    when its only copy is another radio's. Until 0.8.0 any copy of any radio was enough, and a board with a B could lose its factory firmware for good."""
    def asked(t, *says):
        """The owner holds both buttons and starts again. Now it has to ask, and a no leaves everything as it was."""
        t.body.turn_on(buttons=True)
        t.body.run(1_500)
        t.again()
        t.owner.says = [("go on", "no")]
        assert "Nothing was changed" in t.trouble(t.loader.install)
        assert "can't see which one it is" in t.owner.text and "turn it off and on normally" in t.owner.text, t.owner.text
        t.body.turn_on()
        t.body.run(1_500)
        nothing_changed(t)
    asked(Table())
    for board, yes in (("5RHBK", "yes"), ("5RHNRFB", "no")):
        t = Table(says=[("What does the first line say", board), ("Type yes", yes)])
        assert "Nothing was changed" in t.trouble(t.loader.install)
        assert t.copies("*"), "it has copied nothing: then this test tests nothing"
        asked(t)
    one = Table()
    one.loader.install()
    two = Table(nor=factory_chip(used=(1, 2, 9, 4)))
    two.backups = one.backups
    asked(two)


def test_the_cable_at_the_computer_comes_out_while_flashing():
    """What's left is half a firmware, and a dark screen. The loader says what helps, also when it's started once more and nobody answers."""
    t = Table()
    plain = t.owner.progress

    def progress(what, done):
        plain(what, done)
        if what.startswith("Installing") and done >= .4:
            t.body.later(.03, lambda: setattr(t.body, "unplugged", True))
    t.owner.progress = progress
    assert "hold both small buttons" in t.trouble(t.loader.install).replace("\n", " ")
    t.body.unplugged = False
    t.body.turn_off()
    t.body.turn_on()
    t.body.run(3_000)
    t.again()
    assert "hold both small buttons" in t.trouble(t.loader.install)
    t.body.turn_on(buttons=True)
    then_again(t)


def test_a_damaged_program():
    """Each of the files says itself whether it's whole. The program's checksum is in the file with the apps."""
    t, files, folder = Table(), beowulf.Files(), pathlib.Path(testrun.folder())
    for name, b in (("us.pack", SMALL.read_bytes()), ("safety.pack", AROUND.read_bytes()), ("words.pack", files.words()), ("languages.pack", files.languages()), ("exams.pack", files.exams()), ("apps.pack", files.apps())):
        (folder / name).write_bytes(b)
    good, stamp = files.image(), files.apps()[4:8]
    for at in (0x200, 0x8001, 0xE000):
        b = bytearray(good)
        b[at] ^= 0x10
        (folder / "beowulf.bin").write_bytes(b)
        assert "beowulf.bin is damaged" in t.trouble(beowulf.Files(folder).apps), hex(at)
    b = bytearray(good)
    b[good.index(stamp)] ^= 1
    (folder / "beowulf.bin").write_bytes(b)
    assert "another version" in t.trouble(beowulf.Files(folder).apps)
    (folder / "beowulf.bin").write_bytes(good)
    same(beowulf.Files(folder).apps() == files.apps(), True, "the whole ones")


# --- the power goes, or the cable ---

def cut_while(what, share, cable=False):
    """The power goes, or the cable comes out, when `share` of a part of the work is done."""
    t = Table()

    def progress(name, done, plain=t.owner.progress):
        plain(name, done)
        if name.startswith(what) and done >= share and not t.cut:
            t.cut = True
            t.body.later(0.03, (lambda: setattr(t.body, "unplugged", True)) if cable else t.body.cut_power)
    t.cut, t.owner.progress = False, progress
    said = t.trouble(t.loader.install)
    assert t.cut, "it never came to that"
    t.body.unplugged = False
    return t, said


def then_again(t):
    """Whatever has happened: the same program again, and everything is fine."""
    t.body.run(4_000)
    t.again()
    t.owner.says = YES + [("go on", "go on")]
    t.loader.install()
    installed(t)
    same([without_list(c.read_bytes())[:OURS] == without_list(t.before)[:OURS] for c in t.copies("memory-chip-*.bin")], [True], "one copy of the memory chip, as it was")


def test_power_cut_while_flashing_early():
    t, _ = cut_while("Installing", 0.05)
    t.body.run(3_000)
    assert isinstance(t.body.state, (Dead, Boot)), "half a firmware runs"
    # The owner finds the way back into flash mode by themselves.
    t.body.turn_on(buttons=True)
    then_again(t)


def test_power_cut_while_flashing_late():
    t, _ = cut_while("Installing", 0.9)
    t.body.run(3_000)
    # If it gets far enough to be one, it's dead. If something is missing right at its start, the processor ends in the bootloader's handler for faults, and stays there.
    assert isinstance(t.body.state, (Dead, Boot)), "half a firmware runs"
    t.body.turn_on(buttons=True)
    then_again(t)


def lists_cut(share, cable=False):
    """In the middle of the lists: the radio starts, says it has none, and works. Then again."""
    t, _ = cut_while("Writing the lists", share, cable)
    t.body.run(6_000)
    assert isinstance(t.body.state, Beowulf), "the radio doesn't start"
    r = t.body.state.r
    ready(r)
    r.tap("9")
    same(round(r.mhz, 4), 467.5875, "it's on channel 9")
    head = bytes(t.body.nor[0x1_0000:0x1_0040])
    whole = bytes(t.body.nor[0x1_0000:0x1_0000 + len(t.files.lists())]) == t.files.lists()
    assert whole or head[:5] != b"BEOL\x03", "half of the lists look like whole ones"
    then_again(t)


def test_power_cut_at_the_first_list():
    lists_cut(0.01)


def test_power_cut_in_the_lists():
    lists_cut(0.5)


def test_power_cut_at_the_last_list():
    lists_cut(0.9)


def test_cable_out_in_the_lists():
    lists_cut(0.4, cable=True)


def test_cable_out_while_copying():
    t, _ = cut_while("Copying channels", 0.5, cable=True)
    nothing_changed(t)
    then_again(t)


def test_a_bad_cable():
    """One byte in 6,000 arrives wrong, one in 10,000 not at all."""
    t = Table("beowulf", says=[])
    rnd = random.Random(3)

    def damage(b):
        out = bytearray()
        for x in b:
            r = rnd.random()
            if r < 1 / 10_000:
                continue
            out.append(x ^ 1 << rnd.randrange(8) if r < 1 / 10_000 + 1 / 6_000 else x)
        return bytes(out)
    t.body.damage = damage
    t.loader.install()
    t.body.damage = None
    installed(t)
    whole, = t.copies("memory-chip-*.bin")
    same(whole.read_bytes()[:OURS] == t.before[:OURS], True, "the copy of the memory chip")


def test_a_bad_cable_while_flashing():
    """One byte in 3,000 is wrong, one in 6,000 is missing, in both directions: every third block has to be sent again, and some were taken although their answer
    got lost."""
    t = Table()
    rnd = random.Random(5)
    counts = {"hurt": 0}

    def damage(b):
        if not isinstance(t.body.state, Boot):
            return b
        out = bytearray()
        for x in b:
            r = rnd.random()
            if r < 1 / 6_000:
                counts["hurt"] += 1
                continue
            counts["hurt"] += r < 1 / 2_000
            out.append(x ^ 1 << rnd.randrange(8) if r < 1 / 2_000 else x)
        return bytes(out)
    t.body.damage = damage
    t.loader.install()
    t.body.damage = None
    installed(t)
    assert counts["hurt"] > 10, counts
    return f"{counts['hurt']} disturbed bytes"


# --- back to the factory firmware ---

def with_beowulf(with_b=False):
    """A radio from the shop that has had Beowulf since yesterday. From here on the stand-in for the factory firmware runs when Baofeng's file is on it, both parts: the one that's for its board."""
    t = Table()
    if with_b:
        t.body.around["chip"] = WITH_B
    t.loader.install()
    t.body.run(3_000)
    t.body.factory, t.data = factory_program(V13 if with_b else V14)
    starts, block = t.body.start_program, lambda: bytes(t.body.chip.info)[at32emu.EXT - at32emu.INFO:][:len(t.data)]

    def start_program():
        # The firmware calls something in its block of data right away. Without that it gets nowhere.
        if bytes(t.body.chip.flash[0x1000:]).startswith(t.body.factory) and block() != t.data:
            t.body.state = Dead(t.body)
        else:
            starts()
    t.body.start_program = start_program
    t.again()
    t.owner.says = [("Type yes", "yes"), ("type the first line", "5RHNRF B" if with_b else "5RHNRF")]
    return t


def baofengs(t):
    """The firmware for each board as a file, and the letters, the picture and the voice as they were in this radio."""
    return *((RE / f"factory_firmware/{v}.BF").read_bytes() for v in (V14, V13)), t.before[0x1_0000:0x9_0000], t.before[0xC_0000:0x14_C000]


def stocked(t):
    """Baofeng's firmware runs, with its block of data, and in the memory chip everything is as it came from the shop, but for the part where only Beowulf looks."""
    t.body.run(3_000)
    flash, block, at = bytes(t.body.chip.flash), bytes(t.body.chip.info), at32emu.EXT - at32emu.INFO
    assert isinstance(t.body.state, Factory), "the factory firmware doesn't run"
    same(flash[0x1000:0x1000 + len(t.body.factory)] == t.body.factory, True, "the firmware, to the last byte")
    same(block[at:at + 0x1000] == t.data.ljust(0x1000, b"\xff"), True, "its block of data")
    same(flash[:0x1000] == Body_bootloader(), True, "the bootloader, untouched")
    same(without_list(t.body.nor)[:OURS] == without_list(t.before)[:OURS], True, "channels, settings, calibration, letters and voices")
    list_goes_on(t)


def test_stock():
    """And then Beowulf once more, because one may change one's mind."""
    t = with_beowulf()
    began = t.body.ms
    t.loader.stock(*baofengs(t))
    took = t.body.ms - began
    assert "Your channels stay" in t.owner.text and "both small buttons" not in t.owner.text and "is back, and it runs" in t.owner.text, t.owner.text
    stocked(t)
    t.again().install()
    installed(t)
    return f"{took / 60_000:.1f} minutes on a real radio"


def test_stock_with_a_b():
    """The board with the other radio chip gets the other firmware, and nobody has to say which one it is."""
    t = with_beowulf(with_b=True)
    t.loader.stock(*baofengs(t))
    assert "Baofeng's V0.07 goes on the radio now" in t.owner.text and "V0.22" not in t.owner.text, t.owner.text
    stocked(t)


def stock_cut(what, share, cable=False, buttons=False, with_b=False):
    """The power goes, or the cable comes out, in the middle of the way back. Then the same once more."""
    t = with_beowulf(with_b)

    def progress(name, done, plain=t.owner.progress):
        plain(name, done)
        if name.startswith(what) and done >= share and not t.cut:
            t.cut = True
            t.body.later(0.03, (lambda: setattr(t.body, "unplugged", True)) if cable else t.body.cut_power)
    t.cut, t.owner.progress = False, progress
    t.trouble(lambda: t.loader.stock(*baofengs(t)))
    assert t.cut, "it never came to that"
    t.body.unplugged = False
    t.body.run(6_000)
    if buttons:
        assert isinstance(t.body.state, (Dead, Boot)), "half a firmware runs"
        t.body.turn_on(buttons=True)
        t.body.run(1_500)
    else:
        assert isinstance(t.body.state, Beowulf), "Beowulf doesn't run"
        assert bytes(t.body.nor[0x1_0000:0x1_0004]) != b"BEOL", "half of the lists look like whole ones"
        assert "voice" not in what or bytes(t.body.nor[0xC_0000:0xC_0004]) != b"BEOP", "half of police and fire look like all of them"
    t.again()
    t.owner.says = [("Type yes", "yes"), ("type the first line", "5rhnrfb-yp07" if with_b else "5RHNRF V0.22")]
    t.loader.stock(*baofengs(t))
    stocked(t)


def test_stock_and_the_power_goes_in_the_letters():
    stock_cut("Putting the factory's letters", 0.4)


def test_stock_and_the_cable_comes_out_in_the_letters():
    stock_cut("Putting the factory's letters", 0.7, cable=True)


def test_stock_and_the_power_goes_in_the_voice():
    stock_cut("Putting the factory's voice", 0.5)


def test_stock_and_the_power_goes_while_flashing():
    stock_cut("Installing the factory", 0.3, buttons=True)


def test_stock_with_a_b_and_the_power_goes_while_flashing():
    stock_cut("Installing the factory", 0.6, buttons=True, with_b=True)


def test_stock_and_the_power_goes_in_the_block_of_data():
    main, data = map(len, beowulf.regions((RE / f"factory_firmware/{V14}.BF").read_bytes()))
    stock_cut("Installing the factory", (main + 1024) / (main + data), buttons=True)


def beowulf_stays(t, why, says=()):
    """It refuses, or the owner does, and the radio goes on as before."""
    before = bytes(t.body.nor)
    t.again()
    t.owner.says = list(says)
    said = t.trouble(lambda: t.loader.stock(*t.give))
    assert why in said and "Nothing was changed" in said, said
    t.body.run(6_000)
    same(bytes(t.body.nor)[:OURS] == before[:OURS], True, "the memory chip")
    assert isinstance(t.body.state, Beowulf), "Beowulf doesn't run"


def test_stock_only_where_it_fits():
    """Not on a radio chip that nobody knows, not with a damaged file, not over itself, and not without a yes."""
    t = Table("beowulf", says=[])
    t.body.around["chip"], t.give = 0x4810, baofengs(t)
    t.body.turn_on()
    # Ten quiet seconds, and the radio chip sleeps most of the time.
    t.body.run(16_000)
    beowulf_stays(t, "0x4810")
    t = Table("beowulf", says=[])
    file, with_b, letters, voices = t.give = baofengs(t)
    beowulf_stays(t, "Nothing was changed", [("Type yes", "no")])
    for give in ((file[:-1], with_b, letters, voices), (b"", with_b, letters, voices), (file[16:], with_b, letters, voices), (file, with_b[:-1], letters, voices), (file, b"", letters, voices), (file, with_b, b"", voices), (file, with_b, bytes(0xC_0000), voices),
                 (file, with_b, letters, b""), (file, with_b, letters, voices[:-1])):
        t.give, sent = give, t.body.sent
        beowulf_stays(t, "Nothing was changed")
        same(t.body.sent, sent, "bytes sent to the radio")
    t = Table(says=[])
    assert "already" in t.trouble(lambda: t.loader.stock(file, with_b, letters, voices))
    nothing_changed(t)
    # In flash mode it can't see which board it is. Whoever doesn't say it gets neither of the two.
    for said in ("no", "", "go on", "5RHBK", "NRFB"):
        t.body.turn_on(buttons=True)
        t.body.run(1_500)
        t.again()
        t.owner.says = [("type the first line", said)]
        assert "Nothing was changed" in t.trouble(lambda: t.loader.stock(file, with_b, letters, voices)), said
    t.body.turn_on()
    t.body.run(1_500)
    nothing_changed(t)


def refuses_there(body):
    """From now on the radio behaves like one with a Beowulf until 0.8.1 and refuses whoever writes where the factory has its picture and its voice: what's meant for there asks for the calibration's place instead, which every version refuses."""
    def turned(data):
        if data[:2] == b"\xa6W" and 0xC_0000 <= int.from_bytes(data[2:4], "big") * 64 < 0x14_C000:
            data = data[:2] + (0xF000 // 64).to_bytes(2, "big") + data[4:-2]
            data += binascii.crc_hqx(data[1:], 0xFFFF).to_bytes(2, "big")
        return data
    body.damage = turned


def test_stock_from_an_older_beowulf():
    """Until 0.8.1 no Beowulf let anybody write where the factory has its picture and its voice, and none had to: nobody else did. Then the way back is the same as ever. But if a newer one has put its lists there,
    and an older one is on the radio again, it says what to do, before anything changes."""
    t = with_beowulf()
    t.give = baofengs(t)
    refuses_there(t.body)
    t.owner.says = [("Type yes", "yes")]
    said = t.trouble(lambda: t.loader.stock(*t.give))
    assert "bring it up to date first" in said and "Nothing was changed" in said, said
    t.body.run(6_000)
    installed(t)
    t.body.nor[0xC_0000:0x14_C000] = t.give[-1]
    t.again()
    t.owner.says = [("Type yes", "yes")]
    t.loader.stock(*t.give)
    stocked(t)


def test_what_the_radio_takes():
    """The question whether it may be written somewhere changes nothing."""
    t = with_beowulf()
    t.loader.need_beowulf()
    before = bytes(t.body.nor)
    same([t.loader.radio.takes(at) for at in (0, 0x9000, 0xF000, 0x1_0040, 0xB_0000, 0xC_0040, 0x14_BFC0, 0x14_C040, 0x15_0000, 0x1A_0000)], [True, False, False, True, True, True, True, False, False, False], "where")
    t.loader.radio.restart()
    t.body.run(3_000)
    same(without_list(t.body.nor)[:OURS] == without_list(before)[:OURS], True, "the memory chip")


def test_put_back_from_the_internet():
    """Baofeng's four files are kept once they're here, and one that isn't what it should be is refused."""
    import io
    import urllib.request
    # A computer where this program has never run has no folder for copies yet.
    keep, asked, right = pathlib.Path(testrun.folder()) / "beowulf-backup", [], {name: name.encode() * 9 for name, _ in beowulf.STOCK_FILES.values()}
    plain, sums = urllib.request.urlopen, dict(beowulf.STOCK_FILES)
    urllib.request.urlopen = lambda url, timeout: asked.append(url) or io.BytesIO(right[url.rsplit("/", 1)[1]])
    beowulf.STOCK_FILES.update({k: (name, beowulf.hashlib.sha256(right[name]).hexdigest()) for k, (name, _) in sums.items()})
    try:
        for n in (4, 4):
            same(beowulf.Files().stock(keep, print), list(right.values()), "the files")
            same((len(asked), all(u.startswith("https://") for u in asked)), (n, True), "how often it asked")
        next(keep.iterdir()).write_bytes(b"something else")
        try:
            beowulf.Files().stock(keep, print)
            raise AssertionError("it took a damaged file")
        except beowulf.Trouble as e:
            assert "isn't what it should be" in str(e)
    finally:
        urllib.request.urlopen = plain
        beowulf.STOCK_FILES.update(sums)


# --- channels ---

CSV = """Location,Name,Frequency,Duplex,Offset,Tone,rToneFreq,cToneFreq,DtcsCode,DtcsPolarity,Mode,TStep,Skip,Comment,URCALL,RPT1CALL,RPT2CALL,DVCODE
1,WM9W,146.760000,-,0.600000,Tone,107.2,107.2,023,NN,FM,5.00,,Chicago,,,,
2,W9SAR,442.725000,+,5.000000,TSQL,114.8,114.8,023,NN,FM,5.00,S,,,,,
3,Digital,443.000000,+,5.000000,,88.5,88.5,023,NN,DV,5.00,,,,,,
4,Too low,29.620000,-,0.100000,,88.5,88.5,023,NN,FM,5.00,,,,,,
"""


def test_channels_of_a_file():
    t = Table("beowulf", says=[])
    f = t.backups / "mine.csv"
    f.write_text(CSV)
    t.loader.add_channels(f)
    assert "2 channels added" in t.owner.text and "Digital" in t.owner.text and "Too low" in t.owner.text, t.owner.text
    nor = bytes(t.body.nor)
    same(nor[:22 * 32] == t.before[:22 * 32] and nor[24 * 32:OURS] == t.before[24 * 32:OURS], True, "everything else on the chip")
    t.body.run(1_500)
    r = t.body.state.r
    ready(r)
    r.tap("BAND", "9", "2", "3")
    r.run_ms(1_500)
    same(round(r.mhz, 3), 146.76, "Mine 23 is the first of them")
    # Again: they're there already. And back into a file.
    t.again().add_channels(f)
    assert "0 channels added to Mine, 2 were there already" in t.owner.text, t.owner.text
    t.body.run(1_500)
    t.again().save_channels(t.backups / "out.csv")
    lines = (t.backups / "out.csv").read_text().splitlines()
    same((len(lines), lines[23].split(",")[:7]), (25, ["23", "WM9W", "146.760000", "-", "0.600000", "Tone", "107.2"]), "the file")
    # The tables from before are kept.
    same(len(t.copies("channels-*.csv")), 1, "copies of the channels as they were")


def test_channels_of_strange_files():
    """What a line of a file says is what the radio gets, or it's left out with a reason that's true. Nothing is made up."""
    f = pathlib.Path(testrun.folder()) / "x.csv"
    row = lambda **k: beowulf.to_row(1, beowulf.from_row({"Name": "X", "Frequency": "146.94", **k}))

    def refused(**k):
        try:
            row(**k)
        except ValueError as e:
            return str(e)
        raise AssertionError(f"{k} is taken")
    # Tones. The columns that say nothing aren't asked, and if the one that matters is empty, there's no guess.
    same([row(Tone="TSQL", rToneFreq="100.0")[k] for k in ("Tone", "rToneFreq", "cToneFreq")], ["TSQL", "100.0", "100.0"], "only one of the two columns")
    same([row(Tone="TSQL", rToneFreq="88.5", cToneFreq="123.0")[k] for k in ("Tone", "cToneFreq")], ["TSQL", "123.0"], "both columns")
    same([row(Tone="DTCS", DtcsCode="023", RxDtcsCode="754")[k] for k in ("Tone", "DtcsCode", "RxDtcsCode")], ["DTCS", "023", "023"], "a digital code")
    same([row(Tone="Cross", CrossMode="DTCS->Tone", DtcsCode="754", DtcsPolarity="RN", cToneFreq="67")[k] for k in ("Tone", "CrossMode", "DtcsCode", "DtcsPolarity", "cToneFreq")],
         ["Cross", "DTCS->Tone", "754", "RN", "67.0"], "one of each")
    same(row(rToneFreq="nonsense", DtcsCode="?")["Tone"], "", "no tone, whatever stands in the columns for one")
    for k, why in (({"Tone": "Tone"}, "rToneFreq is empty"), ({"Tone": "TSQL"}, "cToneFreq is empty"), ({"Tone": "DTCS"}, "DtcsCode is empty"), ({"Tone": "TSQL-R", "cToneFreq": "100"}, "TSQL-R"),
                   ({"Tone": "Cross", "CrossMode": "TSQL->Tone", "rToneFreq": "100"}, "TSQL->Tone"), ({"Tone": "Tone", "rToneFreq": "1"}, "isn't a tone"), ({"Tone": "DTCS", "DtcsCode": "24"}, "no radio has the digital code 24"),
                   ({"Tone": "Tone", "rToneFreq": "loud"}, "isn't a number"), ({"Frequency": ""}, "a number is missing"), ({"Frequency": "770"}, "out of this radio's range"), ({"Frequency": "860", "Duplex": "-", "Offset": "5"}, "out of this radio's range"),
                   ({"Frequency": "53.01", "Duplex": "-", "Offset": "0.5"}, "out of this radio's range"),
                   # Kilohertz where megahertz belong.
                   ({"Frequency": "442.1", "Duplex": "+", "Offset": "5000"}, "in megahertz"), ({"Frequency": "147.06", "Duplex": "+", "Offset": "600"}, "in megahertz"),
                   ({"Duplex": "-", "Offset": "600"}, "in megahertz"), ({"Duplex": "split", "Offset": "1446.1"}, "in megahertz")):
        assert why in refused(**k), (k, refused(**k))
    # What the radio keeps in Mine by itself comes back: CB, an FM station, and whatever else it can hear.
    for mhz in ("27.185", "90.3", "146.52", "190", "281", "462.5625"):
        same(float(row(Frequency=mhz)["Frequency"]), float(mhz), "a frequency")
    # The same three channels, however the file was saved.
    text = "Location,Name,Frequency,Duplex,Offset,Tone,rToneFreq,Power\r\n1,Zoë,146.94,-,0.6,Tone,103.5,5.0W\r\n2,Two,446.0,,,,,1.0W\r\n3,\"Three, too\",155.16,,,,,\r\n"
    semicolons = text.replace('"Three, too"', "Three. too").replace(",", ";").replace(".", ",").replace("Three, too", '"Three, too"')
    want = None
    for what, raw in (("UTF-8", text.encode()), ("with a mark", text.encode("utf-8-sig")), ("UTF-16", text.encode("utf-16")), ("as Windows has it", text.encode("cp1252")), ("Unix", text.replace("\r", "").encode()),
                      ("remarks on top", b"# Made by CHIRP\r\n#\r\n\r\n" + text.encode()), ("tabs", text.replace("Three, too", "Three; too").replace(",", "\t").replace(";", ",").encode()),
                      ("semicolons", semicolons.encode())):
        f.write_bytes(raw)
        good, bad = beowulf.read_file(f)
        want = want or good
        same((good, bad), (want, []), what)
    same([beowulf.to_row(1, b)["Name"] for b in want], ["Zo?", "Two", "Three, too"], "their names")


def test_channels_that_are_there_already():
    """The same channel with other letters to fill up its record is still the same. What the owner has set differently since then stays, and the loader says so."""
    t = Table("beowulf", says=[])
    rows = [{"Name": f"No. {i}", "Frequency": f"{146.1 + i / 50:.2f}", "Power": "8.0W", "Mode": "FM"} for i in range(4)]
    records = [beowulf.from_row(r) for r in rows]
    # Filled up with zeros or a space, without a tone in the other way there is to write that, and never to talk on.
    records[0] = records[0].replace(b"\xff", b"\0").replace(b"\0\0\0\0", b"\xff" * 4, 0)
    records[0] = beowulf.from_row(rows[0])[:20] + b"No. 0".ljust(12, b"\0")
    records[1] = beowulf.from_row(rows[1])[:20] + b"No. 1 ".ljust(12, b"\xff")
    records[2] = beowulf.from_row(rows[2])[:8] + b"\xff" * 4 + beowulf.from_row(rows[2])[12:]
    records[3] = beowulf.from_row(rows[3])[:15] + bytes([beowulf.from_row(rows[3])[15] | 0x80]) + beowulf.from_row(rows[3])[16:]
    rows[3]["Duplex"] = "off"
    t.body.nor[100 * 32:104 * 32] = b"".join(records)
    before, f = bytes(t.body.nor), t.backups / "again.csv"
    f.write_text(beowulf.table([dict(beowulf.to_row(1, beowulf.from_row(r))) for r in rows]))
    t.loader.add_channels(f)
    assert "0 channels added to Mine, 4 were there already.\n" in t.owner.text + "\n" and "stay" not in t.owner.text, t.owner.text
    rows[1]["Power"], rows[2]["Mode"] = "1.0W", "NFM"
    f.write_text(beowulf.table([dict(beowulf.to_row(1, beowulf.from_row(r))) for r in rows]))
    t.body.run(1_500)
    t.again().add_channels(f)
    assert "4 were there already" in t.owner.text and "2 of those" in t.owner.text, t.owner.text
    same(bytes(t.body.nor[:0x1_0000]) == before[:0x1_0000], True, "the channels, and everything else of the factory's")


def test_channels_into_a_file_that_is_there():
    t = Table("beowulf", says=[])
    f = t.backups / "repeaters.csv"
    f.write_text(CSV)
    sent = t.body.sent
    assert "already" in t.trouble(lambda: t.loader.save_channels(f))
    same((f.read_text() == CSV, t.body.sent), (True, sent), "the file, and nothing sent")


def test_channels_with_an_empty_battery():
    t = Table("beowulf", says=[("Type yes", "yes")])
    f = t.backups / "mine.csv"
    f.write_text(CSV)
    plain = beowulf.Hello.__init__

    def empty(self, b):
        plain(self, b)
        self.battery = 0
    beowulf.Hello.__init__ = empty
    assert "battery" in t.trouble(lambda: t.loader.add_channels(f))
    same(bytes(t.body.nor[:0x1_0000]) == t.before[:0x1_0000], True, "the channels, and everything else of the factory's")


def test_a_picture_of_the_screen():
    """Dot for dot what's on the display, on one screen after the other, while the radio goes on working. And what its chips say."""
    t = Table("beowulf", says=[])
    b = t.body
    ready(b.state.r)
    radio = t.loader.radio
    assert t.loader.who() == "beowulf"
    sizes = []
    for keys in ([], ["5"], ["MENU"], ["DOWN", "MENU"], ["EXIT", "BAND"], ["EXIT", "SIDE1"], ["EXIT", "BAND", "2"], ["#"]):
        for k in keys:
            radio.key(k)
            b.run(150)
        b.run(300)
        # Nothing on the air: the meter stands still.
        began = b.ms
        dots = radio.picture()
        sizes.append(b.ms - began)
        b.run(100)
        same(dots == b.state.r.lcd.fb, True, f"the picture after {keys}")
    assert not b.state.r.sent
    registers, battery = radio.gauges()
    same((registers[0], registers[0x38] | registers[0x39] << 16, battery), (emulated.KIND, round(b.state.r.mhz * 1e5), 2600), "chip, frequency and battery")
    # Seen through the program.
    t.again().screen(t.backups / "screen.png")
    same((t.backups / "screen.png").read_bytes()[:8], b"\x89PNG\r\n\x1a\n", "a picture file")
    return f"{min(sizes) / 1000:.1f} to {max(sizes) / 1000:.1f} s for one"


def test_only_copying():
    """Whatever is on the radio: it gives away what it can, and nothing changes."""
    for program, pattern, n in (("factory", "factory-*.bin", 0x1_0000), ("kestrel", "memory-chip-*.bin", 0x20_0000)):
        t = Table(program, says=[])
        t.loader.backup()
        nothing_changed(t)
        copy, = t.copies(pattern)
        b = copy.read_bytes()
        same((len(b), b[CALIBRATION] == t.before[CALIBRATION]), (n, True), "the copy")
    t.body.turn_on(buttons=True)
    t.body.run(1_500)
    assert "Turn it off and on normally" in t.trouble(t.loader.backup)


def test_the_first_greeting_gets_lost():
    """Noise on the wire just before, or a radio that's still starting: the loader asks again."""
    for noise in (b"PR", b"xxPROGRAMB"):
        t = Table(says=[])
        t.body.state.hear(noise)
        same(t.loader.who(), "factory", f"after {noise}")
        t.loader.copy_factory()
        nothing_changed(t)


def real_factory(version):
    """The same with Baofeng's own code on the other end: it's recognized, and what it hands out is what's in its memory chip."""
    from stock import Stock
    r = Stock(version, factory_chip())
    r.power_cycle()
    r.run(3_000)
    loader = beowulf.Loader(r, None, None, testrun.folder())
    same(loader.who(), "factory", "who is there")
    r.speed = r.ANSWERING
    # `who` has asked it the first of its three questions. The page's own loader keeps its end to itself, so it goes on from here.
    f = beowulf.Factory(r)
    f.open()
    same([len(a) for a in f.about], [15, 1], "how much more it says about itself")
    for at in [*range(0, 0x8000, 0xA00), 0xC000, 0xD000, *range(0xF000, 0x1_0000, 0x100)]:
        wire, chip = f.read(at), bytes(r.nor.mem[at:at + 64])
        same(wire if at >= 0xF000 else beowulf.unveiled(wire), chip, f"{at:#x}")
    assert not r.faults, r.faults


def test_real_factory_firmware_nrf_v013():
    real_factory("5RH_NRF_V0.13_231121")


def test_real_factory_firmware_bk_v014():
    real_factory("5RH_BK_V0.14_231123")


class Worn(Body):
    """When its firmware starts for the second time, a bit in the memory chip has turned over, and the radio chip doesn't take one of its settings."""
    starts = 0

    def start_program(self):
        super().start_program()
        self.starts += 1
        if self.starts == 2:
            self.nor[20] ^= 1
            chip = self.state.r.rf
            plain = chip.read
            chip.read = lambda a: 0x1234 if a == 0x43 else plain(a)


def beside_its_twin(body, steps):
    import beside
    body.run(1_500)
    beside.FIRST, beside.WALK = steps, [("family 1", "EXIT! BAND 1 1", 1.8, "chip"), ("own channels", "EXIT! BAND 9", 0.7)]
    return beside.beside(body, testrun.folder(), person=Owner(body))


def test_beside_knows_a_record():
    """beside.py looks at two things in what the radio has written down: they're where the firmware puts them."""
    import beside
    sys.path.insert(0, str(PROJECT / "firmware" / "emu"))
    from test_firmware import remember

    def record(**k):
        return beside.newest(bytes(remember(bytearray(b"\xff" * 0x20_0000), **k)))
    a, b = record(set_up=0), record(set_up=1)
    same([i for i in range(120) if a[i] != b[i]], [beside.SET_UP], "where it says that the first questions are answered")
    same((bytes(a[i] for i in beside.AREAS), a[beside.AREAS.start - 1] != 0xFF, a[beside.AREAS.stop] != 0xFF), (b"\xff" * 20, True, True), "what the weather channels are like")


def test_beside_its_twin():
    """beside.py on a radio that's fine, somewhere else: a tired battery, and somebody talks now and then."""
    import beside
    nor = factory_chip()
    nor[0x1_0000:0x1_0000 + len(SMALL.read_bytes())] = SMALL.read_bytes()
    air = [emulated.Voice(462_562_500, -80, every=9, lasts=5), emulated.Voice(405_000_000, -90)]
    same(beside_its_twin(Body("beowulf", nor=with_apps(nor), battery_adc=2400, on_air=air), beside.FIRST[1:]), [], "differences")


def test_every_app_without_its_words():
    """A radio has its apps, but the words for them never came, or an update has just broken off. What it shows then is nonsense, and stays on the screen: a picture of every app arrives over the cable, whole."""
    nor = factory_chip()
    nor[0x1_0000:0x1_0000 + len(SMALL.read_bytes())] = SMALL.read_bytes()
    port = Body("beowulf", nor=with_apps(nor))
    port.run(1_500)
    radio = beowulf.Beowulf(port)
    assert radio.hello(times=20)

    def press(*keys):
        for k in keys:
            radio.key(k.rstrip("!"), held=k.endswith("!"))
            port.wait(0.2)
    lost, apps = [], re.findall(r"^(\w+) [0-9A-F]{6}$", (PROJECT / "firmware/core/src/ui/icons.txt").read_text(), re.M)
    press("EXIT!")
    for n, app in enumerate(apps):
        press("EXIT!", "VFO", *["DOWN"] * n, "MENU")
        port.wait(0.5)
        if radio.picture() is None:
            lost.append(app)
    same((len(apps), lost), (16, []), "apps, and those whose picture doesn't arrive")


def test_beside_its_twin_and_not_fine():
    found = beside_its_twin(Worn("beowulf"), [])
    same([f.split(":")[0] for f in found], ["family 1", "own channels", "sectors that nobody may write have changed"], "\n".join(found))
    assert "register 43 is 1234" in found[0] and "dots differ" in found[1] and "[0]" in found[2], found


def test_put_back():
    """Everything back to how it was before the lists."""
    t = Table("beowulf", says=[("Type yes", "yes")])
    t.loader.install()
    f = t.backups / "mine.csv"
    f.write_text(CSV)
    t.body.run(1_500)
    t.again().add_channels(f)
    t.body.run(1_500)
    whole, = t.copies("memory-chip-*.bin")
    t.again().save_channels(t.backups / "today.csv")
    t.body.run(1_500)
    t.again().restore(whole)
    t.body.run(1_500)
    same(bytes(t.body.nor[:0x14_C000]) == t.before[:0x14_C000], True, "the memory chip")
    # The words of the apps and the settings are gone. So the radio says that it has none, and doesn't show rubbish in their place.
    r = t.body.state.r
    ready(r)
    r.hold("MENU")
    r.run_ms(500)
    lines = [r.snap()[y * 160 + 30:y * 160 + 130] for y in range(20, 60)]
    assert r.fetched() is None and max(sum(d > 0x8000 for d in line) for line in lines) < 60, "blocks in place of words"
    # The channels of today aren't lost: they're in a file, and the loader says where.
    kept = [c for c in t.copies("channels-*.csv") if c.read_bytes() == (t.backups / "today.csv").read_bytes()]
    assert len(kept) == 1 and str(kept[0]) in t.owner.text, t.owner.text
    # Another radio's copy is refused.
    other = bytearray(t.before)
    other[0xF000] ^= 1
    (t.backups / "other.bin").write_bytes(other)
    t.again()
    assert "from another radio" in t.trouble(lambda: t.loader.restore(t.backups / "other.bin"))


def test_put_back_from_a_radio_with_the_same_calibration():
    """It looks like the other radio's copy, so the loader asks, and without a clear answer nothing is changed."""
    for answer, goes in (("yes", False), ("sure", True)):
        t = Table("beowulf", says=[("looks like another radio's", answer), ("Type yes", "yes")])
        (t.backups / "other.bin").write_bytes(factory_chip(used=(1, 2, 9, 4)))
        if goes:
            t.loader.restore(t.backups / "other.bin")
            assert "Done." in t.owner.text, t.owner.text
        else:
            assert "Nothing was changed" in t.trouble(lambda: t.loader.restore(t.backups / "other.bin"))
        t.body.run(1_500)
        same(bytes(t.body.nor[MARKS]) == t.before[MARKS], True, "its own list and calibration")


# --- other programs ---

def test_speaks_like_the_factory():
    """What CHIRP says to a Baofeng 5RM, word by word, without needing CHIRP: the greetings, reading channels under the factory's veil, and writing one. The rest of the memory stays."""
    t = Table("beowulf", says=[])

    def ask(words, n):
        t.body.write(words)
        return bytes(t.body.read(n, 1.0))

    def veil(b):
        return bytes(x ^ k if k != 32 and x not in (0, 255, k, k ^ 255) else x for x, k in zip(b, b"CO 7" * 256))
    same((ask(b"PROGRAMBFNORMALU", 1), ask(b"F", 16), ask(b"M", 15)), (b"\x06", b"Beowulf         ", b"Beowulf        "), "the greetings")
    same(ask(b"SEND!" + bytes.fromhex("050d010101041108050d0d01110f091209100400"), 1), b"\x06", "which veil")
    for at in range(0, 0x400, 0x40):
        b = ask(struct.pack(">cHB", b"R", at, 0x40), 0x44)
        same((b[:4], veil(b[4:])), (struct.pack(">cHB", b"R", at, 0x40), t.before[at:at + 0x40]), f"what's at {at:#x}")
    new = t.before[:32] + t.before[96:128]
    same(ask(struct.pack(">cHB", b"W", 0x40, 0x40) + veil(new), 1), b"\x06", "a channel written")
    t.body.run(6_000)
    assert isinstance(t.body.state, Beowulf), "the radio doesn't start again"
    nor = bytes(t.body.nor)
    same((nor[0x40:0x80] == new, {i // 32 for i in range(OURS) if nor[i] != t.before[i]} <= {2, 3}), (True, True), "what has changed")
    return "greetings, 1 KB read, one piece written"


def test_chirp():
    """CHIRP's own driver reads the radio, changes channels and writes them, as if it were any Baofeng 5RM."""
    if not os.environ.get("CHIRP"):
        return "skipped: CHIRP isn't set"
    sys.path.insert(0, os.environ["CHIRP"])
    import builtins
    builtins._ = str
    from chirp.drivers import baofeng_uv17Pro as driver
    t = Table("beowulf", says=[])

    class Pipe:
        timeout = 0.25

        def write(self, b):
            t.body.write(b)

        def read(self, n):
            return t.body.read(n, self.timeout)

        def reset_input_buffer(self):
            t.body.clear()

        def log(self, _):
            pass
    r = driver.BF5RM(Pipe())
    r.status_fn = lambda s: None
    r.sync_in()
    same([r.get_memory(n).name for n in (1, 22)], ["CH-001", "CH-022"], "channels CHIRP sees")
    m = r.get_memory(1)
    m.number, m.name, m.freq, m.duplex, m.offset, m.tmode, m.rtone = 200, "FROM CHIRP", 146_910_000, "-", 600_000, "Tone", 77.0
    r.set_memory(m)
    r.erase_memory(3)
    t.body.run(5_000)  # the radio has restarted
    assert isinstance(t.body.state, Beowulf)
    r.sync_out()
    t.body.run(5_000)
    nor = bytes(t.body.nor)
    changed = {i // 32 + 1 for i in range(OURS) if nor[i] != t.before[i]}
    same(changed, {3, 200}, "channels that changed, and nothing else on the chip")
    s = t.body.state.r
    ready(s)
    s.tap("BAND", "9", "2", "0", "0")
    s.run_ms(1_500)
    same(round(s.mhz, 3), 146.91, "the new channel")


def test_through_a_real_port():
    """The program as it's started from the command line, through a serial port of the operating system. Real time, so only a short talk."""
    import pty
    import select
    import threading
    import tty
    t = Table("beowulf", says=[])
    ours, theirs = pty.openpty()
    tty.setraw(ours)
    name, over = os.ttyname(theirs), False

    def cable():
        began, start = time.monotonic(), t.body.ms
        while not over:
            if select.select([ours], [], [], 0)[0]:
                t.body.write(os.read(ours, 4096))
            t.body.run(2)
            if t.body.out:
                os.write(ours, bytes(t.body.out))
                t.body.out.clear()
            ahead = (t.body.ms - start) / 1000 - (time.monotonic() - began)
            if ahead > 0:
                time.sleep(ahead)
    th = threading.Thread(target=cable)
    th.start()
    try:
        p = subprocess.run([sys.executable, str(PROJECT / "loader/beowulf.py"), "check", "--port", name], capture_output=True, text=True, timeout=60)
    finally:
        over = True
        th.join()
    assert p.returncode == 0 and "Beowulf 0." in p.stdout and "22 channels" in p.stdout, p.stdout + p.stderr


def test_words_instead_of_a_traceback():
    """A cable that's pulled out, and a file that isn't there."""
    import contextlib
    import io
    import pty
    import tty
    ours, theirs = pty.openpty()
    tty.setraw(ours)
    port = beowulf.Port(os.ttyname(theirs))
    os.close(theirs)
    os.close(ours)
    for what in (lambda: port.write(b"x"), lambda: port.read(1, 0.05), port.clear):
        try:
            what()
        except beowulf.Gone as e:
            assert "The cable is gone" in str(e)
        else:
            raise AssertionError("nobody noticed")
    t, said, plain = Table("beowulf", says=[]), io.StringIO(), beowulf.open_port
    beowulf.open_port, sys.argv = lambda name: t.body, ["beowulf.py", "channels", "/nowhere/mine.csv", "--backups", str(t.backups)]
    with contextlib.redirect_stdout(said):
        same(beowulf.main(), 1, "the program's answer")
    beowulf.open_port = plain
    assert "/nowhere/mine.csv" in said.getvalue(), said.getvalue()


if __name__ == "__main__":
    testrun.main(globals(), __file__, ("the_whole", "a_bad", "real_factory", "beside", "from_kestrel", "power", "cable", "another", "put_back", "from_the_shop"))
