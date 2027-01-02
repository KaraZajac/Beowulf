"""Does Beowulf set the radio chip the way Baofeng's own firmware does, on boards that say 5RHNRF and on those that say 5RHNRF B?

    python firmware/emu/test_same_as_factory.py

factory.py has written down what that one does. Here Beowulf gets the same channels and the same calibration, and every register of the radio chip is compared. What's
different on purpose is in ON_PURPOSE, each with its reason.
"""
import json
import os
import sys
from concurrent.futures import ProcessPoolExecutor

from factory import CHANNELS, FILE, FILE_B, calibration
from radio import PLAIN, WITH_B, Radio, Voice, write_channel
from test_firmware import HAM, remember, said_who

HEARS, AIR = ("listening", "listening again", "hearing"), "aircraft"
ALWAYS = (*HEARS, "talking")
MODEM = "the modem waits for digital voices (P25). It's off as soon as somebody talks: that this is so is what's compared here"
# Register, when (or on which channel), and why.
ON_PURPOSE = [
    (0x09, ALWAYS, "filters that listen for dialing tones, which Beowulf doesn't do"),
    (0x73, ALWAYS, "the automatic frequency control follows a voice in the speaker, and quickly: Baofeng leaves it at the chip's own setting, and that takes 20 seconds"),
    (0x28, ALWAYS, "nothing is turned down in the pauses of a voice: the chip does that by itself, and it sputters"),
    (0x36, ("listening", "hearing"), "the output stage is off from the first moment, not only after the first transmission"),
    (0x50, ("listening", "hearing"), "set at the start, not at the first transmission"),
    (0x7D, ("listening", "hearing"), "the microphone's level: set when talking"),
    (0x4E, ALWAYS, "the squelch opens at once: Baofeng leaves it at the chip's own delay, and that was up to a second on a real radio"),
    (0x44, ALWAYS, "how a voice sounds that's sent: as in V0.22, the version Kara's radios came with"),
    (0x45, ALWAYS, "how a voice sounds that's sent: as in V0.22, the version Kara's radios came with"),
    (0x74, ALWAYS, "how a voice sounds that's sent: as in V0.22, the version Kara's radios came with"),
    (0x52, ("digital", "upside down"), "limits for the other kind of tone, unused with a digital code"),
    *((r, HEARS, MODEM) for r in (0x3F, 0x58, 0x59, 0x70)),
    *((r, ALWAYS, "what the modem waits for, and nothing else looks at it") for r in (0x5A, 0x5B, 0x5C, 0x5D, 0x5E, 0x72)),
    (0x48, (AIR,), "AM: as much softer as all other voices, which are as loud as a digital one (docs/HARDWARE.md). The others have the factory's volume here, because in this block that's softer still"),
    (0x14, (AIR,), "AM: the gain goes down earlier, as in UV-K5 firmware, so strong stations don't distort"),
    (0x49, (AIR,), "AM: the gain goes down earlier, as in UV-K5 firmware, so strong stations don't distort"),
]

# On the board with a B, Beowulf has nearly everything from Kestrel, which runs on real radios with that chip (test_same_as_kestrel.py). Baofeng's V0.07 is known since 2027-01-01, and does a lot of it in another way. Nobody has measured which
# one is better, so this only says where they differ. What isn't in here has to be the same.
KESTRELS = {0x13: "gain", 0x14: "gain", 0x17: "?", 0x1C: "?", 0x1D: "?", 0x1F: "?", 0x24: "dialing tones", 0x25: "?", 0x26: "?", 0x2B: "?", 0x2C: "?", 0x33: "the chip's own bits, and the antenna",
            0x36: "the output stage is off while it listens", 0x3A: "?", 0x3D: "the way to the sound", 0x3F: "what calls", 0x40: "how loud a voice is sent", 0x43: "width", 0x44: "the sound of a voice", 0x45: "the sound of a voice",
            0x46: "hands-free", 0x47: "the way to the speaker", 0x48: "volume", 0x49: "gain", 0x4A: "?", 0x4C: "?", 0x4D: "squelch", 0x4E: "squelch", 0x4F: "squelch", 0x52: "limits for the tones",
            0x54: "the sound of a voice", 0x55: "the sound of a voice", 0x5C: "the modem", 0x5D: "the modem", 0x70: "oscillators", 0x71: "oscillators", 0x72: "oscillators", 0x73: "the automatic frequency control", 0x74: "the sound of a voice",
            0x75: "the sound of a voice", 0x7D: "the microphone"}
# Bit 13 of 0x51 turns a digital code upside down. Baofeng has it the other way round on this chip than on the plain one, while it listens and while it talks, and Beowulf has it the same on both. So one of them may be wrong on a radio with a B:
# a user who has one with each firmware has been asked (https://github.com/KaraZajac/Beowulf/issues/2).
ASKED = {(0x51, "digital"), (0x51, "upside down")}


def registers_b(channel):
    return registers(channel, WITH_B)


