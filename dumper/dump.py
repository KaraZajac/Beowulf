#!/usr/bin/env python3
"""Gets Baofeng's factory firmware out of two UV-5RM with the same version. No single radio can give all of it, so each gives a part.

  python3 dump.py               the radio at the cable gives its part, whichever that is
  python3 dump.py back          gives the second radio its data block back, if something went wrong halfway
  python3 dump.py stock FILE    puts a radio back to stock with the complete file

The two radios look alike, and the wrong program on the wrong one would cost the last copy. So this finds out by itself which radio it has, by what the factory
measured on it and by the list of channels its firmware keeps, and decides what goes on. The first radio loses its firmware; the second one gets back what it
gave. Why it works: docs/STOCK-DUMP.md

Everything goes to ~/beowulf-backup, a folder for each radio. Keep it private: the firmware is Baofeng's. Linux and macOS need nothing but Python 3.9.
"""
import argparse
import json
import pathlib
import re
import struct
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "loader")]
import beowulf  # noqa: E402
import capture  # noqa: E402
from beowulf import Stopped, Trouble  # noqa: E402

BLOCK = 1024


def regions(path):
    """The two parts of a .BF file, as they go over the wire: for the beginning of the firmware, and for the data block. Baofeng's own files don't end with a whole
    block, but the bootloader wants one: it's filled up with what blank memory holds."""
    raw = pathlib.Path(path).read_bytes()
    n, a, b = struct.unpack_from(">BLL", raw)
    if len(raw) != 16 + a + b or n not in (1, 2) or a > 0xF000 or b > 0x1000:
        raise Trouble(f"{path} isn't a file for this radio's bootloader.")
    return tuple(part.ljust(-(-len(part) // BLOCK) * BLOCK, b"\xff") for part in (raw[16:16 + a], raw[16 + a:]))


class Dump:
    def __init__(self, port, person, backups, here=HERE):
        self.port, self.person, self.backups, self.here = port, person, pathlib.Path(backups), pathlib.Path(here)
        self.loader = beowulf.Loader(port, person, None, backups)
        try:
            self.dumper, self.dumper2 = regions(self.here / "dumper.BF")[0], regions(self.here / "dumper2.BF")[1]
        except FileNotFoundError:
            raise Trouble("dumper.BF and dumper2.BF aren't here yet: make") from None
        if len(self.dumper) != BLOCK or not capture.is_dumper(self.dumper) or len(self.dumper2) != 4 * BLOCK or not capture.is_dumper2(self.dumper2):
            raise Trouble("dumper.BF or dumper2.BF isn't what it should be. Nothing was changed.")

    # What has been done so far is in the folders.

    def given(self, part):
        """The folder of the radio that has given this part, the first or the second."""
        for f in sorted(self.backups.glob("radio-*/firmware")):
            parts = self.read(f.parent)
            if part == ("first" if capture.is_dumper(parts["flash"][0x1000:0x1400]) else "second" if capture.is_dumper2(parts["datablock"]) else None):
                return f.parent

    def begun(self):
        """The radio that has a dumper on it, or half of one: its folder, and which part it's giving."""
        for f in self.backups.glob("radio-*/begun.json"):
            return f.parent, json.loads(f.read_text())["part"]
        return None, None

    # The steps.

    def go(self):
        radio, part = self.begun()
        if radio:
            return self.go_on(radio, part)
        if self.sends():
            raise Trouble("This is the FIRST radio, the one with the tape. It has given its part, and there's nothing more to get from it.\nBeowulf may go on it now, or it waits for the complete file.")
        who = self.loader.who()
        if who != "factory":
            raise Trouble({"nobody": self.loader.NOBODY,
                           "flash": "The radio is in flash mode, and there I can't tell which one it is. Turn it off and on normally, and start this again."}.get(
                              who, "There's another firmware on this radio already, so its factory firmware is gone. It takes a radio that still has it."))
        self.person.say("The factory firmware is on it. First I copy what it gives away; nothing is changed by that.")
        radio = self.loader.folder(self.loader.copy_factory())
        first = self.given("first")
        if radio in (first, self.given("second")):
            raise Trouble("This radio has given its part already, and is back to stock. There's nothing more to get from it.")
        if self.given("second"):
            raise Trouble(f"Both parts are there already: {self.backups}")
        self.second(radio, first) if first else self.first(radio)

    SCREEN = ("Which version is it?\n  1. Turn the radio off.\n  2. Hold the key 8 and turn it on. A few lines of text come up.\n"
              "What do the first two lines say? Type both in one line:")

    def screen(self, radio):
        said = " ".join(self.person.ask(self.SCREEN).upper().split())
        if re.match(r"5RHNRF(VER:)?V0\.1[34]", said.replace(" ", "")):
            raise Stopped(f"{said} is public already: Baofeng's file for it is in reference/Baofeng-UV-5RM-5RH-RE/factory_firmware/NRF_FD6818. There's nothing to get. Nothing was changed.")
        if not re.match("5RHNRF(B|V|$)", said.replace(" ", "")):
            raise Stopped(f"{said or 'That'} is another kind of radio. There are published factory files for some of those: see docs/STOCK-DUMP.md. Nothing was changed.")
        if not any(c.isdigit() for c in said.replace("5RHNRF", "").replace("YP07", "")):
            raise Stopped("The version is missing, something like V0.13. Nothing was changed.")
        (radio / "screen.txt").write_text(said + "\n")
        return said

    @staticmethod
    def same_screen(a, b):
        return "".join(c for c in a if c.isalnum()) == "".join(c for c in b if c.isalnum())

    FIRST = ("This becomes the FIRST radio. A small program goes over the first 1 KB of its firmware\n"
             "and sends all the rest out through the cable.\n"
             "  THERE'S NO WAY BACK for now: afterwards it has no working firmware, until Beowulf or\n"
             "  Kestrel goes on it or, one day, the complete factory file.\n"
             "  Put a piece of tape on this radio now, and leave the other one alone.\n"
             "Is the tape on it? Type yes to go on:")

    def first(self, radio):
        self.person.say()
        self.screen(radio)
        self.person.say()
        if self.person.ask(self.FIRST).lower() != "yes":
            raise Stopped("Nothing was changed.")
        self.begin(radio, "first")
        self.loader.flash_mode(False)
        self.put(main=self.dumper)
        self.first_part(radio)

    def first_part(self, radio):
        try:
            parts = self.listen()
        except Trouble as e:
            raise Trouble(f"{e}\nThen start this program again: it goes on from here.") from None
        if parts["flash"][0x1000:0x1400] != self.dumper:
            raise Trouble("What arrives isn't from the program I put on the radio, so I can't trust it. Nothing was saved.")
        text, bad = capture.save(parts, radio / "firmware")
        (radio / "begun.json").unlink()
        say = self.person.say
        say(f"\n{text}\nKept in {radio / 'firmware'}")
        if bad:
            say("STOP HERE. There's something wrong with this dump. Leave this radio as it is: no other\n"
                "firmware on it, because that would wipe what's left. And leave the other radio alone.")
        else:
            say("The first radio has given everything it has. It may get Beowulf now: turn it on with both\n"
                "small buttons held, and then  python3 ../loader/beowulf.py install\n"
                "Before it's the second one's turn, that step has to be rehearsed with these files:\n"
                f"    python3 rehearse.py {radio / 'firmware'}")

    SECOND = ("This is the SECOND radio. For a few minutes a small program takes the place of its data\n"
              "block. Its firmware isn't touched. At the end it gets the data block back that the first\n"
              "radio has given, and is as it was.\n"
              "Type yes to go on:")

    def second(self, radio, first):
        if capture.examine(self.read(first))[0]:
            raise Trouble(f"Something is wrong with the first radio's dump, see {first / 'firmware/report.txt'}\nThe second radio stays as it is until that's understood.")
        if not (first / "firmware/rehearsed.txt").exists():
            raise Trouble("This would be the second radio's turn. But that step hasn't been rehearsed yet with what the\nfirst one has given. Nothing was changed. First:\n"
                          f"    python3 rehearse.py {first / 'firmware'}")
        self.person.say()
        one, two = (first / "screen.txt").read_text().strip(), self.screen(radio)
        if not self.same_screen(one, two):
            raise Stopped(f"The first radio said {one}, this one says {two}. Parts of different versions\ndon't fit together, so this radio stays as it is.")
        self.person.say()
        if self.person.ask(self.SECOND).lower() != "yes":
            raise Stopped("Nothing was changed.")
        self.begin(radio, "second")
        self.loader.flash_mode(False)
        self.put(data=self.dumper2)
        self.second_part(radio, first)

    def second_part(self, radio, first):
        say = self.person.say
        try:
            parts = self.listen()
            if parts["datablock"] != self.dumper2:
                raise Trouble("What arrives isn't from the program I put on the radio, so I can't trust it.")
            if capture.is_dumper(parts["flash"][0x1000:0x1400]) or parts["chipinfo"] == self.read(first)["chipinfo"]:
                raise Trouble("This is the first radio again! It can't give the missing part.")
        except Trouble as e:
            say(f"\n{e}\n\nIts firmware is untouched. What's missing on it, the data block, goes back on now.")
            self.back()
            say("If that was the cable or the battery, start this program again. If it happens again, the complete\n"
                "file isn't possible this way, and docs/STOCK-DUMP.md has the others.")
            return
        capture.save(parts, radio / "firmware")
        say(f"\nThe second radio's part is in {radio / 'firmware'}")
        out = self.backups / "factory.BF"
        r = subprocess.run([sys.executable, str(HERE / "join.py"), str(first / "firmware"), str(radio / "firmware"), str(out)], capture_output=True, text=True)
        say((r.stdout + r.stderr).strip())
        if r.returncode:
            raise Trouble("The two parts don't make a whole. Both are kept.\nThis radio still has the small program in the place of its data block. If you want it to have the first radio's\n"
                          "data block all the same: python3 dump.py back")
        say("\nThe factory firmware is COMPLETE. Now this radio gets its data block back.")
        self.back()

    def back(self):
        """The first radio's data block goes on the second one, whose own firmware was never touched."""
        radio, part = self.begun()
        first = self.given("first")
        if part != "second" or not first:
            raise Trouble("There's no radio that waits for its data block.")
        self.loader.flash_mode(False)
        self.put(data=self.read(first)["datablock"])
        self.is_stock(radio)
        (radio / "begun.json").unlink()

    def stock(self, path):
        """The complete file goes on a radio with the same board as the one it's from."""
        main, data = regions(path)
        if len(main) < 56 * BLOCK or not data:  # the smallest of the seven public ones has 57.7
            raise Trouble(f"{path} isn't a complete factory file.")
        who, radio = self.loader.who(), None
        if who == "factory":
            raise Trouble("This radio has its factory firmware. Nothing was changed.")
        # Kestrel only runs on the board with a B. And before anything else: once a computer reads the memory chip, the radio chip is off.
        with_b = who == "kestrel" or who == "beowulf" and self.loader.radio.inside() != beowulf.FD6818
        kind = "I can't see which board this is." if who not in ("kestrel", "beowulf") else "This is the board with a B, 5RHNRFB." if with_b else "This is the board without a B, 5RHNRF."
        if self.person.ask(f"{kind} A factory firmware only fits the kind of board it's from.\nIs the file {path} from a radio of the same kind as this one? Type same:").lower() != "same":
            raise Stopped("Nothing was changed.")
        if who == "beowulf":
            radio = self.loader.folder(self.loader.marks())
            copies = [c for c in sorted(radio.glob("memory-chip-*.bin")) if not c.read_bytes().startswith(b"BEOL", beowulf.LISTS)]
            if not copies:
                raise Trouble("Beowulf's lists are where the factory firmware has its letters, and there's no copy of this radio's\nmemory chip from before. Without it its screens would stay empty. Nothing was changed.")
            self.person.say("First the memory chip: the factory firmware's letters are where Beowulf's lists are now.")
            self.loader.restore(copies[0])
            self.port.wait(3)
            self.loader.who()
        if self.person.ask("Now the factory firmware goes on it. Type yes to go on:").lower() != "yes":
            raise Stopped("The firmware wasn't changed.")
        self.loader.flash_mode(who == "beowulf")
        self.put(main, data)
        self.is_stock(radio)

    # A radio with a dumper on it, or half of one, and this program was started again.

    def go_on(self, radio, part):
        say, first = self.person.say, self.given("first")
        say(f"Last time the {part.upper()} radio's part wasn't finished. It has to be that radio again{', the one with the tape' * (part == 'first')}.")
        if self.sends():
            return self.first_part(radio) if part == "first" else self.second_part(radio, first)
        who = self.loader.who()
        if who == "factory":
            # Either the small program never went on, or it's the other radio.
            if self.loader.folder(self.loader.copy_factory()) != radio:
                raise Trouble("But this is the OTHER radio! Nothing was changed on it. Take the one that was at the cable last time.")
            # Two radios that were hardly ever used can look the same in every byte. The tape can't.
            if part == "first" and self.person.ask("Is this the radio with the tape? Type yes or no:").lower() != "yes":
                raise Trouble("Then it may be the OTHER radio. Nothing was changed on it. Take the one that was at the cable last time.")
            (radio / "begun.json").unlink()
            say("Nothing had been changed on it yet. So once more from the beginning.")
            return self.go()
        if part == "second":
            say("The small program isn't running. The radio gets its data block back now.")
            return self.back()
        if who not in ("nobody", "flash"):
            raise Trouble("There's another firmware on this radio now.")
        # Its firmware is half written. The other radio would show its normal screen, and must never get this far.
        said = self.person.ask("Turn the radio off, and on again normally, without holding a button.\nWhat does the screen show? Type dark if it stays dark:")
        if said.lower() != "dark":
            raise Stopped("Then it's not the radio I was working on. Nothing was changed on it.")
        if self.loader.who() == "factory":
            raise Trouble("But this radio has its factory firmware: it's the OTHER one. Nothing was changed on it.")
        self.loader.flash_mode(False)
        self.put(main=self.dumper)
        self.first_part(radio)

    # The radio.

    @staticmethod
    def begin(radio, part):
        (radio / "begun.json").write_text(json.dumps({"part": part}))

    def put(self, main=b"", data=b""):
        """`main` over the beginning of the firmware, `data` into the data block. Whether it worked is up to what the radio does afterwards."""
        boot, sent = self.loader.boot, 0
        lost = "The radio stopped answering in the middle. That's no harm, its bootloader is untouched.\nStart this program again, with the same radio."
        for command, part in [(4, main)] + [(5, data)] * bool(data):
            if not boot.ask(command, 0, bytes([len(part) // BLOCK])):
                raise Trouble(lost)
            for i in range(0, len(part), BLOCK):
                if not boot.ask(3, i // BLOCK, part[i:i + BLOCK]):
                    raise Trouble(lost)
                sent += BLOCK
                self.person.progress("Sending", sent / (len(main) + len(data)))
        # So little is written so quickly that the person still holds the two buttons, and then the radio comes up in flash mode once more. This command alone
        # restarts it and changes nothing.
        for i in range(30):
            try:
                boot.ask(0x45, seconds=0.5, times=1)
            except beowulf.Gone:
                raise
            except Trouble:
                pass  # it may be gone already, and what comes then isn't an answer
            self.port.wait(0.6)
            if not boot.there():
                return
            if i == 0:
                self.person.say("Let go of the two buttons.")
            self.port.wait(0.7)
        raise Trouble("The radio always comes up in flash mode, as if the two buttons were held. Turn it off and on normally,\nand start this program again.")

    def sends(self):
        """Is a dumper talking?"""
        col, end = capture.Collector(), self.port.clock() + 2
        while self.port.clock() < end and not col.good:
            col.feed(self.port.read(4096, 0.2))
        return col.good > 0

    def listen(self):
        """Everything the dumper sends, each block twice."""
        self.person.say("\nNow it sends. The flashlight blinks.")
        col, stopped = capture.listen(lambda: self.port.read(4096, 0.2), self.port.clock, lambda share: self.person.progress("Copying the firmware", min(share, 0.99)))
        parts = {r: col.region(r) for r in capture.REGIONS}
        if col.conflicts():
            raise Trouble("Some blocks arrive intact, but different each time. Charge the battery.")
        if None in parts.values():
            raise Trouble(stopped)
        self.person.progress("Copying the firmware", 1)
        return parts

    @staticmethod
    def read(radio):
        return {name: (radio / "firmware" / file).read_bytes() for name, file in capture.FILES.items()}

    def is_stock(self, radio):
        """The radio restarts by itself. Its firmware has to answer, and from the same memory chip as before."""
        self.person.say("It starts...")
        self.port.wait(3)
        for _ in range(6):
            if self.loader.who() == "factory":
                break
        else:
            raise Trouble("The factory firmware doesn't answer. Turn the radio off and on. If its screen stays dark, start this again.")
        marks = self.loader.copy_factory()
        if radio and self.loader.folder(marks) != radio:
            raise Trouble("The factory firmware runs, but this isn't the radio I expected.")
        self.person.say("The factory firmware is back, and it runs.")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("what", nargs="?", default="go", choices=["go", "back", "stock"])
    p.add_argument("file", nargs="?")
    p.add_argument("--port", help="if there's more than one cable")
    p.add_argument("--backups", default=pathlib.Path.home() / "beowulf-backup")
    a = p.parse_args()
    if (a.what == "stock") != bool(a.file):
        p.error("stock needs a file" if a.what == "stock" else f"{a.what} takes no file")
    person, port = beowulf.Person(), None
    try:
        port = beowulf.open_port(a.port)
        d = Dump(port, person, a.backups)
        {"go": d.go, "back": d.back, "stock": lambda: d.stock(a.file)}[a.what]()
    except Trouble as e:
        person.end_line()
        sys.exit(f"\n{e}")
    except KeyboardInterrupt:
        person.end_line()
        sys.exit("\nStopped. If a radio was being written to, start this program again with the same one.")
    finally:
        if port:
            port.close()


if __name__ == "__main__":
    main()
