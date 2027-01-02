"""What the version with a diary (./build.sh --features diary) has heard at each place where somebody asked "Where am I?".

    python3 firmware/tools/diary.py /dev/ttyUSB0 FILE     reads it from the radio on the cable. Nothing is changed there
    python3 firmware/tools/diary.py COPY FILE             or from a copy of its memory chip

FILE gets a line for each place, in the order they were tried: the seven weather channels in dBm, and the 203 steps of the FM dial in decibels above a microvolt. That says where somebody was, so it's nobody else's business.
"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "loader"))
import beowulf  # noqa: E402

AT, PAGES, SIGN = 0x15_9000, 64, b"\xD1\xA2"


def pages(source):
    """All pages of a radio on this port, or of a file."""
    if pathlib.Path(source).is_file():
        b = pathlib.Path(source).read_bytes()[AT:AT + PAGES * 256]
    else:
        radio = beowulf.Beowulf(beowulf.Port(source))
        if not radio.hello(times=10):
            sys.exit("The radio doesn't answer. Is it on, and the plug all the way in?")
        b = b"".join(radio.read(at, 1024) for at in range(AT, AT + PAGES * 256, 1024))
    return [b[i:i + 256] for i in range(0, len(b), 256) if b[i:i + 2] == SIGN]


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    found = pages(sys.argv[1])
    lines = [" ".join(str(v - 200) for v in p[2:9]) + "  " + " ".join(map(str, p[9:212])) for p in found]
    pathlib.Path(sys.argv[2]).write_text("\n".join(lines) + "\n" * bool(lines))
    print(f"{len(found)} places; {sum(255 in p[9:212] for p in found)} of them were broken off")


if __name__ == "__main__":
    main()