def registers(channel, chip=PLAIN):
    name, hears, talks, tones, power, flags = channel
    m = calibration(channel)
    write_channel(m, 1, name[:12], hears, talks, tones, power, flags)
    r = Radio(nor=bytes(said_who(remember(m, HAM, group=8), b"")), chip=chip)
    r.run_ms(2_600)
    out = {"listening": dict(r.rf.regs)}
    if talks:
        r.key = "PTT"
        r.run_ms(700)
        assert r.rf.sending, f"it doesn't talk on {name}"
        out["talking"] = dict(r.rf.regs)
        r.key = None
        r.run_ms(1_500)
        out["listening again"] = dict(r.rf.regs)
    r.rf.voices = [Voice(hears, -70, tone=r.rf.subtone() if tones[1] else None)]
    r.run_ms(700)
    assert r.speaker and r.rf.voice(), f"nothing is heard on {name}"
    out["hearing"] = dict(r.rf.regs)
    return name, out


def end_beep():
    """Every strength that our own beep at the end of a transmission has while one of its notes sounds: the upper half of register 0x70, which is for the first of the chip's two tones."""
    told = []

    class Told(dict):
        def __setitem__(self, k, v):
            told.append((k, v))
            super().__setitem__(k, v)
    m = calibration(CHANNELS[3])
    write_channel(m, 1, *CHANNELS[3])
    r = Radio(nor=bytes(said_who(remember(m, HAM, group=8, both=2 * (1 + 5 * 1)), b"")), chip=PLAIN)
    r.run_ms(2_600)
    r.key = "PTT"
    r.run_ms(900)
    assert r.rf.sending, "it doesn't talk"
    r.rf.regs = Told(r.rf.regs)
    r.key = None
    r.run_ms(330)
    return [v >> 8 for k, v in told if k == 0x70 and v]


def main():
    written = json.loads(FILE.read_text())
    theirs = written["channels"]
    bad, used = 0, set()
    with ProcessPoolExecutor(max(2, (os.cpu_count() or 4) - 2)) as pool:
        for name, mine in pool.map(registers, CHANNELS):
            for state, regs in mine.items():
                want = {int(k, 16): int(v, 16) for k, v in theirs[name].get(state, {}).items()}
                assert want, f"nothing written down for {name}, {state}"
                # The oscillators and the modem are off, whether somebody has said so or not. Baofeng's has beeped at the start, and never says a word about a modem.
                want, regs = ({**dict.fromkeys((0x02, 0x3F, 0x58, 0x59, 0x70, 0x71), 0), **x} for x in (want, regs))
                diff = {a: (want.get(a), regs.get(a)) for a in sorted(set(want) | set(regs)) if want.get(a) != regs.get(a)}
                meant = {a: w for a in diff for r, when, w in ON_PURPOSE if r == a and (state in when or name in when)}
                used |= set(meant)
                rest = {a: d for a, d in diff.items() if a not in meant}
                bad += bool(rest)
                print(("ok    " if not rest else "DIFF  ") + f"{name}, {state}: {len(regs)} registers")
                for a, pair in rest.items():
                    print(f"        {a:#04x}: Baofeng {pair[0]}, Beowulf {pair[1]}" if None in pair else f"        {a:#04x}: Baofeng {pair[0]:#06x}, Beowulf {pair[1]:#06x}")
    # Nobody has measured how strong our end beep is on the air. But it's as strong as the one these radios come with.
    strong, ours = next(int(v, 16) >> 8 for _, k, v in written["end beep"] if k == "70"), end_beep()
    bad += ours != [strong] * 3
    print(("ok    " if ours == [strong] * 3 else "DIFF  ") + f"the end beep: its notes are as strong as Baofeng's own ({strong:#04x}, {[hex(x) for x in ours]})")
    idle = {r for r, _, _ in ON_PURPOSE} - used
    assert not idle, f"no longer different: {', '.join(f'{r:#04x}' for r in sorted(idle))}"
    theirs, used = json.loads(FILE_B.read_text())["channels"], set()
    with ProcessPoolExecutor(max(2, (os.cpu_count() or 4) - 2)) as pool:
        for name, mine in pool.map(registers_b, CHANNELS):
            for state, regs in mine.items():
                want = {int(k, 16): int(v, 16) for k, v in theirs[name][state].items()}
                diff = [a for a in sorted(set(want) | set(regs)) if want.get(a) != regs.get(a) and a != 0x0C]
                used |= {a for a in diff if a in KESTRELS} | {(a, name) for a in diff if (a, name) in ASKED}
                rest = [a for a in diff if a not in KESTRELS and (a, name) not in ASKED]
                bad += bool(rest)
                print(("ok    " if not rest else "DIFF  ") + f"with a B, {name}, {state}: {len(regs)} registers, {len(diff)} of them as Kestrel has them")
                for a in rest:
                    print(f"        {a:#04x}: Baofeng {want.get(a)}, Beowulf {regs.get(a)}")
    idle = (set(KESTRELS) | ASKED) - used
    assert not idle, f"no longer different with a B: {sorted(map(str, idle))}"
    print("the same as Baofeng's own everywhere, but for what's known" if not bad else f"{bad} differences")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
