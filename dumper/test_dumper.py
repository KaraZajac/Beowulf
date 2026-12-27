#!/usr/bin/env python3
"""Runs the flash dumpers from start to finish on a simulated UV-5RM. No radio, no serial port.

  python3 test_dumper.py CASE dumper.BF        (each case takes 5 to 30 seconds)

The simulated radio (at32emu.py) runs the real code of the published bootloader, with a published
factory firmware as the stand-in for the unknown one. The PC tools are the real files, run as they
are; they get a stand-in for pyserial and the radio's clock, so they talk to the simulation.

Needs the Python package unicorn and the clones in ../reference.
"""
import atexit
import contextlib
import hashlib
import io
import os
import runpy
import shutil
import struct
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
PROJECT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import at32emu as emu  # noqa: E402

RE = PROJECT + "/reference/Baofeng-UV-5RM-5RH-RE"
KESTREL = PROJECT + "/reference/UV-5RM-Kestrel"
FLASH_BF, CAPTURE = KESTREL + "/tools/flash_bf.py", PROJECT + "/dumper/capture.py"
TWO_PART_FLASH = PROJECT + "/reference/UV-5RM-Radio-Mod/UV-5RM Custom Firmware/firmware-source/tools/flash.py"
# The published bootloader, or that of a real radio: BOOTLOADER=../backup/radio1/bootloader.bin python3 test_dumper.py ...
BOOTLOADER = open(os.environ.get("BOOTLOADER") or RE + "/reverse_engineering/dumped_btldr.bin", "rb").read()[:0x1000]
PROTECTED, OPEN = b"\x00\xFF" + b"\xFF" * 510, b"\xA5\x5A" + b"\xFF" * 510

failed = []
atexit.register(shutil.rmtree, tempfile.gettempdir() + f"/beowulf-dumper-{os.getpid()}", True)
os.makedirs(tempfile.gettempdir() + f"/beowulf-dumper-{os.getpid()}", exist_ok=True)
tempfile.tempdir = tempfile.gettempdir() + f"/beowulf-dumper-{os.getpid()}"     # everything here goes when it's over


def check(what, ok):
    print(("  ok    " if ok else "  FAIL  ") + what, flush=True)
    if not ok:
        failed.append(what)


