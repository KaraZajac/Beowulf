#!/usr/bin/env python3
"""The finished page in real browsers, and at their serial port the loader's simulated radio, in real time: the real bootloader's code, the real firmware file,
and for the way back Baofeng's own firmware, which the page gets from GitHub by itself: V0.22, or V0.07 with --with-b.

  python3 test_whole.py [--page FILE_OR_ADDRESS] [--old FOLDER] [--memory FILE] [--pictures FOLDER] [--with-b] [firefox] [chromium]

One radio's life: it has an older Beowulf and gets this one, goes back to Baofeng's firmware, and gets Beowulf again; and in the middle of both ways the cable comes out. At the very beginning somebody
connects it first and turns it on then. That takes ten minutes, in both browsers at the same time. Without --page it's the page of this folder, built for the test. --old is a released version, unpacked; --memory the copy of a real radio's memory chip.

The page is the one that everybody gets, to the last letter. Only its rules on what it may load let in this test, too, which puts two scripts into it: a serial port with the
radio behind it, and somebody who presses what has to be pressed. It needs what the loader's tests need, the internet for Baofeng's files, and nothing here talks to a real radio.
"""
import argparse
import base64
import hashlib
import http.server
import json
import pathlib
import queue
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request
import zipfile
import zlib

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "loader"))
import beowulf  # noqa: E402
import simulated  # noqa: E402
import stock  # noqa: E402
from beowulf import APPS, EXAMS, LANGUAGES, LISTS, SAFETY, WORDS  # noqa: E402
from simulated import Body, at32emu, without_list  # noqa: E402

OURS = 0x14_C000  # from here on Beowulf keeps what the owner set
LEARNED = slice(0x1A_5000, 0x1A_7000)  # how far one has got: in Morse, and with the questions of the Technician exam
W, H = 160, 128

CABLE = """{
  const say = (what, body) => fetch("/table/" + what, {method: "POST", body});
  /** What the browser gives a page for a cable, with the simulated radio behind it. */
  class Port {
    readable = null; writable = null; connected = true;
    getInfo() { return {usbVendorId: 0x1A86, usbProductId: 0x7523}; }
    async open() {
      const answer = await fetch("/table/listen");
      if (!answer.ok) throw new DOMException("Failed to open serial port.", "NetworkError");
      const reader = answer.body.getReader(), lost = () => new DOMException("The device has been lost.", "NetworkError");
      // Firefox only hands over an answer once its first byte is there, and the radio doesn't speak until it's asked. So the first one is none of the radio's.
      let rest = (await reader.read()).value.subarray(1);
      this.readable = new ReadableStream({
        pull: async c => {
          if (rest.length) { c.enqueue(rest); rest = rest.subarray(rest.length); return; }
          const {value, done} = await reader.read().catch(() => ({done: true}));
          if (!done) return c.enqueue(value);
          this.readable = null;
          this.connected = false;
          c.error(lost());
        },
        cancel: () => reader.cancel(),
      }, {highWaterMark: 0});
      this.writable = new WritableStream({write: async b => { if (!(await say("say", b)).ok) throw lost(); }});
    }
    async close() { this.readable = this.writable = null; await say("hang-up"); }
  }
  let port = new Port();
  Object.defineProperty(navigator, "serial", {configurable: true, value: {
    requestPort: async () => port, getPorts: async () => port.connected ? [port] : [port = new Port()], addEventListener() {}}});
}"""

