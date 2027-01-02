#!/usr/bin/env python3
"""The loader's tests (loader/test_loader.py) once more, with the page's radio.js on the computer's end of the cable instead of beowulf.py: the same simulated
radio, with the real bootloader's code and the real firmware file, and the same things that go wrong.

  python3 test_install.py [NAME ...]        needs node, and what the loader's tests need
"""
import json
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "loader"))
import beowulf  # noqa: E402
import test_loader as theirs  # noqa: E402
import testrun  # noqa: E402
from test_loader import Table, nothing_changed, same  # noqa: E402

Python = beowulf.Loader
FOUND = {"beowulf": "The radio has another Beowulf.", "flash": "", "kestrel": "First I copy what can be copied.", "factory": "First I copy what can be copied."}
# What the page shows, in the words the tests know.
TELL = {"found": lambda d: FOUND[d["who"]], "kept": lambda d: f"Kept in radio-{d['radio']}, {d['name']}, {d['size']} bytes", "chip": lambda d: "Now a copy of the whole memory chip.",
        "hold": lambda d: Python.HOLD, "flashing": lambda d: "", "installed": lambda d: f"Beowulf {d['version']} is on the radio.",
        "back found": lambda d: {"V0.22": "The radio has Beowulf.", "V0.07": "The radio has Beowulf, and it's a board with a B."}.get(d.get("baofeng"), ""), "starts": lambda d: "It starts...", "stocked": lambda d: "Done. The factory firmware is back, and it runs.",
        "same": lambda d: f"The radio has this Beowulf already ({d['version']}).", "up to date": lambda d: "Its lists and languages are up to date, too.", "done": lambda d: "Done."}
ASK = {"board": (Python.BOARD, lambda a: a), "no way back": (Python.REPLACE, lambda a: a == "yes"), "back": (Python.BACK, lambda a: a == "yes"), "halfway": (Python.HALFWAY, lambda a: {"5RHNRF": "V0.22", "5RHNRFV0.22": "V0.22", "5RHNRFB": "V0.07", "5RHNRFB-YP07": "V0.07"}.get(a.upper().replace(" ", ""), False)),
       "unseen": (Python.UNSEEN, lambda a: a == "go on")}
WORK = {"copy": "Copying channels, settings and calibration", "chip": "Copying the memory chip", "firmware": "Installing the firmware", "lists": "Writing the lists", "safety": "Writing police and fire",
        "words": "Writing the letters", "languages": "Writing the languages", "exams": "Writing the license questions", "apps": "Writing the apps", "letters": "Putting the factory's letters back", "voices": "Putting the factory's voice back", "stock": "Installing the factory firmware"}