# ---- factory files
def crypt(data):
    """The .BF scrambling; the same operation both ways."""
    n, out = -(-len(data) // 1024), bytearray()
    for i in range(n):
        block = data[i * 1024:(i + 1) * 1024]
        if 2 <= i < n - 2 and i % 3:
            key = b"KDHT" if i % 3 == 1 else b"RBGI"
            block = bytes(b if b in (0, 255, key[j % 4], key[j % 4] ^ 255) else b ^ key[j % 4]
                          for j, b in enumerate(block))
        out += block
    return bytes(out)


def unpack_bf(path):
    raw = open(path, "rb").read()
    _, n1, n2 = struct.unpack_from(">BLL", raw)
    return crypt(raw[16:16 + n1]), crypt(raw[16 + n1:16 + n1 + n2])


# ---- the radio, with the accidents a test can ask for
class PowerCut(BaseException):
    pass


class Radio(emu.Chip):
    switch_on_at = None         # stay off until this time
    cut_after = None            # lose power after this many programmed words
    erases_everything = False   # a bootloader that wipes the whole application first
    hasty = False               # it restarts before its last answer is out
    fast_clock = False          # it leaves the internal clock at 48 MHz instead of 8

    def tick(self, instructions=3000):
        if self.switch_on_at is not None:
            if self.ms < self.switch_on_at:
                self.ms += 1
                return
            self.switch_on_at = None
            self.power_cycle()
        before = self.resets
        super().tick(instructions)
        if self.resets != before and self.hasty and self.log:
            self.from_radio.clear()
        if self.fast_clock and 0x08001000 <= self.pc < 0x08001400 and 0x40021054 not in self.reg:
            # Its last instruction, so to speak. The program begins again with that.
            self.reg.update({0x40021054: 1 << 9 | 0xD, 0x40021030: 1 << 25})
            self.pc = struct.unpack_from("<I", self.flash, 0x1004)[0] & ~1
            self.from_radio.clear()
        if self.cut_after is not None and len(self.programmed) >= self.cut_after:
            self.cut_after = None
            raise PowerCut

    def _erase(self, addr):
        super()._erase(addr)
        if self.erases_everything and 0x08001000 <= addr < 0x08010000:
            self.flash[0x1000:] = b"\xFF" * 0xF000
            self.uc.mem_write(0x08001000, b"\xFF" * 0xF000)
            self.uc.mem_write(0x1000, b"\xFF" * 0xF000)

    def flash_mode(self):
        self.power_cycle([emu.SIDE1, emu.SIDE2])
        self.run(120)
        self.keys.clear()


def run_tool(radio, path, *args, instructions=3000):
    """Run a PC tool as its own main program. Returns (exit code, everything it printed)."""
    serial = emu.fake_serial(radio, instructions)
    serial.EIGHTBITS, serial.PARITY_NONE, serial.STOPBITS_ONE = 8, "N", 1
    argv, clock, sleep = sys.argv, time.monotonic, time.sleep
    out, code = io.StringIO(), 0
    sys.argv, sys.modules["serial"] = [path, *args], serial
    time.monotonic, time.sleep = (lambda: radio.ms / 1000), (lambda s: radio.run(s * 1000))
    try:
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            runpy.run_path(path, run_name="__main__")
    except SystemExit as stop:
        code = stop.code or 0
    finally:
        sys.argv, time.monotonic, time.sleep = argv, clock, sleep
        del sys.modules["serial"]
    return code, out.getvalue().replace("\r", "\n")


def last_line(text):
    return [line for line in text.splitlines() if line.strip()][-1].strip()


# ---- the steps
def flash_dumper(radio, bf):
    sha = hashlib.sha256(open(bf, "rb").read()).hexdigest()[:16]
    return run_tool(radio, FLASH_BF, bf, "PORT", sha)


def capture(radio, out=None):
    out = out or tempfile.mkdtemp()
    t0 = radio.ms
    code, text = run_tool(radio, CAPTURE, "PORT", out + "/dump", instructions=60_000)
    got = {n: open(f"{out}/dump/{n}", "rb").read() for n in
           (os.listdir(out + "/dump") if os.path.isdir(out + "/dump") else [])}
    return code, text, got, (radio.ms - t0) / 1000


def changed_sectors(before, after):
    return [hex(0x08000000 + i) for i in range(0, 0x10000, 1024) if before[i:i + 1024] != after[i:i + 1024]]


def full_run(name, usd, bf):
    path = f"{RE}/factory_firmware/{name}.BF"
    app, data = unpack_bf(path)
    print(f"{name}, read protection {'on' if usd is PROTECTED else 'off'}: {len(app)} + {len(data)} bytes")
    radio = Radio(BOOTLOADER, app, data, usd)
    flash0, info0 = bytes(radio.flash), bytes(radio.info)

    print(" 1. flash the dumper")
    radio.flash_mode()
    code, text = flash_dumper(radio, bf)
    check(f"flash_bf.py: {last_line(text)}", code == 0 and "FLASH COMPLETE" in text)
    check(f"changed sectors: {changed_sectors(flash0, radio.flash)}", changed_sectors(flash0, radio.flash) == ["0x8001000"])
    check(f"everything erased or refused: {radio.log}", radio.log == [("erase 1 KB", 0x08001000)])
    check("factory data block and option bytes untouched", bytes(radio.info) == info0)

    print(" 2. it restarts by itself; capture")
    radio.run(400)
    check(f"the dumper is running ({radio.pc:#x}), serial port: {radio.uart_ok(True) or 'set up right'}",
          0x08001000 <= radio.pc < 0x08001400 and radio.uart_ok(True) is None)
    code, text, got, seconds = capture(radio)
    check(f"capture.py exit code {code} after {seconds:.0f} s", code == 0)
    check("flash_full.bin is the chip's flash, all 64 KB", got.get("flash_full.bin") == bytes(radio.flash))
    check("factory firmware after the first 1 KB is exact", got.get("flash_full.bin", b"")[0x1400:0x1000 + len(app)] == app[1024:])
    check("data block is exact", got.get("datablock.bin") == bytes(radio.info[0x400:0x1400]) and got["datablock.bin"][:len(data)] == data)
    check("option bytes and chip ID are exact", got.get("options.bin") == usd and got.get("chipinfo.bin") == bytes(radio.info[0x17E0:0x17F4]))
    check("the dumper changed nothing", len(radio.log) == 1 and radio.dropped == 0)

    print(" 3. afterwards")
    radio.flash_mode()
    kestrel = KESTREL + "/release/firmware.BF"
    code, text = run_tool(radio, FLASH_BF, kestrel, "PORT", "43be980013fa0608")
    image, _ = unpack_bf(kestrel)
    check("flash mode still works, and Kestrel goes on correctly", code == 0 and bytes(radio.flash[0x1000:0x1000 + len(image)]) == image)
    radio.flash_mode()
    code, text = run_tool(radio, TWO_PART_FLASH, path, "PORT")
    check(f"a complete factory file puts the radio back to stock, both parts ({last_line(text)})",
          code == 0 and bytes(radio.flash[0x1000:0x1000 + len(app)]) == app and bytes(radio.info[0x400:0x400 + len(data)]) == data)
    check("the bootloader never changed", bytes(radio.flash[:0x1000]) == BOOTLOADER)


def join(*args):
    """join.py doesn't talk to a radio, so it simply runs."""
    r = subprocess.run([sys.executable, HERE + "/join.py", *args], capture_output=True, text=True)
    return r.returncode, (r.stdout + r.stderr).strip()


def dump_first(app, data, usd, bf):
    radio = Radio(BOOTLOADER, app, data, usd)
    radio.flash_mode()
    flash_dumper(radio, bf)
    radio.run(400)
    folder = tempfile.mkdtemp()
    return radio, folder + "/dump", capture(radio, folder)[0]


def dump_second(app, data, usd, bf, radio=None):
    radio = radio or Radio(BOOTLOADER, app, data, usd, uid=bytes(range(21, 33)))
    flash0 = bytes(radio.flash)
    radio.flash_mode()
    code, text = run_tool(radio, TWO_PART_FLASH, os.path.dirname(os.path.abspath(bf)) + "/dumper2.BF", "PORT")
    check(f"second radio: dumper2.BF goes on ({last_line(text)})", code == 0)
    check(f"second radio: erased {radio.log}", radio.log == [("erase 4 KB data area", emu.EXT)])
    check("second radio: all 64 KB of firmware and bootloader untouched", bytes(radio.flash) == flash0)
    radio.watch_data_block()
    radio.run(400)
    where = radio.data_block_entry
    check(f"second radio: the factory firmware starts and calls {where and hex(where[0])}, so the dumper runs ({radio.pc:#x})",
          where is not None and 0x1FFFF200 <= radio.pc < 0x1FFFF400 and radio.uart_ok(True) is None)
    check("second radio: the knob can switch it off, the speaker is off",
          not radio.reg.get(0x48001414, 0) & 1 << 6 and radio.reg.get(0x48000428, 0) == 1 << 7)
    folder = tempfile.mkdtemp()
    return radio, folder + "/dump", capture(radio, folder)[0]


def two_radios(name, usd, bf):
    path = f"{RE}/factory_firmware/{name}.BF"
    app, data = unpack_bf(path)
    print(f"two radios with {name}, read protection {'on' if usd is PROTECTED else 'off'}")
    original = Radio(BOOTLOADER, app, data, usd)
    flash0, info0 = bytes(original.flash), bytes(original.info)
    original.power_cycle()
    original.watch_data_block()
    original.run(400)
    a, dump_a, code_a = dump_first(app, data, usd, bf)
    b, dump_b, code_b = dump_second(app, data, usd, bf)
    check(f"both dumps complete (exit codes {code_a}, {code_b})", code_a == code_b == 0)
    check("neither dump has everything by itself", open(dump_a + "/flash_full.bin", "rb").read() != flash0
          and open(dump_b + "/datablock.bin", "rb").read() != info0[0x400:0x1400])
    joined = tempfile.mkdtemp() + "/factory.BF"
    code, text = join(dump_a, dump_b, joined)
    check("join.py: " + " | ".join(text.splitlines()[:2]), code == 0)
    got_app, got_data = unpack_bf(joined)
    check("the joined file has the complete original firmware and data block, exact",
          got_app[:len(app)] == app and not got_app[len(app):].strip(b"\xFF") and got_data[:len(data)] == data and not got_data[len(data):].strip(b"\xFF"))
    a.flash_mode()
    code, _ = run_tool(a, FLASH_BF, KESTREL + "/release/firmware.BF", "PORT", "43be980013fa0608")
    check("the first radio gets another firmware meanwhile, up to the last block", code == 0 and a.flash[0xFC00:].strip(b"\xFF") != b"")
    for radio, which in ((a, "first"), (b, "second")):
        radio.flash_mode()
        code, text = run_tool(radio, TWO_PART_FLASH, joined, "PORT")
        numberless = lambda info: info[:0x17E8] + info[0x17F4:]       # every chip has its own number
        same = bytes(radio.flash) == flash0 and numberless(bytes(radio.info)) == numberless(info0)
        radio.power_cycle()
        radio.watch_data_block()
        radio.run(400)
        check(f"{which} radio is back to stock: every byte as before, and it starts the same way",
              code == 0 and same and radio.data_block_entry and radio.data_block_entry[::2] == original.data_block_entry[::2])


def join_refuses(bf):
    old, new = (unpack_bf(f"{RE}/factory_firmware/NRF_FD6818/{n}.BF") for n in ("5RH_NRF_V0.13_231121", "5RH_NRF_Fangti_V0.14_231124"))
    _, dump_a, _ = dump_first(*old, PROTECTED, bf)
    _, dump_b, _ = dump_second(*new, PROTECTED, bf)
    out = tempfile.mkdtemp() + "/x.BF"
    for args, why in (((dump_a, dump_b), "V0.13 on one radio, V0.14 on the other"), ((dump_b, dump_a), "folders swapped"), ((dump_a, dump_a), "the same dump twice")):
        code, text = join(*args, out)
        check(f"join.py refuses: {why} -> {text}", code != 0 and not os.path.exists(out))
    # The two radios look alike, and the first one is picked up again.
    again = Radio(BOOTLOADER, *old, PROTECTED)
    again.flash_mode()
    run_tool(again, TWO_PART_FLASH, os.path.dirname(os.path.abspath(bf)) + "/dumper2.BF", "PORT")
    again.run(400)
    folder = tempfile.mkdtemp()
    capture(again, folder)
    code, text = join(dump_a, folder + "/dump", out)
    check(f"join.py refuses: the first radio twice -> {text}", code != 0 and "same radio" in text and not os.path.exists(out))
    zeros = tempfile.mkdtemp() + "/dump"
    shutil.copytree(dump_a, zeros)
    open(zeros + "/datablock.bin", "wb").write(bytes(4096))
    _, dump_c, _ = dump_second(*old, PROTECTED, bf)
    code, text = join(zeros, dump_c, out)
    check(f"join.py refuses: a data block of zeros -> {text}", code != 0 and not os.path.exists(out))
    for one, why in ((dump_a, "only the first radio's dump"), (dump_b, "only the second one's")):
        code, text = join(one, out)
        check(f"join.py refuses: {why} -> {text}", code != 0 and not os.path.exists(out))


def one_copy(bf):
    """A complete copy over the debug pins becomes a factory file, too. For each published firmware."""
    for name in ("NRF_FD6818/5RH_NRF_V0.13_231121", "NRF_FD6818/5RH_NRF_Fangti_V0.14_231124", "BK_BK4819/5RH_BK_Fangti_V0.11_231006", "BK_BK4819/5RH_BK_Fangti_V0.12_231027",
                 "BK_BK4819/5RH_BK_V0.13_231120", "BK_BK4819/5RH_BK_V0.14_231123", "L_AT1846S/5RH_AT1846S_V0.07_FangtiBlueBG_230918"):
        app, data = unpack_bf(f"{RE}/factory_firmware/{name}.BF")
        folder = tempfile.mkdtemp()
        open(folder + "/flash_full.bin", "wb").write((BOOTLOADER.ljust(0x1000, b"\xFF") + app).ljust(0x10000, b"\xFF"))
        open(folder + "/datablock.bin", "wb").write(data.ljust(0x1000, b"\xFF"))
        code, text = join(folder, folder + "/factory.BF")
        same = code == 0 and unpack_bf(folder + "/factory.BF") == (app.ljust(0xF000, b"\xFF"), data.ljust(0x1000, b"\xFF"))
        check(f"{name.split('/')[1]}: the file has all of it, exact", same)


def second_accidents(bf):
    app, data = unpack_bf(RE + "/factory_firmware/NRF_FD6818/5RH_NRF_V0.13_231121.BF")
    dumper2 = os.path.dirname(os.path.abspath(bf)) + "/dumper2.BF"
    for words in (100, 600):
        radio = Radio(BOOTLOADER, app, data, PROTECTED)
        flash0 = bytes(radio.flash)
        radio.flash_mode()
        radio.cut_after = words
        try:
            run_tool(radio, TWO_PART_FLASH, dumper2, "PORT")
            check("power was cut", False)
        except PowerCut:
            pass
        done = len(radio.programmed)
        radio.power_cycle()
        radio.run(400)
        radio.flash_mode()
        code, text = run_tool(radio, TWO_PART_FLASH, dumper2, "PORT")
        radio.run(400)
        check(f"power lost after {done} of 1024 words: the firmware is untouched, flash mode works, second try runs the dumper ({radio.pc:#x})",
              code == 0 and bytes(radio.flash) == flash0 and 0x1FFFF200 <= radio.pc < 0x1FFFF400)
    radio = Radio(BOOTLOADER, app, data, PROTECTED, ext_erase_all=False)
    flash0 = bytes(radio.flash)
    radio.flash_mode()
    code, text = run_tool(radio, TWO_PART_FLASH, dumper2, "PORT")
    check(f"if the chip erased only 1 KB of the data block at a time: the tool stops ({last_line(text)}), the firmware is untouched",
          code != 0 and bytes(radio.flash) == flash0)
    radio.flash_mode()
    code, text = run_tool(radio, FLASH_BF, KESTREL + "/release/firmware.BF", "PORT", "43be980013fa0608")
    check("and flash mode still works", code == 0)


def stand_in(usd=PROTECTED):
    app, data = unpack_bf(RE + "/factory_firmware/NRF_FD6818/5RH_NRF_V0.13_231121.BF")
    return Radio(BOOTLOADER, app, data, usd), app


def power_cut(bf, words):
    radio, app = stand_in()
    radio.flash_mode()
    radio.cut_after = words
    try:
        flash_dumper(radio, bf)
        check("power was cut", False)
    except PowerCut:
        pass
    done = len(radio.programmed)
    radio.power_cycle()
    radio.run(600)
    state = f"stops in the bootloader's fault handler at {radio.pc:#x}" if radio.faults else f"at {radio.pc:#x}"
    print(f"power lost after {done} of 256 words. Switched on again without the keys, the radio {state}")
    log = list(radio.log)
    radio.flash_mode()
    code, text = flash_dumper(radio, bf)
    check(f"flash mode still works: {last_line(text)}", code == 0 and "FLASH COMPLETE" in text)
    check(f"still only the one sector: {radio.log}", {a for _, a in radio.log} == {0x08001000} and len(log) == 1)
    radio.run(400)
    code, _, got, _ = capture(radio)
    check("and the dump is exact", code == 0 and got["flash_full.bin"][0x1400:0x1000 + len(app)] == app[1024:])


def late_start(bf):
    radio, app = stand_in()
    radio.flash_mode()
    flash_dumper(radio, bf)
    radio.switch_on_at = radio.ms + 3000
    code, _, got, seconds = capture(radio)
    check(f"capture.py started 3 s before the radio is switched on: exit code {code} after {seconds:.0f} s",
          code == 0 and got["flash_full.bin"] == bytes(radio.flash))


def lost_answer(bf):
    """The very last answer doesn't arrive. The flash tool then reports a failure that isn't one."""
    radio, app = stand_in()
    radio.hasty = True
    radio.flash_mode()
    code, text = flash_dumper(radio, bf)
    check(f"flash_bf.py is wrong about it: {last_line(text)!r}", code == 1 and "cmd 0x45" in text)
    radio.run(400)
    check(f"the dumper runs all the same ({radio.pc:#x}), and the flashlight blinks", 0x08001000 <= radio.pc < 0x08001400 and radio.uart_ok(True) is None)
    code, _, got, _ = capture(radio)
    check("the dump is exact, only one sector is gone", code == 0 and got["flash_full.bin"][0x1400:0x1000 + len(app)] == app[1024:] and radio.log == [("erase 1 KB", 0x08001000)])
    check("and the light did blink", len(radio.light) > 10)


def fast_clock(bf):
    radio, app = stand_in()
    radio.fast_clock = True
    radio.flash_mode()
    flash_dumper(radio, bf)
    radio.run(400)
    check(f"a bootloader that leaves the internal clock at 48 MHz: the port is {radio.uart_ok(True) or 'right all the same'}", radio.uart_ok(True) is None and radio.sclk()[0] == 8_000_000)
    code, _, got, _ = capture(radio)
    check("the dump is exact", code == 0 and got["flash_full.bin"][0x1400:0x1000 + len(app)] == app[1024:])


def erases_everything(bf):
    radio, app = stand_in()
    radio.erases_everything = True
    radio.flash_mode()
    code, text = flash_dumper(radio, bf)
    radio.run(400)
    code, text, got, _ = capture(radio)
    check(f"a bootloader that wipes the whole firmware is reported (exit code {code})", code == 2 and "PROBLEM: the factory area is blank" in text)
    print("        the factory firmware is gone in this case: that is the risk on an unknown bootloader")


def broken_dumper(bf):
    """Controls: the same steps with faulty dumpers. They have to fail, or the test proves nothing."""
    good = open(bf, "rb").read()
    code = bytearray(good[16:])
    at, = [i for i in range(0, len(code), 2) if code[i] == 69 and code[i + 1] & 0xF8 == 0x20]   # movs rN, #69: the baud rate divider
    code[at] = 80
    slow = tempfile.mktemp(suffix=".BF")
    open(slow, "wb").write(good[:16] + code)
    radio, _ = stand_in()
    radio.flash_mode()
    flash_dumper(radio, slow)
    radio.run(400)
    result, text, got, _ = capture(radio)
    check(f"wrong baud rate ({radio.uart_ok(True)}) is noticed: exit code {result}, {last_line(text)!r}", result != 0 and "makes sense" in text and not got)

    big = tempfile.mktemp(suffix=".BF")         # two blocks instead of one
    open(big, "wb").write(struct.pack(">BLL7x", 1, 2048, 0) + good[16:] + b"\xFF" * 1024)
    radio, app = stand_in()
    before = bytes(radio.flash)
    radio.flash_mode()
    flash_dumper(radio, big)
    check(f"a dumper of 2 blocks is seen to cost 2 sectors: {changed_sectors(before, radio.flash)}", len(changed_sectors(before, radio.flash)) == 2)


CASES = {
    "nrf13": lambda bf: full_run("NRF_FD6818/5RH_NRF_V0.13_231121", PROTECTED, bf),
    "nrf14-open": lambda bf: full_run("NRF_FD6818/5RH_NRF_Fangti_V0.14_231124", OPEN, bf),
    "bk11": lambda bf: full_run("BK_BK4819/5RH_BK_Fangti_V0.11_231006", PROTECTED, bf),
    "bk14": lambda bf: full_run("BK_BK4819/5RH_BK_V0.14_231123", PROTECTED, bf),
    "at1846s": lambda bf: full_run("L_AT1846S/5RH_AT1846S_V0.07_FangtiBlueBG_230918", PROTECTED, bf),
    "two-nrf13": lambda bf: two_radios("NRF_FD6818/5RH_NRF_V0.13_231121", PROTECTED, bf),
    "two-nrf14-open": lambda bf: two_radios("NRF_FD6818/5RH_NRF_Fangti_V0.14_231124", OPEN, bf),
    "two-bk11": lambda bf: two_radios("BK_BK4819/5RH_BK_Fangti_V0.11_231006", PROTECTED, bf),
    "two-bk12": lambda bf: two_radios("BK_BK4819/5RH_BK_Fangti_V0.12_231027", PROTECTED, bf),
    "two-bk13": lambda bf: two_radios("BK_BK4819/5RH_BK_V0.13_231120", PROTECTED, bf),
    "two-bk14": lambda bf: two_radios("BK_BK4819/5RH_BK_V0.14_231123", PROTECTED, bf),
    "two-at1846s": lambda bf: two_radios("L_AT1846S/5RH_AT1846S_V0.07_FangtiBlueBG_230918", PROTECTED, bf),
    "join-refuses": join_refuses,
    "one-copy": one_copy,
    "second-accidents": second_accidents,
    "powercut-1": lambda bf: power_cut(bf, 1),
    "powercut-60": lambda bf: power_cut(bf, 60),
    "powercut-200": lambda bf: power_cut(bf, 200),
    "late": late_start,
    "lost-answer": lost_answer,
    "fast-clock": fast_clock,
    "wiped": erases_everything,
    "controls": broken_dumper,
}

if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[1] not in CASES:
        sys.exit(__doc__ + "\nCases: " + " ".join(CASES))
    CASES[sys.argv[1]](sys.argv[2])
    print("PASSED" if not failed else f"FAILED: {len(failed)}")
    sys.exit(bool(failed))
