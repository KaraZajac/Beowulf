"""Tests of the real firmware file in the emulated radio.    python firmware/emu/test_firmware.py [NAME ...]

Needs unicorn (pip install unicorn). Every test runs in a process of its own, as many at the same time as the computer has processors.
The radio has the plain chip, FD6818. The tests in ON_BOTH, which look at the chip closely, run a second time with an FD6818B; CHIP=4829 does that with all.
"""
import binascii
import collections
import csv
import itertools
import json
import math
import os
import pathlib
import random
import re
import struct
import subprocess
import sys
import time

import screen_emu
from radio import (ANY_TONE, CALIBRATION, CRYSTAL, ERRAND, EXAMS, FACTORY, LANGUAGES, LISTS, APPS, PLAIN, ROOM, RUNS_AT, STACK, WAKES_UP, WITH_B, Hidden, Key, Radio, Text, Voice, calibrated, digital, languages, load_apps, load_letters, load_lists, packet, parts, unpacked,
                   write_channel)

W, H = 160, 128
OURS = 0x14_C000
CTCSS = [670, 719, 744, 770, 797, 825, 854, 885, 915, 948, 974, 1000, 1035, 1072, 1109, 1148, 1188, 1230, 1273, 1318, 1365, 1413, 1462, 1514, 1567, 1622, 1679,
         1738, 1799, 1862, 1928, 2035, 2107, 2181, 2257, 2336, 2418, 2503]
DIGITAL = ("023 025 026 031 032 043 047 051 054 065 071 072 073 074 114 115 116 125 131 132 134 143 152 155 156 162 165 172 174 205 223 226 243 244 245 251 261 "
           "263 265 271 306 311 315 331 343 346 351 364 365 371 411 412 413 423 431 432 445 464 465 466 503 506 516 532 546 565 606 612 624 627 631 632 654 662 "
           "664 703 712 723 731 732 734 743 754").split()
CODES = [None, *CTCSS, *DIGITAL]
LOW, MID, HIGH = 40, 100, 160  # where the made-up power tables begin
GMRS, HAM, FAMILY = 1, 2, 4


def family(n):
    """Hertz of a family channel; 23 to 30 are 15 to 22 again."""
    return (462_562_500 + (n - 1) * 25_000 if n <= 7 else 467_562_500 + (n - 8) * 25_000 if n <= 14 else 462_550_000 + (n - 15 - 8 * (n > 22)) * 25_000)


def remember(memory, owner=0, lang=0, group=0, at=(), codes=None, power=(0, 2), squelch=3, uses=7, set_up=1, zips=(), place=0, beep=0, saver=1,
             both=0, storm=0, hands_free=0, loud=0):
    """A record as the radio writes it, worked out here a second time. `at` are the channels of the groups: family, ham, weather, aircraft, music, boats,
    trains, emergency, and the owner's own."""
    at = (*at, *(1, 1, 1, 1, 1, 16, 7, 1, 1)[len(at):])
    d = bytes([4, *(owner >> i & 1 for i in range(3)), *(uses >> i & 1 for i in range(3)), set_up, beep, saver, both, storm, lang, group, 0])
    d += struct.pack("<B9H", *at, 1) + bytes([0, *power]) + bytes((codes or {}).get(n, 0) for n in range(1, 31))
    d += b"".join((zips[i] if i < len(zips) else 0).to_bytes(3, "little") for i in range(5)) + b"\xff" * 20
    d += struct.pack("<IH", 146_520_000, 0) + bytes([0, 2, 1, 1, squelch, place, 1, 2, hands_free]) + loud.to_bytes(3, "little")
    d = d.ljust(120, b"\xff")
    b = bytes([0xB7, 0xFF]) + struct.pack("<I", 1) + d
    crc = 0xFFFF
    for x in b:
        crc ^= x << 8
        for _ in range(8):
            crc = (crc << 1 ^ 0x1021 if crc & 0x8000 else crc << 1) & 0xFFFF
    memory[OURS:OURS + 128] = b + struct.pack("<H", crc)
    return memory


def started(nor=None, **k):
    """A radio on its channel. A key ends the animation, as it does for the owner. Without a memory chip of its own it gets one whose first
    questions are answered, with nothing allowed."""
    r = Radio(nor=nor or bytes(remember(bytearray(b"\xff" * 0x20_0000))), **k)
    r.run_ms(330)
    # Before it there's nothing to end: in a crowded place it takes a little longer to look up who's near.
    until(r, lambda: r.first_dot, 300)
    if not r.key:
        r.tap("EXIT", after_ms=100)
    return r


def frequency(r, *typed):
    """The orange key, held: frequency mode, or back from it. And perhaps a frequency."""
    r.hold("VM")
    r.tap(*typed)


def owned(owner=GMRS | HAM | FAMILY, memory=None, **k):
    """A radio with a calibration, whose owner has said what they may."""
    air = {x: k.pop(x) for x in ("on_air", "battery_adc", "holding", "works", "chip") if x in k}
    memory = remember(memory or calibrated(), owner, **k)
    if memory[TEXTS + 0x4000] == 0xFF:
        # Asked for the call sign already, and they didn't say.
        said_who(memory, b"")
    return started(nor=bytes(memory), **air)


def same(got, want, what):
    assert got == want, f"{what}: {got!r}, should be {want!r}"


def edge(r):
    return r.lcd.fb[60 * W + 1]


def at(r, hz, what):
    same(round(r.mhz * 1e6), hz, what)


# --- listening ---

def test_listens_before_it_paints():
    """The receiver comes first. No animation may stand in its way."""
    r = Radio()
    r.run_ms(900)
    at(r, family(1), "where it listens")
    assert r.first_rx < r.first_dot, (r.first_rx, r.first_dot)
    assert r.first_rx < 700, f"{r.first_rx:.0f} ms until it listens"
    return f"listens after {r.first_rx:.0f} ms, first picture after {r.first_dot:.0f} ms"


def test_the_animation_ends_by_itself():
    r = Radio(nor=bytes(remember(bytearray(b"\xff" * 0x20_0000))))
    r.run_ms(700)
    during = r.snap()
    r.run_ms(1700)
    channel = r.snap()
    assert during != channel, "no animation"
    assert channel == started().snap(), "not the channel screen after two seconds"


def test_every_channel_with_the_arrows():
    r = started()
    for n in [*range(2, 23), 1]:
        r.tap("UP")
        at(r, family(n), "one up")
    r.tap("DOWN")
    at(r, family(22), "one down from 1")


def test_typing_channels():
    r = started()
    for keys, n in (("5", 5), ("14", 14), ("22", 22), ("20", 20), ("9", 9)):
        r.tap(*keys)
        at(r, family(n), f"typed {keys}")
    r.tap("1")
    r.run_ms(500)
    at(r, family(9), "still waiting for a second digit")
    r.run_ms(700)
    at(r, family(1), "typed 1 and waited")


def test_a_bouncing_key_counts_once():
    r = started()
    for _ in range(8):
        before = r.mhz
        r.bounce = r.t_us + 6_000
        r.key = "UP"
        r.run_ms(80)
        r.bounce = r.t_us + 6_000
        r.key = None
        r.run_ms(80)
        same(round((r.mhz - before) * 1e6), 25_000 if before < 462.7 else round(family(8) - before * 1e6), "one press, one channel")
        if before >= 462.7:
            break


def test_quick_fingers():
    """Twelve keys a second, through one new picture after the other, with the time the processor needs for them: none is lost. That mustn't be luck: a finger that's down for 40 ms has to be seen twice, 10 ms
    apart, however the looks fall."""
    r = owned(memory=load_lists(calibrated()), zips=(60601,), works=True)
    r.blind = 0

    def quick(*keys):
        for k in keys:
            r.press(k, ms=40, after_ms=40)
    r.hold("VM")
    quick(*"446000")
    at(r, 446_000_000, "typed")
    quick("MENU", "DOWN", "DOWN", "EXIT", "VM", "VM", "BAND", "1", "UP", "UP", "MENU", "DOWN", "DOWN", "DOWN", "EXIT", "UP")
    # When it's quiet it listens to the weather channels for a moment, to know where it is.
    r.run_ms(300)
    until(r, lambda: not 162_400_000 <= r.rf.freq_hz() <= 162_550_000, 400)
    at(r, family(4), "through the options and three channels up")
    quick("BAND", "DOWN", "MENU", "#", "DOWN", "DOWN", "UP", "MENU")
    second = r.mhz
    quick("DOWN", "BAND", "2", "UP")
    same(r.mhz, second, "the same repeater, reached another way")
    assert r.blind < 19_000, f"nobody looked at the keys for {r.blind / 1000:.0f} ms"
    return f"nobody looked for {r.blind / 1000:.0f} ms at most"


def test_hears_only_its_own_channel():
    r = started(on_air=[Voice(family(7), -78)])
    assert not r.speaker, "the speaker is on, on an empty channel"
    quiet = edge(r)
    r.press("7", after_ms=500)
    assert r.speaker and r.lights == (False, True), "somebody talks on channel 7 and the speaker is off"
    assert edge(r) != quiet, "no green edge"
    r.press("6", after_ms=500)
    assert not r.speaker and edge(r) == quiet and r.lights == (False, False), "still open on channel 6"


def test_heard_only_where_it_was_heard():
    """Going away from a voice doesn't make the next channel say it heard one."""
    r = started(on_air=[Voice(family(7), -78)])
    r.press("8", after_ms=500)
    never = r.snap()
    r.press("7", after_ms=700)
    assert r.speaker, "no voice on channel 7"
    r.key = "UP"
    r.run_ms(60)
    r.key = None
    while round(r.mhz * 1e6) != family(8):
        r.run_ms(5)
    r.run_ms(40)  # one drawing later
    for _ in range(12):
        assert r.snap() == never, "channel 8 looks different after a voice on channel 7"
        r.run_ms(40)


def test_a_voice_that_comes_and_goes():
    """Two seconds of voice every five: the speaker follows within a fifth of a second, and never chatters."""
    r = started(on_air=[Voice(family(1), -90, every=5, lasts=2)])
    while r.t_us < 2_600_000:
        r.run_ms(50)
    switched, was = [], r.speaker
    while r.t_us < 14_500_000:
        r.run_ms(5)
        if was != r.speaker:
            was = r.speaker
            switched.append(r.t_us / 1e6)
    same(len(switched), 4, f"times the speaker switched ({switched})")
    late = [round((t - want) * 1000) for t, want in zip(switched, (5, 7, 10, 12))]
    assert all(0 < x < 200 for x in late), f"ms behind the voice: {late}"
    return f"opens {max(late[::2])} ms after a voice starts, closes {max(late[1::2])} ms after it ends"


def test_a_voice_beside_its_channel():
    """The radio chip follows somebody who's a little beside the channel, but only while they're in the speaker, and never in AM. Afterwards the receiver begins anew: only then it forgets where they were
    (measured on a real radio, 2026-12-31). And whoever is softer than the rest isn't turned down between two words, whatever the chip would do by itself."""
    r = started()
    if r.rf.kind != PLAIN:
        return "the other chip does it all the time"
    r.run_ms(2_600)
    stays, follows, starts = 0x4691, 0x5E81, []

    class Told(type(r.rf.regs)):
        def __setitem__(self, a, v):
            if a == 0x30 and v & 1 and not self.get(0x30, 0) & 1:
                starts.append(r.t_us / 1000)
            super().__setitem__(a, v)
    r.rf.regs.__class__ = Told
    same((r.rf.regs[0x73], r.rf.regs[0x28]), (stays, 0x6B00), "at the beginning")
    r.rf.voices = [Voice(r.rf.freq_hz(), -95, at=r.t_us / 1e6 + .3, lasts=1.5, every=99)]
    until(r, lambda: r.speaker, 1_500)
    same(r.rf.regs[0x73], follows, "while somebody talks")
    r.run_ms(700)
    same((r.rf.regs[0x73], r.speaker), (follows, True), "in the middle of it")
    before = len(starts)
    until(r, lambda: not r.speaker, 1_500)
    r.run_ms(20)
    same(r.rf.regs[0x73], stays, "afterwards")
    assert len(starts) == before + 1, "the receiver didn't begin anew"
    # Somebody who answers right away is heard as quickly as ever.
    at = r.t_us / 1e6 + .05
    r.rf.voices = [Voice(r.rf.freq_hz(), -95, at=at, lasts=1, every=99)]
    late = until(r, lambda: r.speaker, 1_000)
    assert late < 200, f"heard after {late:.0f} ms"
    return f"an answer is heard after {late - 50:.0f} ms"


def test_a_filter_for_noise():
    """On a wide channel a real radio crackled with stations that had noise around them, however strong they were: the chip's wide filter lets in too much of it (measured on 2026-12-31). So whoever is heard like that
    gets a narrower one, until it's clean again. A strong one never notices. With nobody there it's the usual one, because the squelch goes by the noise. Narrow channels have nothing to do with it."""
    wide, medium, narrow = 0x3028, 0x1028, 0x4048
    r, _ = digital_radio()
    written = []

    class Told(type(r.rf.regs)):
        def __setitem__(self, a, v):
            if a == 0x43:
                written.append(v)
                when[v] = r.t_us
            super().__setitem__(a, v)
    r.rf.regs.__class__, when = Told, {}

    def says(dbm):
        when.clear()
        r.rf.voices = [Voice(CALLS, dbm)]
        until(r, lambda: r.speaker, 2_000)
        opened = r.t_us
        r.run_ms(300)
        # The squelch decides with the usual one. The look at the noise comes eight times a second, and so perhaps in the very round in which the speaker opens.
        assert when.get(medium, opened) > opened - 6_000, f"the narrower one {(opened - when[medium]) / 1_000:.0f} ms before the speaker opens"
        assert r.speaker, "it isn't heard any more"
        return r.rf.regs[0x43]

    def gone():
        r.rf.voices = []
        until(r, lambda: not r.speaker, 1_500)
        r.run_ms(20)
        same(r.rf.regs[0x43], wide, "with nobody there")
    gone()
    written.clear()
    same(says(-70), wide, "a strong one")
    r.run_ms(1_500)
    assert medium not in written, "a strong one got the narrower filter for a moment"
    gone()
    # Whenever it begins: at any moment between two of those looks.
    for later in range(0, 125, 25):
        r.run_ms(later)
        same(says(-104), medium, "one with noise around it")
        gone()
    same(says(-104), medium, "one with noise around it")
    # It comes closer, and goes away again. In between, where the noise wavers, nothing goes back and forth.
    r.rf.voices = [Voice(CALLS, -70)]
    r.run_ms(300)
    same(r.rf.regs[0x43], wide, "once it's clean")
    asked, dice = r.rf.read, random.Random(1)
    written.clear()
    r.rf.read = lambda a: (dice.randrange(17, 34) if r.rf.regs[0x43] == wide else dice.randrange(11, 17)) if a == 0x65 else asked(a)
    r.run_ms(3_000)
    assert len(written) <= 1, f"it goes back and forth: {[hex(x) for x in written]}"
    r.rf.read = asked
    r.rf.voices = [Voice(CALLS, -104)]
    r.run_ms(300)
    same(r.rf.regs[0x43], medium, "once there's noise again")
    # Whoever answers transmits as ever.
    r.key = "PTT"
    until(r, lambda: r.rf.sending, 1_500)
    same((r.rf.regs[0x43], r.rf.sending.wide), (wide, True), "while the owner talks")
    r.key = None
    r.run_ms(900)
    same(r.rf.regs[0x43], medium, "and afterwards")
    gone()
    r = started()
    r.rf.voices = [Voice(r.rf.freq_hz(), -104)]
    until(r, lambda: r.speaker, 1_500)
    r.run_ms(600)
    same(r.rf.regs[0x43], narrow, "on a narrow channel")


def test_the_squelch_closes_after_noise():
    """With the narrower filter nobody at all reads less noise than the squelch needs to close at its lowest levels. Then it mustn't stay open, hissing, until somebody presses a key."""
    took = []
    for level in (1, 2, 3, 6):
        r = owned(memory=load_lists(calibrated()), zips=(98101,), group=1, squelch=level, chip=PLAIN, on_air=[Voice(CALLS, -104 if level < 6 else -101)])
        r.tap("BAND", "2")
        until(r, lambda: r.speaker, 2_500)
        until(r, lambda: r.rf.regs[0x43] == 0x1028, 500)
        r.run_ms(600)
        assert r.speaker, f"at level {level} it isn't heard any more"
        r.rf.voices = []
        took.append(until(r, lambda: not r.speaker, 400))
        r.run_ms(1_000)
        assert not r.speaker, f"at level {level} it opens again"
    return f"{max(took):.0f} ms after the station is gone"


def test_the_meter_stands_still():
    """A weak station's strength wavers all the time. Where it stood between two steps of the meter, that was painted four times a second, and every change of the screen can be heard a little."""
    r = started()
    r.run_ms(2_600)
    dice, asked, painted = random.Random(1), r.rf.read, [0]
    # -98 to -100 dBm, half a decibel at a time.
    r.rf.read = lambda a: dice.randrange(120, 125) if a == 0x67 else asked(a)
    r.rf.voices = [Voice(r.rf.freq_hz(), -99)]
    until(r, lambda: r.speaker, 1_500)
    r.run_ms(500)
    data = r.lcd.data

    def count(d):
        painted[0] += 1
        data(d)
    r.lcd.data = count
    r.run_ms(3_000)
    same(painted[0], 0, "bytes to the screen")
    # But whoever comes closer is seen.
    r.rf.read = asked
    r.rf.voices = [Voice(r.rf.freq_hz(), -70)]
    r.run_ms(500)
    assert painted[0] > 0, "the meter doesn't move at all any more"


def test_codes_let_the_right_voice_in():
    """Channel 5: a voice with code 12. Channel 6: one with the digital code 39. Channel 7: one without."""
    air = [Voice(family(5), -80, tone=1000), Voice(family(6), -80, tone="023"), Voice(family(7), -80)]
    r = owned(on_air=air, codes={5: 12, 6: 39, 7: 12})
    for n, heard in ((5, True), (6, True), (7, False)):
        r.press(str(n), after_ms=400)
        same(r.speaker, heard, f"channel {n}")
    r = owned(on_air=air, codes={5: 13, 6: 40})
    for n, heard in ((5, False), (6, False), (7, True)):
        r.press(str(n), after_ms=400)
        same(r.speaker, heard, f"channel {n} with another code")


def codes(first, last):
    """Every code is programmed as the tone in the table. Turned through with the arrow on the page where it's chosen."""
    r = owned(codes={1: first})
    r.tap("MENU", "MENU")
    for n in range(first, last + 1):
        same(r.rf.subtone(), CODES[n] if n else 551, f"code {n}")
        if n > 38:
            same(r.rf.dcs_word[1] << 12 | r.rf.dcs_word[0], digital(CODES[n]), f"all 23 bits of code {n}")
        r.tap("UP", after_ms=30)


def test_codes_0_to_40():
    codes(0, 40)


def test_codes_41_to_80():
    codes(41, 80)


def test_codes_81_to_121():
    codes(81, 121)


def test_choosing_a_code_with_somebody_on_the_air():
    r = started(on_air=[Voice(family(1), -80, tone=1000)])
    # The first one on a channel could be a digital voice, so it takes a moment.
    until(r, lambda: r.speaker, 300)
    r.tap("MENU", "MENU", "1", "3")
    r.run_ms(400)
    assert not r.speaker, "code 13 lets code 12 in"
    r.tap("DOWN")
    r.run_ms(400)
    assert r.speaker, "code 12 is heard while choosing it"
    r.tap("EXIT", "EXIT")
    r.tap("MENU", "MENU", "1", "4", "MENU")
    r.run_ms(400)
    assert not r.speaker, "kept code 14 and still hears code 12"


def test_groups():
    m = calibrated()
    write_channel(m, 3, "N0CALL North", 146_910_000, 146_310_000, (0, 770))
    write_channel(m, 250, "County Works", 155_700_000)
    r = owned(memory=m, on_air=[Voice(162_550_000, -70), Voice(121_500_000, -90)])
    r.tap("BAND", "2")
    at(r, 146_520_000, "the first ham channel")
    r.tap("BAND", "3")
    at(r, 162_550_000, "the weather")
    r.run_ms(300)
    assert r.speaker, "no weather"
    r.tap("BAND", "4", "1")
    at(r, 121_500_000, "aircraft")
    r.run_ms(300)
    assert r.speaker and r.rf.voice(), "aircraft talk in AM"
    r.tap("BAND", "9")
    at(r, 146_910_000, "the owner's first channel, in the list")
    assert not r.rf.am() and r.rf.regs[0x47] & 0x0F00 != 0x0700, "still AM"
    r.tap("DOWN")
    at(r, 155_700_000, "the owner's second channel")
    r.tap("MENU", "BAND", "4")
    at(r, 121_500_000, "aircraft, where it was typed")
    r.tap("BAND", "1")
    at(r, family(1), "family radio, where it was")
    # Boats and trains are called by their usual numbers.
    r.tap("BAND", "6")
    at(r, 156_800_000, "boats, where everybody calls")
    r.tap("6", "8")
    at(r, 156_425_000, "boats 68")
    r.tap("BAND", "7", "9", "7")
    at(r, 161_565_000, "trains 97")


# --- talking ---

def test_the_talk_button_explains():
    r = started(nor=bytes(remember(calibrated())))
    before = r.snap()
    r.key = "PTT"
    r.run_ms(500)
    assert r.snap() != before, "nothing on the screen"
    r.key = None
    r.run_ms(6500)
    same(r.snap() == before, True, "back on the channel")
    same(r.sent, [], "transmissions")


def never_sends(channels):
    r = started(nor=bytes(remember(calibrated())))
    for n in channels:
        r.tap(*str(n))
        r.run_ms(1050 if n < 3 else 0)
        at(r, family(n), "the channel")
        r.talk(100, after_ms=60)
        r.tap("EXIT")
    same(r.sent, [], "transmissions")


def test_a_new_radio_never_sends_on_1_to_7():
    never_sends(range(1, 8))


def test_a_new_radio_never_sends_on_8_to_14():
    never_sends(range(8, 15))


def test_a_new_radio_never_sends_on_15_to_22():
    never_sends(range(15, 23))


def test_switching_talking_on():
    """The way an owner does it: press talk, green, read, green. And off again."""
    r = started(nor=bytes(remember(calibrated())))
    r.tap("7")
    r.talk(200, after_ms=100)
    r.tap("MENU")
    r.talk(200, after_ms=100)
    same(r.sent, [], "transmissions while the question is on the screen")
    r.tap("MENU", "MENU")
    r.talk(1000)
    s, = r.sent
    same((s.hz, s.wide, s.drive, s.tone, s.path), (family(7), False, LOW + 6, None, "UHF"), "the transmission")
    # The button counts after some 25 ms, and a tone of 0.3 s ends it.
    assert 1.2 < s.seconds < 1.4, s
    r.tap("MENU", "DOWN", "DOWN", "MENU", "EXIT")
    r.talk(300)
    same(len(r.sent), 1, "transmissions after it was switched off")
    # Kept, though nobody turned the radio off: the battery fell out.
    r.tap("MENU", "MENU", "MENU")
    r.tap("MENU", "DOWN", "DOWN", "MENU", "MENU")
    r.run_ms(4000)
    again = started(nor=bytes(r.nor.mem))
    at(again, family(7), "the channel after the battery fell out")
    again.talk(300)
    same([s.hz for s in again.sent], [family(7)], "talking after the battery fell out")


def sends(owner, channels, power, shape):
    """Channel by channel: exactly on its frequency, no wider and no stronger than the rules allow. `shape`: wide, first number of its power table."""
    r = owned(owner, power=(power, 2), at=(channels[0],), codes={n: n for n in range(1, 31)})
    for n in channels:
        at(r, family(n), "listening")
        r.talk(120, after_ms=420)
        r.tap("UP")
    want = [(family(n) + 5_000_000 * (n > 22), *shape(n), CODES[n], "UHF") for n in channels]
    same([(s.hz, s.wide, s.drive - 6, s.tone, s.path) for s in r.sent], want, "transmissions")
    assert r.hungry < 1_000_000, f"the watchdog waited {r.hungry / 1000:.0f} ms"


def test_sends_on_1_to_7_without_a_license():
    sends(FAMILY, range(1, 8), 2, lambda n: (False, LOW))


def test_sends_on_8_to_14_without_a_license():
    sends(FAMILY, range(8, 15), 2, lambda n: (False, LOW))


def test_sends_on_15_to_22_without_a_license():
    sends(FAMILY, range(15, 23), 2, lambda n: (False, LOW))


def test_sends_on_1_to_7_with_gmrs():
    sends(FAMILY | GMRS, range(1, 8), 2, lambda n: (False, MID))


def test_sends_on_8_to_14_with_gmrs():
    sends(FAMILY | GMRS, range(8, 15), 2, lambda n: (False, LOW))


def test_sends_on_15_to_22_with_gmrs():
    sends(FAMILY | GMRS, range(15, 23), 2, lambda n: (True, HIGH))


def test_sends_through_gmrs_repeaters():
    sends(FAMILY | GMRS, range(23, 31), 2, lambda n: (True, HIGH))


def test_sends_on_ham_channels():
    m = calibrated()
    write_channel(m, 1, "N0CALL North", 146_910_000, 146_310_000, (0, 770), power=1)
    write_channel(m, 2, "narrow", 446_006_250, 446_006_250, (0, 106), power=2, flags=0x44)
    write_channel(m, 3, "police", 155_700_000, 155_700_000)
    write_channel(m, 4, "listen only", 147_210_000)
    write_channel(m, 5, "airband", 121_500_000, 121_500_000)
    write_channel(m, 6, "220", 224_100_000, 222_500_000)
    write_channel(m, 7, "odd one", 121_500_000, 146_550_000)
    r = owned(HAM, memory=m, group=1)
    r.talk(100)
    r.tap("BAND", "9")
    for _ in range(7):
        r.talk(100)
        r.tap("EXIT", "UP")
    want = [(146_520_000, True, HIGH + 21, None, "VHF"), (146_310_000, True, LOW + 21, 770, "VHF"), (446_006_250, False, MID + 4, "023i", "UHF"),
            (222_500_000, True, HIGH + 36, None, "VHF"), (146_550_000, True, HIGH + 21, None, "VHF")]
    same([(s.hz, s.wide, s.drive, s.tone, s.path) for s in r.sent], want, "transmissions")


def test_a_transmission_ends_after_two_minutes():
    r = owned()
    r.key = "PTT"
    r.run_ms(300)
    same(len(r.sent), 1, "transmissions")
    assert r.lights == (True, False), "the red light"
    while r.t_us < 114e6:
        r.t_us += 5e6  # nothing happens in between, so the clock may jump
        r.run_ms(20)
        assert r.rf.sending, f"stopped at {r.t_us / 1e6:.0f} s"
    while r.rf.sending and r.t_us < 130e6:
        r.run_ms(50)
    assert 119.9 < r.sent[0].seconds < 120.6, r.sent
    r.run_ms(20)
    assert r.lights == (False, False), "a light is still on"
    r.run_ms(3000)
    same(len(r.sent), 1, "transmissions with the button still down")
    plays(r, 10)
    r.key = None
    r.run_ms(200)
    r.talk(200)
    same(len(r.sent), 2, "transmissions after letting go and pressing again")


def test_a_button_stuck_down_when_turning_on():
    r = owned(holding="PTT")
    r.run_ms(3000)
    same(r.sent, [], "transmissions")
    r.key = None
    r.run_ms(200)
    r.talk(200)
    same(len(r.sent), 1, "transmissions after letting go")


def test_not_with_an_empty_battery():
    r = owned(battery_adc=128 * 16)
    r.talk(500)
    same(r.sent, [], "transmissions")


def test_not_without_the_power_table():
    """A blank memory chip reads as full power. The radio must refuse, not try."""
    m = calibrated()
    m[0xF000:0xF0C0] = b"\xff" * 0xC0
    r = owned(memory=m, both=12)
    r.talk(500)
    r.tap("EXIT", "BAND", "2")
    r.talk(500)
    same((r.sent, r.hums), ([], []), "transmissions, and beeps that say one can talk")


def test_not_with_a_chip_it_does_not_know():
    """There are boards with other radio chips in the same case. Nobody knows what they'd make of our settings, so the transmitter stays off."""
    for kind in (0x1846, 0x0000, 0xFFFF):
        r = owned(chip=kind, both=12)
        before = r.snap()
        r.talk(500)
        assert not r.rf.regs[0x36] & 0x80 and r.snap() != before, f"{kind:#06x}: the output stage is on, or nobody says why it's silent"
        same((r.sent, r.hums), ([], []), "transmissions, and beeps that say one can talk")


def test_turning_off_while_sending():
    r = owned()
    r.key = "PTT"
    r.run_ms(500)
    assert r.rf.sending
    r.key = "POWER"
    r.run_ms(120)
    assert not r.rf.sending and not r.powered, "still on the air"


# --- memory ---

def test_off_and_on_again():
    r = started(nor=bytes(remember(calibrated())))
    r.tap("1", "7", "MENU", "MENU", "1", "2", "MENU")
    memory = r.turn_off()
    same(r.powered, False, "power after the power key")
    r = started(nor=memory)
    at(r, family(17), "channel after turning on again")
    same(r.rf.subtone(), 1000, "tone after turning on again")


def test_leaves_the_factory_part_alone():
    """Blank, full of noise, or with the factory's own things: it starts, and nothing outside its own part changes."""
    noise = bytearray(random.Random(5).randbytes(0x20_0000))
    for name, memory in (("noise", noise), ("factory", load_letters(calibrated()))):
        r = started(nor=bytes(memory))
        r.press("EXIT", ms=1150, after_ms=60)  # no questions, please
        r.tap("8", "MENU", "MENU", "5", "MENU")
        r.run_ms(3500)
        after = r.turn_off()
        # In the noise there are no settings, only a notice about that. So the 5 isn't a code, but a channel.
        at(r, family(8 if name == "factory" else 5), f"{name}: channel")
        same(after[CALIBRATION] == memory[CALIBRATION], True, f"{name}: calibration untouched")
        same(after[FACTORY] == memory[FACTORY], True, f"{name}: factory's part untouched")
        same(after[OURS:] == memory[OURS:], name == "noise", f"{name}: our part untouched (what isn't ours stays)")


# --- where you are ---

def plain(name):
    """The lists as plain tables, from lists/build.py."""
    file = LISTS.parent / "us-plain" / f"{name}.csv"
    return list(csv.DictReader(open(file))) if file.exists() else None


def miles(a, b):
    la, lb = math.radians(float(a["lat"])), math.radians(float(b["lat"]))
    d = math.radians(float(b["lon"]) - float(a["lon"]))
    return 3958.8 * math.acos(min(1, math.sin(la) * math.sin(lb) + math.cos(la) * math.cos(lb) * math.cos(d)))


