"""What every key does, as one picture.    python3 design/keys.py, with pillow"""
import pathlib
from subprocess import check_output

from PIL import Image, ImageDraw, ImageFont

HERE = pathlib.Path(__file__).resolve().parent
# The colors that have a name here: Catppuccin Mocha's.
C = dict(mantle="#181825", subtext0="#a6adc8", text="#cdd6f4")


def rgb(c):
    c = C.get(c, c).lstrip("#")
    return tuple(int(c[i:i + 2], 16) for i in (0, 2, 4))


def mix(a, b, t):
    """a with t of b in it."""
    a, b = rgb(a) if isinstance(a, str) else a, rgb(b) if isinstance(b, str) else b
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def font(family, style, size):
    f = ImageFont.truetype(check_output(["fc-match", "-f", "%{file}", f"{family}:style={style}"], text=True), size)
    try:
        f.set_variation_by_name(style)
    except Exception:
        pass
    return f


HEAD, SUB = font("Red Hat Display", "Bold", 64), font("Red Hat Text", "Regular", 32)
CAP, TAP, HOLD = font("Red Hat Display", "Bold", 44), font("Red Hat Display", "Bold", 33), font("Red Hat Text", "Regular", 28)
W, GAP = 1516, 22
COL = (W - 2 * 60 - 3 * GAP) // 4
im = Image.new("RGB", (W, 2010), rgb("mantle"))
d = ImageDraw.Draw(im)


def fits(s, f, w):
    if f.getlength(s) > w:
        raise SystemExit(f"doesn't fit: {s!r} {f.getlength(s):.0f} > {w}")


def key(x, y, w, h, cap, tap, hold, face="#2c2c33", ink="#f4f4f7", printed="", how="Hold: "):
    d.rounded_rectangle((x, y + 6, x + w, y + h + 6), 22, fill=rgb("#08080a"))
    d.rounded_rectangle((x, y, x + w, y + h), 22, fill=rgb(face))
    cx = x + 22
    if cap in ("menu", "exit", "band", "up"):
        c = {"menu": "#3ddc5b", "exit": "#ff4343", "band": "#ffffff", "up": "#f4f4f7"}[cap]
        a, b = x + 24, y + 26
        if cap == "menu":
            d.polygon([(a, b), (a + 10, b), (a + 10, b + 24), (a + 58, b + 24), (a + 58, b + 36), (a, b + 36)], fill=rgb(c))
            d.rectangle((a + 18, b, a + 58, b + 12), fill=rgb(c))
        elif cap == "exit":
            d.polygon([(a + 48, b), (a + 58, b), (a + 58, b + 36), (a, b + 36), (a, b + 24), (a + 48, b + 24)], fill=rgb(c))
            d.rectangle((a, b, a + 40, b + 12), fill=rgb(c))
        elif cap == "band":
            for p in (((a, b + 12), (a, b), (a + 18, b)), ((a + 38, b), (a + 56, b), (a + 56, b + 12)), ((a, b + 18), (a + 56, b + 18)),
                      ((a, b + 24), (a, b + 36), (a + 18, b + 36)), ((a + 38, b + 36), (a + 56, b + 36), (a + 56, b + 24))):
                d.line(p, fill=rgb(c), width=6)
        else:
            d.polygon([(a, b + 34), (a + 20, b + 2), (a + 40, b + 34)], fill=rgb(c))
            d.polygon([(a + 56, b + 2), (a + 76, b + 34), (a + 96, b + 2)], fill=rgb(c))
    else:
        d.text((cx, y + 16), cap, font=CAP, fill=rgb(ink))
        if printed:
            d.text((cx + CAP.getlength(cap) + 14, y + 30), printed, font=HOLD, fill=rgb("#6db4ff"))
    dark = face not in ("#2c2c33",)
    fits(tap, TAP, w - 40)
    d.text((cx, y + 78), tap, font=TAP, fill=rgb("#ffffff" if dark else "text"))
    if hold:
        fits(how + hold, HOLD, w - 40)
        d.text((cx, y + 122), how + hold, font=HOLD, fill=mix(face, "#ffffff", 0.78) if dark else rgb("subtext0"))


d.text((60, 40), "What the keys do", font=HEAD, fill=rgb("text"))
d.text((62, 116), "Tap for the bold line. Hold a number for what's printed on it in blue.", font=SUB, fill=rgb("subtext0"))
h, y = 176, 196
three = (W - 120 - 2 * GAP) // 3
key(60, y, three, h, "Side, orange", "Busy view", "hear everything", "#d9600f")
key(60 + three + GAP, y, three, h, "Side, big", "Talk", "", "#3a3a43")
key(60 + 2 * (three + GAP), y, three, h, "Side, small", "Flashlight", "emergency", "#3a3a43", how="Five quick taps: ")
y += h + GAP + 6
key(60, y, three, h, "VFO/MR", "The apps", "frequency mode", "#d9600f")
key(60 + three + GAP, y, three, h, "A/B", "Your favorites", "add this one", "#1c6fe0")
key(60 + 2 * (three + GAP), y, three, h, "band", "Groups", "places", "#6ea31a")
y += h + GAP + 6
key(60, y, COL, h, "menu", "Options here", "settings")
key(60 + COL + GAP, y, 2 * COL + GAP, h, "up", "Next channel", "scan the group")
key(60 + 3 * (COL + GAP), y, COL, h, "exit", "Back", "all normal")
rows = ((("1", "STEP", "step"), ("2", "TXP", "power"), ("3", "SAVE", "battery saver"), ("*", "", "key lock")),
        (("4", "VOX", "voice talk"), ("5", "WN", "wide, narrow"), ("6", "ABR", "backlight"), ("0", "SQL", "squelch")),
        (("7", "TDR", "scan favorites"), ("8", "BEEP", "key beep"), ("9", "TOT", "talk limit"), ("#", "", "scan")))
for r in rows:
    y += h + GAP
    for i, (cap, printed, hold) in enumerate(r):
        key(60 + i * (COL + GAP), y, COL, h, cap, {"*": "Weather", "#": "Near me"}.get(cap, "Channel " + cap if cap != "0" else "Number"), hold, printed=printed)
y += h + 40
for line in ("In frequency mode the numbers type a frequency.", "With the talk button down they're touch tones."):
    d.text((62, y), line, font=SUB, fill=rgb("subtext0"))
    y += 46
im.crop((0, 0, W, y + 30)).save(HERE / "keys.png")
print(im.size, y + 30)
