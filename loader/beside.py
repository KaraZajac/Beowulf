#!/usr/bin/env python3
"""The radio on the table and its emulated twin, side by side: the same firmware, the same memory chip, the same keys. Every picture is compared dot by dot,
then what the radio chip is set to, and what the radio wrote down.

  python3 beside.py PORT FOLDER [NAME ...]     the radio needs the Beowulf from firmware/build; this needs unicorn (pip install unicorn)

FOLDER gets a picture for each screen (on the left the radio, in the middle its twin, on the right in pink what differs), the copy of the memory chip, so the
next time takes seconds instead of minutes, and everything the radio chip says. With a NAME only the screens with that in their name are compared.

The radio can't transmit by this: its talk button can't be pressed over the cable. It's on another channel afterwards, and a radio that was never set up is
set up for Seattle. Turned on with the red key held, it begins anew.

What this can't see is the display itself, the speaker, and the keys under a finger: docs/FIRST-RADIO.md.
"""
import binascii
import concurrent.futures
import json
import pathlib
import sys

import beowulf
from simulated import Body, emulated

W, H = 160, 128
FACTORY = 0x14_C000   # up to here it's the factory's, the owner's channels and the lists
RECORDS = range(FACTORY, 0x15_0000, 128)
# In a record (firmware/core/src/kept.rs): whether the first questions are answered, and what the weather channels are like here, which differs in the air.
SET_UP, AREAS = 7, range(82, 102)
PINK = 0xF81F

# A name, the keys (! holds one), the seconds until the screen stands still, and "chip" where the radio chip's registers are compared, too.
# These come first on a radio that has never been set up,
FIRST = [
    ("which language", "", 0.5),
    ("first question", "MENU", 0.5),
    ("everything", "DOWN MENU DOWN MENU", 0.4),
    ("where", "BAND", 0.4),
    ("ZIP code", "9 8 1 0 1", 0.5),
    ("what's near", "MENU", 0.6),
    ("licenses", "MENU", 0.4),
    ("first channel", "BAND", 0.8),
]
# and these on every one.
WALK = [
    ("back to normal", "EXIT!", 0.6),
    ("groups", "BAND", 0.4),
    ("family radio", "1", 0.6),
    ("family 1", "1", 1.8, "chip"),
    ("family 15", "1 5", 1.0, "chip"),
    ("arrows", "UP UP DOWN", 0.6),
    ("options", "MENU", 0.4),
    ("codes", "MENU", 0.4),
    ("code 5", "UP UP UP UP UP", 0.5),
    ("out again", "EXIT EXIT", 0.5),
    ("licenses here", "MENU DOWN DOWN DOWN MENU", 0.5),
    ("settings", "EXIT! MENU!", 0.5),
    ("further down", "DOWN DOWN DOWN DOWN DOWN", 0.4),
    ("battery saver", "EXIT! 3!", 0.5),
    ("hands-free", "EXIT! 4!", 0.5),
    ("languages", "EXIT! MENU! UP UP UP UP MENU", 0.6),
    ("my call sign", "EXIT! MENU! UP UP UP MENU", 0.6),
    ("about", "EXIT! MENU! UP MENU", 0.5),
    ("places", "EXIT! BAND!", 0.5),
    ("a place", "MENU", 0.6),
    ("the list", "EXIT! #", 0.6),
    ("its next page", "DOWN DOWN DOWN DOWN", 0.7),
    ("squelch", "EXIT! 0!", 0.5),
    ("weather", "EXIT! *", 0.7, "chip"),
    ("next station", "*", 0.7),
    ("ham radio", "BAND 2", 0.7, "chip"),
    ("hear them directly", "MENU DOWN DOWN DOWN DOWN MENU", 0.7, "chip"),
    ("its list", "#", 0.6),
    ("its options", "EXIT MENU", 0.5),
    # The apps, from the top of their list on (firmware/core/src/ui/icons.txt has the order).
    ("the apps", "EXIT VFO", 0.6),
    ("ham lingo", "DOWN DOWN MENU", 0.6),
    ("a word of it", "7 7 MENU", 0.6),
    ("spelling alphabet", "EXIT EXIT DOWN MENU", 0.6),
    ("learn Morse", "EXIT DOWN MENU", 0.4),
    ("see the band", "EXIT DOWN DOWN DOWN MENU", 4.5),
    # The first time it asks who one is. Either way red leads back to the list.
    ("messages", "EXIT DOWN DOWN DOWN MENU", 0.8, "chip"),
    ("SSB and Morse", "EXIT DOWN MENU", 0.8, "chip"),
    ("its next place", "MENU", 0.6, "chip"),
    # Of the others only what stands still: nobody's transmitter, no question by chance.
    ("hide a radio", "EXIT DOWN DOWN MENU", 0.6),
    ("share this channel", "EXIT DOWN DOWN MENU", 0.6),
    ("normal again", "EXIT EXIT EXIT", 0.8, "chip"),
    ("aircraft", "EXIT! BAND 4", 0.7),
    ("FM radio", "BAND 5", 0.8),
    ("next FM station", "UP", 0.7),
    ("boats", "BAND 6", 0.7, "chip"),
    ("trains", "BAND 7", 0.7, "chip"),
    ("trains 46", "4 6", 0.7),
    # On a station with several frequencies it would begin to look through them, and then nothing stands still.
    ("police and fire", "BAND 8 #", 0.6),
    ("what rescuers share", "EXIT DOWN", 0.7, "chip"),
    ("its channels", "#", 0.6),
    ("a question", "EXIT SIDE2 SIDE2 SIDE2 SIDE2 SIDE2", 0.5),
    ("more groups", "EXIT BAND", 0.4),
    ("own channels", "9", 0.7),
    ("frequency mode", "EXIT! VFO!", 0.6),
    ("a ham frequency", "1 4 6 5 2 0", 0.6, "chip"),
    ("an aircraft one", "1 2 1 5 0 0", 0.6, "chip"),
    ("a marine one", "1 5 6 8 0 0", 0.6, "chip"),
    ("70 centimeters", "4 4 6 0 0 0", 0.6, "chip"),
    ("frequency options", "MENU", 0.5),
    ("tones", "DOWN MENU", 0.5),
    ("a tone", "UP UP UP", 0.5),
    ("channels again", "EXIT EXIT VFO!", 0.6),
    # The small list behind the blue key, whatever is on it. Held, the key would put a channel there, and nothing of the owner's may change here.
    ("family 7", "BAND 1 7", 1.8),
    ("the favorites", "AB", 0.5),
    ("the weather again", "EXIT *", 0.7),
    ("and back from it", "EXIT", 0.6),
    ("locked", "*!", 0.4),
    ("unlocked", "*!", 0.4),
    ("busy view", "SIDE1", 1.5),
    ("the end", "EXIT!", 0.8),
]
# What the radio chip says there is measured, not set.
MEASURED = {0x0C: "what it hears", 0x5F: "what the modem has heard", 0x0D: "frequency counter", 0x0E: "frequency counter", 0x63: "glitches", 0x64: "loudness", 0x65: "noise", 0x67: "strength",
            0x68: "tone found", 0x69: "code found", 0x6A: "code found", 0x6F: "loudness"}