SOMEBODY = """
const ask = async (what, body) => (await fetch("/table/" + what, {method: "POST", body: body === undefined ? null : JSON.stringify(body)})).json();
const until = async (what, seconds = 30) => {
  for (const end = performance.now() + seconds * 1000; performance.now() < end; await new Promise(r => setTimeout(r, 50))) {
    const e = [...document.querySelectorAll(what)].find(e => e.checkVisibility());
    if (e) return e;
    const note = document.querySelector(".now [role=alert]");
    if (note && !what.includes("alert")) throw new Error(`never came: ${what}, but: ${note.innerText}`);
  }
  throw new Error("never came: " + what);
};
const press = async (what, seconds) => { const e = await until(what, seconds); if (e.disabled) throw new Error("can't be pressed: " + what); e.click(); };
// In the middle of this step the cable comes out. The page says what helps, and somebody does it.
const pull = async (step, seconds) => {
  while (!(parseInt((await until(`#${step} [data-part=percent]`, seconds)).textContent) >= 40)) await new Promise(r => setTimeout(r, 20));
  await ask("hands/unplug");
  await ask("check/cut", {step, says: (await until(`#${step} [role=alert]`)).innerText});
  await ask("hands/plug");
  await ask("hands/both");
};
const errors = [];
addEventListener("error", e => errors.push(e.message));
addEventListener("unhandledrejection", e => errors.push(String(e.reason)));
document.addEventListener("securitypolicyviolation", e => errors.push(`forbidden: ${e.violatedDirective} ${e.blockedURI}`));
// Whoever looks at the page has to see that something is going on. The longest time that nothing moved, and where: not while the page waits for somebody, or shows a bar that moves by itself.
let still = {ms: 0, where: ""}, seen = "", since = performance.now();
setInterval(() => {
  const now = document.querySelector("li.now"), looks = now.innerText + (now.querySelector("[role=progressbar] i")?.style.width ?? "");
  if (looks !== seen || now.querySelector("button, input, .bar.waits")) { seen = looks; since = performance.now(); }
  const ms = performance.now() - since;
  if (ms > still.ms) still = {ms, where: now.innerText.replace(/\\s+/g, " ")};
}, 100);
let began = performance.now();
const took = () => { const s = (performance.now() - began) / 1000; began = performance.now(); return s; };
try {
  // From the older one to this one: nothing to answer and no buttons. The radio is still off when the page begins to look for it.
  took();
  await ask("hands/late");
  await press("#connect [data-do=connect]");
  await until("#ready .save, #firmware .bar.waits", 600);
  if (document.querySelector("#firmware .bar.waits")) {
    // The computer was too busy to catch the radio right after its start. Then the page asks for the buttons, which always works.
    await ask("hands/both");
    await ask("check/buttons", {});
    await until("#ready .save", 600);
  }
  await ask("check/updated", {took: took()});

  // Back to Baofeng's, with the files from GitHub. While its firmware is written, the cable comes out.
  await press("#ways a[href='#back']");
  await press("#files [data-do=get]");
  await press("#plug-in [data-do=connect]", 120);
  await press("#letters [data-do=replace]");
  await pull("stock", 600);
  took();
  await press("#stock [data-do=again]");
  await until("#home .save", 600);
  await ask("check/back", {took: took()});

  // And Beowulf once more. The copy, the first line on the screen, both small buttons; and while the firmware is written, the cable comes out.
  await press("#home .save");
  took();
  await press("#connect [data-do=connect]");
  (await until("#check input", 120)).value = "5rhnrfWITH_B";
  await press("#check .go");
  await press("#firmware .save");
  await press("#firmware [data-do=replace]");
  await until("#firmware .bar.waits");
  await ask("hands/both");
  await pull("firmware", 60);
  took();
  await press("#firmware [data-do=again]");
  await until("#ready .save", 600);
  await ask("check/again", {took: took()});
  await press("#ready .save");
  await new Promise(r => setTimeout(r, 1500));
} catch (e) { errors.push(e.message); }
await ask("over", {errors, still, browser: navigator.userAgent});
"""


def wanted(page):
    """The page itself: a file, an address, or the one of this folder."""
    if not page:
        with tempfile.TemporaryDirectory() as folder:
            out = pathlib.Path(folder) / "index.html"
            subprocess.run([sys.executable, str(HERE / "build.py"), "--out", str(out)], check=True, stdout=subprocess.DEVNULL)
            return out.read_text()
    if page.startswith("https://"):
        with urllib.request.urlopen(urllib.request.Request(page, headers={"User-Agent": "curl"}), timeout=60) as r:
            return r.read().decode()
    return pathlib.Path(page).read_text()


