"""Runs tests side by side, each in a process of its own, and says how it went. A test is a function named test_...; what it returns is a note."""
import atexit
import os
import shutil
import subprocess
import sys
import tempfile
import time


def folder():
    """A new empty folder that's gone when the test is over."""
    f = tempfile.mkdtemp(prefix="beowulf-test-")
    atexit.register(shutil.rmtree, f, True)
    return f


def main(where, file, slow=()):
    """`where`: the module's globals. `slow`: the beginnings of the names of those that should start first."""
    tests = {k[5:]: v for k, v in where.items() if k.startswith("test_")}
    if len(sys.argv) == 3 and sys.argv[1] == "--one":
        print(tests[sys.argv[2]]() or "")
        sys.exit()
    names = [n for n in tests if not sys.argv[1:] or any(a in n for a in sys.argv[1:])]
    names.sort(key=lambda n: not n.startswith(slow))
    t0, bad, waiting, running = time.time(), 0, list(names), {}
    # JOBS says how many at once, for whoever has something else to do meanwhile.
    most = int(os.environ.get("JOBS") or max(2, (os.cpu_count() or 4) - 2))
    while waiting or running:
        while waiting and len(running) < most:
            n = waiting.pop(0)
            running[n] = subprocess.Popen([sys.executable, file, "--one", n], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True), time.time()
        time.sleep(0.05)
        for n in [n for n, (p, _) in running.items() if p.poll() is not None]:
            p, began = running.pop(n)
            text, good = p.communicate()[0].strip(), p.returncode == 0
            bad += not good
            print(("ok    " if good else "FAIL  ") + n.replace("_", " ") + f"  ({text + ', ' if good and text else ''}{time.time() - began:.0f} s)", flush=True)
            if not good:
                print("      " + "\n      ".join(text.splitlines()[-6:]), flush=True)
    print(f"{len(names) - bad} of {len(names)} pass, {time.time() - t0:.0f} s")
    sys.exit(bool(bad))