def newest(nor):
    """What the radio remembers: the data of its newest whole record, 120 bytes, or None."""
    best = 0, None
    for at in RECORDS:
        b = nor[at:at + 128]
        if b[0] == 0xB7 and binascii.crc_hqx(b[:126], 0xFFFF) == int.from_bytes(b[126:], "little"):
            best = max(best, (int.from_bytes(b[2:6], "little"), b[6:126]))
    return best[1]


def press(radio, keys):
    for k in keys.split():
        radio.key(k.rstrip("!"), held=k.endswith("!"))
        radio.port.wait(0.06)


def twin(nor, steps, around):
    """An emulated radio with a copy of the memory chip goes through all steps. Its pictures, its chip's settings, and what it remembers in the end."""
    body = Body("beowulf", nor=nor, **around)
    radio, pictures, chips = beowulf.Beowulf(body), [], []
    body.wait(4)
    for _, keys, seconds, *more in steps:
        press(radio, keys)
        body.wait(seconds)
        r = body.state.r
        pictures.append(list(r.snap()))
        chips.append({a: r.rf.read(a) for a in sorted(r.rf.regs) if a not in MEASURED} if more else None)
    radio.percent(0)  # which makes it write down what it remembers
    return pictures, chips, newest(body.nor)


def twins(nor, steps):
    """One in silence, and one with voices on every channel and a tired battery. Where those two differ, the screen shows what's going on around the radio."""
    noise = {"battery_adc": 2250, "on_air": [emulated.Voice(450_000_000, -60, half=10**9)]}
    with concurrent.futures.ProcessPoolExecutor(2) as pool:
        return [f.result() for f in [pool.submit(twin, nor, steps, around) for around in ({}, noise)]]


