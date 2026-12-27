"""Films the real firmware file in the emulated radio, with a line of text under the screen.

    from film import Film
    f = Film(on_air=[(462_712_500, -78)])
    f.say("Turning on"); f.wait(2500)
    f.say("7 goes to channel 7"); f.press("7"); f.wait(2000)
    f.save("film.gif")
"""
import glob

from PIL import Image, ImageDraw, ImageFont

from radio import Radio

SCALE, FRAME_MS, EDGE, LINE = 4, 60, 24, 72
INK, PAPER = (236, 236, 240), (20, 20, 26)


def text_font(size):
    for name in ("Inter*.ttf", "NotoSans-Medium.ttf", "NotoSans*egular.ttf", "DejaVuSans.ttf"):
        for path in sorted(glob.glob(f"/usr/share/fonts/**/{name}", recursive=True)):
            return ImageFont.truetype(path, size)
    return ImageFont.load_default(size)


class Film:
    def __init__(self, **radio):
        self.r, self.text, self.frames, self.shown, self.colours = Radio(**radio), "", [], None, {}
        self.font, self.clock = text_font(25), self.r.t_us

    def say(self, text):
        self.text = text

    def _frame(self):
        dots = self.r.snap()
        # The last picture stood until now, by the radio's own clock.
        ms, self.clock = round((self.r.t_us - self.clock) / 1000), self.r.t_us
        if self.frames:
            self.frames[-1][1] += ms
        now = (self.text, tuple(dots))
        if now == self.shown:
            return
        self.shown = now
        screen = Image.new("RGB", (160, 128))
        screen.putdata([((p >> 11) * 255 // 31, (p >> 5 & 63) * 255 // 63, (p & 31) * 255 // 31) for p in dots])
        self.colours.update(dict.fromkeys(c for _, c in screen.getcolors(20480)))
        page = Image.new("RGB", (160 * SCALE + 2 * EDGE, 128 * SCALE + EDGE + LINE), PAPER)
        d = ImageDraw.Draw(page)
        d.rounded_rectangle((EDGE - 7, EDGE - 7, page.width - EDGE + 6, EDGE + 128 * SCALE + 6), 10, fill=(0, 0, 0), outline=(70, 70, 82), width=2)
        page.paste(screen.resize((160 * SCALE, 128 * SCALE), Image.NEAREST), (EDGE, EDGE))
        d.text((page.width / 2, page.height - LINE / 2 + 4), self.text, INK, self.font, anchor="mm")
        self.frames.append([page, 0])

    def wait(self, ms):
        end = self.r.t_us + ms * 1000
        while self.r.t_us < end:
            self.r.run_ms(min(FRAME_MS, (end - self.r.t_us) / 1000))
            self._frame()

    def press(self, *keys, ms=120):
        for k in keys:
            self.r.key = k
            self.wait(ms)
            self.r.key = None
            self.wait(300)

    def save(self, path):
        pages = [p for p, _ in self.frames]
        # The screen's own colours for the whole film, plus the shades the text's edges need.
        grey = [tuple(a + (b - a) * i // 31 for a, b in zip(PAPER, INK)) for i in range(32)]
        used = list(dict.fromkeys([*self.colours, *grey, (0, 0, 0), (70, 70, 82)]))[:256]
        colours = Image.new("P", (1, 1))
        colours.putpalette([v for c in used for v in c] + list(used[0]) * (256 - len(used)))
        out = [p.quantize(palette=colours, dither=Image.NONE) for p in pages]
        self.frames[-1][1] += 1500  # a moment to look at the end
        out[0].save(path, save_all=True, append_images=out[1:], duration=[t for _, t in self.frames], loop=0, optimize=True)
