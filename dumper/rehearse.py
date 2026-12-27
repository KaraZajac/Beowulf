#!/usr/bin/env python3
"""The second radio's step, played through on a simulated radio with what the first real one has given: its own bootloader, its own firmware, its own data block.

  python3 rehearse.py FOLDER         FOLDER: the first radio's dump, ~/beowulf-backup/radio-.../firmware

Only after this has passed does dump.py touch the second radio. The 1 KB that's missing in the dump is rebuilt from the published version that's most like it
(rebuild_test.py); it has to start the firmware, not to be exact. Needs the Python packages unicorn and capstone, and the clones in ../reference.
"""
import datetime
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "loader")]
import at32emu as emu  # noqa: E402
import capture  # noqa: E402
import dump  # noqa: E402
import rebuild_test  # noqa: E402
import test_dumper  # noqa: E402
from beowulf import Trouble  # noqa: E402

VERSIONS = [t for t, _ in rebuild_test.PAIRS] + ["5RH_BK_V0.14_231123"]


class Cable:
    """The loader's end of a cable to a simulated radio."""

    def __init__(self, radio):
        self.radio = radio

    def write(self, data):
        self.radio.to_radio += bytes(data)

    def read(self, n, seconds):
        r = self.radio
        end = r.ms + seconds * 1_000
        while len(r.from_radio) < n and r.ms < end:
            r.tick(30_000 if not r.to_radio else 3_000)
        out = bytes(r.from_radio[:n])
        del r.from_radio[:n]
        return out

    def clear(self):
        self.radio.from_radio.clear()

    def wait(self, seconds):
        self.radio.run(seconds * 1_000)

    def clock(self):
        return self.radio.ms / 1_000


class Quiet:
    def say(self, _=""):
        pass

    def progress(self, *_):
        pass


def rebuilt(rest, data, leave_out=()):
    """The whole firmware again, with a first 1 KB from the published version that fits best. Returns it, that version, and what's uncertain."""
    best = None
    for name in VERSIONS:
        if name in leave_out:
            continue
        relative = rebuild_test.load(name)
        try:
            first, notes = rebuild_test.rebuild(relative, (bytes(1024) + rest, data))
        except (TypeError, ValueError):
            continue  # too different to find its way around
        fits = rest[:10] == relative[0][1024:1034]
        if best is None or (not fits, len(notes)) < best[0]:
            best = (not fits, len(notes)), first + rest, name, notes
    if best is None:
        raise Trouble("None of the published versions is like it, so its first 1 KB can't be rebuilt.")
    return best[1:]


def rehearse(folder, say=print, leave_out=()):
    parts = {name: (pathlib.Path(folder) / file).read_bytes() for name, file in capture.FILES.items()}
    bad, _ = capture.examine(parts)
    if bad:
        raise Trouble("Something is wrong with this dump: " + "; ".join(bad))
    flash, data = parts["flash"], parts["datablock"]
    if not capture.is_dumper(flash[0x1000:0x1400]):
        raise Trouble("That's not the dump of a first radio.")
    app, like, notes = rebuilt(flash[0x1400:], data, leave_out)
    say(f"  the missing 1 KB is rebuilt from {like}, {len(notes)} places uncertain")

    def fresh():
        r = test_dumper.Radio(flash[:0x1000], app, data, parts["options"], uid=bytes(range(101, 113)))
        r.info[0x17E0:0x17E8] = parts["chipinfo"][:8]
        return r

    def check(what, good):
        say(("  ok    " if good else "  FAIL  ") + what)
        if not good:
            raise Trouble("STOP: " + what + " - it isn't so. The second radio must stay as it is.")
    r = fresh()
    before = bytes(r.flash), bytes(r.info)
    r.power_cycle()
    r.watch_data_block()
    r.run(400)
    normal = r.data_block_entry
    check(f"with the rebuilt start the firmware runs, and enters its data block at {normal and hex(normal[0])} within {normal and round(normal[1])} ms", normal and not r.faults)
    cable = Cable(r)
    tool = dump.Dump(cable, Quiet(), folder)
    there = tool.loader.boot.there

    def flash_mode():
        r.flash_mode()
        return there(times=3)
    check("this radio's own bootloader comes up in flash mode", flash_mode())
    tool.put(data=tool.dumper2)
    check(f"it erases the data block and nothing else: {[f'{what} at {at:#x}' for what, at in r.log]}", bytes(r.flash) == before[0] and {at for _, at in r.log} == {emu.EXT})
    r.power_cycle()
    got = tool.listen()
    check("the firmware starts, runs into the small program, and all of it arrives, exact", got["flash"] == before[0] and got["datablock"] == tool.dumper2)
    check("flash mode works with the small program in the data block", flash_mode())
    tool.put(data=data)
    check("with the data block back, every byte is as before", (bytes(r.flash), bytes(r.info)) == before)
    r.power_cycle()
    r.watch_data_block()
    r.run(400)
    check("and the firmware starts as before", r.data_block_entry and r.data_block_entry[0] == normal[0] and not r.faults)
    # The power goes in the worst moment: the data block is erased, and nothing is there yet.
    r.info[emu.EXT - emu.INFO:emu.EXT - emu.INFO + emu.EXT_SIZE] = b"\xFF" * emu.EXT_SIZE
    check("flash mode works even with an empty data block, after a power cut", flash_mode())
    tool.put(data=data)
    check("and the data block goes back on", (bytes(r.flash), bytes(r.info)) == before)
    return like, notes


def main():
    if len(sys.argv) != 2 or sys.argv[1].startswith("-"):
        sys.exit(__doc__)
    folder = pathlib.Path(sys.argv[1])
    try:
        like, notes = rehearse(folder)
    except Trouble as e:
        sys.exit(f"\n{e}")
    except FileNotFoundError as e:
        sys.exit(f"{e.filename} is missing.")
    (folder / "rehearsed.txt").write_text(f"{datetime.datetime.now():%Y-%m-%d %H:%M}, with a first 1 KB from {like}\n" + "\n".join(notes) + "\n")
    print("\nThe second radio's step works with this radio's bootloader and firmware. dump.py may do it now.")


if __name__ == "__main__":
    main()