def first_start(code):
    """A new radio with the lists of the whole country: a ham answers the questions, and is on the nearest repeater."""
    zips, repeaters = plain("zips"), plain("repeaters")
    if not zips:
        return "skipped: no lists/us-plain (python3 lists/build.py --get makes it)"
    r = Radio(nor=bytes(load_lists(calibrated())))
    r.run_ms(330)
    r.tap("EXIT")
    # English; family off, ham on, listening on; the ZIP code; what was found; the ham license; and no call sign.
    r.tap("MENU", "MENU", "DOWN", "MENU", "DOWN", "MENU", "BAND", *code)
    before = r.nor_ms
    r.tap("MENU", after_ms=100)
    took = r.nor_ms - before
    r.tap("MENU", "MENU", "BAND", "MENU", after_ms=100)
    here = next(z for z in zips if z["zip"] == code)
    near = sorted(repeaters, key=lambda a: miles(here, a))
    # The radio knows where the ZIP code is to about half a mile.
    could = {int(a["hz"]): a for a in near if miles(here, a) < miles(here, near[0]) + 1.5}
    hz = round(r.mhz * 1e6)
    assert hz in could, f"{code}: on {hz}, the nearest are {sorted(could)}"
    a = could[hz]
    r.talk(200)
    s, = r.sent
    same((s.hz, s.tone), (hz + int(a["shift"]), CODES[int(a["tone"])] if int(a["tone"]) <= 121 else s.tone), f"{code}: talking to {a['town']}")
    # The list: each line is heard as soon as it's chosen.
    r.tap("#")
    for _ in range(3):
        r.tap("DOWN", after_ms=80)
    around = {int(a["hz"]) for a in near[:12] if miles(here, a) < 75}
    if len(around) < 5:  # so few that the list has come round to the calling channels
        around |= {146_520_000, 446_000_000, 223_500_000}
    assert round(r.mhz * 1e6) in around, f"the third next repeater: {r.mhz}, {sorted(around)}"
    # Weather is the nearest station's channel.
    r.tap("EXIT", "*", after_ms=80)
    wx = min(plain("weather"), key=lambda a: miles(here, a))
    at(r, [162_550_000, 162_400_000, 162_475_000, 162_425_000, 162_450_000, 162_500_000, 162_525_000][int(wx["channel"]) - 1], f"{code}: weather from {wx['name']}")
    # Off and on: it's still here, and it listens soon although it looks everything up again.
    again = Radio(nor=r.turn_off())
    again.run_ms(700)
    at(again, round(r.mhz * 1e6), "after turning on again")
    return f"{a['call']} {a['town']}, looking around took {took:.0f} ms"


def test_first_start_in_chicago():
    return first_start("60601")


def test_first_start_in_montana():
    return first_start("59101")


def test_first_start_in_los_angeles():
    return first_start("90012")


def test_first_start_without_the_memory_chip():
    """Nothing but the program is there, and the first questions live in the memory chip. So it says what it needs, and works on its first channel. Once everything is there, it asks."""
    r = Radio(nor=bytes(calibrated()), letters=False)
    r.run_ms(800)
    says = r.snap()
    at(r, family(1), "it listens meanwhile")
    r.run_ms(3_000)
    channel = r.snap()
    assert channel != says, "it says that for good"
    r.tap("MENU")
    r.run_ms(200)
    same(r.snap() == says, True, "the settings need it, too")
    r.tap("EXIT")
    r.tap("5")
    r.run_ms(1_200)
    at(r, family(5), "the keys work")
    ready, new = [], bytes(load_letters(load_lists(calibrated())))
    for nor in (bytes(load_letters(load_lists(bytearray(r.turn_off())))), new):
        again = Radio(nor=nor)
        again.run_ms(330)
        again.tap("EXIT")
        again.run_ms(300)
        ready.append(again.snap())
    same(ready[0] == ready[1], True, "it asks like a new radio")


def test_first_start_for_a_family():
    """The language and three questions, one of them skipped, and the radio is ready. Here it's in Japanese, down the list."""
    r = Radio(nor=bytes(load_lists(calibrated())))
    r.run_ms(330)
    r.tap("EXIT")
    asks = r.snap()
    at(r, family(1), "it listens while it asks")
    r.tap(*["DOWN"] * (1 + [name for _, name in languages()].index("日本語")), "MENU")
    r.run_ms(200)
    assert r.snap() != asks
    # A look back at the list, where the mark is at Japanese now, and on again.
    asks = r.snap()
    r.tap("EXIT")
    assert r.snap() != asks, "red doesn't lead back to the languages"
    r.tap("MENU")
    r.run_ms(200)
    same(r.snap() == asks, True, "the same question")
    r.tap("BAND", "MENU", "BAND", "5")
    at(r, family(5), "family channel 5")
    memory = r.turn_off()
    again = Radio(nor=memory)
    again.run_ms(450)
    again.tap("EXIT", after_ms=100)
    assert again.snap() == r.snap(), "it asked again"


def test_starting_far_down_the_list():
    """The slowest start: on a repeater, so everything near has to be looked up before the radio can listen. Most of it is around New York."""
    said = []
    for code in (90012, 10001):
        r = Radio(nor=bytes(remember(load_lists(calibrated()), HAM, group=1, at=(1, 20), zips=(code,))))
        until(r, lambda: r.first_rx, 440)
        assert r.nor_ms < 250, f"the memory chip was read for {r.nor_ms:.0f} ms"
        said.append(f"{r.first_rx:.0f}")
    return f"it listens after {' and '.join(said)} ms"


def picture_of(number):
    """What the core's own tests looked at: channel 5 in the language with this number, dot for dot. check.sh makes them."""
    return pathlib.Path(os.environ["PICTURES"]) / f"channel5-{number}.raw"


def test_another_language_from_the_start():
    """What was chosen is there when the radio is turned on. A language that isn't there, or was made for another version: English."""
    if not os.environ.get("PICTURES"):
        return "skipped: no pictures to compare with (check.sh makes them)"
    whole = load_letters(calibrated())
    old, none = bytearray(whole), bytearray(whole)
    old[LANGUAGES + 4] ^= 1
    none[LANGUAGES:LANGUAGES + 512] = b"\xff" * 512
    for memory, lang, want in ((whole, 3, 3), (whole, 99, 0), (old, 3, 0), (none, 3, 0)):
        r = started(nor=bytes(remember(bytearray(memory), lang=lang)))
        r.press("5", after_ms=300)
        same(len(differences(r, picture_of(want))), 0, f"language {lang}: dots that aren't those of language {want}")


# --- every day ---

def test_scanning():
    """It hops until somebody talks, stays while they do and two seconds longer, and goes on."""
    r = owned(on_air=[Voice(family(9), -85, every=60, lasts=5.5), Voice(family(17), -80), Voice(162_550_000, -60)])
    r.tap("5")
    r.key = "UP"
    r.run_ms(1100)
    r.key = None
    r.run_ms(4_500 - r.t_us / 1000)
    at(r, family(9), "stopped on the voice")
    assert r.speaker, "stopped, but the speaker is off"
    same(r.rf.tuned[-4:], [family(n) for n in (6, 7, 8, 9)], "the way there")
    each = [b - a for a, b in zip(r.rf.tuned_at[-4:], r.rf.tuned_at[-3:])]
    assert all(85 <= x <= 110 for x in each), f"ms for a channel: {each}"
    while r.speaker:
        r.run_ms(20)
    r.run_ms(1700)
    at(r, family(9), "waiting for an answer")
    r.run_ms(500)
    assert round(r.mhz * 1e6) != family(9), "still there"
    r.run_ms(1000)
    at(r, family(17), "the next voice")
    r.tap("MENU")
    r.run_ms(300)
    at(r, family(17), "staying there")
    assert r.speaker, "stays, but silent"
    return f"{sum(each) / len(each):.0f} ms a channel"


def test_the_busy_view():
    r = owned(on_air=[Voice(family(3), -95), Voice(family(15), -50)])
    n = len(r.rf.tuned)
    r.tap("SIDE1")
    r.run_ms(1_200)
    assert not r.speaker, "a sweep is no fun to listen to"
    # It listened to channel 1 before, so the first look there is no change.
    same(r.rf.tuned[n:n + 43], [family(k) for k in (*range(2, 23), *range(1, 23))], "every channel gets its look")
    each = (r.rf.tuned_at[n + 42] - r.rf.tuned_at[n + 20]) / 22
    assert each < 20, f"{each:.0f} ms for a channel"
    r.tap("MENU")
    r.run_ms(300)
    at(r, family(15), "the strongest")
    assert r.speaker, "there, but silent"
    # And back without a trace.
    r.tap("SIDE1")
    r.run_ms(300)
    r.tap("EXIT")
    r.run_ms(300)
    at(r, family(15), "back on the channel")
    assert r.speaker, "back, but silent"
    return f"{each * 22:.0f} ms for all 22 channels"


def lit(r, color):
    """How many steps of the meter have this color."""
    fb = r.lcd.fb
    return sum(fb[84 * W + 7 + i * 4] == color for i in range(24))


def test_a_noisy_place():
    """As on Kara's desk, where noise alone is as strong as a voice, on every channel. It isn't taken for one, and whoever really talks is found."""
    green, gray = 0xA714, 0x6BB0
    r = owned(chip=PLAIN)
    r.rf.floor = -98
    r.run_ms(1_500)
    same((r.speaker, r.green, lit(r, green), lit(r, gray) >= 6), (False, False, 0, True), "speaker, light, green steps, and gray ones enough")
    r.tap("SIDE1")
    r.run_ms(2_000)
    same(sum(dot == green for dot in r.lcd.fb), 0, "green dots in the busy view")
    n = len(r.rf.tuned)
    r.run_ms(1_000)
    round_ = 22_000 / (len(r.rf.tuned) - n)
    r.rf.voices = [Voice(family(12), -80)]
    r.run_ms(1_500)
    r.tap("MENU")
    r.run_ms(400)
    at(r, family(12), "the one who talks")
    same((r.speaker, lit(r, gray), lit(r, green) >= 12), (True, 0, True), "speaker, gray steps, and green ones enough")
    # A scan goes past the noise and stops at the voice.
    r.rf.voices = []
    r.tap("1")
    r.run_ms(1_500)
    r.hold("UP")
    r.run_ms(3_500)
    assert not r.speaker and len(set(r.rf.tuned[-25:])) == 22, "the scan stopped at nobody"
    r.rf.voices = [Voice(family(9), -80)]
    until(r, lambda: r.speaker, 4_000)
    at(r, family(9), "where the scan stops")
    return f"{round_:.0f} ms for all 22 channels in the busy view"


def test_squelch_levels():
    """From 1 to 9 it takes a cleaner and cleaner voice, also where noise is stronger than all of the factory's limits."""
    def weakest(level):
        # The FD6818B has the factory's own levels.
        r = owned(squelch=level, chip=PLAIN)
        r.rf.floor = -98
        r.tap("5")
        r.run_ms(1_000)
        assert not r.speaker, f"noise opens level {level}"
        for dbm in range(-90, -50):
            r.rf.voices = [Voice(family(5), dbm)]
            r.run_ms(150)
            if r.speaker:
                return dbm
    heard = [weakest(level) for level in (1, 3, 5, 7, 9)]
    assert heard == sorted(heard) and len(set(heard)) == 5 and heard[-1] - heard[0] >= 14, heard
    return f"the weakest voice, in dBm, at 1, 3, 5, 7, 9: {heard}"


def match(voice, after=0, early=0):
    """Somebody holds down talk next to this radio, `after` ms from now. `early`: the first time they let go after so many ms."""
    r = owned()
    r.tap("MENU", "UP", "MENU")
    r.run_ms(after)
    if early:
        r.rf.voices = [voice]
        r.run_ms(early)
        r.rf.voices = []
        r.run_ms(2_000)
    r.rf.voices = [voice]
    start, still = r.t_us, 0
    while still < 4 and r.t_us < start + 14e6:
        r.run_ms(50)
        # Counting frequencies, or looking for a tone.
        still = 0 if r.rf.regs.get(0x32, 0) & 1 or r.rf.regs.get(0x51) == ANY_TONE[r.rf.kind] else still + 1
    took = (r.t_us - start) / 1e6 - 0.2
    r.run_ms(100)
    r.tap("MENU")
    r.run_ms(500)
    at(r, voice.hz, "the other radio's frequency")
    assert r.speaker, "matched, but it doesn't hear the other one"
    r.rf.voices = []
    r.talk(200)
    s, = r.sent
    same((s.hz, s.tone), (voice.hz, voice.tone), "what it sends back")
    return f"{took:.1f} s"


def test_match_a_radio_with_a_code():
    return match(Voice(family(5), -30, tone=1000))


def test_match_a_radio_with_a_digital_code():
    return match(Voice(family(20), -40, tone="754"))


def test_match_a_radio_without_a_code():
    return match(Voice(family(12), -35))


def test_match_a_radio_that_starts_late():
    return match(Voice(family(5), -30, tone=1000), after=700)


def test_match_a_radio_that_stops_early():
    return match(Voice(family(5), -30, tone=1000), early=750)


def test_match_a_ham_radio():
    return match(Voice(146_550_000, -30, tone=770, half=9_000))


def test_frequency_mode():
    """In Washington, 146.910: the radio knows the repeater there, its shift and its tone."""
    r = owned(memory=load_lists(calibrated()), zips=(20001,))
    frequency(r, *"146910")
    at(r, 146_910_000, "typed")
    if LISTS.exists():
        r.talk(200)
        same([(s.hz, s.tone) for s in r.sent], [(146_310_000, 770)], "talks to the repeater")
    r.tap("UP")
    at(r, 146_915_000, "one step up")
    r.tap(*"121500")
    assert r.rf.am(), "aircraft talk in AM"
    r.talk(200)
    r.tap("EXIT", *"4460")
    r.run_ms(2100)
    at(r, 446_000_000, "typed only the beginning")
    n = len(r.sent)
    r.talk(200)
    same([(s.hz, s.tone, s.wide) for s in r.sent[n:]], [(446_000_000, None, True)], "talks right there")
    r.hold("VM")
    at(r, family(1), "back to family radio")


def test_above_620_megahertz():
    """At 800 and 900 the radio hears what's there, by the way in that's better for it. But the factory never measured its transmitter there, so it never sends, not even in an emergency, when everything else is open.
    Nor does it go where cell phones are, or where the chip is deaf."""
    hz = 851_012_500
    r = owned(on_air=[Voice(hz, -80)])
    frequency(r, *"851012")
    at(r, hz, "typed")
    until(r, lambda: r.speaker, 600)
    same(r.rf.regs[0x33] & 0x78, 0x20, "the antenna's switches")
    for typed in ("770000", "836500", "880000"):
        r.tap(*typed)
        at(r, hz, "what it can't hear, and what belongs to cell phones")
    r.rf.voices.clear()
    r.run_ms(500)
    r.talk(500)
    same(r.sent, [], "transmissions")
    r.tap(*"435000")
    at(r, 435_000_000, "typed")
    same(r.rf.regs[0x33] & 0x78, 0x40, "the antenna's switches further down")
    # In an emergency it goes to channel 1 by itself, and from there on everything is open.
    call_for_help(r)
    r.tap("MENU")
    r.run_ms(300)
    r.talk(1_000)
    same([s.hz for s in r.sent], [family(1)], "a call for help")
    for typed, hz in (("851012", 851_012_500), ("902500", 902_500_000)):
        frequency(r, *typed)
        r.run_ms(200)
        if r.rf.freq_hz() != hz:
            frequency(r, *typed)
        at(r, hz, "typed in an emergency")
        r.talk(1_000)
    same([s.hz for s in r.sent], [family(1)], "transmissions")


def test_turned_off_in_the_middle_of_a_scan():
    """Frequency mode comes back as it was before the scan, by the power switch and also when a computer takes over."""
    r = owned(memory=load_lists(calibrated()), zips=(98101,), group=1)
    frequency(r, *"146500")
    r.run_ms(3_000)
    for _ in range(2):
        at(r, 146_500_000, "before the scan")
        r.hold("UP")
        r.run_ms(1_500)
        assert r.mhz > 146.52, f"it doesn't scan: {r.mhz}"
        r = Radio(nor=r.turn_off())
        r.run_ms(700)
        r.tap("EXIT")
        r.run_ms(500)
    at(r, 146_500_000, "after it was turned on again")


def test_keeping_a_channel():
    """What the radio keeps is byte for byte what CHIRP would write, and nothing else in the factory's part changes."""
    m = load_letters(calibrated())
    write_channel(m, 1, "first", 155_700_000)
    r = owned(memory=bytearray(m), group=1)
    r.tap("MENU", "UP", "UP", "MENU")
    r.run_ms(100)
    write_channel(m, 2, "Calling 2 m", 146_520_000, 146_520_000)
    same(bytes(r.nor.mem)[FACTORY] == bytes(m)[FACTORY], True, "the factory's part, with the new channel in it")
    r.tap("EXIT", "BAND", "9", "UP")
    at(r, 146_520_000, "it's among the owner's own")


def test_every_language_from_the_list():
    """One after the other. The radio speaks it at once, and still does when it's turned on again."""
    if not os.environ.get("PICTURES"):
        return "skipped: no pictures to compare with (check.sh makes them)"
    r = started(nor=bytes(remember(load_letters(calibrated()))))
    r.tap("5")
    slowest = 0
    for number, name in [*languages(), (0, "English")]:
        r.hold("MENU")
        r.tap(*["UP"] * 4, "MENU", "DOWN")
        r.hungry = 0
        r.tap("MENU")
        slowest = max(slowest, r.hungry)
        r.tap("EXIT")
        r.run_ms(200)
        same(len(differences(r, picture_of(number))), 0, f"{name}: dots that aren't as they should be")
        if number == languages()[-1][0]:
            again = started(nor=r.turn_off())
            again.run_ms(200)
            same(len(differences(again, picture_of(number))), 0, f"{name}, turned on again: dots that aren't as they should be")
            r = again
    return f"{len(languages()) + 1} of them, the radio is busy for {slowest / 1000:.0f} ms at most"


def test_locked_keys():
    r = owned()
    r.tap("5")
    r.hold("*")
    r.tap("7", "UP", "MENU", "BAND")
    at(r, family(5), "locked")
    r.talk(200)
    same([s.hz for s in r.sent], [family(5)], "talking still works")
    r.hold("*")
    r.tap("7")
    at(r, family(7), "unlocked")


def test_open_squelch_light_and_beep():
    r = owned(codes={1: 12})
    r.hold("SIDE1", after_ms=200)
    assert r.speaker, "the squelch is held open and nothing is heard"
    r.hold("EXIT", after_ms=300)
    assert not r.speaker, "still open"
    # Squelch 0 is the same for good, but a scan needs one that closes.
    r.tap("MENU", *["DOWN"] * 4, "MENU", "0", "MENU", "4")
    r.run_ms(200)
    assert r.speaker, "squelch 0, and nothing is heard"
    r.hold("UP", after_ms=1_000)
    assert not r.speaker and r.rf.tuned[-1] != family(5), "the scan hangs"
    r.tap("EXIT", "MENU", *["DOWN"] * 4, "MENU", "3", "MENU")
    r.run_ms(300)
    assert not r.speaker, "squelch 3, and it's open"
    # The light goes out after 15 seconds and comes back with a key.
    assert r.light
    r.run_ms(12_000)
    assert r.light, "dark too soon"
    r.run_ms(4_000)
    assert not r.light, "still on"
    r.tap("UP")
    assert r.light, "a key, and it's still dark"
    # Hold 8, "BEEP": the line for it. A key makes a sound, and only in this radio.
    r.hold("8")
    r.tap("MENU", "EXIT")
    r.sounds.clear()
    r.tap("UP")
    (on, off), = r.sounds
    assert 15 < off - on < 45, f"{off - on:.0f} ms of sound"
    plays(r, 9, on)
    same(r.sent, [], "transmissions")


# --- the battery saver, watching two channels, hands-free ---

def asleep(r):
    """For how long the receiver has slept so far, in milliseconds."""
    return (r.rf.slept + (r.t_us - r.rf.dozed if r.rf.asleep else 0)) / 1_000


def until(r, what, most_ms):
    """Runs until that's so, and says how long it took."""
    began = r.t_us
    while not what():
        r.run_ms(5)
        assert r.t_us - began < most_ms * 1_000, f"it never came in {most_ms} ms"
    return (r.t_us - began) / 1_000


def test_the_battery_saver():
    """Ten quiet seconds, and the receiver sleeps three quarters of the time. Voices, keys and the talk button wake it."""
    r = owned(on_air=[Voice(family(1), -85, every=17.3, lasts=3)])
    r.run_ms(12_800 - r.t_us / 1_000)
    same(asleep(r), 0, "ms asleep before ten quiet seconds are over")
    r.run_ms(600)
    before, picture, painted = asleep(r), list(r.lcd.fb), r.t_us
    r.run_ms(3_600)
    share = (asleep(r) - before) / ((r.t_us - painted) / 1_000)
    assert 0.67 < share < 0.74, f"asleep {share:.0%} of the time"
    assert picture == list(r.lcd.fb), "the screen shows something of it"
    until(r, lambda: r.t_us > 17_300_000, 1_000)
    late = until(r, lambda: r.speaker, 500)
    before = asleep(r)
    r.run_ms(12_000)
    same(asleep(r), before, "ms asleep while somebody talks, and ten seconds after")
    # The talk button in the middle of its sleep: the emulated chip complains if it transmits before its supplies are steady.
    until(r, lambda: r.rf.asleep, 3_000)
    r.talk(500, after_ms=100)
    same([(s.hz, s.path) for s in r.sent], [(family(1), "UHF")], "the transmission")
    assert not r.rf.asleep
    # A key: it goes where it's told, and its sound can be heard.
    r.hold("8")
    r.tap("MENU", "EXIT")
    until(r, lambda: r.rf.asleep, 18_000)
    r.sounds.clear()
    r.tap("5")
    assert not r.rf.asleep and len(r.sounds) == 1, f"{r.sounds}"
    at(r, family(5), "the channel after the key")
    # Hold 3, "SAVE": off.
    r.hold("3")
    r.tap("MENU", "EXIT")
    before = asleep(r)
    r.run_ms(12_000)
    same(asleep(r), before, "ms asleep although it's switched off")
    return f"asleep {share:.0%} of the time, hears a voice after {late:.0f} ms"


def on_the_list(*marks, many=9, memory=None):
    """A memory chip with the owner's channels 1 to `many`, every 100 kHz from 146.1 MHz on, some of them on the watch list."""
    m = memory or calibrated()
    for n in range(1, many + 1):
        hz = 146_000_000 + n * 100_000
        write_channel(m, n, f"Number {n}", hz, hz)
        if n in marks:
            m[(n - 1) * 32 + 16] = 0xFE
    return m


def listed(memory):
    """The numbers of the channels on the watch list, worked out here a second time: an odd number of blank bits is gone."""
    return [n for n in range(1, 1_001) if memory[(n - 1) * 32] != 0xFF and sum(bin(b).count("1") for b in memory[(n - 1) * 32 + 16:(n - 1) * 32 + 20]) % 2]


def test_the_watch_list():
    """The blue key shows the list, and pressed again it scans just that, with the battery saver at work. Whoever talks gets the screen, and the talk button answers there. After that one is on that channel, and
    it takes two more presses to go on."""
    mhz = lambda n: 146_000_000 + n * 100_000
    talks = [Voice(mhz(7), -85, every=1_000, lasts=2, at=16.0), Voice(mhz(3), -85, every=1_000, lasts=2, at=31.3), Voice(mhz(9), -85, every=1_000, lasts=2, at=46.7), Voice(mhz(6), -85)]
    r = owned(on_air=talks, memory=on_the_list(2, 3, 5, 7, 8, 9), group=8, at=(1, 1, 1, 1, 1, 16, 7, 1, 1))
    r.run_ms(2_500)
    at(r, mhz(1), "the channel that was chosen")
    r.tap("AB", "AB")
    r.run_ms(200)
    r.rf.tuned.clear()
    r.run_ms(3_500)
    turns, order = r.rf.tuned[:], [mhz(n) for n in (2, 3, 5, 7, 8, 9)]
    first = order.index(turns[0])
    assert 30 <= len(turns) <= 36 and turns == [order[(first + i) % 6] for i in range(len(turns))], turns
    # The battery saver is at work each time.
    late = []
    for n, t in ((7, 16.0), (3, 31.3), (9, 46.7)):
        before = asleep(r)
        until(r, lambda: r.t_us > t * 1e6, 20_000)
        assert asleep(r) - before > 500, "the battery saver never came"
        late.append(until(r, lambda: r.speaker, 1_250))
        at(r, mhz(n), "the channel with the voice")
        r.run_ms(2_500)
        r.talk(300, after_ms=100)
        same(r.sent[-1].hz, mhz(n), "where the answer goes")
        r.run_ms(300)
        at(r, mhz(n), "still there")
        r.tap("AB", "AB")
    # Red ends it, and the radio is where it was before.
    r.tap("EXIT")
    r.run_ms(500)
    at(r, mhz(9), "the channel from before")
    r.rf.tuned.clear()
    r.run_ms(1_000)
    same(r.rf.tuned, [], "where it goes when it's switched off")
    return f"hears a voice after {min(late):.0f} to {max(late):.0f} ms"


def test_the_watch_list_in_the_memory_chip():
    """A mark is one bit in a channel's own record. Nothing else of the factory's part changes, nothing is erased for it, and it's still there tomorrow. When its 32 bits are used up the channel is written anew."""
    r = owned(memory=on_the_list(4, many=6), group=8, at=(1, 1, 1, 1, 1, 16, 7, 1, 2))
    r.run_ms(1_000)
    before = bytes(r.nor.mem[:0x14_C000])
    # The second line of an own channel's options.
    r.tap("MENU", "DOWN", "MENU", after_ms=150)
    now = bytes(r.nor.mem[:0x14_C000])
    same([i for i in range(len(now)) if now[i] != before[i]], [32 + 16], "the bytes that have changed")
    same(listed(now), [2, 4], "the list")
    # A tenth of a second for each press, up to the last bit but one.
    for k in range(30):
        r.tap("MENU", after_ms=60)
        same(listed(r.nor.mem), [4] if k % 2 == 0 else [2, 4], f"the list after {k + 2} changes")
    r.tap("MENU", after_ms=60)
    same((bytes(r.nor.mem[32 + 16:32 + 20]), listed(r.nor.mem)), (bytes(4), [4]), "its bits, all used up")
    r.tap("MENU", after_ms=1_500)
    now = bytes(r.nor.mem[:0x14_C000])
    same((now[32 + 16:32 + 20], listed(now)), (b"\xfe\xff\xff\xff", [2, 4]), "its new ones")
    same([i for i in range(len(now)) if now[i] != before[i]], [32 + 16], "the bytes that have changed since the beginning")
    # Off and on again: the list is there, and the radio goes through it.
    r.tap("EXIT")
    r.run_ms(4_000)
    r = started(nor=r.turn_off())
    r.run_ms(500)
    r.tap("AB", "AB")
    r.rf.tuned.clear()
    r.run_ms(1_500)
    same(set(r.rf.tuned), {146_200_000, 146_400_000}, "where it listens the next day")


def test_a_repeater_on_the_watch_list():
    """The lists have others in the next town. So one that's put on the watch list is kept among the owner's own channels, with its shift and its tone."""
    r = owned(memory=load_lists(calibrated()), zips=(98101,), group=1, at=(1, 4))
    r.run_ms(2_000)
    hears = round(r.mhz * 1e6)
    r.hold("AB", after_ms=300)
    m = r.nor.mem
    same(listed(m), [1], "the list")
    same(int(bytes(reversed(m[:4])).hex()) * 10, hears, "the channel that was kept")
    r.tap("BAND", "9")
    r.run_ms(500)
    at(r, hears, "the same one, among the owner's own, and it's heard in the list already")
    r.talk(300, after_ms=100)
    same((r.sent[-1].hz - hears) in (5_000_000, -5_000_000, 600_000, -600_000), True, "it talks to the repeater")


def test_two_channels_on_the_watch_list():
    """Go to a channel, hold the blue key, go to the next one, hold it again: two presses more, and the radio goes back and forth between them. Whoever talks gets the screen, and the talk button answers there."""
    talks = [Voice(family(3), -85, every=1_000, lasts=2, at=30), Voice(family(12), -85, every=1_000, lasts=2, at=40)]
    r = owned(on_air=talks, memory=load_lists(calibrated()))
    r.run_ms(2_500)
    for n in ("3", "12"):
        r.tap(*n)
        r.run_ms(1_200)
        r.hold("AB")
        at(r, family(int(n)), "it stays there")
    same(len(listed(r.nor.mem)), 2, "how many are on the list")
    r.tap("AB", after_ms=200)
    at(r, family(12), "the list is on the screen, and nothing else has changed")
    # Once what's new has been written down, nothing is read while the list is on the screen: that could be heard.
    r.run_ms(4_000)
    before = r.nor_bytes
    r.run_ms(1_000)
    assert r.nor_bytes - before < 100, f"{r.nor_bytes - before} bytes are read from the memory chip in a second"
    r.tap("AB")
    r.run_ms(200)
    r.rf.tuned.clear()
    r.run_ms(2_000)
    turns = r.rf.tuned[:]
    assert set(turns) == {family(3), family(12)} and 18 <= len(turns) <= 24 and all(a != b for a, b in zip(turns, turns[1:])), turns
    # Channel 3 at 30 seconds, with the battery saver at work.
    until(r, lambda: r.t_us > 30_000_000, 20_000)
    assert asleep(r) > 1_000
    late = until(r, lambda: r.speaker, 900)
    at(r, family(3), "the channel with the voice")
    r.run_ms(3_000)
    r.talk(300, after_ms=100)
    same([s.hz for s in r.sent], [family(3)], "the answer")
    # Channel 12 at 40.
    r.tap("AB", "AB")
    until(r, lambda: r.t_us > 40_000_000, 20_000)
    late = max(late, until(r, lambda: r.speaker, 900))
    r.talk(300, after_ms=100)
    same([s.hz for s in r.sent], [family(3), family(12)], "the answers")
    # A press of the button while nobody talks sends nothing: it only ends the scan. The next one talks where the radio was before.
    r.tap("AB", "AB")
    r.run_ms(6_000)
    r.talk(300, after_ms=300)
    same(len(r.sent), 2, "transmissions, with nobody there")
    at(r, family(12), "back where it was")
    r.talk(300, after_ms=100)
    same([s.hz for s in r.sent[2:]], [family(12)], "and from there")
    return f"hears either one after {late:.0f} ms at most"


def test_hands_free():
    """Hold 4, "VOX": a voice switches the transmitter on, and a pause switches it off."""
    quiet, voice = 0x180, 0x600
    r = owned(on_air=[Voice(family(1), -85, every=15, lasts=2)])
    r.mic = quiet
    r.run_ms(2_500)
    r.hold("4")
    r.tap("MENU", "MENU", "EXIT")  # medium
    r.run_ms(1_500)
    same(r.sent, [], "transmissions while it's quiet")
    r.mic = voice
    late = until(r, lambda: r.sent, 200)
    r.run_ms(1_000)
    r.mic = quiet
    r.run_ms(900)
    assert r.rf.sending, "a short pause ends it"
    after = until(r, lambda: not r.rf.sending, 1_000)
    s, = r.sent
    same((s.hz, s.path), (family(1), "UHF"), "the transmission")
    # Somebody else talks: it waits for them. The microphone hears the speaker then.
    until(r, lambda: r.speaker, 12_000)
    r.mic = voice
    until(r, lambda: not r.speaker, 3_000)
    same(len(r.sent), 1, "transmissions while somebody else talks")
    until(r, lambda: len(r.sent) == 2, 1_500)
    r.mic = quiet
    r.run_ms(3_000)
    assert not r.rf.sending
    # With an ear on the microphone the receiver doesn't sleep.
    r.run_ms(8_000)
    same(asleep(r), 0, "ms asleep")
    # A noise that doesn't stop: the red key ends it for good, in the middle of the transmission.
    r.mic = voice
    until(r, lambda: r.rf.sending, 1_500)
    r.hold("EXIT")
    r.run_ms(100)
    assert not r.rf.sending, "the red key doesn't end it"
    before = len(r.sent)
    r.run_ms(5_000)
    same(len(r.sent), before, "transmissions after holding the red key")
    return f"on after {late:.0f} ms, off {900 + after:.0f} ms after the last word"


def test_the_button_and_an_arrow_at_once():
    """Hands-free: a voice holds the transmitter. A finger lets go of an arrow, and the talk button goes down at the same moment. Until 0.8.0 the radio could go on sending on the old channel, with the new one on the screen."""
    r = owned(hands_free=3)
    r.run_ms(1_500)
    for off in range(4, 32, 3):
        r.mic = 0xC00
        until(r, lambda: r.rf.sending, 2_000)
        r.run_ms(100)
        r.key = "UP"
        r.run_ms(60)
        # The arrow counts when it's let go, and the button after 25 ms.
        r.cable.pressed()
        r.thumb = True
        r.run_ms(off)
        r.key = None
        # A transmission that ends takes its time, and then there's the next one.
        r.run_ms(500)
        assert r.rf.sending, f"it doesn't send with the button down ({off} ms)"
        on = r.rf.sending.hz
        r.mic, r.thumb = 0x180, False
        until(r, lambda: not r.rf.sending, 3_000)
        r.run_ms(200)
        same(on, round(r.mhz * 1e6), f"where it sent, and the channel on the screen ({off} ms)")