def beside(port, folder, names=(), person=None):
    """Returns what's different, a line for each. Empty is good."""
    folder = pathlib.Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    files, trouble = beowulf.Files(), []
    loader = beowulf.Loader(port, person or beowulf.Person(), files, folder)
    radio, say, program = loader.radio, loader.person.say, files.program()
    loader.need_beowulf()
    if radio.program(len(program) // 1024) != beowulf.crc(program):
        raise beowulf.Trouble("The radio has another Beowulf than firmware/build. First: beowulf.py install")

    # The same memory for both. What was copied last time is only looked at.
    kept = folder / "memory-chip.bin"
    nor = loader.copy_chip(kept.read_bytes() if kept.exists() else None)
    kept.write_bytes(nor)
    before = radio.sums(0, FACTORY // beowulf.SECTOR)
    radio.restart()
    known = newest(nor)
    steps = WALK if known and known[SET_UP] == 1 else FIRST + WALK
    chosen = [i for i, s in enumerate(steps) if not names or any(n in s[0] for n in names)]
    steps = steps[:max(chosen) + 1] if chosen else steps
    say(f"The twin walks ahead, {len(steps)} screens.")
    (pictures, set_to, remembers), (noisy, set_noisy, _) = twins(nor, steps)

    say("Now the radio.")
    if not radio.hello(times=20):
        raise beowulf.Trouble("The radio doesn't come back after its restart.")
    port.wait(4)
    chips = {}
    for i, (name, keys, seconds, *more) in enumerate(steps):
        press(radio, keys)
        port.wait(seconds)
        want, other = pictures[i], noisy[i]
        # Somebody may just be talking, or a byte got lost: a few looks before it counts.
        for _ in range(4):
            got = radio.picture()
            wrong = [k for k in range(W * H) if got[k] != want[k] == other[k]] if got else None
            if wrong == []:
                break
            port.wait(0.5)
        if got is None:
            trouble.append(f"{name}: no picture arrives")
            say(f"  {name:20} no picture arrives")
            continue
        alive = sum(a != b for a, b in zip(want, other))
        if i in chosen:
            marks = set(wrong)
            rows = []
            for y in range(0, W * H, W):
                rows += [*got[y:y + W], *[0] * 8, *want[y:y + W], *[0] * 8, *(PINK if y + x in marks else got[y + x] >> 2 & 0x39E7 for x in range(W))]
            (folder / f"{i + 1:02} {name}.png").write_bytes(beowulf.png(rows, 3 * W + 16, 3))
            line = f"{len(wrong)} dots differ, x {min(k % W for k in wrong)} to {max(k % W for k in wrong)}, y {wrong[0] // W} to {wrong[-1] // W}" if wrong else "the same"
            say(f"  {name:20} {line}" + (f", {alive} dots show what's going on" if alive else ""))
            if wrong:
                trouble.append(f"{name}: {line}")
        if more:
            registers, battery = radio.gauges()
            chips[name] = {"registers": registers, "battery": battery, "twin": set_to[i]}
            # While somebody is heard, some are different.
            other = [f"{a:02X} is {registers[a]:04X}, not {v:04X}" for a, v in set_to[i].items() if registers[a] not in (v, set_noisy[i].get(a))]
            say(f"  {'its radio chip':20} " + (", ".join(other) or f"all {len(set_to[i])} settings the same")
                + f"; hears {(registers[0x67] & 0x1FF) / 2 - 160:.0f} dBm, noise {registers[0x65] & 0x7F}, battery {battery}")
            trouble += [f"{name}: register {o}" for o in other]
    (folder / "chips.json").write_text(json.dumps(chips, indent=1))

    radio.percent(0)
    after = b"".join(radio.read(at, 1024) for at in range(RECORDS.start, RECORDS.stop, 1024))
    wrote = newest(bytes(FACTORY) + after)
    differ = [k for k in range(120) if k not in AREAS and wrote[k] != remembers[k]] if wrote else ["everything"]
    if differ:
        trouble.append(f"what it wrote down differs in {differ}")
    say(f"  {'what it wrote down':20} " + (f"differs in {differ}" if differ else "the same"))
    touched = [i for i, (a, b) in enumerate(zip(before, radio.sums(0, len(before)))) if a != b]
    if touched:
        trouble.append(f"sectors that nobody may write have changed: {touched}")
    say(f"  {'everything else':20} " + (f"CHANGED in sectors {touched}" if touched else "untouched"))
    radio.restart()
    return trouble


def main():
    if len(sys.argv) < 3 or sys.argv[1].startswith("-"):
        sys.exit(__doc__)
    try:
        trouble = beside(beowulf.Port(sys.argv[1]), sys.argv[2], sys.argv[3:])
    except beowulf.Trouble as e:
        sys.exit(str(e))
    print("\nEverything is as in the emulator." if not trouble else f"\n{len(trouble)} differences. The pictures are in {sys.argv[2]}.")
    sys.exit(bool(trouble))


if __name__ == "__main__":
    main()