def with_us(page, with_b):
    """The page with this test's two scripts in it, and its rules let in those two and this computer, and nothing else."""
    somebody = SOMEBODY.replace("5rhnrfWITH_B", "5rhnrf b" if with_b else "5rhnrf")
    one = lambda s: f"'sha256-{base64.b64encode(hashlib.sha256(s.encode()).digest()).decode()}'"  # noqa: E731
    for old, new in (("connect-src ", "connect-src 'self' "), ("script-src ", f"script-src {one(CABLE)} {one(somebody)} "), ('<script type="module">', f'<script>{CABLE}</script><script type="module">'),
                     ("</body>", f'<script type="module">{somebody}</script></body>')):
        assert page.count(old) == 1, f"{old} is in the page {page.count(old)} times"
        page = page.replace(old, new)
    return page


class Table(threading.Thread):
    """The radio on its table. It goes by this computer's clock, and nobody but this thread touches it."""

    def __init__(self, body):
        super().__init__(daemon=True)
        self.body, self.orders, self.listener, self.late, self.over = body, queue.SimpleQueue(), None, 0.0, False

    def run(self):
        began = time.monotonic() - self.body.ms / 1_000
        while not self.over:
            while not self.orders.empty():
                order, answer = self.orders.get()
                try:
                    answer.put((order(), None))
                except Exception as e:  # whoever asked wants to know
                    answer.put((None, e))
            behind = (time.monotonic() - began) * 1_000 - self.body.ms
            if behind < 0.3:
                time.sleep(0.0003)
                continue
            if behind > 100:  # This computer has too much to do. Then the radio takes longer, but it never hurries.
                self.late += behind
                began += behind / 1_000
                continue
            self.body.run(min(behind, 2.0))
            if self.body.out:
                if self.listener:
                    self.listener.put(bytes(self.body.out))
                self.body.out.clear()

    def do(self, order):
        answer = queue.SimpleQueue()
        self.orders.put((order, answer))
        done, wrong = answer.get()
        if wrong:
            raise wrong
        return done