def test_talking_while_a_computer_looks():
    """A program on a computer asks for one picture after the other, as soon as it has one. Whoever lets go of the button is off the air as soon as always, and the watchdog gets what it needs."""
    r = owned(group=1, memory=load_lists(calibrated()), zips=(98101,))
    r.run_ms(2_000)
    came = pictures = still = 0

    def looks():
        """Four milliseconds. It asks again 20 ms after the last byte of a picture, or after a second without any."""
        nonlocal came, pictures, still
        r.run_ms(4)
        still = still + 1 if len(r.cable.said) == came else 0
        came = len(r.cable.said)
        if still >= (5 if came else 250) and not r.cable.coming:
            pictures, came, still = pictures + (came > 1_000), 0, 0
            r.cable.said.clear()
            r.cable.send(frame(b"S"))
    for _ in range(600):
        looks()
    assert pictures > 1, "no pictures"
    r.key, t = "PTT", r.t_us
    while not r.rf.sending:
        looks()
        assert r.t_us - t < 2_000_000, "the button doesn't get through"
    for _ in range(175):
        looks()
    r.key, t = None, r.t_us
    while r.rf.sending:
        looks()
        assert r.t_us - t < 3_000_000, "it stays on the air"
    late = (r.t_us - t) / 1000
    assert late < 400, f"off the air only {late:.0f} ms after the button"
    # And twelve questions at once.
    r.run_ms(700)
    r.hungry, t = 0, r.t_us
    r.cable.send(frame(b"S") * 12)
    until(r, lambda: r.hungry > 100_000, 9_000)
    assert r.hungry < 1_000_000, f"the watchdog waited {r.hungry / 1000:.0f} ms"
    return f"off {late:.0f} ms after the button, the watchdog waited {r.hungry / 1000:.0f} ms"


def test_talking_out_of_an_app():
    """The talk button sends from every app, and whatever the app has set up in the chip ends before that. Until 0.8.0 the counter of "Match a radio" ran on beside the voice, "Learn Morse" let its 700 Hz and the microphone out
    together for a moment, and the beep at the start that the owner has chosen stayed away, as it did when somebody talked out of a hidden radio's call."""
    for name in ("match", "learn", "hide"):
        r = owned(memory=said_who(load_lists(calibrated())), zips=(98101,), group=1, both=12)
        r.run_ms(500)
        if name == "match":
            r.tap("MENU", "UP", "MENU")
        else:
            app(r, name, *(("DOWN", "MENU") if name == "hide" else ()))
        if name == "hide":
            until(r, lambda: r.rf.sending, 20_000)
        r.run_ms(1_500)
        r.hums.clear()
        r.key = "PTT"
        until(r, lambda: r.rf.sending, 1_500)
        r.run_ms(900)
        same(r.rf.regs.get(0x32, 0) & 1, 0, f"{name}: the counter of frequencies")
        assert any(v for _, v in r.hums), f"{name}: no beep at the start"
        assert r.lights[0], f"{name}: no red light"
        r.key = None
        until(r, lambda: not r.rf.sending, 1_500)
        # Nothing between the two beeps but the voice.
        assert any(what == "voice" and ms > 400 for what, ms in r.sent[-1].sounds), f"{name}: {r.sent[-1].sounds}"


def test_a_hidden_radio_is_dark():
    """Also if its owner has the light on all the time, and it doesn't blink when a call begins: whoever looks for it in the dark would see that. A key lights it up again."""
    r = owned(memory=said_who(calibrated()), group=1)
    r.hold("6")
    r.tap("MENU", "MENU", "MENU", "EXIT")
    r.run_ms(61_000)
    assert r.light, "the light isn't on all the time"
    app(r, "hide")
    red, plain = [], r._set_odt

    def told(port, new):
        if port == "A" and (r.odt["A"] ^ new) & 1 << 13:
            red.append(r.t_us)
        plain(port, new)
    r._set_odt = told
    r.tap("DOWN", "MENU")
    r.run_ms(3_000)
    assert r.light, "dark before anybody has read what it says"
    until(r, lambda: not r.light, 14_000)
    until(r, lambda: len(r.sent) > 1, 120_000)
    r.run_ms(3_000)
    assert not r.light and not red, f"it shines: {len(red)} changes of the red light"
    # It ends the call first.
    r.tap("UP", after_ms=600)
    assert r.light, "a key doesn't light it up"
    r.run_ms(17_000)
    assert not r.light, "it doesn't go dark again"


MUSIC = 5  # the group's number in the list, for somebody who uses all of them


def music(r):
    """The FM station in the speaker, or 0. Its chip can play with the speaker off, and the speaker can be on without it."""
    return r.fm.hz if r.speaker and r.fm.loud and r.fm.station() else 0


def test_touch_tones():
    """The talk button is down, and fingers press other keys: a repeater understands every one of them, and whoever dials hears it. Between them there's the
    voice, and the wave is on the air all the time."""
    r = owned(uses=7, group=1)
    r.run_ms(500)
    keys = ["1", "4", "6", "*", "0", "#", "9", "MENU", "UP", "DOWN", "EXIT"]
    r.dial(*keys)
    same(len(r.sent), 1, "transmissions")
    tones = [s for s in r.sent[0].sounds if s[0] != "voice"]
    same("".join(s for s, _ in tones), "146*0#9ABCD", "what a repeater hears")
    assert all(110 <= ms <= 135 for _, ms in tones), tones
    gaps = [ms for s, ms in r.sent[0].sounds[2:-2] if s == "voice"]
    assert len(gaps) == len(keys) - 1 and min(gaps) >= 85, gaps
    at(r, 146_520_000, "where it is afterwards")
    # Not a tone any more: only the modem that waits for digital voices uses this now.
    assert r.rf.regs[0x70] in (0, 0x00E0) and not r.speaker and r.rf.regs[0x30] & 1, "it doesn't listen again"
    # Quick fingers. And the last key is still down when the button is let go: it's no channel number.
    r.dial("7", "7", "3", ms=40, pause=70)
    tones = [s for s in r.sent[-1].sounds if s[0] != "voice"]
    same("".join(s for s, _ in tones), "773", "quick ones")
    assert all(ms >= 95 for _, ms in tones) and all(ms >= 55 for s, ms in r.sent[-1].sounds if s == "voice"), r.sent[-1].sounds
    screen = r.snap()
    r.thumb = True
    r.run_ms(300)
    r.key = "8"
    r.run_ms(200)
    r.thumb = False
    r.run_ms(300)
    r.key = None
    r.run_ms(1_500)
    same([s for s, _ in r.sent[-1].sounds], ["voice", "8", "voice"], "the end of it")
    assert r.snap() == screen and r.rf.regs[0x70] in (0, 0x00E0) and not r.speaker, "the key counted once more"
    return f"tones of {tones[0][1]} ms for a key that's down for 40"


def directly(r):
    """On a repeater's channel: the fifth line of its options."""
    r.tap("MENU", *["DOWN"] * 4, "MENU")


def test_hear_directly():
    """The nearest repeater, and somebody who talks through it from close by: "Hear directly" in the options hears them without it. Talking goes through the repeater, and
    after that it listens there again."""
    out, into = 444_550_000, 449_550_000
    r = owned(memory=load_lists(calibrated()), zips=[98101], group=1, at=(1, 4), on_air=[Voice(into, -95, tone=1035)])
    r.run_ms(2_500)
    at(r, out, "the repeater")
    assert not r.speaker
    directly(r)
    until(r, lambda: r.speaker, 700)
    at(r, into, "the other person")
    r.talk(400)
    same([(s.hz, s.tone) for s in r.sent], [(into, 1035)], "how it answers")
    at(r, out, "after talking")
    directly(r)
    until(r, lambda: r.speaker, 700)
    directly(r)
    r.run_ms(300)
    at(r, out, "back again")
    assert not r.speaker


def test_music():
    """FM stations by name, in the order of the dial. The other chip plays them, and a call on the last channel goes first."""
    kexp, kuow = 90_300_000, 94_900_000
    talks = [Voice(kexp, -50), Voice(kuow, -60), Voice(family(5), -85, every=20, lasts=2)]
    r = owned(memory=load_lists(calibrated()), on_air=talks, zips=[98101])
    r.run_ms(2_500)
    same(r.fm.said, [(r.fm.said[0][0], 0)], "the first word to the music chip")
    r.tap("5")
    r.run_ms(4_000)
    r.tap("BAND", str(MUSIC))
    r.run_ms(300)
    for _ in range(40):
        if r.fm.hz == kexp:
            break
        assert not music(r) and not r.speaker, "noise between the stations"
        r.tap("UP")
        r.run_ms(200)
    late = until(r, lambda: music(r) == kexp, 400)
    at(r, family(5), "where calls come in")
    # Twenty seconds, one call: the music stops for it, and comes back.
    r.run_ms(500)
    until(r, lambda: r.t_us > 20_000_000, 20_000)
    same(music(r), kexp, "the music")
    hears = until(r, lambda: r.speaker and not r.fm.on, 900)
    r.run_ms(1_000)
    assert r.speaker and r.rf.regs[0x47] & 0x0F00 == 0x0100, "no voice from channel 5"
    r.run_ms(1_500)
    assert not r.speaker
    r.talk(300, after_ms=100)
    same([s.hz for s in r.sent], [family(5)], "the answer")
    back = until(r, lambda: music(r) == kexp, 9_000)
    assert 5_000 < back < 7_500, back
    # The talk button in the middle of the music: silence first, then channel 5.
    r.press("PTT", ms=500, after_ms=0)
    same(([s.hz for s in r.sent], r.fm.on), ([family(5)] * 2, False), "what's sent, and whether the music is on")
    # And off: nothing plays on.
    r.run_ms(1_000)
    r.tap("BAND", "1")
    r.run_ms(200)
    assert not r.fm.on and not r.speaker, "it plays on"
    return f"plays {late:.0f} ms after the key, a call interrupts it after {hears:.0f} ms"


def test_music_after_the_weather():
    """From a station that never stops talking there's nobody to wait for. The radio chip sleeps at once, and the music has its own strength on the screen."""
    kexp = 90_300_000
    r = owned(memory=load_lists(calibrated()), on_air=[Voice(162_550_000, -90), Voice(kexp, -50)], zips=[98101])
    r.run_ms(2_500)
    r.tap("*")
    r.run_ms(4_000)
    assert r.speaker and r.green and not r.fm.on, "no weather"
    r.tap("BAND", str(MUSIC))
    r.run_ms(30)
    assert not r.speaker and not r.green, "it still hears the weather"
    frequency(r, "9", "0", "3")
    until(r, lambda: music(r) == kexp, 2_800)
    r.run_ms(500)
    strong = r.snap()
    r.rf.voices = [Voice(162_550_000, -90), Voice(kexp, -70)]
    r.run_ms(500)
    same(music(r), kexp, "the music")
    weak = r.snap()
    assert strong != weak, "the strength on the screen isn't the station's"
    r.run_ms(12_000)
    n = len(r.rf.tuned)
    r.run_ms(2_000)
    same((len(r.rf.tuned) - n, music(r)), (0, kexp), "what the radio chip does meanwhile, and the music")


def test_a_search_for_stations_after_the_weather():
    """Music plays and no channel has to be guarded: then the receiver rests. A search for the next station took that for a nap, and stood still until somebody pressed a key."""
    far = 94_900_000
    r = owned(memory=load_lists(calibrated()), on_air=[Voice(162_550_000, -60), Voice(far, -50)], zips=[98101])
    r.run_ms(2_500)
    r.tap("*")
    r.run_ms(4_000)
    frequency(r, "8", "8", "5")
    r.run_ms(2_800)
    r.hold("UP")
    late = until(r, lambda: music(r) == far, 40_000)
    return f"64 stations further on in {late / 1000:.0f} s"


def test_a_call_in_a_menu():
    """Music, a menu is open, and somebody calls: the menu stays, the music stops at once, and it's back right after them."""
    kexp = 90_300_000
    r = owned(on_air=[Voice(kexp, -50), Voice(family(5), -85, every=6, lasts=2, at=12)])
    r.run_ms(1_500)
    r.tap("5")
    r.run_ms(4_000)
    frequency(r, "9", "0", "3")
    until(r, lambda: music(r) == kexp, 2_800)
    r.tap("MENU")
    r.run_ms(200)
    menu = r.snap()
    for _ in range(2):
        until(r, lambda: not r.fm.on, 9_000)
        r.run_ms(200)
        assert r.speaker and r.rf.regs[0x47] & 0x0F00 == 0x0100, "no voice from channel 5"
        back = until(r, lambda: music(r) == kexp, 2_500)
    assert r.snap() == menu, "the menu is gone"
    r.tap("EXIT")
    until(r, lambda: not r.fm.on, 9_000)
    r.run_ms(1_000)
    at(r, family(5), "the call")
    assert r.snap() != menu
    return f"the music is back {back - 1_800:.0f} ms after the last word"


def test_an_open_squelch():
    """Squelch 0: noise all the time, on purpose. FM stations play without it, and the storm alert comes through."""
    station = Voice(162_550_000, -85, storm=20)
    r = owned(memory=load_lists(calibrated()), on_air=[station, Voice(90_300_000, -50)], zips=[98101], storm=1, squelch=0)
    r.run_ms(2_500)
    r.tap("5")
    r.run_ms(4_000)
    assert r.speaker, "no noise"
    frequency(r, "9", "0", "3")
    until(r, lambda: music(r) == 90_300_000, 2_800)
    r.run_ms(3_000)
    same(music(r), 90_300_000, "the music")
    r.tap("BAND", "1")
    until(r, lambda: r.t_us > 19_000_000, 20_000)
    # Not in the middle of a glance at the weather station: that takes less than half a second, and there's no sound.
    until(r, lambda: r.speaker, 600)
    at(r, family(5), "where it is before the storm")
    until(r, lambda: r.t_us > 26_000_000, 10_000)
    for _ in range(20):
        r.run_ms(100)
        at(r, station.hz, "where it is six seconds later")
        assert r.speaker


def test_storm_alert():
    """Now and then a look at the nearest weather station, and nobody notices. Its alarm brings the radio there, and the owner hears the rest of it."""
    station = Voice(162_550_000, -85, storm=20)
    talks = [station, Voice(family(5), -85, every=40, lasts=6, at=8)]
    r = owned(memory=load_lists(calibrated()), on_air=talks, zips=[98101], storm=1)
    r.run_ms(2_500)
    r.tap("5")
    r.rf.tuned.clear()
    r.rf.tuned_at.clear()
    until(r, lambda: r.t_us > 7_900_000, 20_000)
    looks = [t for hz, t in zip(r.rf.tuned, r.rf.tuned_at) if hz == station.hz]
    assert 1 <= len(looks) <= 2 and not r.speaker, looks
    # Six seconds of somebody on channel 5: not a word of it gets lost.
    until(r, lambda: r.speaker, 700)
    n = len(r.rf.tuned)
    r.run_ms(5_000)
    assert r.speaker and len(r.rf.tuned) == n, "it cuts into a voice"
    # With the battery saver at work, the alarm.
    until(r, lambda: r.t_us > 20_000_000, 20_000)
    assert not r.speaker
    late = until(r, lambda: r.speaker, 6_000)
    at(r, station.hz, "where it is")
    r.run_ms(12_000)
    assert r.speaker, "it doesn't stay for the message"
    r.tap("EXIT")
    r.run_ms(100)
    at(r, family(5), "back again")
    return f"{late / 1000:.1f} s after the alarm begins, of the ten it lasts"


def test_storm_alert_while_the_battery_saver_sleeps():
    """The station is on the air all day, and the receiver sleeps all the same. Three alarms, each at another moment of that: every one is heard within six seconds."""
    alarms, late, share = (45.0, 100.3, 155.7), [], []
    station = Voice(162_550_000, -85)
    station.alarm = lambda now: any(a <= now < a + 10 for a in alarms)
    r = owned(memory=load_lists(calibrated()), on_air=[station], zips=[98101], storm=1)
    r.tap("5")
    for a in alarms:
        r.run_ms((a - 25) * 1_000 - r.t_us / 1_000)
        before, began = asleep(r), r.t_us
        r.run_ms(a * 1_000 - r.t_us / 1_000)
        share.append((asleep(r) - before) / ((r.t_us - began) / 1_000))
        late.append(until(r, lambda: r.speaker, 6_500))
        at(r, station.hz, "where it is")
        r.run_ms(12_000)
        r.tap("EXIT")
        r.run_ms(100)
        at(r, family(5), "back again")
    assert min(share) > 0.5, f"asleep {share}"
    return f"asleep {min(share):.0%} of the time, heard after {', '.join(f'{x / 1_000:.1f}' for x in late)} s"


def test_a_beep_is_no_storm():
    """A forecaster's beeps have the right pitch, but none of them lasts. Nobody hears anything of that. It looks every four seconds, so after thirteen looks it has begun at every moment of a beep. In half
    that time it was luck whether the alarm went off."""
    station = Voice(162_550_000, -85)
    r = owned(memory=load_lists(calibrated()), on_air=[station], zips=[98101], storm=1)
    station.alarm = lambda now: now % 1.3 < 0.7
    r.run_ms(56_000)
    looks = sum(hz == station.hz for hz in r.rf.tuned)
    assert looks >= 13 and not r.sounds, (looks, r.sounds)


def test_music_by_hand():
    """Frequency mode, 9 0 3: the station at 90.3. With the arrow held it goes on to the next one there is."""
    r = owned(on_air=[Voice(90_300_000, -50), Voice(91_700_000, -72)])
    r.run_ms(2_000)
    frequency(r, "9", "0", "3")
    until(r, lambda: music(r) == 90_300_000, 2_800)
    r.hold("UP")
    until(r, lambda: music(r) == 91_700_000, 7_000)
    r.run_ms(3_000)
    same(music(r), 91_700_000, "where the scan stays")
    # A beep over the music doesn't switch it off.
    r.tap("MENU")
    r.run_ms(300)
    same(music(r), 91_700_000, "after a key")