class Loader:
    """Has the methods of beowulf.Loader that the tests use. Behind them is radio.js in Node; the cable, the owner and the clock are here."""

    def __init__(self, port, person, files, backups):
        self.port, self.person = port, person
        folder = self.folder = pathlib.Path(testrun.folder())
        if files:
            (folder / "beowulf.bin").write_bytes(files.image())
            lists = files.lists()
            (folder / "us.pack").write_bytes(lists[:int.from_bytes(lists[28:32], "little")])
            safety = files.safety()
            (folder / "safety.pack").write_bytes(safety[:int.from_bytes(safety[20:24], "little")])
            (folder / "words.pack").write_bytes(files.words())
            (folder / "languages.pack").write_bytes(files.languages())
            (folder / "exams.pack").write_bytes(files.exams())
            (folder / "apps.pack").write_bytes(files.find("apps.pack", "firmware/build/apps.pack"))
        self.node = subprocess.Popen(["node", str(HERE / "bridge.mjs"), str(folder), str(backups)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

    def order(self, what):
        self.node.stdin.write(json.dumps({"do": what, "now": self.port.clock() if self.port else 0}) + "\n")
        while True:
            self.node.stdin.flush()
            line = self.node.stdout.readline()
            assert line, "radio.js gave up"
            m = json.loads(line)
            if m[0] == "end":
                return m[1]
            if m[0] == "trouble":
                kind = {"Stopped": beowulf.Stopped, "Gone": beowulf.Gone, "HalfPlugged": lambda _: beowulf.HalfPlugged()}.get(m[1], beowulf.Trouble)
                raise kind(m[2])
            answer = {}
            try:
                answer["is"] = getattr(self, "on_" + m[0])(*m[1:])
            except beowulf.Gone as e:
                answer["gone"] = str(e)
            answer["now"] = self.port.clock()
            self.node.stdin.write(json.dumps(answer) + "\n")

    def on_write(self, b):
        self.port.write(bytes.fromhex(b))

    def on_read(self, n, seconds):
        return self.port.read(n, seconds).hex()

    def on_clear(self):
        self.port.clear()

    def on_wait(self, seconds):
        self.port.wait(seconds)

    def on_tell(self, what, data):
        self.person.say(TELL[what](data))

    def on_ask(self, what, d=None):
        question, meaning = ASK[what]
        d = d or {}
        return meaning(self.person.ask(question.replace("{}", d.get("baofeng") or ("V0.22" if d.get("plain") else "V0.07"))))

    def on_progress(self, what, done):
        self.person.progress(WORK[what], done)

    def who(self):
        return self.order("who")

    def install(self):
        self.order("install")

    def backup(self):
        self.order("backup")

    def stock(self, firmware, with_b, letters, voices):
        for name, b in (("stock.BF", firmware), ("stock-b.BF", with_b), ("letters.bin", letters), ("voices.bin", voices)):
            (self.folder / name).write_bytes(b)
        self.order("stock")

    def copy_factory(self):
        self.order("copy")


beowulf.Loader = Loader  # the tests ask for it there

# What the page doesn't do: saying what's on a radio, channels from a file, putting copies back, pictures. And what's about the radio rather than the loader. What helps when the cable comes out at the computer the page shows with a picture (test_page.mjs).
NOT = ("the_cable_at_the_computer", "what_is_on_it", "channels_", "a_picture", "beside", "put_back", "chirp", "through_a_real_port", "words_instead", "what_the_radio_takes")
globals().update({k: v for k, v in vars(theirs).items() if k.startswith("test_") and not k[5:].startswith(NOT)})


def test_same_copies_as_the_program():
    """What the page keeps of a radio is what beowulf.py keeps, under the same names."""
    kept = []
    for loader in (Python, Loader):
        t = Table(says=[])
        loader(t.body, t.owner, t.files, t.backups).backup()
        nothing_changed(t)
        kept.append({str(f.relative_to(t.backups)): f.read_bytes() for f in t.copies("*")})
    same(list(kept[1]), list(kept[0]), "names")
    same(kept[1] == kept[0], True, "contents")


def test_damaged_files():
    """Nothing is sent to a radio if a file of the page isn't what it should be."""
    good = beowulf.Files()
    for what, hurt in (("image", lambda b: b[:8] + b.replace(b"BEOWULF", b"BEOWOLF")[8:]), ("image", lambda b: b"\0" * 8 + b[8:]), ("image", lambda b: b[:0x8001] + bytes([b[0x8001] ^ 1]) + b[0x8002:]),
                       ("lists", lambda b: b[:9_999] + bytes([b[9_999] ^ 1]) + b[10_000:]),
                       ("words", lambda b: b"X" + b[1:]), ("words", lambda b: b[:30_000] + bytes([b[30_000] ^ 1]) + b[30_001:]), ("languages", lambda b: b[:5_000] + bytes([b[5_000] ^ 1]) + b[5_001:]),
                       ("exams", lambda b: b[:150_000] + bytes([b[150_000] ^ 1]) + b[150_001:]), ("exams", lambda b: b[:-4096])):
        class Hurt(theirs.Few):
            pass
        plain = getattr(theirs.Few if what in ("lists", "languages") else beowulf.Files, what)
        setattr(Hurt, what, lambda self, plain=plain, hurt=hurt: hurt(plain(self)))
        t = Table(files=Hurt())
        sent = t.body.sent
        assert "damaged" in t.trouble(t.loader.install), what
        same(t.body.sent, sent, "bytes sent to the radio")
    assert good


if __name__ == "__main__":
    testrun.main(globals(), __file__, ("the_whole", "a_bad", "real_factory", "from_kestrel", "power", "cable", "another", "from_the_shop"))