class Life:
    """The radio, what it had at first, and what has to be true after each step."""

    def __init__(self, page, old=None, memory=None, pictures=None, name="", with_b=False):
        self.page, self.name, self.pictures, self.bad, self.done = with_us(page, with_b), name, pictures, 0, threading.Event()
        parts = {k: zlib.decompress(base64.b64decode(re.search(f'<script type="text/plain" id="{k}">(.*?)</script>', page, re.S)[1]), -15) for k in ("program", "pack", "safety", "words", "languages", "exams", "apps")}
        self.version = json.loads(re.search(r'<script type="application/json" id="about">(.*?)</script>', page, re.S)[1])["version"]
        self.program = parts["program"].ljust(-(-len(parts["program"]) // 1024) * 1024, b"\0")
        self.packs = ((LISTS, parts["pack"]), (SAFETY, parts["safety"]), (WORDS, parts["words"]), (LANGUAGES, parts["languages"]), (EXAMS, parts["exams"]), (APPS, parts["apps"]))
        keep = pathlib.Path.home() / "beowulf-backup"
        self.temp = pathlib.Path(tempfile.mkdtemp(prefix="beowulf-whole-"))
        firmware, other, letters, voices = beowulf.Files().stock(keep if keep.exists() else self.temp, lambda _: None)
        # The board with a B has another radio chip, and gets another firmware.
        self.with_b, self.theirs = with_b, "V0.07" if with_b else "V0.22"
        self.baofengs = self.temp / f"{self.theirs}.BF"
        self.baofengs.write_bytes(other if with_b else firmware)
        nor = bytearray(memory.read_bytes() if memory else simulated.factory_chip())
        if not memory:
            nor[LISTS:OURS] = letters.ljust(SAFETY - LISTS, b"\xff") + voices
        self.shop = bytes(nor)
        if old:
            older = (old / "beowulf.bin").read_bytes().ljust(61_440, b"\0")
            for name_, at in (("us.pack", LISTS), ("safety.pack", SAFETY), ("words.pack", None), ("languages.pack", LANGUAGES)):
                if (old / name_).exists():
                    b = (old / name_).read_bytes()
                    at = SAFETY - len(b) if at is None else at
                    nor[at:at + len(b)] = b
        else:
            now = self.version.encode()
            assert self.program.count(now) == 1 and len(now) == 5
            older = self.program.replace(now, b"0.0.9")
            for at, b in self.packs[:3]:
                nor[at:at + len(b)] = b
        self.set = settings(nor)
        # Somebody has learned with it: some letters, and with the sum of the questions in front the first hundred of them, as 0.4.0 writes it down.
        nor[LEARNED] = (bytes(range(1, 200)).ljust(4096, b"\xff") + b"\xbd\xb2" + bytes(12) + b"\xf0").ljust(8192, b"\xff")
        self.learned = bytes(nor[LEARNED])
        # The simulated radio knows its factory firmware by its first bytes: here it's the real one.
        self.body = Body(older, nor=bytes(nor))
        self.body.factory, self.data = stock.unpacked(self.baofengs)
        self.body.image, self.body.old = self.program, older
        if with_b:
            self.body.around["chip"] = 0x4829
        self.body.turn_on()
        self.body.run(2_000)
        self.first = bytes(self.body.chip.flash[:0x1000])
        self.table = Table(self.body)

    def say(self, what, ok, more=""):
        print(f"{'ok   ' if ok else 'FAIL '} {self.name}: {what}" + (f"  ({more})" if more else ""), flush=True)
        self.bad += not ok

    def picture(self, name):
        r = getattr(self.body.state, "r", None)
        if self.pictures and r:
            draw(r.snap(), self.pictures / f"{self.name}-{name}.png")

    def check(self, what, told):
        """In the radio's own thread, so nothing moves meanwhile."""
        b = self.body
        nor, flash, time_ = bytes(b.nor), bytes(b.chip.flash), f"{told['took'] / 60:.1f} minutes" if "took" in told else ""
        if what == "buttons":
            return print(f"      {self.name}: the radio had to be turned on with both buttons, because this computer was too busy", flush=True)
        if what == "cut":
            whose = {"stock": "Baofeng's", "firmware": "our"}[told["step"]]
            self.say(f"the cable comes out while {whose} firmware is written: no whole one is on it", isinstance(b.state, simulated.Boot))
            return self.say("the page says what helps", "both small buttons" in told["says"].lower(), told["says"].split("\n")[0])
        if what == "back":
            self.say("and then the way back goes on: Baofeng's " + self.theirs + " is on it, to the last byte", isinstance(b.state, simulated.Factory) and flash[0x1000:].startswith(b.factory), time_)
            at = at32emu.EXT - at32emu.INFO
            self.say("and its block of data", bytes(b.chip.info)[at:at + 0x1000] == self.data.ljust(0x1000, b"\xff"))
            self.say("channels, settings, calibration, letters and voices are as they came from the shop", without_list(nor)[:OURS] == without_list(self.shop)[:OURS])
            self.after = nor
        else:
            name = {"updated": "the update", "again": "Beowulf once more, after the cable"}[what]
            self.say(f"{name}: Beowulf {self.version} runs", isinstance(b.state, simulated.Beowulf) and flash[0x1000:0x1000 + len(self.program)] == self.program, time_)
            self.say("its lists, letters, languages and license questions are on it", all(nor[at:at + len(x)] == x for at, x in self.packs))
            self.say("what the owner had set and learned is still there", nor[OURS:OURS + 128] == self.set and nor[LEARNED] == self.learned)
            self.say("channels, settings and calibration are as they came from the shop", without_list(nor)[:LISTS] == without_list(self.shop)[:LISTS])
            self.picture(what)
        self.say("nobody has touched the bootloader", flash[:0x1000] == self.first)

    def hands(self, what):
        b = self.body
        if what == "both":
            b.turn_off()
            b.turn_on(buttons=True)
        elif what == "late":
            b.turn_off()
            b.later(2.0, b.turn_on)
        elif what == "unplug":
            b.unplugged = True
            if self.table.listener:
                self.table.listener.put(None)
        elif what == "plug":
            b.unplugged = False
            b.clear()

    def ends(self, told):
        self.say("no complaints from the browser", not told["errors"], "; ".join(told["errors"]))
        self.say("something always moves on the page", told["still"]["ms"] < 5_000, f"at most {told['still']['ms'] / 1000:.1f} s without: {told['still']['where'][:140]}")
        # The copies it saved: whole, and what's in them was on the radio.
        saved = sorted((self.temp / "saved").glob("beowulf-copy-*.zip"), key=lambda p: p.stat().st_mtime)
        inside = [n for p in saved for n in zipfile.ZipFile(p).namelist() if not zipfile.ZipFile(p).testzip()]
        copies = [zipfile.ZipFile(p).read(n) for p in saved for n in zipfile.ZipFile(p).namelist() if n.startswith("factory-") and n.endswith(".bin")]
        self.say("the copies are saved as files, and they're right", len(saved) == 2 and any("memory-chip" in n for n in inside) and copies
                 and all(beowulf.unveiled(c[:0xE000]) == self.shop[:0xE000] and c[0xF000:0x1_0000] == self.shop[0xF000:0x1_0000] for c in copies), f"{len(saved)} files, {len(inside)} copies in them")
        print(f"      {self.name}: {told['browser'].split(' ')[-1]}, and this computer was late by {self.table.late / 1000:.1f} s in all", flush=True)
        self.done.set()


def settings(nor):
    """An owner who has set up everything: both licenses, two places, codes on channels. The radio's own tests make the record."""
    sys.path.insert(0, str(HERE.parent / "firmware/emu"))
    from test_firmware import remember
    remember(nor, 7, lang=1, group=1, at=(5, 1), codes={5: 12, 7: 3}, zips=(98101, 98040), storm=1, power=(1, 2), squelch=4, loud=1 << 8)
    return bytes(nor[OURS:OURS + 128])


def draw(dots, to):
    from PIL import Image
    im = Image.new("RGB", (W, H))
    im.putdata([((v >> 11) * 255 // 31, (v >> 5 & 63) * 255 // 63, (v & 31) * 255 // 31) for v in dots])
    im.resize((3 * W, 3 * H), 0).save(to)


def server(life):
    class Handler(http.server.BaseHTTPRequestHandler):
        protocol_version, disable_nagle_algorithm = "HTTP/1.1", True

        def log_message(self, *_):
            pass

        def answer(self, body=b"{}", kind="application/json", status=200):
            self.send_response(status)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            if self.path == "/":
                return self.answer(life.page.encode(), "text/html; charset=utf-8")
            if self.path != "/table/listen" or life.body.unplugged:
                return self.answer(status=404)
            # The radio's side of the cable: everything it says, as soon as it says it.
            mine = queue.SimpleQueue()
            life.table.do(lambda: setattr(life.table, "listener", mine))
            self.send_response(200)
            for k, v in (("Content-Type", "application/octet-stream"), ("X-Content-Type-Options", "nosniff"), ("Transfer-Encoding", "chunked")):
                self.send_header(k, v)
            self.end_headers()
            try:
                self.wfile.write(b"1\r\n\0\r\n")
                while (b := mine.get()) is not None:
                    self.wfile.write(b"%x\r\n%s\r\n" % (len(b), b))
                self.wfile.write(b"0\r\n\r\n")
            except OSError:
                pass
            self.close_connection = True

        def do_POST(self):
            data, (what, _, which) = self.rfile.read(int(self.headers.get("Content-Length") or 0)), self.path.removeprefix("/table/").partition("/")
            try:
                if what == "say":
                    life.table.do(lambda: life.body.write(data))
                elif what == "hang-up":
                    if life.table.listener:
                        life.table.listener.put(None)
                    life.table.listener = None
                elif what == "hands":
                    life.table.do(lambda: life.hands(which))
                elif what == "check":
                    # The radio has just been told to start: give it time for that.
                    time.sleep(5)
                    life.table.do(lambda: life.check(which, json.loads(data)))
                elif what == "over":
                    life.ends(json.loads(data))
            except beowulf.Gone:
                return self.answer(status=410)
            self.answer()

    class Server(http.server.ThreadingHTTPServer):
        def handle_error(self, *_):
            """A browser that's closed at the end lets go of everything at once."""
    s = Server(("127.0.0.1", 0), Handler)
    s.daemon_threads = True
    threading.Thread(target=s.serve_forever, daemon=True).start()
    return f"http://127.0.0.1:{s.server_address[1]}/"


def browse(name, temp, address):
    """This computer's Firefox, or a Chromium, without a window, with a profile of its own and a folder for what it saves."""
    profile, saved = temp / "profile", temp / "saved"
    saved.mkdir()
    if name == "firefox":
        profile.mkdir()
        (profile / "user.js").write_text("".join(f"user_pref({json.dumps(k)}, {json.dumps(v)});\n" for k, v in (
            ("browser.download.folderList", 2), ("browser.download.dir", str(saved)), ("browser.shell.checkDefaultBrowser", False), ("datareporting.policy.dataSubmissionEnabled", False))))
        command = [shutil.which("firefox") or "firefox", "--headless", "--no-remote", "--profile", str(profile), address]
    else:
        (profile / "Default").mkdir(parents=True)
        (profile / "Default/Preferences").write_text(json.dumps({"download": {"default_directory": str(saved), "prompt_for_download": False}, "profile": {"default_content_setting_values": {"automatic_downloads": 1}}}))
        there = sorted((pathlib.Path.home() / ".cache/ms-playwright").glob("chromium-*/chrome-linux*/chrome"))
        command = [shutil.which("google-chrome") or shutil.which("chromium") or str(there[-1]), "--headless=new", "--no-first-run", "--no-default-browser-check", f"--user-data-dir={profile}", address]
    return subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def baofengs_own(life):
    """And then Baofeng's own firmware itself on what's in the memory chip now, not the stand-in: does it start, and show its picture?"""
    stock.VERSIONS[life.theirs] = life.baofengs
    r = stock.Stock(life.theirs, life.after)
    r.wait(2.5)
    lit = sum(map(bool, r.lcd.fb))
    life.say(f"Baofeng's {life.theirs} starts from there and has something on its screen", lit > 1_000 and len(set(r.lcd.fb)) > 3, f"{lit} of {W * H} dots")
    if life.pictures:
        draw(r.lcd.fb, life.pictures / f"{life.name}-back.png")


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--page")
    for name in ("--old", "--memory", "--pictures"):
        a.add_argument(name, type=pathlib.Path)
    a.add_argument("--with-b", action="store_true", help="a radio that says 5RHNRF B")
    a.add_argument("browsers", nargs="*", default=["firefox", "chromium"])
    a = a.parse_args()
    if len(a.browsers) > 1:  # each with a radio and a processor of its own
        more = [x for k in ("page", "old", "memory", "pictures") if getattr(a, k) for x in ("--" + k, str(getattr(a, k)))]
        more += ["--with-b"] * a.with_b
        all_ = [subprocess.Popen([sys.executable, "-W", "ignore", __file__, *more, b]) for b in a.browsers]
        sys.exit(any([p.wait() for p in all_]))
    if a.pictures:
        a.pictures.mkdir(exist_ok=True)
    [name] = a.browsers
    life = Life(wanted(a.page), a.old, a.memory, a.pictures, name, a.with_b)
    life.table.start()
    browser = browse(name, life.temp, server(life))
    try:
        if not life.done.wait(1_800):
            life.say("it comes to an end within half an hour", False)
    finally:
        browser.terminate()
        browser.wait(20)
        life.table.over = True
        life.table.join()
    if hasattr(life, "after"):
        baofengs_own(life)
    shutil.rmtree(life.temp, ignore_errors=True)
    print(f"{life.bad} FAIL in {name}" if life.bad else f"all fine in {name}", flush=True)
    sys.exit(bool(life.bad))


if __name__ == "__main__":
    main()