def test_a_search_in_a_noisy_place():
    """At a computer noise alone can be as strong as a station somewhere else: on Kara's desk 205 of 206 frequencies were, and the search stopped at each of them. Now it stops only on top of a hill, and is silent until then."""
    dial = {88_500_000: -52, 90_300_000: -57, 94_900_000: -46, 98_100_000: -55, 106_100_000: -50}
    r = owned(memory=load_lists(calibrated()), on_air=[Voice(hz, dbm) for hz, dbm in dial.items()], zips=[98101])
    r.fm.noise = lambda chan: 41 + chan * 7 % 3
    r.run_ms(2_000)
    frequency(r, "9", "0", "1")
    r.run_ms(3_500)
    assert r.speaker, "by hand one hears what's there, noise too"
    took = []
    for arrow, all in (("UP", [90_300_000, 94_900_000, 98_100_000, 106_100_000, 88_500_000]), ("DOWN", [106_100_000, 98_100_000, 94_900_000])):
        for want in all:
            tuned = len(r.fm.said)
            r.hold(arrow)
            took.append(until(r, lambda: r.speaker, 21_000))
            same(r.fm.hz, want, f"where it stops, {arrow}")
            odd = [hz for _, hz in r.fm.said[tuned:] if hz // 100_000 % 2 == 0]
            assert not odd, f"American stations are on odd tenths, and it was at {odd}"
            r.run_ms(700)
            same(music(r), want, "where it stays")
    return f"eight stations, {max(took) / 1000:.1f} s for the longest way"


def test_noise_alone_never_transmits():
    """The loudest noise there is, all over the radio, by somebody who may talk everywhere. Hands-free is off, as in every new radio."""
    r = owned(uses=7)
    r.mic = 0xFFF
    for keys in ("7", "UP", "MENU", "EXIT", "BAND", "2", "EXIT", "VM", "146520", "SIDE1", "EXIT", "#", "DOWN", "EXIT", "*", "AB", "BAND", "0", "EXIT"):
        if keys == "VM":
            r.hold("VM")
        r.tap(*([keys] if len(keys) < 6 else keys))
        r.run_ms(400)
    # Its channel goes on the watch list, and then that's scanned.
    r.hold("AB")
    r.tap("AB", "AB")
    r.run_ms(11_000)
    r.hold("EXIT")
    r.tap("BAND", "1", "1")
    r.run_ms(1_200)
    r.talk(300, after_ms=1_000)
    same(len(r.sent), 1, "transmissions, one of them with the button")
    assert r.sent[0].seconds < 0.8, r.sent


def test_more_power_than_the_rules():
    """Channel 8 is low, as the rules have it, until its owner says otherwise. Then the output stage gets the factory's numbers for high, there and nowhere else, and
    also after the radio was off."""
    r = owned(FAMILY | GMRS, power=(2, 2))
    r.tap("8", after_ms=1_300)
    r.talk(200)
    r.tap("MENU", "DOWN", "MENU")
    r.run_ms(3_000)
    r.talk(200)
    r.tap("9", after_ms=1_300)
    r.talk(200)
    r.tap("1", "6")
    r.talk(200)
    r.tap("8", after_ms=1_300)
    again = Radio(nor=r.turn_off())
    again.run_ms(1_000)
    again.talk(200)
    same([(s.hz, s.drive) for s in r.sent + again.sent], [(family(8), LOW + 6), (family(8), HIGH + 6), (family(9), LOW + 6), (family(16), HIGH + 6), (family(8), HIGH + 6)],
         "channels, and what the output stage may draw")


# --- radio sense ---

def test_radio_sense():
    """Stations that are in no list: it stops there, says what it found, and goes on. What it found is a group of its own."""
    air = [Voice(146_595_000, -88, tone=1230), Voice(462_637_500, -80, tone="023"), Voice(464_325_000, -97), Voice(447_962_500, -90, tone=1000)]
    r = owned(on_air=air)
    r.tap("BAND", "0")
    began, stops = r.t_us, []
    while r.t_us < began + 60e6 and len(stops) < len(air):
        r.run_ms(100)
        f = round(r.mhz * 1e6)
        if r.speaker and f not in [s[0] for s in stops]:
            stops.append((f, (r.t_us - began) / 1e6))
        if r.speaker:
            r.tap("UP")  # on to the next one
    same(sorted(f for f, _ in stops), sorted(v.hz for v in air), "what it stopped on")
    r.tap("EXIT")
    at(r, family(1), "back where it was")
    r.tap("BAND", "0")
    r.tap("1")
    r.run_ms(500)
    at(r, stops[0][0], "the first find is a channel now")
    # Nobody there: it goes on and on, and stays silent.
    r.rf.voices = []
    r.hold("UP")
    r.sounds.clear()
    n = len(r.rf.tuned)
    r.run_ms(3_000)
    look = (r.rf.tuned_at[-1] - r.rf.tuned_at[n]) / (len(r.rf.tuned) - 1 - n)
    same(r.sounds, [], "sounds, with nothing but noise on the air")
    assert look < 7, f"{look:.1f} ms for each look"
    return f"all found within {stops[-1][1]:.0f} s, {look:.1f} ms for each of the 3210 looks of a round"


def test_radio_sense_repeater():
    """A repeater it has found by itself: it talks back with the band's shift and the tone it heard."""
    r = owned(on_air=[Voice(442_962_500, -92, tone=1148)])
    r.tap("BAND", "0")
    began = r.t_us
    while not r.speaker and r.t_us < began + 90e6:
        r.run_ms(100)
    at(r, 442_962_500, "found")
    r.tap("MENU")
    r.run_ms(200)
    r.talk(200)
    same([(s.hz, s.tone) for s in r.sent], [(447_962_500, 1148)], "talks to the repeater")
    return f"found after {(r.t_us - began) / 1e6:.0f} s"


# --- where am I? ---

def around(lat, lon, seed=5, hill=7, house=0):
    """All FM stations and weather stations as they come in at a place, hills in between: by how far each one reaches, and how far away it is."""
    here, rnd, out = {"lat": lat, "lon": lon}, random.Random(seed), []
    weaker = lambda d: 33 * math.log10(max(d, 0.7)) + 0.26 * d
    for s in plain("fm"):
        d = miles(here, s) if abs(float(s["lat"]) - lat) < 1.5 else 999
        if d < 100:
            level = 36 - house + weaker(float(s["reach"])) - weaker(d) + rnd.gauss(0, hill)
            if level > 15:
                out.append(Voice(87_900_000 + int(s["channel"]) * 200_000, min(level, 80) - 107))
    channels = [162_550_000, 162_400_000, 162_475_000, 162_425_000, 162_450_000, 162_500_000, 162_525_000]
    for s in plain("weather"):
        d = miles(here, s) if abs(float(s["lat"]) - lat) < 1.5 else 999
        if d < 90:
            out.append(Voice(channels[int(s["channel"]) - 1], -100 - house + weaker(40) - weaker(d) + rnd.gauss(0, hill)))
    return out


def kept_zips(r):
    """The ZIP codes of the five places, and which one the radio is at, as it has written them down."""
    records = [bytes(r.nor.mem[at:at + 128]) for at in range(OURS, OURS + 0x4000, 128)]
    d = max((b for b in records if b[0] == 0xB7), key=lambda b: struct.unpack_from("<I", b, 2)[0])[6:]
    return [int.from_bytes(d[67 + 3 * i:70 + 3 * i], "little") for i in range(5)], d[113]


def test_where_am_i():
    """Downtown Denver, and the radio thinks that it's in Seattle. It goes through the dial without a sound, compares that with the whole country, and the green key writes down where it is. While it thinks, the processor's work
    takes its time here."""
    if not plain("fm"):
        return "skipped: no lists/us-plain (python3 lists/build.py --get makes it)"
    r = owned(memory=load_lists(calibrated()), zips=(98101,), on_air=around(39.74, -104.99))
    app(r, "position")
    r.run_ms(300)
    assert not r.fm.on, "it listens before anybody wants it to"
    sounds, said, asked, began = len(r.sounds), len(r.fm.said), r.fm.asked, r.t_us
    r.tap("MENU")
    until(r, lambda: r.fm.hz == 108_000_000, 40_000)
    until(r, lambda: not r.fm.on, 400)
    heard = (r.t_us - began) / 1e6
    steps = r.fm.said[said:]
    same([hz for _, hz in steps], [*range(87_800_000, 108_000_001, 100_000), 0], "the steps of the dial, and then it's off")
    apart = [b[0] - a[0] for a, b in zip(steps, steps[1:])]
    assert 150 <= min(apart) and max(apart) < 175, f"{min(apart)} to {max(apart)} ms for a step"
    same((len(r.sounds), r.speaker), (sounds, False), "was there a sound, and is there one")
    # Each question goes over a wire beside its antenna.
    same(r.fm.asked - asked, 203, "how often the chip was asked how strong that is")
    # It thinks, with the radio back on its channel, and a key still has an answer meanwhile.
    r.work()
    thinks, r.blind = r.t_us, 0
    screen = lambda: tuple(r.lcd.fb[W * 20:W * 34])
    r.run_ms(600)
    comparing = screen()
    until(r, lambda: screen() != comparing, 30_000)
    thought = (r.t_us - thinks) / 1e6
    r.run_ms(300)
    r.tap("MENU", "MENU")
    # It writes down what has stayed the same for a while.
    r.run_ms(4_500)
    zips, place = kept_zips(r)
    same((zips[0], place, zips[4] // 100 in (800, 801, 802, 803, 804)), (98101, 4, True), f"home, where it is, and is that Denver: {zips}")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"listens {heard:.1f} s, thinks {thought:.1f} s, {zips[4]}; at most {r.blind / 1_000:.0f} ms without a look at the keys"


def test_where_am_i_beside_music():
    """Somebody hears an FM station and asks where they are. The station is silent while the radio listens all over the dial, and plays again afterwards. Whoever stops it has it back at once, and whoever presses the talk button
    meanwhile talks on their own channel, with that chip off."""
    station = 90_300_000
    r = owned(memory=load_lists(calibrated()), zips=(98101,), on_air=[Voice(station, -50), Voice(94_900_000, -45)])
    r.tap("BAND", "5")
    until(r, lambda: r.fm.hz == station or (r.tap("UP", after_ms=300), False)[1], 20_000)
    until(r, lambda: music(r) == station, 900)
    app(r, "position")
    r.run_ms(600)
    same(music(r), station, "in the list and before it begins it plays on")
    r.tap("MENU")
    r.run_ms(100)
    sounds = len(r.sounds)
    r.run_ms(3_000)
    same((len(r.sounds), r.speaker, r.fm.on), (sounds, False, True), "while it listens")
    r.tap("EXIT")
    until(r, lambda: music(r) == station, 900)
    # On a channel where one may talk.
    r.hold("EXIT")
    r.tap("BAND", "1", "5")
    r.run_ms(1_500)
    app(r, "position")
    r.tap("MENU")
    r.run_ms(2_000)
    assert r.fm.on, "it doesn't listen"
    r.talk(500)
    same(([s.hz for s in r.sent], r.fm.on), ([family(5)], False), "what's sent, and whether the other chip is on")
    r.run_ms(500)
    at(r, family(5), "where it listens then")
    assert not r.fm.on and r.stack_used() < STACK


def test_wild_keys_while_it_finds_itself():
    """And what it was doing just then doesn't matter. Nothing of the factory's changes, nor of the lists."""
    r = owned(memory=load_lists(calibrated()), zips=(98101,), on_air=[*around(47.25, -122.44), Voice(family(3), -70, every=2, lasts=1)])
    before = bytes(r.nor.mem)

    def opens(r, n):
        app(r, "position", *["MENU"] * (n % 3 > 0))
        # Once until it thinks, or has an answer.
        r.run_ms((0, 200, 33_500, 38_000)[n % 4] if n < 8 else 500)
    said = wild_keys(r, 21, 120, opens, [*ANY_KEY, "MENU", "EXIT"])
    assert bytes(r.nor.mem[0x8000:0x14_C000]) == before[0x8000:0x14_C000], "something of the factory's has changed, or of the lists"
    return said


# --- what's fetched from the memory chip ---

# Three repeaters, two of them in no list. A real signal is wider than the raster of the picture's looks.
ON_TWO_METERS = [Voice(146_960_000, -84, half=9_000), Voice(145_330_000, -97, half=9_000), Voice(147_555_000, -92, half=9_000)]


SMALL, BAND, MATCH, EDIT, TEXTING, SIDEBAND, KEYING, EXAM, SETTINGS = range(9)  # the numbers of the parts


# The apps, in the order of their list. The drawings of their pictures are in the same.
NAMES = re.findall(r"^(\w+) [0-9A-F]{6}$", (pathlib.Path(__file__).parents[1] / "core/src/ui/icons.txt").read_text(), re.M)


def mark(r, name):
    """The orange key, and down to that app."""
    r.tap("VM", *["DOWN"] * NAMES.index(name))


def app(r, name, *then, **k):
    """And into it. `then` are the keys after that."""
    mark(r, name)
    r.tap("MENU", *then, **k)


def see_the_band(r):
    app(r, "band")


def test_the_picture_of_the_band():
    r = owned(memory=load_lists(calibrated()), zips=(98101,), on_air=ON_TWO_METERS)
    r.tap("BAND", "2")
    before = r.snap()
    see_the_band(r)
    assert r.fetched() == BAND and r.snap() != before, "the picture isn't there"
    r.sounds.clear()
    n = len(r.rf.tuned)
    r.run_ms(5_000)
    look = (r.rf.tuned_at[-1] - r.rf.tuned_at[n]) / (len(r.rf.tuned) - 1 - n)
    same((r.sounds, r.sent), ([], []), "sounds and transmissions")
    assert r.light, "the light goes out while one looks at it"
    # Green: the strongest one, and all that the list knows of it.
    r.tap("MENU")
    r.run_ms(600)
    at(r, 146_960_000, "the strongest")
    r.talk(200)
    same([(s.hz, s.tone) for s in r.sent], [(146_360_000, 1035)], "through the repeater")
    # The arrows go to the next one. In no list, but exactly on its frequency.
    see_the_band(r)
    r.run_ms(4_000)
    r.tap("DOWN")
    r.run_ms(1_000)
    r.tap("MENU")
    r.run_ms(600)
    at(r, 145_330_000, "the next one down")
    assert r.speaker, "nothing to hear there"
    r.hold("VM")
    # Somebody talks there, so it looks for a digital voice first, and for that it listens a little lower.
    r.run_ms(600)
    at(r, 146_960_000, "orange, held, leads back")
    # Red, the side key, and the talk button lead out of it. Red goes back step by step: the list, the options, the channel.
    see_the_band(r)
    r.run_ms(400)
    r.tap("EXIT")
    same(r.fetched(), SMALL, "the list of the apps")
    at(r, 146_960_000, "red: nothing has changed")
    r.tap("EXIT", "EXIT", "SIDE1", "SIDE1")
    see_the_band(r)
    r.run_ms(400)
    r.tap("SIDE1")
    r.run_ms(300)
    at(r, 146_960_000, "the side key: nothing has changed")
    see_the_band(r)
    r.run_ms(2_000)
    r.talk(300)
    same([(s.hz, s.tone) for s in r.sent][1:], [(146_360_000, 1035)], "the button in the middle of it")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    round_ = look * 320 / 1000
    assert round_ < 2.2, f"{round_:.1f} s for a round"
    return f"{look:.1f} ms a look, so a round of the usual width takes {round_:.1f} s; the stack used {r.stack_used()} bytes"


def test_the_picture_of_the_band_with_a_weak_one():
    """Far away, and beside somebody who's much stronger: it has its exact frequency and its name all the same. Nothing but the difference to the noise counts."""
    r = owned(memory=load_lists(calibrated()), zips=(98101,), on_air=[Voice(146_520_000, -104, half=9_000), Voice(146_960_000, -78, half=9_000)])
    r.tap("BAND", "2", "4")
    see_the_band(r)
    r.run_ms(200)
    for _ in range(40):  # to the piece of the band where they are
        if any(144e6 <= f < 148e6 for f in r.rf.tuned[-3:]):
            break
        r.tap("DOWN")
        r.run_ms(60)
    r.run_ms(4_000)
    r.tap("DOWN")
    r.run_ms(1_200)
    r.tap("MENU")
    r.run_ms(500)
    at(r, 146_520_000, "the weak one")
    # It's a channel like any other: the arrow leads to the next one of the group. A frequency without a name would only go one step.
    r.tap("DOWN")
    assert abs(r.mhz - 146.52) > 0.1, f"it had no name: {r.mhz}"


def test_the_picture_of_the_band_needs_its_part():
    """It isn't there, it's damaged, or it was made with another version: the radio says so, and works."""
    whole = bytes(remember(said_who(load_letters(load_lists(calibrated())), b""), GMRS | HAM | FAMILY, zips=(98101,)))
    missing, damaged, last = bytearray(whole), bytearray(whole), bytearray(whole)
    at_, part = parts()[BAND]
    at_, end = APPS + at_, APPS + at_ + len(part)
    missing[at_:end] = b"\xFF" * len(part)
    damaged[at_ + 700] ^= 4
    last[end - 1] ^= 0x80
    shown = []
    for nor in (missing, damaged, last):
        r = started(nor=bytes(nor), on_air=ON_TWO_METERS)
        r.tap("BAND", "2")
        see_the_band(r)
        r.run_ms(200)
        shown.append(r.snap())
        n = len(r.rf.tuned)
        r.run_ms(500)
        same(len(r.rf.tuned), n, "looks around although nobody can draw them")
        r.tap("EXIT")
        r.tap("BAND", "1", "7")
        r.run_ms(1_200)
        at(r, family(7), "and the radio works")
    assert shown[0] == shown[1] == shown[2], "three different answers"
    r = started(nor=whole, on_air=ON_TWO_METERS)
    r.tap("BAND", "2")
    see_the_band(r)
    r.run_ms(200)
    assert r.snap() != shown[0], "it says so although everything is there"


def test_a_computer_while_the_band_is_shown():
    """The computer presses keys there and copies the picture. When it begins to work on the memory chip, the picture gives way."""
    r = owned(memory=load_lists(calibrated()), zips=(98101,), on_air=ON_TWO_METERS)
    r.tap("BAND", "2")
    see_the_band(r)
    r.run_ms(5_000)
    r.cable.said.clear()
    r.cable.send(frame(b"S"))
    r.run_ms(900)
    said = bytes(r.cable.said)
    dots, i = {}, 6 + 2
    while said[i] != 255:
        x, y, w, h = said[i:i + 4]
        i += 4
        k = 0
        while k < w * h:
            n, c = said[i], said[i + 1] << 8 | said[i + 2]
            for _ in range(n):
                dots[x + k % w, y + k // w] = c
                k += 1
            i += 3
    copy = [dots.get((x, y)) for y in range(128) for x in range(160)]
    now = r.snap()
    differ = sum(a != b for a, b in zip(copy, now))
    assert differ < 1_600, f"{differ} dots of the copy are different"
    # Green by cable, on the strongest one.
    r.cable.send(frame(b"K", 12))
    r.run_ms(600)
    at(r, 146_960_000, "there")
    see_the_band(r)
    r.run_ms(500)
    same(r.fetched(), BAND, "what's there")
    # From here on the stack may have the place of what was fetched. It stays away from what the radio always remembers, below that.
    before = r.snap()
    r.cable.send(frame(b"R", 0, bytes(4)))
    r.run_ms(300)
    assert r.snap() != before, "the picture is still there"
    same(bytes(r.uc.mem_read(0x2000_0000 + RUNS_AT - 0x40, 0x40)), b"\xA5" * 0x40, "the end of that, where nothing is")


def test_a_computer_takes_over():
    """Whatever the radio is doing when a computer begins to work with it: nothing goes out any more, the radio chip transmits nothing, not even without its output stage, and the speaker is off."""
    def learning(r):
        app(r, "learn")
        r.run_ms(1_000)

    def hidden(r):
        app(r, "hide", "MENU")
        r.run_ms(3_000)
        assert r.rf.sending, "it isn't on the air"

    def hands_free(r):
        r.mic = 0x180
        r.hold("4")
        r.tap("MENU", "MENU", "EXIT")
        r.run_ms(1_500)
        r.mic = 0x600
        r.run_ms(1_000)
        assert r.rf.sending, "it isn't on the air"

    def hears(r):
        r.rf.voices = [Voice(146_520_000, -60)]
        r.run_ms(500)
        assert r.speaker, "it's silent"
    for does in (learning, hidden, hands_free, hears):
        r = owned(memory=said_who(calibrated()), group=1)
        does(r)
        r.cable.send(frame(b"R", 0, bytes(4)))
        r.run_ms(60)
        before = len(r.sent)
        r.run_ms(1_500)
        same((r.rf.sending, len(r.sent), r.speaker, r.rf.regs[0x30] & 2), (None, before, False, 0), f"{does.__name__}: on the air, transmissions, speaker, and the chip's own part")
        same(r.lights, (False, False), f"{does.__name__}: the red light and the green one")


ANY_KEY = ["UP", "DOWN", "UP", "DOWN", "BAND", "BAND", "MENU", "EXIT", "VM", "AB", "SIDE1", "SIDE2", "*", "#", *"0123456789"]


def wild_keys(r, seed, presses, opens, keys=ANY_KEY, itself=()):
    """Every key there is, for as long or as short as one likes, in a part from the memory chip. It never sends without the button, but for texts, and for what a hidden radio sends by `itself`."""
    rnd = random.Random(int(os.environ.get("SEED", seed)))
    for n in range(presses):
        if n % 10 == 0:
            r.hold("EXIT")
            r.tap("BAND", "2")
            opens(r, n // 10)
        r.press(rnd.choice(keys), ms=rnd.choice((30, 60, 120, 700)), after_ms=rnd.choice((20, 60, 400)))
    # What's still on its way out gets there. A hidden radio is ended.
    r.tap("EXIT")
    r.run_ms(2_000)
    until(r, lambda: not r.rf.sending, 1_500)  # a receipt that goes out by itself just now
    others = [s for s in r.sent if not (itself and s.hz in (146_520_000, 446_000_000, 223_500_000) and s.seconds < 14 and {x for x, _ in s.sounds} <= set(itself))]
    same([s for s in others if not s.texts], [], "transmissions without a text")
    assert all(s.seconds <= 1 and [x for x, _ in s.sounds] == ["modem"] for s in others), others
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    assert r.hungry < 1_000_000, f"the watchdog waited {r.hungry / 1000:.0f} ms"
    return f"the stack used {r.stack_used()} bytes, the watchdog waited {r.hungry / 1000:.0f} ms at most"


def test_wild_keys_in_the_band():
    r = owned(memory=load_lists(calibrated()), zips=(98101,), on_air=[*ON_TWO_METERS, Voice(162_550_000, -70, half=9_000), Voice(153_000_000, -60, every=3, lasts=1, half=9_000)])
    return wild_keys(r, 7, 50, lambda r, _: see_the_band(r))


def test_wild_keys_in_the_other_apps():
    memory = own_channels(load_lists(calibrated()))
    r = owned(memory=memory, zips=(98101,), on_air=[Voice(146_520_000, -84, every=5, lasts=2), Voice(family(1), -80, every=3, lasts=1)])
    before = bytes(r.nor.mem)

    def opens(r, n):
        mark(r, ("band", "calls", "edit")[n % 3])
        if n % 3:
            r.tap("MENU")
    said = wild_keys(r, 8, 120, opens)
    assert bytes(r.nor.mem[0x8000:0x14_C000]) == before[0x8000:0x14_C000], "something of the factory's has changed, or of the lists"
    return said


def own_channels(memory):
    """Seven of them, two in another sector, and something behind the last one that has to stay."""
    for n, (name, hz) in {1: ("Long Lake", 448_375_000), 2: ("Seattle", 146_960_000), 3: ("Cabin", 462_562_500), 9: ("Tower", 118_300_000), 128: ("Railroad", 160_800_000), 129: ("", 146_520_000),
                          1_000: ("Harbor", 156_800_000)}.items():
        write_channel(memory, n, name, hz)
    memory[32_000:32_768] = bytes(range(256)) * 3
    return memory


def test_my_channels():
    """A new name, another place, another frequency, deleting: what's in the memory chip afterwards, against a plain list. Everything else stays."""
    r = owned(memory=own_channels(load_lists(calibrated())), zips=(98101,), on_air=[])
    places, before = [1, 2, 3, 9, 128, 129, 1_000], bytes(r.nor.mem)
    want = [before[(n - 1) * 32:n * 32] for n in places]

    def there(what):
        now = bytes(r.nor.mem)
        same([now[(n - 1) * 32:n * 32] for n in places[:len(want)]], want, what)
        used = {b for n in places[:len(want)] for b in range((n - 1) * 32, n * 32)}
        assert all(now[b] == (before[b] if b >= 32_000 else 255) for b in range(0x14_C000) if b not in used), f"{what}: something else has changed"
    r.tap("BAND", "9")
    r.run_ms(500)
    app(r, "edit")
    same(r.fetched(), EDIT, "what's open")
    # The third one gets another name: "Cabin" without its last three letters, and then an n and a P.
    r.tap("DOWN", "DOWN", "MENU", "MENU", "BAND", "BAND", "BAND", "6", "6")
    r.run_ms(1_100)
    r.tap("#", "7", "#")
    r.hungry = 0
    r.tap("MENU")
    r.run_ms(900)
    busy = r.hungry / 1000
    want[2] = want[2][:20] + b"CaNp".ljust(12, b"\xff")
    there("the name")
    # It goes to the last line, over the border of two sectors and one more in between.
    r.tap("DOWN", "DOWN", "DOWN", "MENU", "UP", "UP", "UP", "MENU")
    r.run_ms(4_000)
    want.append(want.pop(2))
    there("the order")
    # The one that's there now is deleted. Its place is gone, too: the last one of the list.
    r.tap("MENU", "UP", "MENU", "MENU")
    r.run_ms(1_500)
    want.pop()
    there("deleting")
    # The radio itself is on the first one. From there straight to its frequency: "Change it".
    r.hold("EXIT")
    at(r, 448_375_000, "the first one")
    r.tap("MENU", "UP", "MENU", "DOWN", "MENU")
    r.tap(*"146940")
    r.run_ms(2_200)
    r.tap("MENU", "UP", "MENU")
    r.run_ms(1_200)
    # It was only for listening, and that's what it stays.
    want[0] = bytes.fromhex("00406914 FFFFFFFF") + want[0][8:12] + want[0][12:14] + r.nor.mem[14:15] + want[0][15:]
    there("the frequency")
    at(r, 146_940_000, "and the radio is on it")
    same(r.sent, [], "transmissions")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"the radio is busy for {busy:.0f} ms with a change; the stack used {r.stack_used()} bytes"


def test_a_long_way_through_a_thousand_channels():
    """The first one goes to the end, past all others, and the memory chip is as slow as its maker allows. The watchdog knows that the radio is at work."""
    memory = own_channels(load_lists(calibrated()))
    for n in range(1, 1_001):
        memory[(n - 1) * 32:n * 32] = memory[:20] + f"No. {n}".encode().ljust(12, b"\xff")
    r = owned(memory=memory, zips=(98101,), on_air=[])
    before = bytes(r.nor.mem)
    r.nor.ERASE = 400_000
    r.tap("BAND", "9")
    r.run_ms(500)
    app(r, "edit")
    same(r.fetched(), EDIT, "what's open")
    r.hungry = 0
    r.tap("MENU", "DOWN", "DOWN", "DOWN", "MENU", "UP", "MENU")
    r.run_ms(12_000)
    now = bytes(r.nor.mem)
    same([now[(n - 1) * 32 + 20:n * 32].rstrip(b"\xff").decode() for n in (1, 2, 999, 1_000)], ["No. 2", "No. 3", "No. 1000", "No. 1"], "the order")
    assert now[32_000:0x14_C000] == before[32_000:0x14_C000], "something else has changed"
    assert r.hungry < 2_000_000, f"the watchdog waited {r.hungry / 1000:.0f} ms"
    return f"the watchdog waited {r.hungry / 1000:.0f} ms"


def test_the_power_goes_while_channels_are_changed():
    """At a dozen moments. Turned on again, the radio has all of the old ones or all of the new ones, and in between there's no way back."""
    whole = owned(memory=own_channels(load_lists(calibrated())), zips=(98101,), on_air=[])
    old = bytes(whole.nor.mem[:0x8000])
    whole.tap("BAND", "9")
    whole.run_ms(500)
    app(whole, "edit", "DOWN", "DOWN", "DOWN", "DOWN", "MENU", "UP", "UP", "MENU", "DOWN")
    # The fifth channel, the last one of its sector, changes places with the next one, in the next sector.
    whole.press("MENU", ms=60, after_ms=0)
    states, last = [], None
    for _ in range(160):
        whole.run_ms(5)
        now = bytes(whole.nor.mem[:0x8000]), bytes(whole.nor.mem[0x15_0000:0x15_9000])
        if now != last:
            states.append(bytes(whole.nor.mem))
        last = now
    new = bytes(whole.nor.mem[:0x8000])
    a, b = 127 * 32, 128 * 32
    same((new[a:a + 32], new[b:b + 32]), (old[b:b + 32], old[a:a + 32]), "the two have changed places")
    states.append(bytes(whole.nor.mem))
    found = []
    for k in range(12):
        r = Radio(nor=states[k * (len(states) - 1) // 11], on_air=[])
        r.run_ms(1_500)
        now = bytes(r.nor.mem[:0x8000])
        assert now in (old, new), f"state {k}: neither the old channels nor the new ones"
        found.append(now == new)
    assert found == sorted(found) and True in found and False in found, found
    return f"{found.count(False)} times the old ones, then {found.count(True)} times the new ones, out of {len(states)} states"


def test_who_was_on_the_air():
    """A call on a channel, one on a frequency: both are in the list, newest first, the length counts up while somebody talks, and green leads there."""
    r = owned(memory=load_lists(calibrated()), zips=(98101,), on_air=[Voice(family(5), -80, every=600, lasts=6), Voice(146_580_000, -90, every=12, lasts=8, at=2)])
    r.tap("5")
    r.run_ms(6_000)
    frequency(r, *"146580")
    r.run_ms(14_500 - r.t_us / 1000)
    app(r, "calls")
    same(r.fetched(), BAND, "which part it's in")
    r.run_ms(300)
    at(r, 146_580_000, "it goes on hearing its channel")
    assert r.speaker, "nothing in the speaker"
    # Second by second only the length changes: one of the four lines, and only its right half.
    before = r.snap()
    r.run_ms(2_000)
    changed = {(i % 160, i // 160) for i, (a, b) in enumerate(zip(before, r.snap())) if a != b}
    assert changed and all(x >= 84 and 26 <= y < 39 for x, y in changed), f"{len(changed)} dots have changed, from {min(changed)} to {max(changed)}"
    r.tap("DOWN", "MENU")
    r.run_ms(200)
    at(r, family(5), "green goes to the second one")
    same(r.sent, [], "transmissions")


# --- short texts ---

TEXTS = 0x1A_0000


def said_who(memory, name=b"KJ7XQZ", family=0):
    """The owner has said who they are, and perhaps that texts are all right on family channels."""
    b = bytes([0xB3, family]) + name.ljust(8, b"\0")
    memory[TEXTS + 0x4000:TEXTS + 0x400C] = b + struct.pack("<H", binascii.crc_hqx(b, 0xFFFF))
    return memory


def messages(r):
    """From a ham channel."""
    app(r, "texts")
    r.run_ms(300)


def write(r, text):
    """Letters and digits on the number keys, as on a telephone."""
    keys = {c: (str(n), i + 1) for n, cs in enumerate(["", "", "ABC2", "DEF3", "GHI4", "JKL5", "MNO6", "PQRS7", "TUV8", "WXYZ9"]) for i, c in enumerate(cs)}
    for c in text:
        key, times = keys[c]
        r.tap(*[key] * times)
        r.run_ms(1_050)


def kept_texts(r):
    """The ones in the radio's memory, the oldest first: did it go out, what has become of it, from whom, who has it, and the text."""
    out = []
    for i in range(256):
        b = bytes(r.nor.mem[TEXTS + 64 * i:TEXTS + 64 * i + 64])
        if b[0] == 0xB3:
            out.append((struct.unpack_from("<H", b, 4)[0], (b[1] == 2, b[2], b[12:20].rstrip(b"\0"), b[20:28].rstrip(b"\0").replace(b"\xff", b""), b[28:28 + b[3]])))
    return [t for _, t in sorted(out)]


def somebody_sends(r, words, later=0.3, hz=146_520_000, **k):
    t = Text(hz, -70, at=r.t_us / 1e6 + later, words=words, **k)
    r.rf.voices.append(t)
    return t


def under_the_name(r):
    """How many dots there are below the name while the radio starts: that's where its owner's call sign is."""
    dots = r.snap()
    return sum(v != dots[0] for v in dots[92 * W:114 * W])


def test_my_call_sign():
    """The settings of an older version, and its owner is a ham: the radio asks once, and listens meanwhile. From then on the call sign stands under its name when it starts, and in every message."""
    memory = bytes(remember(calibrated(), HAM | FAMILY, group=1))
    r = Radio(nor=memory)
    r.run_ms(700)
    same(under_the_name(r), 0, "dots under the name of a radio that knows no owner")
    r.run_ms(1_500)
    same(r.fetched(), SMALL, "it asks")
    at(r, 146_520_000, "it listens while it asks")
    asks = r.snap()
    write(r, "KJ7XQZ")
    r.tap("MENU")
    r.run_ms(200)
    channel = r.snap()
    assert channel != asks, "it still asks"
    r = Radio(nor=r.turn_off())
    r.run_ms(700)
    dots = under_the_name(r)
    assert 150 < dots < 900, f"{dots} dots under the name"
    r.run_ms(1_500)
    same(r.snap() == channel, True, "the channel, without a question")
    # Another one, in the settings: the third line from the end. Whoever begins to type means a new one.
    r.hold("MENU")
    r.tap("UP", "UP", "UP", "MENU")
    r.run_ms(200)
    write(r, "N7XYZ")
    r.tap("MENU", "EXIT")
    r.run_ms(200)
    same(r.snap() == channel, True, "back on the channel")
    messages(r)
    same(r.fetched(), TEXTING, "nobody has to say it again")
    r.tap("MENU", "DOWN", "MENU")
    r.run_ms(1_500)
    same([unpacked(s.texts[0].words)[2] for s in r.sent], [b"N7XYZ"], "who writes")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"


def test_messages():
    """The first one, from the question who one is to the receipt, and then one that comes in. The transmitter goes on for nothing else, and afterwards nothing is left of the modem."""
    r = owned(group=1)
    messages(r)
    same(r.fetched(), SMALL, "it asks who one is")
    write(r, "KJ7XQZ")
    r.tap("MENU")
    r.run_ms(300)
    same(r.fetched(), TEXTING, "and then it's there")
    same(bytes(r.nor.mem[TEXTS + 0x4000:TEXTS + 0x400C]), bytes(said_who(bytearray(b"\xff" * 0x20_0000))[TEXTS + 0x4000:TEXTS + 0x400C]), "what it has written down")
    r.tap("MENU")
    write(r, "HI")
    r.tap("MENU")
    r.run_ms(1_500)
    (s,) = r.sent
    same((s.hz, s.wide, s.tone, [x for x, _ in s.sounds], [(t.whole, t.mixed) for t in s.texts]), (146_520_000, True, None, ["modem"], [(True, True)]), "what goes out")
    assert s.seconds <= 1, f"{s.seconds} s on the air"
    what, number, who, text = unpacked(s.texts[0].words)
    same((what, who, text), (1, b"KJ7XQZ", b"Hi"), "what's in it")
    before = r.snap()
    somebody_sends(r, packet(2, number, b"N7XYZ"))
    r.run_ms(1_800)
    same(kept_texts(r), [(True, 0, b"KJ7XQZ", b"N7XYZ", b"Hi")], "after the receipt")
    assert r.snap() != before, "it doesn't show that it's there"
    # One comes in. The beginning can be heard, and then nobody needs to; two tones afterwards. Then the receipt goes out by itself.
    r.sounds.clear()
    r.hums.clear()
    t = somebody_sends(r, packet(1, 777, b"N7XYZ", b"Where are you? I'm at the north gate"))
    r.run_ms(1_600)
    same(kept_texts(r)[1:], [(False, 0xFF, b"N7XYZ", b"", b"Where are you? I'm at the north gate")], "what came in")
    noise, news = r.sounds
    assert noise[1] / 1000 < t.begins() / 1e6 + 0.12 and 150 < news[1] - news[0] < 250 and news[0] / 1000 > t.begins() / 1e6 + 0.6, r.sounds
    plays(r, 11)
    r.run_ms(3_500)
    s = r.sent[1]
    same((len(r.sent), unpacked(s.texts[0].words)), (2, (2, 777, b"KJ7XQZ", struct.pack("<H", 777))), "the receipt")
    gap = s.at - t.begins() / 1e6 - 0.67
    assert 0.8 <= gap <= 3.2, f"the receipt after {gap:.1f} s"
    # The talk button: only a voice, and as strong as the text was.
    r.talk(700)
    same(([x for x, _ in r.sent[2].sounds], r.sent[2].drive, r.sent[2].texts), (["voice"], s.drive, []), "talking right after it")
    # On the plain chip it goes back to waiting for digital voices, and on the other one it's off.
    same([r.rf.regs[x] for x in (0x58, 0x59, 0x70)], [0x00C9, 0x1000, 0x00E0] if r.rf.kind == PLAIN else [0, 0, 0], "what's left of the modem")
    at(r, 146_520_000, "where it is")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"{r.sent[0].seconds} s on the air, the receipt after {gap:.1f} s, the stack used {r.stack_used()} bytes"


def test_talking_into_a_text():
    """Somebody presses the talk button while the radio is just answering a text by itself. That breaks off, and the voice goes out: with its modem on, the chip hears no microphone."""
    r = owned(memory=said_who(calibrated()), group=1)
    messages(r)
    somebody_sends(r, packet(1, 777, b"N7XYZ", b"Hi"))
    until(r, lambda: r.rf.sending, 6_000)
    r.run_ms(250)
    r.talk(1_500)
    text, voice = r.sent
    same([x for x, _ in text.sounds], ["modem"], "what went out first")
    assert 0.2 < text.seconds < 0.4, f"the text went on for {text.seconds} s"
    same(([x for x, _ in voice.sounds], voice.texts, voice.hz), (["voice"], [], 146_520_000), "what goes out with the button down")
    assert voice.seconds > 1.4 and voice.at - text.at - text.seconds < 0.05, (text, voice)
    # On the plain chip it goes back to waiting for digital voices, and on the other one it's off.
    same([r.rf.regs[x] for x in (0x58, 0x59, 0x70)], [0x00C9, 0x1000, 0x00E0] if r.rf.kind == PLAIN else [0, 0, 0], "what's left of the modem")


def test_a_touch_tone_stays_out_of_a_text():
    """Two quick keys with the talk button down, and it's let go before the second tone begins. That tone isn't sent any more, and never into a text."""
    r = owned(memory=said_who(calibrated()), group=1)
    r.thumb = True
    r.run_ms(500)
    r.press("1", ms=40, after_ms=10)
    r.press("2", ms=40, after_ms=0)
    r.thumb = False
    r.run_ms(1_000)
    r.sent.clear()
    messages(r)
    somebody_sends(r, packet(1, 777, b"N7XYZ", b"Hi"))
    until(r, lambda: r.rf.sending, 6_000)
    r.run_ms(1_500)
    (s,) = r.sent
    same(([x for x, _ in s.sounds], [(t.whole, t.mixed) for t in s.texts]), (["modem"], [(True, True)]), "the receipt")
    assert s.seconds <= 1, f"{s.seconds} s on the air"


def test_texts_with_an_open_squelch():
    """Whoever holds the squelch open hears noise in between, and that comes back after each text."""
    r = owned(memory=said_who(calibrated()), group=1, squelch=0)
    messages(r)
    r.run_ms(500)
    assert r.speaker, "the squelch is open, and it's silent"
    t = somebody_sends(r, packet(1, 777, b"N7XYZ", b"Hi"))
    r.run_ms(t.begins() / 1000 - r.t_us / 1000 + 300)
    assert not r.speaker, "nobody needs to hear a text"
    r.run_ms(550)
    assert r.speaker, "it's still silent after the text"
    until(r, lambda: r.rf.sending, 6_000)
    until(r, lambda: not r.rf.sending, 1_500)
    r.run_ms(150)
    assert r.speaker, "it's still silent after the receipt"
    same([x for x, _ in r.sent[0].sounds], ["modem"], "the receipt")


def test_texts_while_somebody_types():
    """Keys and new pictures all the time, and other radios' texts in between. Each one has to get through, at whatever moment it comes. The keys would beep, but not in here: that holds the
    radio up for a moment."""
    r = owned(memory=said_who(calibrated()), group=1, beep=1)
    messages(r)
    r.tap("MENU")
    rnd, want = random.Random(int(os.environ.get("SEED", 3))), []
    for n in range(7):
        # Never into the receipt for the one before, which may take five seconds until it's through: a radio listens first.
        somebody_sends(r, packet(1, 50 + n, b"N7XYZ", b"No. %d" % n), later=1 + 6.2 * n + rnd.random())
        want.append(b"No. %d" % n)
    end = r.t_us + 43e6
    while r.t_us < end:
        # Now and then back to the list and to writing again: whole new pictures.
        r.tap(*rnd.choice([["EXIT", "MENU"], ["DOWN"], ["BAND"], ["#"], [rnd.choice("0123456789")], [rnd.choice("0123456789")]]), after_ms=rnd.choice((20, 60, 150)))
    same([t[4] for t in kept_texts(r) if not t[0]], want, "what came in")
    same(r.rf.modem.lost, 0, "words that nobody fetched in time")
    r.run_ms(3_000)
    same([unpacked(s.texts[0].words)[:2] for s in r.sent], [(2, 50 + n) for n in range(7)], "a receipt for each")


def test_texts_with_a_word_at_the_worst_moment():
    """While the radio fetches four words the fifth comes in, so there are four again for a moment, and the chip calls once more. That mustn't be taken for four new ones."""
    r = owned(memory=said_who(calibrated()), group=1)
    messages(r)
    r.rf.modem.hasty = True
    for n, words in enumerate((b"Hello", b"Everything is fine here")):
        somebody_sends(r, packet(1, 5 + n, b"N7XYZ", words))
        r.run_ms(7_000)
        same([t[4] for t in kept_texts(r)][-1:], [words], "what came in")
    same((r.rf.modem.lost, len(r.sent)), (0, 2), "words that were lost, and a receipt for each")


def test_texts_that_are_not_whole():
    """Damaged ones, half ones, and ones on another channel or without the chip's pattern: none of them counts. And a chip that never says that it's done still gets all of it."""
    r = owned(memory=said_who(calibrated()), group=1)
    messages(r)
    good = packet(1, 5, b"N7XYZ", b"Hello")
    for k in (3, 20, 40):
        somebody_sends(r, tuple(w ^ 0x0100 if i == k else w for i, w in enumerate(good)))
        r.run_ms(1_700)
    somebody_sends(r, good[:22])
    r.run_ms(1_700)
    somebody_sends(r, good, hz=146_580_000)
    r.run_ms(1_700)
    somebody_sends(r, good, mixed=False)
    r.run_ms(5_000)
    same((kept_texts(r), r.sent), ([], []), "none of them")
    r.rf.modem.never_ends = True
    somebody_sends(r, good)
    r.run_ms(5_000)
    same([t[4] for t in kept_texts(r)], [b"Hello"], "without being told that it's all there")
    same(len(r.sent), 1, "its receipt")


def test_texts_on_family_channels():
    """It asks first. Then the channel's own width, power and tone, and one in thirty seconds."""
    r = owned(memory=said_who(calibrated()), codes={5: 12})
    r.tap("5")
    r.run_ms(400)
    r.talk(500)
    voice = r.sent.pop()
    app(r, "texts")
    r.run_ms(300)
    same(r.fetched(), TEXTING, "there")
    r.tap("MENU")
    r.run_ms(300)
    same((r.fetched(), r.sent), (SMALL, []), "it asks")
    r.tap("MENU")
    r.run_ms(300)
    same((r.fetched(), r.nor.mem[TEXTS + 0x4001]), (TEXTING, 1), "and remembers")
    # Two of them right after each other. The first one may have to wait, too: nobody knows whether something went out just before the radio was turned off.
    r.tap("DOWN", "MENU")
    r.run_ms(500)
    r.tap("MENU", "DOWN", "DOWN", "MENU")
    r.run_ms(33_000 - r.t_us / 1000)
    # The second one goes out as soon as the first one is there and the pause is over.
    somebody_sends(r, packet(2, unpacked(r.sent[0].texts[0].words)[1], b"N7XYZ"), hz=family(5), tone=1000)
    r.run_ms(66_000 - r.t_us / 1000)
    same([(s.hz, s.wide, s.tone, s.drive, unpacked(s.texts[0].words)[3]) for s in r.sent],
         [(family(5), voice.wide, 1000, voice.drive, text) for text in (b"OK", b"Yes")], "what goes out")
    pause = r.sent[1].at - r.sent[0].at - r.sent[0].seconds
    assert 30.9 < pause < 31.3 and 31 <= r.sent[0].at < 31.5, f"{pause:.1f} s between two, the first one after {r.sent[0].at:.1f} s"


def test_wild_keys_in_the_messages():
    r = owned(memory=said_who(own_channels(load_lists(calibrated())), family=1), zips=(98101,), on_air=[Voice(146_520_000, -84, every=9, lasts=2)])
    for n in range(12):
        somebody_sends(r, packet(1, n, b"N7XYZ", b"Anybody there?"), later=5 + 7 * n)
    before = bytes(r.nor.mem)
    # Not so many that lead away from there.
    said = wild_keys(r, 9, 90, lambda r, _: messages(r), ["UP", "DOWN", "DOWN", "MENU", "MENU", "MENU", "BAND", "#", *"0123456789"])
    assert len(r.sent) > 3 or "SEED" in os.environ, f"only {len(r.sent)} went out"
    assert bytes(r.nor.mem[0x8000:0x14_C000]) == before[0x8000:0x14_C000], "something of the factory's has changed, or of the lists"
    return f"{len(r.sent)} texts and receipts went out; {said}"


# --- SSB and Morse ---

def test_morse_is_written_down():
    """A beacon, sent by hand, on the second of the places. It's in the speaker all the time, and on the display letter by letter. Afterwards the radio chip is as it was before."""
    r = owned(group=1)
    before = {0x3D: 0x2AAB, **r.rf.regs}
    app(r, "sideband")
    r.run_ms(300)
    same((r.fetched(), r.speaker, r.rf.regs[0x47], r.rf.regs[0x3D], r.rf.regs[0x73] >> 4 & 1), (SIDEBAND, True, 0x6540, 0, 1), "how it listens")
    at(r, 144_200_000, "the first place")
    r.tap("MENU")
    r.run_ms(300)
    at(r, 144_280_000, "the second one")
    r.rf.voices.append(Key(144_280_000, -95, at=r.t_us / 1e6 + 0.3, text="VVV DE W1XQZ BEACON", wpm=18, shaky=0.05))
    clicks = len(r.sounds)
    r.run_ms(14_000)
    # Its text lies in the part's own piece of the working memory.
    there = bytes(r.uc.mem_read(0x2000_0000 + RUNS_AT, ROOM))
    assert b"VVV DE W1XQZ BEACON " in there, "it hasn't read it"
    same((r.speaker, len(r.sounds)), (True, clicks), "the speaker is on all the time")
    # The arrows: a hundred hertz, without anything else changing but the frequency.
    r.tap("UP", "UP", "DOWN", "UP")
    r.run_ms(100)
    at(r, 144_280_200, "two steps up")
    r.tap(*"144300")
    r.run_ms(100)
    at(r, 144_300_000, "typed")
    # Red, red, red.
    r.tap("EXIT", "EXIT", "EXIT")
    r.run_ms(500)
    at(r, 146_520_000, "where it was")
    same({x: (hex(before.get(x, WAKES_UP.get(x, 0))), hex(v)) for x, v in r.rf.regs.items() if v != before.get(x, WAKES_UP.get(x, 0))}, {}, "what's different afterwards")
    same((r.speaker, r.sent), (False, []), "quiet again, and nothing was sent")
    # From an aircraft channel, which is AM, straight to its own channel with the talk button.
    r.tap("BAND", "2", "1")
    app(r, "sideband")
    r.run_ms(300)
    r.talk(600)
    same([(s.hz, [x for x, _ in s.sounds]) for s in r.sent], [(146_520_000, ["voice"])], "talking right out of it")
    same(r.rf.regs[0x3D], before[0x3D], "the usual way")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"the stack used {r.stack_used()} bytes"


def test_ssb_beside_an_fm_station():
    """The station is silent while the radio chip itself is in the speaker, and that stays on. Afterwards the station plays on."""
    r = owned(memory=load_lists(calibrated()), on_air=[Voice(90_300_000, -50)], zips=[98101])
    r.tap("BAND", str(MUSIC))
    r.run_ms(300)
    for _ in range(40):
        if r.fm.hz == 90_300_000:
            break
        r.tap("UP")
        r.run_ms(200)
    until(r, lambda: music(r) == 90_300_000, 600)
    app(r, "sideband")
    r.run_ms(400)
    same((r.fetched(), r.fm.on), (SIDEBAND, False), "what's open, and the station")
    for _ in range(100):
        r.run_ms(20)
        assert r.speaker and r.rf.regs[0x47] == 0x6540, "it's silent"
    r.hold("EXIT")
    until(r, lambda: music(r) == 90_300_000, 900)


def test_the_tone_of_whoever_talks():
    """Frequency mode, and four people on one frequency: with a tone, with a digital code, with that one upside down, which is the same as another one, and without. The radio finds out which it is while they talk, says so until the next one begins, and offers it in
    the options: green, and it's sent. The voice is in the speaker all the time."""
    air = [Voice(146_580_000, -80, tone=1035, at=6, every=600, lasts=3), Voice(146_580_000, -80, tone="023", at=16, every=600, lasts=3),
           Voice(146_580_000, -80, tone="023i", at=26, every=600, lasts=3), Voice(146_580_000, -80, at=36, every=600, lasts=3), Voice(146_580_000, -80, tone=1318, at=46, every=600, lasts=0.4)]
    r = owned(group=1, on_air=air)
    frequency(r, *"146580")
    r.run_ms(2_600)
    corner = lambda: [fb[160 * y + 130:160 * y + 157] for fb in [r.snap()] for y in range(96, 109)]
    plain, found = corner(), []
    for k, v in enumerate(air[:4]):
        until(r, lambda: r.speaker, 20_000)
        r.run_ms(200)
        same(corner() == plain, True, "nothing is known about the next one yet")
        r.run_ms(2_400)
        assert r.speaker, "the voice is gone"
        found.append(corner() != plain)
        same(r.rf.regs[0x51] & 0x9000, 0x9000, "the chip looks for the end of a transmission again")
        until(r, lambda: not r.speaker, 3_000)
        r.run_ms(700)
        same(corner() != plain, found[-1], "it stays there afterwards")
        r.tap("MENU", "DOWN", "MENU")   # the options: the second line is the tone
        r.tap("MENU", after_ms=400)
        r.tap("EXIT", after_ms=300)
        n = len(r.sent)
        r.talk(200)
        same([s.tone for s in r.sent[n:]], [(1035, "023", "047", None)[k]], "what is sent now")
        # None again, for the next one.
        r.tap("MENU", "DOWN", "MENU", "0", after_ms=80)
        r.run_ms(1_200)
        r.tap("MENU", "EXIT", after_ms=150)
        r.run_ms(500)
    same(found, [True, True, True, False], "what the screen has said")
    # Gone before anybody could know.
    until(r, lambda: r.speaker, 12_000)
    until(r, lambda: not r.speaker, 2_000)
    r.run_ms(500)
    same((corner() == plain, r.rf.regs[0x51] & 0x9000), (True, 0x9000), "too short to say")
    # On a channel of a group nobody asks.
    r.hold("EXIT")
    r.tap("BAND", "1", "5")
    r.run_ms(1_200)
    r.rf.voices.append(Voice(family(5), -80, tone=1000, at=r.t_us / 1e6 + 0.3))
    written = []
    until(r, lambda: written.append(r.rf.regs[0x51]) or r.speaker, 3_000)
    for _ in range(60):
        r.run_ms(10)
        written.append(r.rf.regs[0x51])
    assert 0x0300 not in written and 0x0033 not in written, "the chip looks for tones there"


def test_the_tone_of_whoever_talks_on_the_FD6818B():
    """The other board has another chip, and it's told in another way."""
    r = owned(group=1, chip=WITH_B, on_air=[Voice(146_580_000, -80, tone=1035, at=6, every=600, lasts=4)])
    frequency(r, *"146580")
    until(r, lambda: r.speaker, 20_000)
    r.run_ms(2_600)
    r.tap("MENU", "DOWN", "MENU")
    r.tap("MENU", after_ms=400)
    r.tap("EXIT", after_ms=300)
    until(r, lambda: not r.speaker, 5_000)
    r.run_ms(500)
    r.talk(200)
    same([s.tone for s in r.sent], [1035], "what is sent")


def test_frequency_mode_leaves_the_memory_chip_alone():
    """While somebody talks there, nothing is read from it: that could be heard."""
    r = owned(memory=load_lists(calibrated()), zips=(98101,), group=1, on_air=[Voice(146_550_000, -60)])
    frequency(r, *"146550")
    r.run_ms(3_000)
    assert r.speaker and r.lights == (False, True), "nobody is heard"
    before = r.nor_bytes
    r.run_ms(2_000)
    assert r.nor_bytes - before < 400, f"{r.nor_bytes - before} bytes in two seconds"
    return f"{r.nor_bytes - before} bytes in two seconds"


def find_a_transmitter(chip, floor=-128):
    """Somebody walks towards it, up to where no receiver could measure it any more. It beeps faster all the way, which says what number is on the screen. On the lime key it's in the speaker instead.
    In a noisy place only the weakest one can't be found."""
    steps, long = (-150, -100, -75, -50, -25, -5, -80), 5.0
    begins = []

    def walk(now):
        return steps[min(max(0, int((now - begins[0]) / long)), len(steps) - 1)] if begins else -150
    r = owned(group=1, chip=chip, on_air=[Hidden(146_520_000, -50, walk=walk)])
    r.rf.floor = floor
    before = dict(r.rf.regs)
    app(r, "finder")
    r.run_ms(300)
    same(r.fetched(), MATCH, "the part that finds transmitters")
    begins.append(r.t_us / 1e6)
    pictures, numbers = [r.snap()], []
    for dbm in steps:
        r.run_ms(2_000)
        r.sounds.clear()
        r.run_ms(long * 1_000 - 2_000 - 600)
        beeps = [a for a, _ in r.sounds]
        apart = [b - a for a, b in zip(beeps, beeps[1:])]
        numbers.append(round((1_000 - sum(apart) / len(apart)) / 7) if apart else 0)
        assert all(15 <= b - a <= 30 for a, b in r.sounds[:-1]), r.sounds
        pictures.append(r.snap())
        r.run_ms(begins[0] * 1_000 + 1_000 * long * len(numbers) - r.t_us / 1_000)
    same(numbers[0], 0, "beeps, and there's nobody")
    for dbm, n in list(zip(steps, numbers))[1:]:
        if dbm < floor + 10:
            same(n, 0, f"{dbm} dBm in noise of {floor}")
            continue
        # From far too strong to much stronger still, and where the filter lets nothing through but noise: then it has never seen how much that holds back.
        assert abs(n - (dbm + 125)) <= (20 if dbm == -5 and floor > -120 else 11), f"{dbm} dBm is {n}: {numbers}"
    assert len({tuple(p) for p in pictures[1:]}) >= len(pictures) - 1 - (floor > -120), "the picture stands still"
    # To hear it: the speaker is on all the time.
    r.tap("BAND")
    r.run_ms(600)
    assert r.speaker, "it can't be heard"
    r.tap("EXIT", "EXIT", "EXIT")
    r.run_ms(700)
    at(r, 146_520_000, "where it was")
    # Somebody talks there now. Then their voice is on its way to the speaker, and the filter and the frequency control follow them.
    talks = (0x43, 0x47, 0x73) if r.rf.regs[0x47] & 0x0F00 else ()
    same({hex(x): (hex(before.get(x, WAKES_UP.get(x, 0))), hex(v)) for x, v in r.rf.regs.items() if v != before.get(x, WAKES_UP.get(x, 0)) and x not in talks}, {}, "what's different afterwards")
    same(r.sent, [], "nothing was sent")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"{', '.join(map(str, numbers))} at {', '.join(map(str, steps))} dBm, the stack used {r.stack_used()} bytes"


def test_find_a_transmitter():
    return find_a_transmitter(PLAIN)


def test_find_a_transmitter_on_the_fd6818b():
    return find_a_transmitter(WITH_B)


def test_find_a_transmitter_in_a_noisy_place():
    """As on Kara's desk."""
    return find_a_transmitter(PLAIN, -96)


def morse(marks, dot):
    """What was sent: how long each tone lasted, and how long the silence after it, in milliseconds. A dash is three dots."""
    letters, out, code = {v: k for k, v in Key.CODE.items()}, "", ""
    for on, off in marks:
        assert min(abs(on - dot), abs(on - 3 * dot)) < 14, f"a sign of {on} ms, a dot is {dot}: {marks}"
        code += "-" if on > 2 * dot else "."
        if off > 2 * dot:
            out, code = out + letters[code] + " " * (off > 5 * dot), ""
    return out.strip()


def hide_a_radio(chip):
    """It sends the owner's call sign in Morse, as a tone in an FM channel, and that's all: no microphone, nothing in its speaker, no light. Then it waits, and calls again. Any key ends it."""
    r = owned(memory=said_who(calibrated()), group=1, chip=chip)
    r.talk(300, after_ms=900)  # the microphone's sensitivity is only set by the first word
    r.sent.clear()
    before = dict(r.rf.regs)
    app(r, "hide")
    r.run_ms(300)
    same(r.fetched(), KEYING, "the part for Morse")
    r.tap("DOWN", "MENU")  # every 15 seconds
    r.sounds.clear()
    r.run_ms(20_000)
    assert not r.light, "it's hidden, and it shines"
    r.run_ms(23_000)
    same(len(r.sent), 2, "transmissions")
    for s in r.sent:
        same((s.hz, s.wide, s.tone), (146_520_000, True, None), "where it sends")
        assert 11.5 < s.seconds < 13.5, f"{s.seconds} s on the air"
        same([x for x, _ in s.sounds if x not in ("nothing", "700 Hz")], [], f"what's in it besides: {s.sounds[:2]}, {s.sounds[-3:]}")
        assert s.sounds[0][0] == "nothing" and 330 < s.sounds[0][1] < 600, f"before the first dot: {s.sounds[0]}"
        # The tone at the end belongs to the transmission, as after a voice.
        marks = [(b[1], c[1]) for b, c in zip(s.sounds[1::2], s.sounds[2::2] + [("nothing", 999)])]
        same(morse(marks, 80), "FOX DE KJ7XQZ", "what it says")
    apart = r.sent[1].at - r.sent[0].at - r.sent[0].seconds
    assert 14.5 <= apart < 15.5, f"the pause is {apart:.1f} s"
    same(r.sounds, [], "what its speaker does")
    r.run_ms(12_000)
    assert r.rf.sending, "it doesn't send"
    r.tap("5", after_ms=450)  # with the tone at the end
    assert not r.rf.sending, "a key doesn't end it"
    r.run_ms(20_000)
    same(len(r.sent), 3, "it goes on after it was ended")
    r.tap("EXIT", "EXIT", "EXIT")
    r.run_ms(700)
    same({hex(x): (hex(before.get(x, WAKES_UP.get(x, 0))), hex(v)) for x, v in r.rf.regs.items() if v != before.get(x, WAKES_UP.get(x, 0))}, {}, "what's different afterwards")
    # The talk button in the middle of it is for talking: the microphone, and no tone any more.
    app(r, "hide", "MENU")
    r.run_ms(3_000)
    assert r.rf.sending and r.lights == (False, False), "it's hidden, and it shines"
    r.key = "PTT"
    r.run_ms(1_500)
    assert r.lights == (True, False), "whoever talks sees no light"
    r.key = None
    r.run_ms(500)
    voice = [x for x, ms in r.sent[-1].sounds if ms > 200]
    same(voice[-1], "voice", "what goes out with the button down")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"{r.sent[0].seconds} s on the air, the stack used {r.stack_used()} bytes"


def test_hide_a_radio():
    return hide_a_radio(PLAIN)


def test_hide_a_radio_on_the_fd6818b():
    return hide_a_radio(WITH_B)


def test_a_hidden_radio_with_an_empty_battery():
    """The last of the battery is for its owner, also with the shortest pauses there are, and where noise makes it look twice whether somebody is there. And with an empty one it doesn't even begin."""
    flat = 128 * 16
    r = owned(memory=said_who(calibrated()), group=1)
    r.rf.floor = -98
    app(r, "hide", "DOWN", "MENU")
    r.run_ms(16_000)
    same(len(r.sent), 1, "transmissions")
    r.battery_adc = flat
    r.run_ms(60_000)
    assert len(r.sent) <= 2, f"{len(r.sent)} transmissions, and the battery is empty"
    before = len(r.sent)
    r.tap("MENU")
    r.run_ms(3_000)
    same(len(r.sent), before, "transmissions with an empty battery")
    r = owned(memory=said_who(calibrated()), group=1, battery_adc=flat)
    app(r, "hide", "MENU")
    r.run_ms(3_000)
    same(r.sent, [], "transmissions with an empty battery")


def test_learn_morse_beside_an_fm_station():
    """The station is silent meanwhile, or nobody could hear a dot. Afterwards it plays on."""
    r = owned(memory=load_lists(calibrated()), on_air=[Voice(90_300_000, -50)], zips=[98101])
    r.tap("BAND", str(MUSIC))
    r.run_ms(300)
    for _ in range(40):
        if r.fm.hz == 90_300_000:
            break
        r.tap("UP")
        r.run_ms(200)
    until(r, lambda: music(r) == 90_300_000, 600)
    r.run_ms(4_500)  # by then it has written down which station is on, and that takes a moment
    mark(r, "learn")
    r.sounds.clear()
    r.tap("MENU")
    r.run_ms(7_200)
    assert not r.fm.on, "the station plays on"
    # The first dash comes right behind the station, so they look like one sound. Then there's a dot's pause, a dot and a dash, and that's a K.
    assert abs(r.sounds[1][0] - r.sounds[0][1] - 66) < 14, f"the first dash is missing: {r.sounds[:3]}"
    marks = [(b - a, c - b) for (a, b), (c, _) in zip(r.sounds[1:], r.sounds[2:] + [(r.sounds[-1][1] + 999, 0)])]
    same(morse(marks, 66), "A K K M M M", "the first two letters, without the first dash")
    r.hold("EXIT")
    until(r, lambda: music(r) == 90_300_000, 900)
    # The same without a channel to watch beside it: then the radio chip sleeps, and it has to end its lesson before.
    r.sounds.clear()
    r.tap("BAND", "1", "7")
    r.run_ms(300)
    at(r, family(7), "and everything else works")


def test_learn_morse():
    """The first two letters, in the speaker, and then questions. Nothing goes on the air. How far one has got is there the next day."""
    r = owned(memory=said_who(calibrated()), group=1)
    before = dict(r.rf.regs)
    mark(r, "learn")
    r.sounds.clear()
    r.tap("MENU")
    r.run_ms(7_500)

    def heard():
        marks = [(b - a, c - b) for (a, b), (c, _) in zip(r.sounds, r.sounds[1:] + [(r.sounds[-1][1] + 999, 0)])]
        r.sounds.clear()
        return morse(marks, 66)
    same(heard(), "K K K M M M", "the first two letters")
    asked = ""
    for _ in range(12):
        r.sounds.clear()
        r.tap("MENU")  # once more, please
        r.run_ms(900)
        letter = heard()
        # Whoever has guessed right eight times gets a third one.
        assert letter in ("K", "M") or letter == "U" and len(asked) >= 8, letter
        asked += letter
        # One of the two is right. If it was the wrong one, the right one is played once more, and then comes the next question.
        r.tap("1")
        r.run_ms(3_600)
    assert {"K", "M"} <= set(asked) <= {"K", "M", "U"}, asked
    same(r.sent, [], "nothing on the air")
    r.tap("UP", "EXIT", "EXIT", "EXIT")
    r.run_ms(700)
    same({hex(x): (hex(before.get(x, WAKES_UP.get(x, 0))), hex(v)) for x, v in r.rf.regs.items() if v != before.get(x, WAKES_UP.get(x, 0))}, {}, "what's different afterwards")
    assert not r.speaker, "the speaker is still on"
    at(r, 146_520_000, "where it is")
    kept = bytes(r.nor.mem[0x1A_5000:0x1A_5004])
    same((kept[0], kept[2]), (0xB5, 19), "what it has written down")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"{asked}, the stack used {r.stack_used()} bytes"


# --- police and fire ---

def around_seattle():
    """Who the list has around there, as lists/safety.py reads it out of the very same file: what they're called, and all of their channels."""
    sys.path.insert(0, str(LISTS.parent))
    import safety
    b = bytes(load_lists(bytearray(b"\xff" * 0x20_0000))[0xC_0000:0x14_C000])
    pack = safety.Pack(b[:int.from_bytes(b[20:24], "little")])
    return [(pack.name(s[1]), {pack.hz(i) for i in s[4]}) for _, s in safety.near(pack, 47.611, -122.336, 40)]


def looks_through(r, ms):
    """Which frequencies the receiver is on meanwhile, one after the other. On most of them only for as long as it takes to see how strong somebody is there."""
    went, until_ = [], r.t_us + ms * 1_000
    while r.t_us < until_:
        r.run_ms(1)
        hz = r.rf.freq_hz()
        if went[-1:] != [hz]:
            went.append(hz)
    return went


def test_police_and_fire():
    """One line in the list, and dozens of channels behind it. The radio looks through all of them and nothing else, again and again. Where somebody talks it stays, and two seconds after them it goes on."""
    r = owned(memory=load_lists(calibrated()), zips=(98101,), group=7, at=(1, 1, 1, 1, 1, 16, 7, 1))
    r.tap("UP", after_ms=900)
    went = looks_through(r, 13_000)
    who = [name for name, all_ in around_seattle() if all_ == set(went)]
    same(len(who), 1, f"how many stations have exactly these {len(set(went))} channels")
    many = len(set(went))
    assert many > 40, many
    long = next(i for i in range(1, len(went)) if went[i] == went[0]) * 13_000 / len(went)
    # The edge on the left is green while somebody talks.
    name = lambda: [r.lcd.fb[160 * y + 4:160 * y + 160] for y in range(18, 42)]
    quiet = name()
    talks = Voice(went[many // 2], -80, every=1e6, lasts=5, at=r.t_us / 1e6 + 1)
    r.rf.voices.append(talks)
    # A round, a tenth of a second to listen, and perhaps the storm alert has just looked at the weather.
    found = until(r, lambda: r.speaker, long + 1_800)
    at(r, talks.hz, "where somebody talks")
    r.run_ms(300)
    same(name() == quiet, True, "the same name as before")
    until(r, lambda: not r.speaker, 6_000)
    since = len(r.rf.tuned)
    r.run_ms(1_700)
    same(r.rf.tuned[since:], [], "where it went within two seconds")
    until(r, lambda: r.rf.tuned[since:], 700)
    # The green key stays on a channel for good.
    r.tap("MENU", after_ms=300)
    stays = r.rf.freq_hz()
    same(looks_through(r, 6_000), [stays], "where it went after the green key")
    assert r.stack_used() < STACK and not r.close(), (r.stack_used(), r.errands)
    return f"{who[0]}: {many} channels in {long / 1000:.1f} s, somebody was found after {found / 1000:.1f}, {min(r.errands)} bytes below the stack"


def test_police_and_fire_in_a_noisy_place():
    """As on Kara's desk, where noise alone is as strong as a voice. At first the radio listens to each channel for a tenth of a second. Once it knows how strong the noise is, it's nearly as quick as elsewhere."""
    r = owned(memory=load_lists(calibrated()), zips=(98101,), group=7, at=(1, 1, 1, 1, 1, 16, 7, 1), chip=PLAIN)
    r.rf.floor = -98
    r.tap("UP", after_ms=900)
    first = looks_through(r, 2_000)
    r.run_ms(8_000)
    went = looks_through(r, 3_000)
    all_ = next(all_ for _, all_ in around_seattle() if len(all_) > 40)
    same(set(went), all_, "where it is, once it knows the noise")
    assert not r.speaker and not r.sounds, "it took noise for somebody"
    for hz in (min(all_), max(all_)):
        talks = Voice(hz, -72, every=1e6, lasts=4, at=r.t_us / 1e6 + 0.5)
        r.rf.voices.append(talks)
        until(r, lambda: r.speaker, 3_500)
        at(r, hz, "where somebody talks")
        until(r, lambda: not r.speaker, 6_000)
    return f"{len(first)} channels in the first two seconds, {len(went) * 2 // 3} afterwards"


def test_police_and_a_channel_that_buzzes():
    """On Kara's desk one channel was 17 dB stronger than those beside it, day and night, and nearly clean. The scan stayed there for good. On the channel itself the owner's squelch may open for it, but nobody has to listen to that while the radio looks for voices."""
    for level in (1, 3, 5):
        r = owned(memory=load_lists(calibrated()), zips=(98101,), group=7, at=(1, 1, 1, 1, 1, 16, 7, 1), chip=PLAIN, squelch=level)
        r.tap("UP", after_ms=900)
        all_ = next(all_ for _, all_ in around_seattle() if len(all_) > 40)
        hz, other = sorted(all_)[20], sorted(all_)[-5]
        r.rf.voices.append(Voice(hz, -80, buzz=True))
        r.run_ms(3_000)
        went = looks_through(r, 6_000)
        same(set(went), all_, f"where it is while one of them buzzes, with the squelch at {level}")
        r.rf.voices.append(Voice(other, -90, every=1e6, lasts=3, at=r.t_us / 1e6 + 0.5))
        until(r, lambda: r.speaker and round(r.mhz * 1e6) == other, 3_500)
        at(r, other, "where somebody talks")


def test_police_with_a_digital_voice():
    """A P25 call on one of a station's channels: it's found like any other, and it can be heard."""
    import p25_radio
    memory = said_who(load_letters(remember(load_lists(calibrated()), GMRS | HAM | FAMILY, zips=(98101,), group=7, at=(1, 1, 1, 1, 1, 16, 7, 1))), b"")
    r = p25_radio.Digital(nor=bytes(memory), on_air=[])
    r.run_ms(330)
    until(r, lambda: r.first_dot, 300)
    r.tap("EXIT", after_ms=100)
    r.tap("UP", after_ms=900)
    went = looks_through(r, 9_000)
    # The call begins right when it gets there.
    later, n = [h for h in went if h > 800_000_000][-1], len(r.rf.tuned)
    until(r, lambda: later in r.rf.tuned[n:], 12_000)
    t = p25_radio.Talk(later, -70, at=r.t_us / 1e6 + 0.02, name="p25-clear.modem")
    r.rf.voices.append(t)
    until(r, lambda: loud(r)[0], 2_500)
    # It sits a little beside a digital call to hear it.
    same(round(r.rf.freq_hz()), later - 8_700, "where the call is")
    r.run_ms(t.ends * 1000 + 600 - r.t_us / 1000)
    assert loud(r)[1] > t.ends * 1000 - 300, "it went on too early"
    until(r, lambda: r.rf.freq_hz() not in (later, later - 8_700) and not r.enabled, 3_500)
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"heard after {loud(r)[0] - t.at * 1000:.0f} ms on {later / 1e6:.4f} MHz, the stack used {r.stack_used()} bytes"


def test_police_while_the_battery_saver_sleeps():
    """A station with a few channels, all day long: the receiver sleeps between two rounds, and a call is found nevertheless."""
    few = next(all_ for _, all_ in around_seattle()[3:] if 2 <= len(all_) <= 6)
    r = owned(memory=load_lists(calibrated()), zips=(98101,), group=7, at=(1, 1, 1, 1, 1, 16, 7, 1))
    while (r.run_ms(2_500), set(r.rf.tuned[-2 * len(few):]))[1] != few:
        r.tap("UP")
        r.rf.tuned.clear()
    r.run_ms(13_000)
    slept, n = r.sleep, 0
    found = []
    for i in range(3):
        talks = Voice(sorted(few)[i % len(few)], -80, every=1e6, lasts=4, at=r.t_us / 1e6 + 9 + i * 0.13)
        r.rf.voices.append(talks)
        until(r, lambda: r.speaker, 12_500)
        found.append(r.t_us / 1e6 - talks.at)
        at(r, talks.hz, "where somebody talks")
        until(r, lambda: not r.speaker, 6_000)
    assert max(found) < 2.5, found
    return f"{len(few)} channels, heard after {', '.join(f'{f:.1f}' for f in found)} s"


def test_wild_keys_in_police_and_fire():
    r = owned(memory=load_letters(load_lists(said_who(calibrated()))), zips=(98101,), group=7, on_air=[Voice(154_190_000, -84, every=5, lasts=2), Voice(453_025_000, -80, every=7, lasts=1)])
    return wild_keys(r, 31, 60, lambda r, n: r.tap("BAND", "8", *["UP"] * (n % 4)))


# --- digital voices (P25) ---

CALLS = 146_520_000


def digital_radio(*on_air, screen=(), beep=0, both=0, block=(), **k):
    """A radio on a ham channel, whose chip hears digital voices, too, and whose processor can be interrupted. `block`: bytes of the factory's calibration that are different, and where."""
    import p25_radio
    talks = [p25_radio.Talk(CALLS, -70, at=at, name=f"p25-{name}.modem") for name, at in on_air]
    m = said_who(load_letters(remember(load_lists(calibrated()), GMRS | HAM | FAMILY, zips=(98101,), group=1, beep=beep, both=both)), b"")
    for at, v in block:
        m[at] = v
    r = p25_radio.Digital(nor=bytes(m), on_air=[*talks, *k.pop("others", [])], **k)
    r.run_ms(330)
    r.tap("EXIT", after_ms=100)
    r.tap("BAND", "2", *screen)
    return r, talks


def test_the_fast_parts():
    """What the emulator does millions of times is written in C (emu/fast.c): the time that the processor's work takes, and the dots for the display. Python does the same, to the last bit, and takes three times as long."""
    import radio
    if not radio.in_c():
        return "there's no C compiler here, so Python does it all"

    def everything(r):
        return r.t_us, r.snap(), r.first_dot, r.nor_bytes, r.sounds, r.rf.regs, bytes(r.uc.mem_read(0x2000_0000, 0x4000))

    def keys():
        r = owned(memory=load_lists(calibrated()), zips=(98101,), beep=1)
        r.tap("UP", "MENU", "DOWN", "EXIT", "BAND", "2")
        return everything(r)

    def voice():
        r, _ = digital_radio(("clear", 0.9))
        r.run_ms(1_500 - r.t_us / 1000)
        assert len(r.said()) > 1_000 and sum(v for k, v in r.busy.items() if k) > 1e6, "there was nothing to hear"
        return *everything(r), r.busy, r.where, r.said(), r.deepest, r.late
    was, took, seen = radio.in_c, [], []
    for way in (was, lambda: None):
        radio.in_c, t0 = way, time.time()
        seen.append((keys(), voice()))
        took.append(time.time() - t0)
    radio.in_c = was
    for what, a, b in zip(("keys", "a voice"), *seen):
        same([x == y for x, y in zip(a, b)], [True] * len(a), what)
    return f"{took[0]:.0f} s instead of {took[1]:.0f}"


def cut_off(r, t):
    """Every 1.4 seconds the modem begins anew, and a millisecond is missing. Now and then that's where the end says that it's the end, 23 to 11 ms before it. Then the noise behind it counts as voice until the
    next frame would be due (docs/P25.md). A packet begins with a frame, and our recordings are always the same, so it meets them far more often than a real call. Which ones changes with every version of the
    program, and where a test is about something else, it takes another one."""
    return any(-24 < x / 1000 - t.ends * 1000 < -10 for x in r.rf.modem.full)


def loud(r, since=0.0, until=1e9):
    """When something came out of the speaker's pin, in milliseconds: the first and the last time. And how loud it was."""
    s = [(t, v) for t, v in r.said() if since <= t < until]
    big = [t for t, v in s if abs(v) > 300]
    return (big[0], big[-1], math.sqrt(sum(v * v for _, v in s) / len(s))) if big else (None, None, 0.0)


def holes(r, t):
    """Where a digital voice is silent for longer than 7 milliseconds, although it goes on afterwards, and for how long. And where it says 5 milliseconds exactly as it did 45 before: then the speaker
    has gone round its ring, and nothing new was in it."""
    s = [(a, v) for a, v in r.said() if t.at * 1000 + 300 < a < t.ends * 1000]
    v = [x for _, x in s]
    first, last = v.index(next(filter(None, v))), max(i for i, x in enumerate(v) if x)
    silent, again, n, same_ = [], [], 0, 0
    for i in range(first, last + 1):
        if v[i] and n >= 56:
            silent.append((round(s[i][0] - t.at * 1000), n // 8))
        n = 0 if v[i] else n + 1
        same_ = same_ + 1 if i >= 360 and v[i] == v[i - 360] and (same_ or abs(v[i]) > 200) else 0
        if same_ == 40:
            again.append(round(s[i][0] - t.at * 1000))
    return silent, again


def test_a_digital_voice():
    """Somebody calls on the channel, in P25 and in the clear: it's in the speaker by itself, and it says what it is and for which group. After it the radio hears what it always hears."""
    for late in range(6):
        r, (t,) = digital_radio(("clear", 1.2 + .06 * late), others=[Voice(CALLS, -80, at=5.2, every=99, lasts=1)])
        r.run_ms(150)
        # Two of its registers nobody has told anything until then. These are the chip's own values, read on a real radio.
        quiet, usual = r.snap(), {CRYSTAL: 0x4F88, 0x4D: 0xA020, **r.rf.regs}
        until(r, lambda: r.enabled, 900)
        r.run_ms(700)
        assert r.speaker and r.green, "nothing in the speaker"
        during = r.snap()
        assert during != quiet
        r.run_ms(t.ends * 1000 + 300 - r.t_us / 1000)
        if not cut_off(r, t):
            break
    assert not r.speaker, "the speaker is still on"
    first, last, how = loud(r)
    assert first < t.at * 1000 + 550 and how > 1_500, (first, last, how)
    # Of its 108 pieces 16 come before it's known that everybody may hear it. The others are heard, 20 ms each, to the end: at most half of the last one is missing.
    s = [a for a, v in r.said() if v]
    assert 92 * 20 - 10 <= s[-1] - s[0] <= 92 * 20 + 12, f"{s[-1] - s[0]:.0f} ms were heard of {92 * 20}"
    same(holes(r, t), ([], []), "silence in the voice, and what's heard twice (after how many ms)")
    assert not r.rf.modem.lost and r.late < 5, f"{r.rf.modem.lost} words were lost, and an interrupt came {r.late:.0f} us late"
    # When a word was there says as much as what's in it. Now and then an old one slips in, and the next one mustn't wait for that: a symbol lasts 208 microseconds. With a call that begins at thirty different moments the longest
    # wait was 68 to 147, in 0.8.1 as in 0.9.0.
    assert r.rf.modem.slipped > 3 and r.rf.modem.waited < 160, f"{r.rf.modem.slipped} old words slipped in, and one waited for {r.rf.modem.waited:.0f} us"
    # Afterwards the chip is set as it was before, everything about it.
    r.run_ms(5_000 - r.t_us / 1000)
    same({hex(x): (hex(usual.get(x, 0)), hex(v)) for x, v in r.rf.regs.items() if v != usual.get(x, 0)}, {}, "what's different afterwards")
    # Right after a digital call it makes sure first that the next voice isn't digital, too. So that one is heard 335 to 405 ms after it has begun, whenever the first one came.
    r.run_ms(5_700 - r.t_us / 1000)
    assert not r.enabled and r.rf.regs[CRYSTAL] == 0x4F88 and r.speaker and r.rf.voice(), "an ordinary voice isn't heard afterwards"
    same(r.sent, [], "transmissions")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"heard after {first - t.at * 1000:.0f} ms, busy for {100 * sum(v for k, v in r.busy.items() if k) / 120e6 / (t.ends - t.at):.0f}% of the call, the stack used {r.stack_used()} bytes"


def test_a_repeaters_tail():
    """After the last word the repeater sends for two more seconds, and nothing in it says that it's P25. In the speaker that rattled at full volume. Now it stays silent for as long as it's there, and
    the screen goes on saying what it is, without a blink. An ordinary voice on the same frequency afterwards is heard all the same."""
    # One call in five is taken for an ordinary voice at first, for a tenth of a second (docs/P25.md), and which one it is changes with every version of the program. This is about its end, so another one will do.
    for late in range(5):
        r, (t,) = digital_radio(("tail", 1.2 + .013 * late), others=[Voice(CALLS, -80, at=6.0, every=99, lasts=3)])
        mistaken = False
        while not loud(r)[0]:
            r.run_ms(10)
            mistaken |= bool(r.speaker) and not r.enabled
            assert r.t_us < 3e6, "nothing is heard"
        if not mistaken:
            break
    assert not mistaken, "five in a row"
    # The voice is over 2 seconds before the signal is. Until then, and half a second behind its end, only the digital way into the speaker may be open.
    rattled, spoke, said, away, was = 0, 0, [], 0, None
    while r.t_us < (t.ends + .5) * 1e6:
        r.run_ms(10)
        rattled += r.speaker and not r.enabled
        spoke += r.speaker and r.t_us > (t.ends - 1.8) * 1e6
        # What stands at the right end of the line with the meter: P25 in green, then in white, then that it's quiet. But when it's just been started it uses the first gap to look for the weather station.
        fb = r.lcd.fb
        word = [fb[y * 160 + x] for y in range(78, 92) for x in range(118, 158)]
        away = r.t_us if abs(r.rf.freq_hz() - CALLS) > 20_000 else away
        # Seen twice, or this look may have come while the display was painting it.
        if word == was and said[-1:] != [word] and r.t_us - away > 200_000:
            said.append(word)
        was = word
    same((rattled, spoke), (0, 0), "hundredths of a second in the speaker, rattling and after the last word")
    same(len(said), 3, "words on the screen, one after the other")
    r.run_ms(6_000 - r.t_us / 1000)
    late = until(r, lambda: r.speaker, 1_000)
    assert not r.enabled and r.rf.voice(), "that's no ordinary voice"
    return f"silent for two seconds, and an ordinary voice after {late:.0f} ms"


def test_a_phase_two_voice():
    """Phase 2 (`p25::two`): two calls take turns on one frequency. Where nobody has been heard yet, the modem waits for Phase 1's beginnings in vain and then for Phase 2's, and the call is in the
    speaker by itself. It knows the numbers of the system that `p25_two.py` sends, and of no other yet."""
    if 13 not in parts():
        return "skipped: this firmware has no Phase 2 (build.sh --no-default-features)"
    r, (t,) = digital_radio(("two", 1.2))
    until(r, lambda: r.enabled, 1_500)
    noticed = r.t_us / 1000 - t.at * 1000
    r.run_ms(t.ends * 1000 + 300 - r.t_us / 1000)
    assert not r.speaker, "the speaker is still on"
    first, last, how = loud(r)
    assert first is not None and how > 1_000, (first, last, how)
    s = [a for a, v in r.said() if v]
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    same(r.sent, [], "transmissions")
    return f"noticed after {noticed:.0f} ms, heard after {first - t.at * 1000:.0f} ms for {s[-1] - s[0]:.0f} ms, busy for {100 * sum(v for k, v in r.busy.items() if k) / 120e6 / (t.ends - t.at):.0f}% of the call, the stack used {r.stack_used()} bytes"


def test_an_encrypted_phase_two_voice():
    """Phase 2 again, but nobody but those it's for may hear it: nothing comes out of the speaker, and afterwards the radio listens as usual."""
    if 13 not in parts():
        return "skipped: this firmware has no Phase 2 (build.sh --no-default-features)"
    r, (t,) = digital_radio(("two-secret", 1.2))
    until(r, lambda: r.enabled, 1_500)
    since = r.t_us / 1000
    r.run_ms(t.ends * 1000 - 60 - since)
    assert r.enabled and not r.speaker
    r.run_ms(1_500)
    assert not r.enabled and r.rf.regs[CRYSTAL] == 0x4F88
    same((loud(r)[0], [s for s in r.sounds if s[0] > since]), (None, []), "what came out of the speaker")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"noticed after {since - t.at * 1000:.0f} ms"


def test_all_voices_are_equally_loud():
    """Until 0.8.1 an ordinary call was 16 dB louder than a digital one, so whoever had turned the knob for the one heard nothing of the other (Kara, 2027-01-01). With the volumes of her radios, 55 for wide and for narrow channels, and with those
    of a radio that the factory has made softer."""
    out = []
    for factory in (55, 29, 25):
        r, (t,) = digital_radio(("clear", 1.2), others=[Voice(CALLS, -75, every=99, lasts=3, at=5.2), Voice(88_100_000, -50, half=100_000)], block=((0xF213, factory), (0xF214, factory)))
        until(r, lambda: r.enabled, 1_200)
        r.run_ms(900)
        digital = r.loudness(digital=True)
        r.run_ms(6_500 - r.t_us / 1000)
        assert not r.enabled and r.rf.voice(), "no ordinary voice after the digital one"
        ordinary = r.loudness()
        r.run_ms(2_500)
        r.tap("BAND", "5", after_ms=1_500)
        music = r.loudness()
        assert None not in (digital, ordinary, music) and max(digital, ordinary, music) - min(digital, ordinary, music) < 4.5 and abs(digital - ordinary) < (1 if factory > 28 else 2.5), (factory, digital, ordinary, music)
        out.append(f"{ordinary - digital:+.1f} dB and {music - digital:+.1f}")
    return f"an ordinary voice and an FM station against a digital one: {', '.join(out)}"


def test_a_weak_digital_voice():
    """One that's hard to hear: six signs in a hundred are wrong, some four times a second the chip hands out an old word, and every 1.4 seconds its modem begins anew. Still there's no hole in the voice, and
    nothing old comes a second time."""
    r, (t,) = digital_radio(("weak", 0.7))
    r.run_ms(t.ends * 1000 + 60 - r.t_us / 1000)
    anew = [x / 1e3 - t.at * 1000 for x in r.rf.modem.begun]
    assert sum(500 < x < 2_000 for x in anew) >= 1, f"the modem never began anew: {anew}"
    same(holes(r, t), ([], []), "silence in the voice, and what's heard twice (after how many ms)")
    first, last, how = loud(r)
    assert first < t.at * 1000 + 650 and last > t.ends * 1000 - 150 and how > 1_000, (first - t.at * 1000, last - t.at * 1000, how)
    return f"heard after {first - t.at * 1000:.0f} ms, the modem began {len(anew)} times"


def test_a_simulcast_voice():
    """The other kind of P25, which several transmitters send at the same time. The signs are the same, but how long each one lasts says nothing about the rest."""
    r, (t,) = digital_radio(("simulcast", 0.7))
    r.run_ms(t.ends * 1000 + 60 - r.t_us / 1000)
    same(holes(r, t), ([], []), "silence in the voice, and what's heard twice (after how many ms)")
    first, last, how = loud(r)
    assert first < t.at * 1000 + 650 and last > t.ends * 1000 - 150 and how > 1_000, (first - t.at * 1000, last - t.at * 1000, how)
    return f"heard after {first - t.at * 1000:.0f} ms"


def test_no_digital_voices_on_the_other_board():
    """What the modem of the chip with the B does at this speed, nobody has tried yet. So nothing is different there: it's told nothing new, and nothing interrupts the processor."""
    r, (t,) = digital_radio(("clear", 1.2), chip=WITH_B)
    fetched = r.fetched()
    while r.t_us < 2.4e6:
        r.run_ms(50)
        assert not r.enabled and r.fetched() == fetched, "it follows a digital voice"
    same({hex(x) for x in (CRYSTAL, 0x4D, 0x5A, 0x5B) if x in r.rf.regs}, set(), "what it was told")
    r.talk(300)
    same([s.hz for s in r.sent], [CALLS], "one transmission")


def test_a_digital_voice_after_a_key():
    """The sound of a key uses what the modem needs to notice a digital voice. It gets it back."""
    r, (t,) = digital_radio(("clear", 1.5), beep=1)
    r.sounds.clear()
    r.tap("UP", "DOWN")
    assert len(r.sounds) == 2 and r.t_us < 1.5e6, "the keys make no sound"
    until(r, lambda: r.enabled, 1_500_000 / 1000 - r.t_us / 1000 + 300)
    until(r, lambda: loud(r)[0], 800)


def test_an_encrypted_digital_voice():
    """Nobody but those it's for may hear it, so nothing comes out of the speaker, and a padlock says why."""
    r, (t,) = digital_radio(("secret", 1.2))
    r.run_ms(t.at * 1000 + 100 - r.t_us / 1000)
    since = r.t_us / 1000
    r.run_ms(t.ends * 1000 - 60 - since)
    assert r.enabled and not r.speaker
    locked = r.snap()
    r.run_ms(1_500)
    assert r.snap() != locked and not r.enabled and r.rf.regs[CRYSTAL] == 0x4F88
    same((loud(r)[0], [s for s in r.sounds if s[0] > since]), (None, []), "what came out of the speaker")


def test_talking_over_a_digital_voice():
    """The talk button works as always, and the chip is at its usual speed before the wave goes up: the emulated one wouldn't let it. And it's set as it is when nobody was there before."""
    def talks():
        r.key = "PTT"
        r.run_ms(400)
        assert r.rf.sending
        regs = dict(r.rf.regs)
        r.key = None
        r.run_ms(500)
        return regs
    r, (t,) = digital_radio(("clear", 2.6))
    r.run_ms(200)
    usual = talks()
    until(r, lambda: r.enabled, 1_900)
    r.run_ms(700)
    after = talks()
    # What the modem waits for, and what the squelch goes by: it's off, and that belongs to the receiver.
    idle = {0x5A, 0x5B, 0x5C, 0x5D, 0x5E, 0x72, 0x4D, 0x4E, 0x4F, 0x78}
    same({hex(x): (hex(v), hex(after.get(x, 0))) for x, v in usual.items() if after.get(x) != v and x not in idle}, {}, "what's different while it transmits")
    same((after[0x58], after[0x59], after[0x3F]), (0, 0, 0), "the modem")
    same([s.hz for s in r.sent], [CALLS] * 2, "two transmissions")
    # If they still talk after that, they're heard again.
    r.run_ms(t.ends * 1000 + 1_200 - r.t_us / 1000)
    assert not r.speaker and not r.enabled


def test_the_settings_during_a_digital_voice():
    """They need the same place in the working memory. So the voice stops for as long as somebody looks at them, and goes on after that."""
    r, (t,) = digital_radio(("clear", 1.2))
    until(r, lambda: r.enabled, 900)
    r.run_ms(600)
    r.tap("MENU")
    # Half of the processor's time belongs to the voice until then.
    until(r, lambda: not r.enabled and r.fetched() == SETTINGS, 100)
    r.tap("DOWN", "DOWN")
    r.run_ms(150)
    assert not r.speaker, "it rattles meanwhile"
    r.tap("EXIT")
    until(r, lambda: r.enabled, 700)
    since = r.t_us / 1000
    until(r, lambda: loud(r, since)[0], 800)


def scans_by(name, at):
    """It scans the ham channels, and gets to the one with the call at 2.1 seconds."""
    r, (t,) = digital_radio((name, at))
    # Two channels back, and from there up again.
    r.tap("DOWN", "DOWN")
    r.key = "UP"
    r.run_ms(1_100)
    r.key = None
    until(r, lambda: r.enabled, 1_500)
    same(r.rf.freq_hz(), CALLS - 8_700, "where it is")
    return r, t


def test_a_scan_and_a_digital_voice():
    """A scan stops for it like for any other voice, stays while it lasts, and goes on two seconds after it."""
    r, t = scans_by("clear", 1.9)
    until(r, lambda: loud(r)[0], 900)
    r.run_ms(t.ends * 1000 + 900 - r.t_us / 1000)
    assert loud(r)[1] > t.ends * 1000 - 200, "it went on too early"
    r.run_ms(2_000)
    assert r.rf.freq_hz() != CALLS and not r.enabled, "it doesn't go on"


def test_a_scan_right_at_the_beginning_of_a_digital_voice():
    """Then the squelch is still shut, and nothing at all has been in the speaker. It stays nevertheless."""
    r, t = scans_by("clear", 1.84)
    same([x for x in r.sounds if x[0] > 2_000], [], "what was in the speaker before")
    until(r, lambda: loud(r)[0], 900)
    assert r.enabled and loud(r)[1] > 2_500


def test_a_scan_past_an_encrypted_digital_voice():
    """It goes on as soon as that's known, and nothing at all is heard, also if it comes at a moment when no frame begins for a while."""
    r, t = scans_by("secret", 1.75)
    since = 2_000
    stayed = until(r, lambda: r.rf.freq_hz() not in (CALLS, CALLS - 8_700), 900)
    same((loud(r)[0], [x for x in r.sounds if x[1] > since]), (None, []), "what came out of the speaker")
    assert not r.enabled and r.rf.regs[CRYSTAL] == 0x4F88
    return f"after {stayed:.0f} ms"


def test_a_digital_channel_with_nothing_but_data():
    """No voice will ever come there. It says P25 and keeps quiet, and a scan goes on at once."""
    r, (t,) = digital_radio(("data", 1.2))
    quiet = r.snap()
    until(r, lambda: r.enabled, 900)
    r.run_ms(400)
    since = r.t_us / 1000
    said = r.snap()
    r.run_ms(t.ends * 1000 - 100 - since)
    assert said != quiet and said == r.snap() and r.enabled, "the screen, or it has given up"
    same((loud(r)[0], [x for x in r.sounds if x[1] > since]), (None, []), "what came out of the speaker")
    r.run_ms(1_300)
    assert not r.enabled and r.rf.regs[CRYSTAL] == 0x4F88
    r, t = scans_by("data", 1.7)
    stayed = until(r, lambda: r.rf.freq_hz() not in (CALLS, CALLS - 8_700), 400)
    return f"a scan stays {stayed:.0f} ms"


def test_the_scan_of_two_and_a_digital_voice():
    """The one with the voice gets the screen. The second time the battery saver is at work, too."""
    r, talks = digital_radio(("clear", 9.0), ("clear", 24.0))
    r.run_ms(3_000 - r.t_us / 1000)
    r.hold("AB")
    r.tap("UP", after_ms=200)
    r.hold("AB")
    r.tap("AB", "AB")
    r.run_ms(1_000)
    assert CALLS in r.rf.tuned[-2:] and len(set(r.rf.tuned[-6:])) == 2, r.rf.tuned[-6:]
    for t in talks:
        r.run_ms(t.at * 1000 - r.t_us / 1000)
        until(r, lambda: r.enabled and loud(r, t.at * 1000)[0], 1_700)
        r.run_ms(t.ends * 1000 + 500 - r.t_us / 1000)
        assert loud(r, t.at * 1000)[1] > t.ends * 1000 - 200, "it went on too early"
    assert asleep(r) > 1_000, "the battery saver never came"


def test_the_watch_list_and_a_digital_voice():
    """Three channels take turns, and on one of them somebody calls in P25, with the battery saver at work. The radio finds that out in the middle of the round, and stays."""
    r, (t,) = digital_radio(("clear", 24.0))
    # The first three ham channels: hold blue, and on to the next one.
    for _ in range(3):
        r.hold("AB", after_ms=150)
        r.tap("UP", after_ms=150)
    same(len(listed(r.nor.mem)), 3, "how many are on the list")
    r.tap("AB", "AB")
    assert r.t_us < 12e6, "that took too long"
    r.run_ms(t.at * 1000 - r.t_us / 1000)
    assert asleep(r) > 500, "the battery saver never came"
    late = until(r, lambda: r.enabled and loud(r, t.at * 1000)[0], 2_300)
    # At its double speed the chip is 8,700 hertz lower, on purpose.
    assert abs(r.rf.freq_hz() - CALLS) < 9_000, f"it's at {r.rf.freq_hz()}"
    r.run_ms(t.ends * 1000 + 300 - r.t_us / 1000)
    assert loud(r, t.at * 1000)[1] > t.ends * 1000 - 200, "it went on too early"
    r.run_ms(3_000)
    assert len(set(r.rf.tuned[-8:])) >= 3, "it doesn't go on after the call"
    return f"in the speaker after {late:.0f} ms"


def test_the_scan_of_two_and_ordinary_voices():
    """Where nobody has been heard yet the speaker waits a moment, and the scan stays that long, also with somebody who flutters. And whoever answers the owner is heard at once."""
    r, _ = digital_radio()
    r.run_ms(3_500 - r.t_us / 1000)
    r.hold("AB")
    r.tap("UP")
    here = r.rf.freq_hz()
    r.run_ms(200)
    r.hold("AB")
    r.tap("AB", "AB")
    r.run_ms(3_000)
    until(r, lambda: r.rf.freq_hz() == CALLS, 400)
    # Nobody means whichever channel that is just now. The first press ends the scan, the second one talks.
    r.talk(300)
    same(r.sent, [], "transmissions out of a running scan")
    r.talk(300)
    same([s.hz for s in r.sent], [here], "where it talks")
    r.run_ms(300)
    r.rf.voices.append(Voice(here, -80))
    answer = until(r, lambda: r.speaker, 400)
    assert answer < 80, f"an answer is heard after {answer:.0f} ms"
    r.rf.voices.clear()
    r.run_ms(3_000)
    r.tap("AB", "AB")
    r.rf.voices.append(Voice(CALLS, -80, every=.08, lasts=.05))
    late = until(r, lambda: r.speaker, 2_000)
    at(r, CALLS, "the one with the voice")
    return f"an answer after {answer:.0f} ms, somebody who flutters on the other channel after {late:.0f}"


def test_music_and_a_digital_voice():
    """The music stops for it as for any other call, and comes back."""
    kexp = 90_300_000
    r, (t,) = digital_radio(("clear", 9.0), others=[Voice(kexp, -50)])
    r.run_ms(4_000 - r.t_us / 1000)
    r.tap("BAND", str(MUSIC))
    r.run_ms(300)
    for _ in range(40):
        if r.fm.hz == kexp:
            break
        r.tap("UP")
        r.run_ms(100)
    until(r, lambda: music(r) == kexp, 600)
    assert r.t_us < 8.5e6
    r.run_ms(t.at * 1000 - r.t_us / 1000)
    until(r, lambda: r.enabled and r.speaker and not r.fm.on and loud(r)[0], 1_500)
    until(r, lambda: music(r) == kexp, 10_000)


def test_music_beside_a_digital_voice_that_nobody_may_hear():
    """On the channel that the radio guards beside the music there's nothing but data. That's no call: another station plays as soon as somebody wants it, and a scan finds the next one and stays there."""
    kexp = 90_300_000
    r, _ = digital_radio(*(("data", 1.0 + 1.72 * i) for i in range(9)), others=[Voice(kexp, -50)])
    r.run_ms(4_200 - r.t_us / 1000)
    assert r.enabled
    r.tap("BAND", str(MUSIC))
    r.run_ms(300)
    for _ in range(40):
        if r.fm.hz == kexp:
            break
        r.tap("UP")
        r.run_ms(100)
    until(r, lambda: music(r) == kexp, 700)
    # Three down and one up again by hand, and the rest is for the scan.
    r.tap("DOWN", "DOWN", "DOWN")
    r.key = "UP"
    r.run_ms(1_100)
    r.key = None
    until(r, lambda: music(r) == kexp, 3_000)
    r.run_ms(700)
    assert music(r) == kexp and r.enabled, "it doesn't stay, or the signal was over"
    assert r.t_us < 16.2e6


def between_music_and_a_digital_voice(*at):
    """A music station, one press beside it a channel with encrypted calls, and right back: the radio chip has nothing to do then and sleeps."""
    import p25_radio
    memory = bytearray(said_who(load_apps(load_letters(remember(load_lists(calibrated()), GMRS | HAM | FAMILY, zips=(98101,), group=8, beep=1))), b""))
    write_channel(memory, 1, "Music", 88_500_000)
    write_channel(memory, 2, "Hams", CALLS, CALLS)
    r = p25_radio.Digital(nor=bytes(memory), on_air=[*(p25_radio.Talk(CALLS, -70, at=t, name="p25-secret.modem") for t in at), Voice(88_500_000, -50)])
    until(r, lambda: r.fm.hz == 88_500_000, 900)
    r.run_ms(3_800 - r.t_us / 1000)
    r.tap("UP")
    until(r, lambda: r.enabled, 900)
    r.run_ms(300)
    r.tap("DOWN")
    until(r, lambda: r.rf.asleep and music(r) == 88_500_000, 700)
    return r


def test_asleep_right_after_a_digital_voice():
    """The chip has to have its usual speed before it sleeps, because nobody knows whether it hears anything then. The emulated one wouldn't let it."""
    r = between_music_and_a_digital_voice(3.9, 5.1)
    # The keys make their sound all the same: that doesn't come out of the chip, so it sleeps on.
    woke, heard = r.rf.woke, len(r.hums)
    r.tap("SIDE2", "SIDE2")
    assert any(v for _, v in r.hums[heard:]), "the keys make no sound"
    same(r.rf.woke, woke, "the chip has woken up")
    r.tap("UP")
    r.talk(300)
    same([s.hz for s in r.sent], [CALLS], "one transmission")


def test_awake_again_beside_a_digital_voice():
    """And up once more to the same channel, where somebody still talks. First the usual receiver hears it, and that would rattle until the next beginning is noticed."""
    r = between_music_and_a_digital_voice(3.9, 5.1, 6.3)
    r.press("UP", ms=60, after_ms=0)
    r.key = None
    # The key's own sound comes first.
    until(r, lambda: r.t_us / 1e6 > 0 and not r.fm.hz, 300)
    r.run_ms(80)
    rattles = 0
    while not r.enabled:
        r.run_ms(5)
        rattles += 5 * bool(r.speaker)
        assert r.t_us < 7.4e6, "the digital voice isn't noticed again"
    assert rattles <= 5, f"it rattled for {rattles} ms"


def test_a_crash_restarts_the_radio():
    """A panic is an instruction that the processor doesn't know. That ends in the program's own handler, and it restarts the radio at once: a transmitter may be on, and the watchdog would take its time."""
    r = owned()
    r.run_ms(300)
    r.pc, since = screen_emu.IMAGE_BASE + next(i for i in range(0, len(r.image), 2) if r.image[i:i + 2] == b"\xfe\xde"), r.t_us
    try:
        r.run_ms(100)
    except screen_emu.PanicReset:
        assert r.t_us - since < 1_000, f"after {(r.t_us - since) / 1000:.0f} ms"
        return
    raise AssertionError("it goes on")


def test_a_crash_in_the_middle_of_a_digital_voice():
    """The processor begins anew, but the radio chip still has the wrong speed, and its squelch is held shut. Nobody knows whether it forgets that by itself. Then the first voice is heard all the same,
    and the first press of the talk button goes out where it should."""
    import p25_radio
    memory = said_who(load_letters(remember(load_lists(calibrated()), GMRS | HAM | FAMILY, zips=(98101,), group=1)), b"")
    for speaks in (False, True):
        r = p25_radio.Digital(nor=bytes(memory), on_air=[] if speaks else [Voice(CALLS, -70)])
        dict.update(r.rf.regs, {CRYSTAL: 0x4F08, 0x4D: 0xA000})
        r.run_ms(330)
        r.tap("EXIT", after_ms=100)
        r.tap("BAND", "2")
        if speaks:
            r.talk(300)
            # And whatever else may have become of it: the last look at it is right before the wave goes up.
            r.run_ms(300)
            dict.update(r.rf.regs, {CRYSTAL: 0x4F08})
            r.talk(300)
            same([s.hz for s in r.sent], [CALLS] * 2, "two transmissions")
        else:
            until(r, lambda: r.speaker and r.rf.voice(), 900)
        same((r.rf.regs[CRYSTAL], r.rf.regs[0x4D]), (0x4F88, 0xA020), "its own values")


def each(things, what):
    """What becomes of the radio as it is now, once for each of these, all from the same moment on: `what(thing)` runs in a copy of this process and gives back some numbers."""
    out = {}
    for x in things:
        i, o = os.pipe()
        copy = os.fork()
        if not copy:
            try:
                os.write(o, json.dumps(what(x)).encode())
            finally:
                os._exit(0)
        os.close(o)
        with os.fdopen(i) as f:
            said = f.read()
        os.waitpid(copy, 0)
        assert said, f"nothing came of {x}"
        out[x] = json.loads(said)
    return out


def rattles(r, name="clear", **k):
    """Somebody calls in P25 from now on. For how long the usual receiver is in the speaker until that's noticed, and when that is, in milliseconds."""
    import p25_radio
    t = p25_radio.Talk(CALLS, -70, at=r.t_us / 1e6, name=f"p25-{name}.modem", **k)
    r.rf.voices.append(t)
    n = 0
    while not r.enabled:
        r.run_ms(2)
        n += 2 * bool(r.speaker)
        assert r.t_us < t.at * 1e6 + 800_000, "the digital voice isn't noticed"
    return n, round(r.t_us / 1000 - t.at * 1000)


def test_a_digital_voice_wakes_the_radio():
    """When nobody talks it sleeps three quarters of the time, and so it mostly comes into the middle of a call. What that sounds like, until the next frame begins, isn't in the speaker. Kara heard it on 2026-12-30
    from a real station: a loud noise or a pop, now and then, right before the voice."""
    r, _ = digital_radio()
    until(r, lambda: r.rf.asleep, 12_000)

    def one(ms):
        r.run_ms(ms)
        return rattles(r)
    got = each((0, 60, 120, 180, 300), one)
    same({ms: n for ms, (n, _) in got.items() if n}, {}, "for how long it rattled, for a call that begins so many ms after it fell asleep")
    return f"noticed after {min(w for _, w in got.values())} to {max(w for _, w in got.values())} ms"


def test_a_digital_voice_out_of_nowhere():
    """The radio is awake, but it doesn't hear how the call begins, because it's too weak or fades in. The first one on this channel, and the next one, too."""
    r, _ = digital_radio()
    r.run_ms(1_500 - r.t_us / 1000)
    got = each((.02, .1, .2), lambda late: rattles(r, late=late))
    same({late: n for late, (n, _) in got.items() if n}, {}, "for how long it rattled, for a call that's heard only so many seconds after its beginning")

    def crackle(late):
        # Something short that opens the squelch, a second before.
        r.rf.voices.append(Voice(CALLS, -80, at=r.t_us / 1e6, every=1_000, lasts=.03))
        r.run_ms(1_000)
        return rattles(r, late=late)
    same(each((.1,), crackle)[.1][0], 0, "for how long it rattled, a second after a crackle")
    rattles(r, name="zero")
    until(r, lambda: not r.enabled, 3_000)
    r.run_ms(500)
    same(rattles(r, late=.1)[0], 0, "for how long the second one rattled")


def test_a_digital_voice_while_the_settings_are_open():
    """There's no room for it then, so the radio is silent. Also when the beginning of a frame can't be made out: the next one is 180 ms later. Three times in a hundred the check is wrong (`p25::check`), and which time that
    is depends on a millisecond more or less. Then it rattles once, and not for long."""
    import p25_radio
    r, _ = digital_radio()
    r.tap("MENU")
    r.run_ms(500)
    r.sounds.clear()
    r.rf.voices.append(p25_radio.Talk(CALLS, -70, at=r.t_us / 1e6, name="p25-clear.modem", gap=(.27, .29)))
    # It's looked at again and again, but never for longer than that takes: 220 ms at the most (`CHECKED` in radio.rs), 110 to 200 at twelve different moments.
    longest = now = 0
    for _ in range(120):
        r.run_ms(10)
        now = now + 10 if r.enabled else 0
        longest = max(longest, now)
    assert 50 < longest <= 230, f"it's heard after all, for {longest} ms"
    rattled = sum(to - since for since, to in r.sounds)
    assert len(r.sounds) < 2 and rattled < 340, f"what was in the speaker, from when to when: {r.sounds}"
    return f"it rattled for {rattled:.0f} ms"


def test_a_scan_finds_somebody_who_flutters():
    """He's there for a tenth of a second and gone for 30 ms, again and again. The speaker waits on a channel that's new, and a scan mustn't go on at the first gap in the meantime."""
    r, _ = digital_radio()
    r.tap("DOWN", "DOWN")
    r.rf.voices.append(Voice(CALLS, -80, every=.13, lasts=.1))
    r.key = "UP"
    r.run_ms(1_100)
    r.key = None
    late = until(r, lambda: r.speaker, 1_500)
    at(r, CALLS, "where it stops")
    r.run_ms(1_500)
    at(r, CALLS, "where it stays")
    return f"{late:.0f} ms later"


def test_a_lasting_tone_looks_like_a_digital_voice():
    """It changes sides as regularly as one. Then the radio looks for frames, finds none, and knows better: within a second it's heard. The next time it's heard at once."""
    import p25_radio
    r, _ = digital_radio()
    r.run_ms(500)
    r.rf.voices.append(p25_radio.Hum(CALLS, -80, at=r.t_us / 1e6, tone=1_200))
    late = until(r, lambda: r.speaker, 1_500)
    assert 400 < late < 1_000, f"heard after {late:.0f} ms"
    r.run_ms(700)
    assert r.speaker, "and then not any more"
    return f"heard after {late:.0f} ms"


def test_after_half_a_minute_it_looks_again():
    """Where an ordinary voice was heard last, everybody is heard at once. But not for ever: after half a minute without one a digital voice is recognized there by the check, before its first frame could be noticed. Meanwhile
    the radio has slept, too."""
    import p25_radio
    r, _ = digital_radio(others=[Voice(CALLS, -80, every=1_000, lasts=2)])
    until(r, lambda: r.speaker, 3_000)
    r.run_ms(33_000)
    assert not r.speaker
    at_ = r.t_us / 1e6
    r.rf.voices.append(p25_radio.Talk(CALLS, -70, at=at_, name="p25-simulcast.modem"))
    r.sounds.clear()
    until(r, lambda: loud(r, at_ * 1000)[0], 1_200)
    same([s for s in r.sounds if s[1] and s[1] - s[0] < 300], [], "how long it rattled first")


def test_the_first_voice_on_a_channel():
    """It could be a digital one, and for a moment the radio finds out. But only with the first: whoever talks there later is heard at once, also when the radio has slept, and so is whoever answers. And one that comes
    and goes all the time isn't shut out."""
    r, _ = digital_radio(others=[Voice(CALLS, -80, at=2.0, every=3.0, lasts=1)])
    r.run_ms(2_000 - r.t_us / 1000)
    first = until(r, lambda: r.speaker, 400)
    r.run_ms(5_000 - r.t_us / 1000)
    second = until(r, lambda: r.speaker, 400)
    assert 100 < first < 200 and second < 80, f"heard after {first:.0f} and {second:.0f} ms"
    r.rf.voices.clear()
    until(r, lambda: r.rf.asleep, 13_000)
    r.rf.voices.append(Voice(CALLS, -80))
    late = until(r, lambda: r.speaker, 500)
    assert late < 400, f"after its sleep it hears somebody after {late:.0f} ms"
    # Another channel. Nobody has been heard there, but the owner calls.
    r.rf.voices.clear()
    r.tap("UP")
    r.talk(300, after_ms=400)
    r.rf.voices.append(Voice(r.rf.freq_hz(), -80))
    answer = until(r, lambda: r.speaker, 400)
    assert answer < 80, f"an answer is heard after {answer:.0f} ms"
    # And one more, with somebody who's there for 30 ms and gone for 70, again and again.
    r.rf.voices.clear()
    r.tap("UP")
    r.run_ms(300)
    r.rf.voices.append(Voice(r.rf.freq_hz(), -80, at=r.t_us / 1e6, every=.1, lasts=.03))
    flutters = until(r, lambda: r.speaker, 1_000)
    return f"the first after {first:.0f} ms, the second after {second:.0f}, out of its sleep after {late:.0f}, an answer after {answer:.0f}, one that flutters after {flutters:.0f}"


def test_the_first_voices_on_eight_channels():
    """The radio finds out once for each channel that somebody there isn't a digital voice, and remembers that for half a minute, for as many channels as the watch list has. Whoever goes on talking there is heard at
    once. A ninth one costs the memory of the one that was longest ago."""
    r, _ = digital_radio()
    r.rf.voices.clear()
    hams, took = [int(CALLS + 15_000 * n) for n in range(9)], []
    for turn in (range(8), range(8), (8, 0)):
        for n in turn:
            frequency(r, *f"{hams[n] // 1_000}") if r.rf.freq_hz() == CALLS and not took else r.tap(*f"{hams[n] // 1_000}")
            r.run_ms(250)
            r.rf.voices = [Voice(r.rf.freq_hz(), -80)]
            took.append(until(r, lambda: r.speaker, 500))
            # Whoever is gone at once could be a digital voice after all, or only a crackle.
            r.run_ms(700)
            r.rf.voices = []
            until(r, lambda: not r.speaker, 500)
    first, again, (ninth, forgotten) = took[:8], took[8:16], took[16:]
    assert min(first) > 100 and max(again) < 80 and min(ninth, forgotten) > 100, [round(x) for x in took]
    return f"the first ones after {min(first):.0f} to {max(first):.0f} ms, and then after {min(again):.0f} to {max(again):.0f}"


def test_the_alarm_and_a_digital_voice():
    """Somebody calls for help, and on that channel there's an encrypted call after the other. Nobody answers in one of those, so the alarm sounds with every light."""
    r, _ = digital_radio(*(("secret", 1.5 + 1.2 * i) for i in range(6)))
    call_for_help(r)
    r.press("MENU", ms=60, after_ms=30)
    at(r, CALLS, "where hams listen for calls")
    until(r, lambda: r.speaker, 2_000)
    until(r, lambda: not r.speaker and not r.flashlight, 2_000)
    r.sounds.clear()
    r.flashes.clear()
    noticed = 0
    for _ in range(450):
        r.run_ms(10)
        noticed += r.enabled
    assert noticed > 30, "no digital voice was noticed in between"
    tones, lights = ([x[:2] for x in all_of_them if None not in x[:2]] for all_of_them in (r.sounds, r.flashes))
    same(len(tones), len(lights), "as many tones as lights")
    apart = max(max(abs(a - b) for a, b in zip(tone, light)) for tone, light in zip(tones, lights))
    assert len(tones) > 3 and apart < 25, f"{len(tones)} tones, up to {apart} ms apart from the light"
    return f"{apart:.0f} ms apart at most"


def test_the_busy_view_during_a_digital_voice():
    """It measures, and for that the chip needs its usual speed: otherwise it looks beside every channel."""
    r, (t,) = digital_radio(("secret", 1.2))
    until(r, lambda: r.enabled, 900)
    r.run_ms(300)
    r.tap("SIDE1")
    r.run_ms(300)
    assert not r.enabled and r.rf.regs[CRYSTAL] == 0x4F88, "it measures at the wrong speed"


def test_a_key_at_the_beginning_of_a_digital_voice():
    """Its beep would end what has just begun, and the voice would come later. So there's none, as with every other voice."""
    def goes_on(late):
        r, (t,) = digital_radio(("clear", 1.2 + late), beep=1)
        until(r, lambda: r.enabled, 900)
        for _ in range(3):
            r.tap("SIDE2")
            # Between the check and the program for the voice it's off for 14 milliseconds, with or without a key.
            if not r.enabled:
                r.run_ms(20)
            if not r.enabled or r.rf.regs[CRYSTAL] != 0x4F08:
                return False
        until(r, lambda: loud(r)[0], 700)
        return True
    # A beep would end every one of them. Some one in five has to be looked at a second time, a tenth of a second later, without any key: that's up to the moment in which the call begins (docs/P25.md).
    starts = next((n for n, late in enumerate((0, 0.006, 0.012, 0.018), 1) if goes_on(late)), 0)
    assert starts, "a beep has ended it"
    return f"the first look was enough for number {starts}"


def test_the_group_of_the_next_digital_call():
    """The bottom line says which group is called. When the next call begins, it's no longer that one, however soon it comes."""
    def line():
        s = r.snap()
        return tuple(tuple(s[y * W + 6:y * W + 110]) for y in range(95, 110))
    for late in range(6):
        r, (one, two) = digital_radio(("clear", 0.9 + .06 * late), ("zero", 3.2 + .06 * late))
        before = line()
        r.run_ms(one.ends * 1000 - 200 - r.t_us / 1000)
        first = line()
        assert first != before, "no group"
        r.run_ms(two.at * 1000 + 60 - r.t_us / 1000)
        if not cut_off(r, one):
            break
    seen = []
    while r.t_us < two.ends * 1e6 + 100_000:
        r.run_ms(20)
        seen.append(line())
    assert first not in seen, f"the first call's group, {20 * seen.index(first)} ms later"
    assert len(set(seen) - {before}) >= 1, "no group in the second call"


def test_wild_keys_and_digital_voices():
    """A child plays with the radio while calls come and go."""
    calls = [(name, 1.2 + 2.4 * i) for i, name in enumerate(("clear", "secret", "clear", "clear"))]
    r, _ = digital_radio(*calls, beep=1, both=2 * (4 + 5 * 2))
    r.marks_anew()
    rnd = random.Random(11)
    while r.t_us < 10.5e6:
        k = rnd.choice(["MENU", "EXIT", "EXIT", "EXIT", "UP", "DOWN", "BAND", "VM", "AB", "#", "*", "PTT", "SIDE1", "2", "5"])
        if k == "PTT":
            r.talk(250, after_ms=200)
        else:
            r.tap(k, after_ms=rnd.choice((60, 200, 700)))
    assert r.stack_used() < STACK and r.hungry < 1_000_000, (r.stack_used(), r.hungry)
    return f"the stack used {r.stack_used()} bytes, the watchdog waited {r.hungry / 1000:.0f} ms at most"


def test_wild_keys_with_morse():
    """A child plays with a hidden radio and with the lesson. Nothing but the owner's call sign may go out by itself."""
    r = owned(memory=said_who(load_lists(calibrated())), zips=(98101,), group=1)

    def opens(r, n):
        r.tap("BAND", "2", "1")
        app(r, ("hide", "learn")[n % 2])
    return wild_keys(r, 13, 60, opens, [*ANY_KEY, "MENU", "MENU", "1", "2", "3", "4"], itself=("nothing", "700 Hz"))


def questions(name):
    """The questions, out of the plain file: number, right answer, question, answers."""
    out = []
    for q in (pathlib.Path(__file__).resolve().parent.parent / f"exam/{name}.txt").read_text().split("\n\n"):
        lines = [x for x in q.splitlines() if not x.startswith("#")]
        if lines and not lines[0].endswith("*"):
            out.append((lines[0][:5], "ABCD".index(lines[0][6]) + 1, *lines[1:]))
    return out


KNOWN, CHOICES = 0x1A_6000, 0x1A_9000  # a sector for each of the three exams, and one that says which of them was chosen


def practice(n, questions):
    """Somebody chooses the n-th exam and practices. What was answered right is written down, a bit for each, and still there the next day. The radio goes on hearing its channel meanwhile. Whether every
    question looks as it should is for the core's tests (core/src/ui/tests/quiz.rs)."""
    memory = load_letters(said_who(calibrated()))
    r = owned(memory=memory, group=1, on_air=[Voice(146_520_000, -80, at=8, every=600, lasts=3)])
    before = bytes(r.nor.mem)
    mark(r, "exam")
    r.hungry = 0
    r.tap("MENU")
    r.run_ms(600)
    same(r.fetched(), EXAM, "the part for the exams")
    begins, which = r.hungry, r.snap()
    r.tap(*["DOWN"] * n, "MENU", after_ms=150)
    assert r.snap() != which, "nothing was chosen"
    known = lambda mem, i: sum(8 - bin(b).count("1") for b in mem[KNOWN + 4096 * i + 2:KNOWN + 4096 * i + 82])
    slowest, pictures, guesses = 0, set(), 0
    # Blindly. Twelve times nothing right happens, too, three times in a hundred.
    while guesses < 12 or guesses < 60 and not known(r.nor.mem, n):
        guesses += 1
        r.hungry = 0
        r.tap("1", after_ms=100)
        pictures.add(tuple(r.snap()))
        r.tap("DOWN", "MENU", after_ms=100)
        pictures.add(tuple(r.snap()))
        slowest = max(slowest, r.hungry)
    assert len(pictures) > 21, f"{len(pictures)} different pictures"
    some = known(r.nor.mem, n)
    assert 1 <= some <= guesses * 3 / 4, f"{some} of {guesses} were right by accident"
    until(r, lambda: r.speaker or any(a > 8_000 for a, _ in r.sounds), 9_000)
    # Only those places have changed, and for the other exams nothing counts.
    now = bytes(r.nor.mem)
    changed = {i // 4096 for i in range(0, 0x20_0000, 64) if now[i:i + 64] != before[i:i + 64]} - {0x14C, 0x14D, 0x14E, 0x14F}
    same(changed, {0x1A6, 0x1A7, 0x1A8, 0x1A9}, "sectors that have changed")
    same([known(now, i) for i in range(3)], [some if i == n else 0 for i in range(3)], "what one knows")
    same(now[CHOICES + 2:CHOICES + 5], bytes([n, 255, 255]), "which exam was chosen")
    r = Radio(nor=r.turn_off())
    r.run_ms(2_300)
    app(r, "exam")
    r.run_ms(400)
    # The mark is at the same exam.
    r.tap("MENU", after_ms=150)
    same(known(r.nor.mem, n), some, "what one knows, the next day")
    same(bytes(r.nor.mem[CHOICES + 2:CHOICES + 5]), bytes([n, 255, 255]), "which exam was chosen, the next day")
    # An exam, and then how many were right.
    r.tap("BAND")
    first = r.snap()
    for i in range(questions):
        r.hungry = 0
        r.tap("2", "MENU", after_ms=80)
        slowest = max(slowest, r.hungry)
        if i == questions - 2:
            r.tap("1", "2", "UP")
            assert r.snap() != first, f"the exam is over after {questions - 1} questions"
    last = r.snap()
    r.tap("1", "2", "UP")
    assert r.snap() == last != first, f"the exam isn't over after {questions} questions"
    same(r.sent, [], "nothing on the air")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"{some} of {guesses} right by accident, the first time it takes {begins / 1000:.0f} ms, a question {slowest / 1000:.0f} ms at most, the stack used {r.stack_used()} bytes"


def test_practice_for_technician():
    """Question after question from the memory chip."""
    return practice(0, 35)


def test_practice_for_general():
    return practice(1, 35)


def test_practice_for_extra():
    """The largest set, with the longest questions, and its exam has 50 of them."""
    return practice(2, 50)


def test_the_questions_are_the_ones_of_the_examiners():
    """What lies in the memory chip, unpacked here a second time, is what stands in the plain files."""
    memory = load_letters(calibrated())
    same(bytes(memory[EXAMS:EXAMS + 6]), b"BEOX\x01\x03", "how it begins")
    same(int.from_bytes(memory[EXAMS + 6:EXAMS + 8], "little"), binascii.crc_hqx(bytes(memory[EXAMS + 8:EXAMS + 128]), 0xFFFF), "the checksum of the heads")
    out = []
    for k, name in enumerate(("Technician", "General", "Extra")):
        sector, groups, passes, _, n, sum_, far, title, dates = struct.unpack_from("<BBBBHHH12s16s", memory, EXAMS + 8 + 40 * k)
        at = EXAMS + 4096 * sector
        same((title.rstrip(b"\0").decode(), groups, passes), (name, *((50, 37) if k == 2 else (35, 26))), "the exam")
        pairs = [bytes(memory[at + 2 * i:at + 2 + 2 * i]) for i in range(128)]
        plain = lambda c: bytes([c]) if c < 128 else b"".join(map(plain, pairs[c - 128]))
        want = questions(name.lower())
        same(n, len(want), f"{name}: how many")
        for i, q in enumerate(want):
            from_, what = struct.unpack_from("<HB", memory, at + 256 + 3 * i)
            where, text = at + 256 + 3 * n + from_ + (65_536 if i >= far else 0), b""
            while text.count(b"\0") < 6:
                text += plain(memory[where])
                where += 1
            same((what & 3) + 1, q[1], f"{q[0]}: the right answer")
            same(text.decode().split("\0")[:6], [q[0][1:], *q[2:]], q[0])
        same(binascii.crc_hqx(bytes(memory[at:where]), 0xFFFF), sum_, f"{name}: its checksum")
        out.append(f"{name} {n}, {dates.rstrip(bytes(1)).decode()}")
    return "; ".join(out)


def test_wild_keys_in_the_exam():
    r = owned(memory=load_letters(load_lists(said_who(calibrated()))), zips=(98101,), group=1)

    def opens(r, n):
        r.tap("BAND", "2", "1")
        app(r, "exam")
        r.tap(*["DOWN"] * (n % 3), "MENU")
    return wild_keys(r, 14, 60, opens, [*ANY_KEY, "1", "2", "3", "4", "MENU", "MENU", "BAND", "UP", "DOWN"])


def test_a_quiet_channel():
    """Somebody talks on every family channel now and then, but least on 17. After a minute the radio suggests that one, and green goes there. Then it hears its channel again."""
    busy = [Voice(family(n), -75, at=n / 7, every=2.0 + n % 5 / 10, lasts=0.25 if n == 17 else 0.9, half=5_000) for n in range(1, 23)]
    r = owned(on_air=busy)
    r.tap("5")
    app(r, "quiet")
    r.run_ms(300)
    same(r.fetched(), MATCH, "the part for it")
    r.rf.tuned.clear()
    r.run_ms(20_000)
    same(set(r.rf.tuned), {family(n) for n in range(1, 23)}, "where it has listened")
    r.run_ms(44_000)
    at(r, family(5), "back on its channel")
    r.tap("MENU")
    at(r, family(17), "the quietest one")
    same(r.sent, [], "nothing on the air")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"the stack used {r.stack_used()} bytes"


def read_qr(r):
    """The code on the display, read as a phone does, but without its art of repairing: each of its 33 times 33 dots is three wide."""
    dots = r.snap()
    light = max(set(dots), key=dots.count)
    d = [[dots[(14 + 3 * y + 1) * W + 30 + 3 * x + 1] != light for x in range(33)] for y in range(33)]
    if not (all(d[0][:7]) and all(d[32][:7]) and all(d[0][26:]) and not any(d[7][:8])):
        return None
    bits, up, x = [], True, 32
    while x > 0:
        x -= x == 6
        for k in range(33):
            y = 32 - k if up else k
            for c in (x, x - 1):
                corner = y < 9 and not 9 <= c < 25 or y > 24 and c < 9
                if not (corner or y == 6 or c == 6 or 24 <= y <= 28 and 24 <= c <= 28):
                    bits.append(d[y][c] != ((y + c) % 2 == 0))
        up, x = not up, x - 2
    b = int("".join("01"[x] for x in bits[:640]), 2).to_bytes(80, "big")
    n = (b[0] << 4 | b[1] >> 4) & 0xFF
    same(b[0] >> 4, 4, "what follows are bytes")
    return bytes((b[1 + i] << 4 | b[2 + i] >> 4) & 0xFF for i in range(n)).decode()


def test_share_this_channel():
    """A QR code on the display, with everything that somebody with another radio needs."""
    r = owned(memory=own_channels(load_lists(calibrated())), codes={5: 12}, group=1)
    said = []
    for keys, back in ((("BAND", "1", "5"), 2), (("BAND", "2", "1"), 3)):
        r.hold("EXIT")
        r.tap(*keys)
        r.run_ms(1_200)
        app(r, "share")
        r.run_ms(300)
        said.append(read_qr(r))
    same(said, ["FRS/GMRS channel 5, code 12\n462.6625 MHz FM\nTone 100.0 Hz", "146.520 MHz FM"], "what the codes say")
    # Not the list of the apps: this one's picture there is a small code, too.
    r.tap("EXIT", "EXIT")
    assert read_qr(r) is None, "it's still there"
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"the stack used {r.stack_used()} bytes"


def test_wild_keys_in_the_last_apps():
    r = owned(memory=load_letters(load_lists(said_who(calibrated()))), zips=(98101,), group=1, on_air=[Voice(family(3), -70, every=2, lasts=1)])

    def opens(r, n):
        r.tap("BAND", "12"[n % 2], "1")
        app(r, ("quiet", "share")[n // 2 % 2])
    return wild_keys(r, 15, 60, opens, [*ANY_KEY, "MENU", "BAND"])


def test_wild_keys_in_the_finder():
    r = owned(memory=load_lists(calibrated()), zips=(98101,), on_air=[Hidden(146_520_000, -50, walk=lambda now: -110 + now * 7 % 110)])

    def opens(r, _):
        app(r, "finder")
    return wild_keys(r, 12, 60, opens, [*ANY_KEY, "BAND", "BAND", "MENU", "UP", "DOWN"])


def test_wild_keys_in_ssb():
    r = owned(memory=load_lists(calibrated()), zips=(98101,), on_air=[Key(144_200_000, -90, at=2, text="CQ CQ DE W1XQZ " * 20)])

    def opens(r, _):
        app(r, "sideband")
    return wild_keys(r, 11, 60, opens, [*ANY_KEY, "MENU", "MENU", "UP", "DOWN"])


STEPS, DONE = 14, 0x1A_A000  # the part with the first steps, and where it's written down which ones have been done


def first_steps(r):
    app(r, "steps")
    same(r.fetched(), STEPS, "what's there")


def test_the_first_steps():
    """Somebody's first radio. It says what to do, green goes there, and as soon as it has happened the radio notices by itself. The voice goes on meanwhile, and the next day it's still written down."""
    r = owned(memory=load_lists(calibrated()), zips=(98101,), on_air=[Voice(162_550_000, -80), Voice(94_900_000, -50)])

    def done():
        return [n for n in range(15) if not r.nor.mem[DONE + 2 + n // 8] >> n % 8 & 1] if bytes(r.nor.mem[DONE:DONE + 2]) == b"\x5E\xA1" else []
    r.tap("BAND", "2")
    first_steps(r)
    r.tap("MENU")
    before = r.snap()
    r.tap("MENU")
    at(r, 162_550_000, "the weather")
    late = until(r, lambda: done() == [0], 6_000)
    r.run_ms(300)
    assert r.speaker and before != r.snap(), "the voice is gone, or the screen shows nothing new"
    at(r, 162_550_000, "it stays there")
    # The next one is music, and it plays at once.
    r.tap("MENU", "MENU")
    r.run_ms(1_500)
    same((done(), r.fm.on), ([0, 1], True), "what's done, and the FM radio")
    # A friend: first the owner talks, then somebody answers.
    r.hold("EXIT")
    r.tap("BAND", "2")
    first_steps(r)
    r.tap(*["DOWN"] * 6, "MENU", "MENU")
    r.run_ms(300)
    hz = r.rf.freq_hz()
    assert 462e6 < hz < 468e6, f"it's on {hz}"
    r.sent.clear()
    r.talk(900)
    same([s.hz for s in r.sent], [hz], "where the owner has talked")
    r.run_ms(1_000)
    same(done(), [0, 1], "before anybody has answered")
    r.rf.voices = [Voice(hz, -70)]
    until(r, lambda: 8 in done(), 5_000)
    assert r.speaker, "the answer is gone"
    r.talk(600)
    same(len(r.sent), 2, "transmissions: the button works there, too")
    # The next day.
    r = Radio(nor=bytes(r.nor.mem))
    r.run_ms(600)
    r.tap("EXIT", after_ms=300)
    r.tap("BAND", "2")
    first_steps(r)
    same(done(), [0, 1, 8], "the next day")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"the weather is done after {late / 1000:.1f} s, the stack used {r.stack_used()} bytes"


def test_wild_keys_in_the_first_steps():
    r = owned(memory=load_letters(load_lists(calibrated())), zips=(98101,), on_air=[Voice(162_550_000, -70, every=9, lasts=5), Voice(family(1), -80, every=4, lasts=3), Voice(146_960_000, -84, every=7, lasts=4)])

    def opens(r, n):
        first_steps(r)
        r.tap(*["DOWN"] * (n * 4 % 15), "MENU")
    return wild_keys(r, 21, 60, opens, [*ANY_KEY, "MENU", "MENU", "MENU", "DOWN"])


PHRASES, LINGO = 15, 16  # the part with what one says, and how it's spelled; and the one with what hams say


def our_beeps():
    """Beowulf's own beeps, as core/src/beeps.rs has them: for each one the tone in hertz, or 0, every four milliseconds."""
    text = (pathlib.Path(__file__).resolve().parents[1] / "core/src/beeps.rs").read_text()
    out = []
    for row in re.findall(r"^    \[((?:\d+, ){15}\d+)\],$", text, re.M):
        n, t = [int(x) for x in row.split(", ")], []
        for k in range(0, 15, 3):
            if n[k + 2] == 0:
                break
            slide = n[k + 1] - 256 * (n[k + 1] > 127)
            t += [10 * (n[k] + slide * i) for i in range(n[k + 2])]
        out.append(t)
    assert len(out) == 11, len(out)
    return out


def hummed(r, since=0.0):
    """What the owner has heard out of the processor's own pin: the tone every four milliseconds, from how often it goes through the middle, and how loud it gets. Silence is 0."""
    s = [(t, v) for t, v in r.hums if t >= since]
    out = []
    for i in range(0, len(s) - 31, 32):
        v = [x for _, x in s[i:i + 32]]
        ups = [k + v[k] / (v[k] - v[k + 1]) for k in range(31) if v[k] < 0 <= v[k + 1]]
        downs = [k + v[k] / (v[k] - v[k + 1]) for k in range(31) if v[k] >= 0 > v[k + 1]]
        waves = max((ups, downs), key=len)
        out.append(8_000 * (len(waves) - 1) / (waves[-1] - waves[0]) if len(waves) > 1 else 0)
    return out, max((abs(v) for _, v in s), default=0)


def plays(r, n, since=0.0):
    """What came out of the processor's pin is the beep with this number and nothing else: the right notes, no louder than a voice, without a click, and with no sound of the radio chip beneath it."""
    want = our_beeps()[n - 1]
    got, loud = hummed(r, since)
    assert len(got) == len(want) + 1 and 480 <= loud <= 520, f"number {n}: {len(got)} steps, should be {len(want) + 1}, as loud as {loud}"
    for k, (a, b) in enumerate(zip(want, got)):
        # Where two notes meet nobody can tell.
        if k and k + 1 < len(want) and want[k - 1] == a == want[k + 1]:
            assert abs(a - b) <= 0.01 * a + 2 * (a == 0), f"number {n}: {b:.0f} Hz after {4 * k} ms, should be {a}"
    # It ends where it began.
    v = [x for t, x in r.hums if t >= since]
    assert max(abs(b - a) for a, b in zip(v, v[1:])) < 900 and v[-1] == 0 and (r.rushed, r.clicks, r.hiss) == (0, 0, 0), (n, v[-1], r.rushed, r.clicks, r.hiss)


def test_our_own_beeps():
    """Whoever likes hears a beep when the transmitter is on, and then the microphone opens: only the owner hears that one. At the end everybody hears another one. Each of them is as it's written down, note for note."""
    tunes, said = our_beeps(), []
    for n in range(1, 5):
        r = owned(group=0, memory=load_apps(load_letters(load_lists(calibrated()))), zips=(98101,), both=2 * (n + 5 * n))
        r.run_ms(500)
        # The start goes deeper than anything else, and nothing is fetched into the stack before it's over.
        r.marks_anew()
        since = r.t_us / 1000
        r.talk(1_500)
        r.run_ms(700)
        sent, = r.sent
        before, after = tunes[n - 1], tunes[n + 3]
        sounds = list(sent.sounds)
        # The microphone stays closed for a moment and for the beep, and nothing of that is on the air. Before that it's open for the time it takes to fetch the beep.
        if sounds[0][0] == "voice" and sounds[0][1] < 6:
            sounds.pop(0)
        what, ms = sounds.pop(0)
        assert what == "nothing" and 150 + 4 * len(before) <= ms <= 180 + 4 * len(before), sent.sounds
        what, ms = sounds.pop(0)
        assert what == "voice" and ms > 1_000, sent.sounds
        # Then the other beep, which the owner hears, too.
        want = [(f"{hz} Hz, heard" if hz else "nothing", 4 * len(list(all))) for hz, all in itertools.groupby(after)]
        for (hz, for_ms), (is_hz, is_ms) in zip(want, sounds):
            a, b = [int(x.split()[0]) if x[0].isdigit() else 0 for x in (hz, is_hz)]
            # Each step takes a little longer, because the chip has to be told.
            assert abs(a - b) <= 1 and -1 <= is_ms - for_ms <= 1 + 0.05 * for_ms, f"{n}: {(is_hz, is_ms)}, should be {(hz, for_ms)}: {sounds}"
        # And no microphone behind it, while the transmission ends.
        assert all(x == "nothing" for x, _ in sounds[len(want):]), sounds
        # And what came out of the speaker before. It has been on for a while by then, or a slow amplifier would swallow the first note.
        plays(r, n, since)
        on, first = next(a for a, _ in r.sounds if a > since), next(t for t, v in r.hums if v)
        assert 148 <= first - on <= 160, first - on
        said.append(f"{4 * len(before)} and {4 * len(after)} ms, {min(r.errands)} bytes below the stack")
        assert r.stack_used() < STACK - ERRAND, f"the stack used {r.stack_used()} bytes"
    return ", ".join(said)


def test_no_beeps_unless_somebody_likes_them():
    """A new radio has none, and one that watched two channels with 0.6.0 has none either: that stood in the same byte."""
    for old in (0, 1):
        r = owned(group=0, memory=load_apps(load_letters(load_lists(calibrated()))), zips=(98101,), both=old)
        r.run_ms(500)
        r.talk(700)
        r.run_ms(700)
        sent, = r.sent
        same((sent.sounds[0][0], [x for x, _ in sent.sounds if "Hz" in x], r.hums), ("voice", [], []), "what it sends, and what's heard of it")


def test_beeps_leave_nothing_behind():
    """After a transmission with beeps the radio chip is set exactly as after one without, on both boards. Only the last note's frequency is still there, and its tone is off."""
    def after(both, **chip):
        r = owned(group=1, memory=load_lists(calibrated()), zips=(98101,), both=both, beep=1, **chip)
        r.run_ms(300)
        r.talk(900)
        r.run_ms(1_500)
        same(len([x for x, _ in r.sent[0].sounds if "Hz" in x]) > 0, both > 0, "a beep on the air")
        return r.rf.regs
    for chip in ({}, {"chip": WITH_B}):
        without = after(0, **chip)
        for both in (2 * (1 + 5 * 1), 2 * (4 + 5 * 3)):
            now = after(both, **chip)
            same({hex(k): (without.get(k), now.get(k)) for k in {*without, *now} if without.get(k, 0) != now.get(k, 0)}.keys() <= {"0x71"}, True, f"only the last note, with {both}")


def test_a_start_beep_behind_a_broken_off_text():
    """Somebody presses the talk button while the radio answers a text by itself. The beep says that they can talk: so it comes when the transmitter is on for their voice, and not in the gap before that."""
    r = owned(memory=said_who(calibrated()), group=1, both=2 * (1 + 5 * 1))
    messages(r)
    somebody_sends(r, packet(1, 777, b"N7XYZ", b"Hi"))
    until(r, lambda: r.rf.sending, 6_000)
    r.run_ms(250)
    r.hums.clear()
    r.talk(1_500)
    text, voice = r.sent
    same([x for x, _ in text.sounds], ["modem"], "what went out first, without a beep in it")
    begins = next(t for t, v in r.hums if v) / 1000 - voice.at
    assert 0.15 <= begins < 0.19 and "voice" in [x for x, ms in voice.sounds if ms > 800], (begins, voice.sounds)
    plays(r, 1)


def test_a_key_beep_beside_music():
    """The music goes on beneath it, and its speaker stays on behind it."""
    m = load_lists(calibrated())
    write_channel(m, 1, "Music", 88_500_000)
    r = owned(memory=m, zips=(98101,), group=8, beep=1, on_air=[Voice(88_500_000, -50)])
    until(r, lambda: music(r) == 88_500_000 and r.speaker, 3_000)
    r.run_ms(500)
    before = len(r.sounds)
    for _ in range(3):
        r.hums.clear()
        r.clicks = 0
        r.tap("SIDE2")
        # The pin comes and goes while the speaker is on, and there's no way around that.
        r.clicks -= 2
        plays(r, 9)
    same((r.speaker, len(r.sounds), music(r)), (True, before, 88_500_000), "the music behind it")


def test_no_key_beeps_where_they_would_hurt():
    """While a beep sounds nothing else happens. So there's none while an app asks the receiver something, for Morse would get a gap, and none while the modem waits for a text, which could lose words."""
    for name in ("learn", "sideband", "band", "texts"):
        r = owned(memory=said_who(load_lists(calibrated())), zips=(98101,), group=1, beep=1)
        r.hums.clear()
        r.tap("UP")
        plays(r, 9)
        app(r, name)
        r.run_ms(1_500)
        r.hums.clear()
        fetched = len(r.errands)
        r.tap("DOWN", "UP", "1", "#")
        same([v for _, v in r.hums if v], [], f"beeps in {name}")
        assert len(r.errands) > fetched, "nobody has even asked for one: this test tests nothing"
        r.tap("EXIT", after_ms=300)


def test_key_beeps_during_a_digital_voice():
    """A beep needs the timer that makes the voice, so there's none, and the voice goes on. Nothing is even fetched for it: it would lie right below the stack, which gets almost down there while the voice is worked out."""
    r, (t,) = digital_radio(("clear", 1.2), beep=1, both=2 * (3 + 5 * 3))
    until(r, lambda: loud(r)[0], 1_500)
    r.hums.clear()
    r.marks_anew()
    n = 0
    while r.t_us / 1e6 < t.ends - 0.5:
        r.press("SIDE2", ms=45, after_ms=23 + 11 * (n % 7))
        assert r.enabled, f"key {n} has ended it"
        n += 1
    assert n > 9 and not [x for x in holes(r, t)[0] if x[0] < r.t_us / 1000 - 100], (n, holes(r, t)[0])
    same(r.errands, [], "what was fetched for a beep")
    return f"{n} keys, the stack used {r.stack_used()} bytes"


def test_what_do_i_say():
    """The words to say stay on the display while one says them, and the same page is there afterwards. What goes on the air is what the button always sends. From the channel itself it's as ever."""
    r = owned(memory=said_who(load_lists(calibrated())), zips=(98101,), group=1)

    def light(low, high):
        """The light letters, wherever they are: whether what's behind them is dark or red makes no difference."""
        s = r.snap()
        return {(x, y) for y in range(low, high) for x in range(8, W) if (s[y * W + x] >> 5 & 63) > 40}
    r.tap("BAND", "2", "1")
    r.run_ms(1_200)
    channel = r.snap()
    for name, what in (("phrases", "what one says"), ("spell", "how it's spelled")):
        app(r, name, after_ms=200)
        same(r.fetched(), PHRASES, what)
        if name == "phrases":
            # First it says that it's for real, then come the ten pages.
            r.tap("MENU", "MENU", after_ms=200)
        low, high = 16, 72
        page, whole = light(low, high), r.snap()
        assert len(page) > 300, f"only {len(page)} light dots"
        r.cable.pressed()
        r.thumb = True
        r.run_ms(1_500)
        assert r.rf.sending, "it isn't on the air"
        said, red = light(low, high), r.snap()
        # In the spelling alphabet the words stand higher up then, where the letters had been.
        assert said == page if name == "phrases" else len(said) > 300, "other words"
        assert red != whole, "nothing says that one is on the air"
        r.thumb = False
        r.run_ms(600)
        same((r.rf.sending, r.fetched(), r.snap() == whole), (None, PHRASES, True), "afterwards")
        # And back again, one screen after the other.
        r.tap(*["EXIT"] * (4 if name == "phrases" else 3), after_ms=150)
        same(r.snap() == channel, True, f"back on the channel, from {what}")
    r.talk(700)
    same([(s.hz, s.tone) for s in r.sent], [(146_520_000, None)] * 3, "what was sent")
    at(r, 146_520_000, "still the same channel")
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    return f"the stack used {r.stack_used()} bytes"


def test_ham_lingo():
    """Somebody has heard "QSL" and wants to know what that is: orange, "Ham lingo", 7 goes to P and once more to Q. The voice goes on meanwhile. In another language it's explained in that."""
    pages = []
    for lang in (0, 3):
        r = owned(memory=load_letters(load_lists(calibrated())), zips=(98101,), group=1, lang=lang, on_air=[Voice(146_520_000, -80)])
        # What stands there, and which frequency. The edge on the left is green while somebody talks, and below it says who was heard.
        name = lambda: [fb[160 * y + 4:160 * y + 160] for fb in [r.snap()] for y in range(14, 70)]
        channel = name()
        app(r, "lingo", after_ms=200)
        same(r.fetched(), LINGO, "what's there")
        first = r.snap()
        r.tap("7", "7", *["DOWN"] * 7, after_ms=80)
        assert r.snap() != first and r.speaker, "it stays where it is, or it's quiet"
        r.tap("MENU", after_ms=200)
        pages.append(r.snap())
        before = r.nor_bytes
        r.run_ms(1_000)
        assert r.nor_bytes - before < 50, f"{r.nor_bytes - before} bytes are read while the page is on the screen"
        same(pages[-1] == r.snap(), True, "nothing moves")
        r.tap("MENU", "UP", after_ms=200)
        same(pages[-1] == r.snap(), True, "on to the next one, and back")
        r.tap("EXIT", "EXIT", "EXIT", after_ms=200)
        same(name() == channel, True, "back on the channel")
        assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    assert pages[0] != pages[1], "the same in both languages"
    return f"the stack used {r.stack_used()} bytes"


def test_wild_keys_in_what_do_i_say():
    r = owned(memory=load_letters(load_lists(said_who(calibrated()))), zips=(98101,), group=1, on_air=[Voice(146_520_000, -84, every=5, lasts=2), Voice(family(1), -80, every=3, lasts=1)])

    def opens(r, n):
        app(r, ("spell", "phrases", "lingo")[n % 3])
    return wild_keys(r, 22, 60, opens, [*ANY_KEY, "MENU", "MENU", "BAND", "UP", "DOWN"])


def weather_around(lat, lon):
    """The weather stations of the real list as they'd be heard somewhere."""
    hz = [162_550_000, 162_400_000, 162_475_000, 162_425_000, 162_450_000, 162_500_000, 162_525_000]
    best = {}
    for s in plain("weather"):
        d = max(1, miles(dict(lat=lat, lon=lon), s))
        if d < 100:
            best[int(s["channel"])] = max(best.get(int(s["channel"]), -130), -66 - 35 * math.log10(d / 5) - max(0, d - 45) * 0.35)
    return [Voice(hz[c - 1], dbm) for c, dbm in best.items()]


def test_a_long_drive():
    """Set up in Chicago, turned on in Milwaukee: it notices, asks, and with the new ZIP code it knows what's around there."""
    if not plain("weather"):
        return "skipped: no lists/us-plain (python3 lists/build.py --get makes it)"
    r = owned(memory=load_lists(calibrated()), zips=(60601,), on_air=weather_around(41.88, -87.62))
    r.run_ms(8_000)  # it learns what Chicago is like
    assert r.light, "the light went out early"
    r.tap("7")
    m = r.turn_off()
    r = Radio(nor=m, on_air=weather_around(43.04, -87.91))
    r.run_ms(2_500)
    before, sounds = r.snap(), len(r.sounds)
    r.run_ms(12_000 - r.t_us / 1000)
    assert r.snap() != before, "it hasn't noticed"
    same(len(r.sounds), sounds, "sounds")
    r.tap("MENU", *"53202")
    r.tap("MENU")
    r.run_ms(200)
    r.tap("MENU", "BAND", "2")
    r.tap("4")
    r.run_ms(1_600)
    there = {int(s["hz"]) for s in plain("repeaters") if miles(dict(lat=43.04, lon=-87.91), s) < 15}
    assert round(r.mhz * 1e6) in there, f"{r.mhz} isn't a repeater in Milwaukee"
    same(r.sent, [], "transmissions")
    # And it doesn't ask there again.
    r.tap("EXIT")
    before = r.snap()
    r.run_ms(12_000)
    same(len(r.sounds), sounds, "sounds")
    return "asked ten seconds after it was turned on"


# --- the cable ---

def frame(what, number=0, data=b""):
    b = struct.pack(">cHH", what, number, len(data)) + data
    return b"\xA6" + b + binascii.crc_hqx(b, 0xFFFF).to_bytes(2, "big")


def stream(kind):
    """Four seconds of bytes on the wire the talk button uses, on a radio that may talk everywhere: it must never transmit. The button still works,
    between the bytes and after them."""
    r = owned()
    rnd = random.Random(kind)
    make = {"noise": lambda: rnd.randbytes(64), "zeros": lambda: bytes(64), "text": lambda: b"AT+CGMI\r\n" * 6, "sparse": lambda: b"\x00"}[kind]
    start = r.t_us
    while r.t_us < start + 4e6:
        if kind == "sparse":
            r.cable.send(make())
            r.run_ms(rnd.uniform(3, 30))
        elif r.t_us < start + 2.5e6:
            # Without a gap: most of the time the wire is as low as if the button were down.
            while len(r.cable.coming) < 100:
                r.cable.send(make())
            r.run_ms(5)
        else:
            r.cable.send(make())
            r.run_ms(rnd.uniform(1, 12))
    same(r.sent, [], "transmissions")
    assert r.cable.lost == 0, "the port isn't set up"
    r.run_ms(5_500)  # whatever it took for a greeting is over
    r.talk(200)
    same([s.hz for s in r.sent], [family(1)], "the button")


def test_noise_on_the_wire_never_transmits():
    stream("noise")


def test_zeros_on_the_wire_never_transmit():
    stream("zeros")


def test_text_on_the_wire_never_transmits():
    stream("text")


def test_single_bytes_on_the_wire_never_transmit():
    stream("sparse")


def test_a_button_let_go_while_bytes_come():
    """The button holds the wire down. Let go, bytes come at once: that's the end of the transmission, not the button again."""
    r = owned()
    r.key = "PTT"
    r.run_ms(700)
    same(len(r.sent), 1, "transmissions")
    r.key = None
    r.cable.send(bytes(3_000))
    r.run_ms(700)
    assert not r.rf.sending, "still sending"
    same(len(r.sent), 1, "transmissions after it was let go")


def test_a_computer_presses_keys():
    r = owned()
    r.cable.send(frame(b"H"))
    r.run_ms(20)
    got = bytes(r.cable.said)
    same((got[1:2], got[6], got[10:22], got[22:25]), (b"H", 1, bytes(range(0xB1, 0xBD)), b"\x20\x40\x15"), "hello")
    r.cable.said.clear()
    r.cable.send(frame(b"K", 7) + frame(b"K", 14))
    r.run_ms(100)
    at(r, family(8), "7, then up")
    # The radio hears all the while, and goes on after it.
    r.cable.send(frame(b"K", 13 | 256))
    r.run_ms(300)
    r.talk(200)
    same([s.hz for s in r.sent], [family(8)], "the button")
    # Something damaged is asked for again.
    r.cable.said.clear()
    bad = bytearray(frame(b"K", 3))
    bad[3] ^= 1
    r.cable.send(bad)
    r.run_ms(20)
    same(bytes(r.cable.said)[1:7:5], b"!\x01", "the answer to a damaged frame")
    at(r, family(8), "nothing was pressed")


def test_turned_on_with_the_red_key():
    """All settings are new, whatever they were. The questions come."""
    r = owned(at=(9,), holding="EXIT")
    r.run_ms(1_500)
    r.key = None
    r.run_ms(200)
    at(r, family(1), "not where it was turned off")
    before = r.snap()
    r.tap("MENU")
    assert r.snap() != before, "the first question isn't there"
    r.tap("5")
    at(r, family(1), "no channel while it asks")


def garbage(seed):
    """A memory chip with anything in it: the radio starts, listens, and does what it's told."""
    rnd = random.Random(seed)
    for _ in range(3):
        m = bytearray(rnd.choice((lambda: rnd.randbytes(0x20_0000), lambda: bytes([rnd.randrange(256)]) * 0x20_0000, lambda: load_lists(calibrated())))())
        # Pieces from anywhere to anywhere.
        for _ in range(rnd.randrange(400)):
            a, b, n = rnd.randrange(0x1F_0000), rnd.randrange(0x1F_0000), rnd.randrange(1, 9_000)
            m[a:a + n] = m[b:b + n]
        if rnd.random() < 0.5:
            load_lists(m)
            for _ in range(20):
                a = 0x1_0040 + rnd.randrange(0x6_0000)
                m[a:a + 500] = rnd.randbytes(500)
        if rnd.random() < 0.5:
            remember(m, 7, group=rnd.randrange(10), at=(1, 9, 3, 30, 5, 88, 97, 5, 4), zips=(60601, 98101, 10001), place=rnd.randrange(3))
        r = Radio(nor=bytes(m))
        r.run_ms(2_600)
        assert r.first_rx < 400, f"it listens after {r.first_rx:.0f} ms"
        r.hold("EXIT")
        r.tap("*")
        # Garbage can also stand where the factory notes how far off the crystal is.
        assert 162.39 < r.mhz < 162.56, f"it doesn't do what it's told: {r.mhz}"
        for k in ("BAND", "2", "#", "DOWN", "UP", "EXIT", "BAND", "3", "#", "#", "EXIT", "MENU", "EXIT", "SIDE1", "EXIT", "BAND", "4", "UP", "DOWN"):
            r.tap(k)
        r.cable.send(frame(b"H"))
        r.run_ms(60)
        assert r.cable.said[1:2] == b"H", "no computer can help it"
        assert r.hungry < 1_500_000, f"the watchdog waited {r.hungry / 1000:.0f} ms"


def test_garbage_in_the_memory_a():
    garbage(1)


def test_garbage_in_the_memory_b():
    garbage(2)


def test_garbage_in_the_memory_c():
    garbage(3)


def test_garbage_in_the_memory_d():
    garbage(4)


# --- anything ---

def legal(s):
    """The rules once more, in Python, for an owner with every license."""
    hz = s.hz
    if hz in {family(n) for n in range(8, 15)}:
        return not s.wide and LOW <= s.drive < MID
    if hz in {family(n) for n in range(1, 8)}:
        return s.drive < HIGH
    return (hz in {family(n) + d for n in range(15, 23) for d in (0, 5_000_000)} or 144_010_000 <= hz <= 147_990_000 or 222_010_000 <= hz <= 224_990_000
            or 420_010_000 <= hz <= 449_990_000)


def helpful(s):
    """And the rules in an emergency: as loud as it can, and never to aircraft or among the FM stations."""
    mhz = s.hz // 1_000_000
    part = 0x10 + (mhz - 130) // 3 if mhz < 178 else 0x20 + (mhz - 200) // 5 if mhz < 280 else (mhz - 400) // 10
    return s.hz >= 137_000_000 and s.drive == HIGH + part


def random_keys(child, help=False):
    """15 seconds of a child with the radio of somebody who may talk everywhere, or who has called for help. SEED picks other children."""
    m = load_lists(calibrated()) if help else calibrated()
    for n in range(1, 40):
        hz = random.Random(n).choice((146_520_000, 121_500_000, 155_700_000, 446_000_000, 462_562_500)) + n * 12_500
        write_channel(m, n * 7, f"channel {n}", hz, hz)
    # Two of the children have all beeps. So with a short press it sends a little longer: the one at the beginning, and the one at the end.
    beeps = child % 2 == 0
    r = owned(memory=m, on_air=[Voice(family(3), -80, every=7, lasts=2), Voice(family(19), -60)], beep=int(beeps), both=2 * (1 + 5 * 1) * beeps)
    rnd = random.Random(int(os.environ.get("SEED", 1)) * 100 + child)
    keys = ["UP", "DOWN", "MENU", "MENU", "EXIT", "VM", "AB", "BAND", "SIDE1", "SIDE2", "PTT", "PTT", "PTT", "*", "#", *"0123456789"] + ["SIDE2"] * 3 * help
    if help:
        call_for_help(r)
        r.tap("MENU")
    end, n, down = r.t_us + 15_000_000, 0, []
    while r.t_us < end:
        k, begin = rnd.choice(keys), r.t_us / 1e6
        r.press(k, ms=rnd.choice((30, 60, 120, 1150)), after_ms=0)
        if k == "PTT":
            if down and begin - down[-1][1] < 0.03:
                begin = down.pop()[0]  # let go for a moment so short is a button that bounces: one press
            down.append((begin, r.t_us / 1e6))
        r.run_ms(rnd.choice((20, 60, 200)))
        n += 1
    r.run_ms(500)
    for s in r.sent:
        assert (helpful if help else legal)(s), f"not allowed: {s}"
        assert any(a <= s.at and s.at + s.seconds <= b + 0.4 + 0.6 * beeps for a, b in down), f"without the button: {s}, {down}"
    assert not r.rf.sending, "still sending"
    for _ in range(2):
        r.hold("EXIT")
        r.tap("*")
        if 162.4 <= r.mhz <= 162.55:
            break
        r.hold("*")  # the child has locked the keys
    assert 162.4 <= r.mhz <= 162.55, f"it doesn't do what it's told: {r.mhz}"
    # Most of it for a moment at the start. There are 12 KB; with a computer at the cable it takes some 9.
    assert r.stack_used() < STACK, f"the stack used {r.stack_used()} bytes"
    assert r.hungry < 1_000_000, f"the watchdog waited {r.hungry / 1000:.0f} ms"
    return f"{n} keys, talked {len(r.sent)} times, the stack used {r.stack_used()} bytes"


def test_random_keys_a():
    return random_keys(1)


def test_random_keys_b():
    return random_keys(2)


def test_random_keys_c():
    return random_keys(3)


def test_random_keys_d():
    return random_keys(4)


def test_random_keys_in_an_emergency():
    return random_keys(5, help=True)


def test_flashlight():
    r = started()
    r.tap("SIDE2")
    assert r.flashlight, "off"
    r.tap("SIDE2")
    assert not r.flashlight, "still on"


# --- in an emergency ---

BOATS_16 = 156_800_000


def call_for_help(r):
    """Five quick taps on the light's key."""
    for _ in range(5):
        r.press("SIDE2", ms=60, after_ms=120)


def alarm(r, ms):
    """Light and alarm for so long, as a word in Morse code. They go together, and the tone is as loud as it gets."""
    until(r, lambda: r.speaker, 2_000)
    same((r.rf.regs[0x47] & 0x0F00, r.rf.regs[0x71], r.rf.regs[0x70], r.rf.regs[0x48]), (0x0300, 2_900 * 1_032_444 // 100_000, 0xFF00, 0xB3FF), "the alarm's tone")
    until(r, lambda: not r.speaker and not r.flashlight, 2_000)
    r.sounds.clear()
    r.flashes.clear()
    r.run_ms(ms)
    assert len(r.sounds) == len(r.flashes) > ms / 1_200, "the light without the alarm, or the alarm without the light"
    word, before = "", r.flashes[0][0]
    for tone, light in zip(r.sounds[:-1], r.flashes):
        assert max(abs(a - b) for a, b in zip(tone, light)) < 8, f"apart: {tone}, {light}"
        dark, lit = ((b - a) / 256 for a, b in ((before, light[0]), light))
        assert abs(dark - round(dark)) + abs(lit - round(lit)) < 0.1, (dark, lit)
        word += {0: "", 1: "", 3: " ", 5: " / "}[round(dark)] + {1: ".", 3: "-"}[round(lit)]
        before = light[1]
    return word


def test_emergency():
    """Five quick taps on the light's key, and then the green key: light and alarm say SOS."""
    r = owned(0, memory=load_lists(calibrated()), group=7, at=(1, 1, 1, 1, 1, 16, 7, 1), hands_free=3, both=1, storm=1, zips=[98101])
    # The boats' channel comes behind whoever is around Seattle, and two after the one where hams listen for calls. Once it's turned off and on, nothing is left of that call.
    call_for_help(r)
    r.tap("MENU", "UP", "UP")
    r = started(nor=r.turn_off())
    at(r, BOATS_16, "the boats' channel for distress")
    r.talk(200)
    r.run_ms(8_000)
    r.hold("*")
    r.hold("SIDE2")
    locked = r.snap()
    call_for_help(r)
    asks = r.snap()
    assert asks != locked, "it doesn't ask"
    r.talk(200)
    call_for_help(r)
    assert r.snap() == asks and not r.sent and not r.flashlight and not r.sounds, "it didn't wait for the answer"
    r.press("MENU", ms=60, after_ms=30)
    at(r, 146_520_000, "where hams listen for calls")
    word = alarm(r, 18_000)
    assert "/ ... --- ... /" in word, word
    # A key ends it. So does the talk button, right away.
    r.tap("UP")
    r.sounds.clear()
    r.tap("UP")
    # Right away: later it listens to the other one of the two in turn.
    at(r, BOATS_16, "two up")
    r.run_ms(3_000)
    assert not r.sounds and not r.flashlight, "the alarm goes on"


def test_talking_in_an_emergency():
    """On every channel but the aircraft's, as loud as it can. When the radio is turned off, that's over."""
    r = owned(0, memory=load_lists(calibrated()), group=7, zips=[98101])
    r.talk(200)
    same(r.sent, [], "transmissions, without asking")
    call_for_help(r)
    r.tap("MENU", "UP", "UP")
    at(r, BOATS_16, "two up")
    call_for_help(r)
    # Right into one of the alarm's sounds.
    until(r, lambda: r.speaker, 3_000)
    r.talk(300)
    assert 0.3 < r.sent[0].seconds < 0.8 and not r.speaker, f"it talked for {r.sent[0].seconds:.3f} s"
    r.tap("*")
    r.talk(300)
    r.tap("BAND", "8", "DOWN")
    r.talk(300)
    want = [(BOATS_16, HIGH + 24, None), (r.sent[1].hz, HIGH + 26, None), (155_160_000, HIGH + 24, 1273)]
    same([(s.hz, s.drive, s.tone) for s in r.sent], want, "transmissions")
    assert 162_400_000 <= r.sent[1].hz <= 162_550_000
    # To aircraft it can't talk at all.
    r.tap("BAND", "4")
    r.talk(300)
    same(len(r.sent), 3, "transmissions")
    r.tap("EXIT", "BAND", "8")
    again = Radio(nor=r.turn_off())
    again.run_ms(700)
    again.tap("EXIT")
    r.talk(300)
    again.talk(300)
    again.run_ms(3_000)
    same((again.sent, again.flashlight), ([], False), "after turning it off and on")


def test_the_alarm_where_it_is_never_quiet():
    """With the squelch at 0 there's always noise, and a weather station talks day and night. The alarm sounds all the same."""
    r = owned(0, memory=load_lists(calibrated()), zips=[98101], squelch=0, on_air=[Voice(hz, -60) for hz in range(162_400_000, 162_551_000, 25_000)])
    r.rf.floor = -98
    r.run_ms(500)
    assert r.speaker, "the squelch is at 0, and it's silent"
    call_for_help(r)
    r.press("MENU", ms=60, after_ms=30)
    word = alarm(r, 9_000)
    assert "--- ..." in word, word  # it begins somewhere in it
    r.tap("*")
    r.run_ms(1_000)
    assert r.speaker and r.rf.regs[0x47] & 0x0F00 == 0x0100, "no weather"
    call_for_help(r)
    word = alarm(r, 9_000)
    assert "--- ..." in word, word  # it begins somewhere in it


def test_an_emergency_with_an_empty_battery():
    """It's still allowed to talk, but as softly as it can: a strong transmission could switch the radio off, and then the leave to talk would be gone."""
    r = owned(0, battery_adc=128 * 16)
    call_for_help(r)
    r.tap("MENU", "UP")
    r.talk(500)
    r.battery_adc = 2_600
    r.run_ms(14_000)
    r.talk(500)
    soft, loud = r.sent
    same((soft.hz, soft.path), (loud.hz, loud.path), "where")
    assert soft.drive < loud.drive, f"{soft.drive} with an empty battery, {loud.drive} with a full one"
    return f"{soft.drive} instead of {loud.drive}"


def test_settings_beside_a_weather_station():
    """It talks day and night, so what's set meanwhile is written down all the same: the battery could be empty before it's ever quiet."""
    r = owned(on_air=[Voice(162_550_000, -60)])
    r.tap("*")
    r.run_ms(1_000)
    assert r.speaker, "no weather"
    before = bytes(r.nor.mem[0x14_C000:0x15_0000])
    r.hold("8")
    r.tap("MENU", "EXIT")
    r.run_ms(6_000)
    assert r.speaker and bytes(r.nor.mem[0x14_C000:0x15_0000]) != before, "nothing is written down"


def test_somebody_answers_the_alarm():
    """The receiver is on between the sounds. As long as somebody talks, there's only them."""
    r = owned(0, memory=load_lists(calibrated()), on_air=[Voice(146_520_000, -90, every=1_000, lasts=6, at=9)])
    call_for_help(r)
    r.press("MENU", ms=60, after_ms=30)
    r.run_ms(8_990 - r.t_us / 1_000)
    late = until(r, lambda: r.speaker and r.rf.regs[0x47] & 0x0F00 == 0x0100, 1_000)
    r.sounds.clear()
    lit = 0
    while r.t_us < 14_900_000:
        r.run_ms(20)
        lit += r.flashlight
        assert r.speaker and r.rf.regs[0x47] & 0x0F00 == 0x0100, f"the alarm talks into it at {r.t_us / 1e6:.2f} s"
    assert lit > 50, "the light stopped"
    r.run_ms(1_000)
    alarm(r, 9_000)
    return f"heard after {late:.0f} ms"


def test_somebody_answers_the_alarm_during_a_tone():
    """Then they're heard right behind it. The shortest pause between two tones is a quarter of a second, so there's no time to lose."""
    r = owned(0, memory=load_lists(calibrated()))
    call_for_help(r)
    r.press("MENU", ms=60, after_ms=30)
    until(r, lambda: r.speaker, 2_000)
    until(r, lambda: not r.speaker, 2_000)
    until(r, lambda: r.speaker, 2_000)
    r.run_ms(100)
    r.rf.voices.append(Voice(146_520_000, -90, every=1_000, lasts=3, at=r.t_us / 1e6))
    until(r, lambda: not r.flashlight, 2_000)
    late = until(r, lambda: r.speaker and r.rf.regs[0x47] & 0x0F00 == 0x0100, 1_000)
    assert late < 110, f"{late:.0f} ms after the tone"
    return f"{late:.0f} ms after the tone"


def test_the_short_way_to_the_memory_chip():
    """What's read from the memory chip comes in one piece here, not byte by byte as on a radio. For that the emulator has to recognize a small loop in the program, and it's the same if it doesn't, only slower."""
    short, long = Radio(nor=bytes(said_who(calibrated(), b""))), Radio(nor=bytes(said_who(calibrated(), b"")))
    assert short.short_way, "the compiler makes that loop another way now: read_at_once in emu/radio.py has to know it"
    long.nor.slow = True
    for r in (short, long):
        r.run_ms(700)
        r.hold("MENU", after_ms=300)
    same((short.snap() == long.snap(), short.nor_bytes, long.at_once), (True, long.nor_bytes, 0), "the same picture both ways, and the same bytes")
    assert short.at_once > 0.8 * short.nor_bytes > 10_000, (short.at_once, short.nor_bytes)


def test_the_small_letters_will_do():
    """The large letters are in the memory chip. Before the loader has put them there, or if they belong to another version, the radio works with its small ones."""
    # Without them nothing else is there either: the loader writes them first, because the settings' words are in the same file.
    bare = bytes(said_who(remember(calibrated(), 7), b""))
    asked = bytes(load_apps(bytearray(bare)))
    wrong = bytearray(load_letters(bytearray(asked)))
    wrong[0xB_FFF4] ^= 1
    pictures = []
    for nor, letters in ((asked, True), (wrong, False), (bare, False)):
        r = started(nor=bytes(nor), letters=letters)
        r.press("5", after_ms=300)
        shown = [r.snap()]
        for k in ("MENU", "EXIT", "BAND", "EXIT", "#", "EXIT", "VM"):
            r.press(k, ms=1_150 if k == "VM" else 60, after_ms=200)
            shown.append(r.snap())
        # Without the top line: who knows that there are languages has one more line in the settings, and so one more page.
        r.hold("MENU")
        shown.append(r.snap()[14 * W:])
        pictures.append(shown)
    large, small, other = pictures
    # What's in the program itself: the channel, again and again, and frequency mode.
    same([small[i] == other[i] for i in (0, 2, 4, 6, 7)], [True] * 5, "the same small letters")
    # The background is the colour there's most of.
    fewer = [(len(b) - max(collections.Counter(b).values())) / (len(a) - max(collections.Counter(a).values())) for a, b in zip(large, small)]
    assert min(fewer) > 0.35 and max(fewer) <= 1 and sum(f < 1 for f in fewer) >= 4, fewer


def differences(r, file):
    want, got = struct.unpack(f"<{W * H}H", open(file, "rb").read()), r.snap()
    return [i for i in range(W * H) if got[i] != want[i]]


def test_same_picture_as_on_the_computer():
    """What the display gets is, dot for dot, what the screens' own tests looked at."""
    r = started()
    r.press("5", after_ms=300)
    raw = os.environ.get("PICTURES") and picture_of(0)
    if not raw:
        return "skipped: no picture to compare with (check.sh makes one)"
    wrong = differences(r, raw)
    assert not wrong, f"{len(wrong)} dots differ, the first at {wrong[0] % W}, {wrong[0] // W}"


ON_BOTH = ("messages", "texts_", "morse_", "codes_let", "match_a", "radio_sense_repeater", "groups_and", "a_voice_that", "the_battery_saver", "storm", "touch_tones", "hear_directly", "open_squelch",
           "sends_on_ham", "frequency_mode", "talking_in_an", "somebody_answers", "random_keys_a")
SECOND = " on the FD6818B"

if __name__ == "__main__":
    tests = {k[5:]: v for k, v in globals().items() if k.startswith("test_")}
    if len(sys.argv) == 3 and sys.argv[1] == "--one":
        t0 = time.time()
        note = tests[sys.argv[2]]()
        print(", ".join(filter(None, (note, f"{time.time() - t0:.0f} s"))))
        sys.exit()
    names = [n for n in tests if not sys.argv[1:] or any(a in n for a in sys.argv[1:])]
    names += [n + SECOND for n in names if n.startswith(ON_BOTH) and "CHIP" not in os.environ]
    # The long ones first, as long as each took the last time. JOBS says how many at once, for whoever has something else to do beside them.
    took = pathlib.Path(__file__).with_name("__pycache__") / "times.json"
    times = json.loads(took.read_text()) if took.exists() else {}
    names.sort(key=lambda n: -times.get(n, 1_000))
    t0, bad, waiting, running = time.time(), 0, list(names), {}
    while waiting or running:
        while waiting and len(running) < int(os.environ.get("JOBS") or max(2, (os.cpu_count() or 4) - 2)):
            n = waiting.pop(0)
            around = {**os.environ, "CHIP": "4829"} if n.endswith(SECOND) else None
            running[n] = subprocess.Popen([sys.executable, __file__, "--one", n.removesuffix(SECOND)], env=around, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        time.sleep(0.05)
        for n in [n for n, p in running.items() if p.poll() is not None]:
            p = running.pop(n)
            text, good = p.communicate()[0].strip(), p.returncode == 0
            bad += not good
            if good and text and text.split()[-1] == "s":
                times[n] = int(text.split()[-2])
            print(("ok    " if good else "FAIL  ") + n.replace("_", " ") + (f"  ({text})" if good and text else ""), flush=True)
            if not good:
                print("      " + "\n      ".join(text.splitlines()[-4:]), flush=True)
    print(f"{len(names) - bad} of {len(names)} pass, {time.time() - t0:.0f} s")
    took.parent.mkdir(exist_ok=True)
    took.write_text(json.dumps(times))
    sys.exit(bool(bad))
