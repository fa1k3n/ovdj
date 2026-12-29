#!/usr/bin/python3
"""Mockups of the kit's display (#532): 256 x 64 dots, 16 greys. python3 design/mockup-532/draw.py; the pictures go to design/ux/532-m-*."""

import math, pathlib
from PIL import Image, ImageDraw, ImageFont, ImageOps

HERE = pathlib.Path(__file__).resolve().parent
REPO, UX = HERE.parent.parent, HERE.parent / "ux"
W, H = 256, 64
BIG = 4  # each dot in the enlarged pictures


def font(size, weight="SemiBold"):
    return ImageFont.truetype(REPO / f"clients/ovcp-web/fonts/Barlow-{weight}.ttf", size)


def page():
    im = Image.new("L", (W, H))
    return im, ImageDraw.Draw(im)


def g(level):
    return level * 17


def text(d, x, base, s, size, level=15, weight="SemiBold", anchor="ls"):
    d.text((x, base), s, fill=g(level), font=font(size, weight), anchor=anchor)
    return d.textlength(s, font=font(size, weight))


def sixteen(im):
    return im.point(lambda v: round(v / 17) * 17)


def logo(size, turn=0.0, stick=1.0, level=1.0, wide=None):
    """The app's logo in greys, the record turned by `turn` (0 to 1); `stick`: how far the stick has come in."""
    k = 6
    n = size * k
    wide = wide or size  # room at the right for a stick on its way
    im = Image.new("L", (wide * k, n))
    d = ImageDraw.Draw(im)
    f = n / 208  # the logo's own 256 units, without its margin
    ox, oy = 28, 20
    p = lambda x, y: ((x - ox) * f, (y - oy) * f)
    cx, cy = 116, 124

    def ring(r, wide, v, a0=0, a1=360):
        x0, y0 = p(cx - r, cy - r)
        x1, y1 = p(cx + r, cy + r)
        d.arc((x0, y0, x1, y1), a0, a1, fill=int(v * level), width=max(1, int(wide * f)))
    ring(81, 9, 255)
    a = turn * 360
    for half in (0, 180):
        for r, v in ((58, 120), (44, 160), (30, 200)):
            ring(r + 3, 6, v, a + half + 188, a + half + 264)
    x0, y0 = p(cx - 20, cy - 20)
    x1, y1 = p(cx + 20, cy + 20)
    d.ellipse((x0, y0, x1, y1), fill=int(255 * level))
    # the hole, out of the middle, so that the turning is seen in the label too
    hx, hy = cx + 9 * math.cos(math.radians(a)), cy + 9 * math.sin(math.radians(a))
    d.ellipse((*p(hx - 5, hy - 5), *p(hx + 5, hy + 5)), fill=0)
    if stick > 0:
        dx, dy = (1 - stick) * 90, -(1 - stick) * 150
        q = lambda x, y: p(x + dx, y + dy)
        v = int(170 * level)
        poly = [q(154, 160), q(176, 172), q(174, 190), q(162, 201), q(148, 206), q(96, 214), q(89, 209), q(94, 202), q(140, 186)]
        # a dark edge, or the stick and the record are one
        d.line([q(206, 36), q(160, 168)], fill=0, width=int(24 * f))
        d.line(poly + poly[:1], fill=0, width=int(12 * f), joint="curve")
        d.line([q(206, 36), q(160, 168)], fill=v, width=int(12 * f))
        d.ellipse((*q(196, 26), *q(216, 46)), fill=v)
        d.polygon(poly, fill=v)
    return im.resize((wide, size), Image.LANCZOS)


def cover(size):
    """A photo, as a real cover is, with all sixteen greys used."""
    im = Image.open(REPO / "clients/ovcp-web/bg/hockey.jpg").convert("L")
    n = im.height
    return ImageOps.autocontrast(im.crop(((im.width - n) // 2, 0, (im.width + n) // 2, n)).resize((size, size), Image.LANCZOS), cutoff=1)


def meters(d, left, right, peaks=(0, 0)):
    """Left and right of what goes out, 0 to 1 (-36 to 0 dBFS, 3 dB a step), with a mark that falls slowly."""
    for x, v, peak, name in ((228, left, peaks[0], "L"), (244, right, peaks[1], "R")):
        for i in range(12):
            y = 48 - i * 4
            lit = v * 12 > i
            d.rectangle((x, y - 2, x + 9, y), fill=g((9 if i < 9 else 15) if lit else 2))
            if not lit and i == int(peak * 12 - .001) and peak > 0:
                d.rectangle((x, y - 2, x + 9, y), fill=g(6))
        text(d, x + 5, 62, name, 11, 8, "Medium", "ms")


def clock(s):
    return f"{int(s) // 60}:{int(s) % 60:02}"


def playing(title, artist, at, length, art=False, l=.7, r=.66, peaks=(0, 0), scroll=0, foot="ovdj.local   ·   2 screens"):
    im, d = page()
    left = 0
    if art:
        im.paste(cover(46), (0, 0))
        left = 54
    right = 220
    line = Image.new("L", (right - left, 22))
    wide = font(18).getlength(title)
    ImageDraw.Draw(line).text((-scroll, 17), title, fill=255, font=font(18), anchor="ls")
    if wide > right - left:
        # it goes out in the dark at the edges, not in the middle of a letter
        for x in range(10):
            for edge in ([x] if scroll else []) + ([line.width - 1 - x] if wide - scroll > line.width else []):
                for y in range(22):
                    line.putpixel((edge, y), line.getpixel((edge, y)) * x // 10)
    im.paste(line, (left, 0))
    text(d, left, 32, artist, 13, 10, "Medium")
    text(d, right, 32, "–" + clock(length - at), 13, 10, "Medium", "rs")
    d.rectangle((left, 40, right, 43), fill=g(3))
    d.rectangle((left, 40, left + (right - left) * at / length, 43), fill=g(15))
    text(d, 0, 61, foot, 12, 7, "Medium")
    meters(d, l, r, peaks)
    return im


def ready(level=1.0, where="ovdj.local", foot="10.42.0.1", word="Ready"):
    im, d = page()
    im.paste(logo(60, 123 / 25 / 1.8 % 1), (0, 2))
    text(d, 74, 21, word, 19, 15)
    text(d, 74, 45, where, 25, 15)
    text(d, 74, 61, foot, 12, 8, "Medium")
    return im.point(lambda v: int(v * level))


def big(head, *rows, mark=None):
    """What has to be read from a distance."""
    im, d = page()
    x = 0
    if mark:
        x = 62
        cx, cy = 26, 32
        if mark == "off":
            d.arc((cx - 19, cy - 17, cx + 19, cy + 21), -55, 235, fill=g(15), width=5)
            d.line((cx, cy - 22, cx, cy - 2), fill=g(15), width=5)
        elif mark == "ok":
            d.ellipse((cx - 23, cy - 23, cx + 23, cy + 23), fill=g(15))
            d.line((cx - 11, cy + 1, cx - 3, cy + 9, cx + 12, cy - 8), fill=0, width=5, joint="curve")
        elif mark == "bad":
            d.polygon((cx, cy - 24, cx + 26, cy + 20, cx - 26, cy + 20), fill=g(15))
            d.line((cx, cy - 9, cx, cy + 6), fill=0, width=5)
            d.rectangle((cx - 2, cy + 11, cx + 2, cy + 15), fill=0)
        elif mark == "wait":
            im.paste(logo(56, .3, 0), (-2, 6))
    size = next(n for n in range(28, 18, -1) if font(n).getlength(head) <= W - x)
    text(d, x, 28, head, size, 15)
    for i, r in enumerate(rows):
        assert font(14, "Medium").getlength(r) <= W - x, r
        text(d, x, 46 + i * 15, r, 14, 11, "Medium")
    return im


def up(im, k=BIG):
    return sixteen(im).resize((im.width * k, im.height * k), Image.NEAREST)


def sheet(name, screens, columns=2):
    """Each screen enlarged, over it what it is, and beside that the same at its own 256 x 64."""
    k = 3
    cw, ch, gap = W * k + 24, H * k + 60, 18
    rows = -(-len(screens) // columns)
    out = Image.new("L", (columns * cw + (columns + 1) * gap, rows * (ch + gap) + gap), 52)
    d = ImageDraw.Draw(out)
    for i, (label, im) in enumerate(screens):
        x, y = gap + (i % columns) * (cw + gap), gap + i // columns * (ch + gap)
        d.text((x, y + 20), label, fill=235, font=font(19, "SemiBold"), anchor="ls")
        d.rectangle((x, y + 30, x + cw - 1, y + 30 + H * k + 23), fill=0, outline=95)
        out.paste(up(im, k), (x + 12, y + 42))
    out.save(UX / f"532-m-{name}.png", optimize=True)


def gif(name, frames, ms=40):
    frames = [up(f, 3).convert("P", palette=Image.ADAPTIVE, colors=16) for f in frames]
    frames[0].save(UX / f"532-m-{name}.gif", save_all=True, append_images=frames[1:], duration=ms, loop=0, optimize=True)


def ease(t):
    t = max(0, min(1, t))
    return t * t * (3 - 2 * t)


def start_frame(i, word="Starting …"):
    im, d = page()
    t = i / 25
    im.paste(logo(60, t / 1.8 % 1, ease((t - .5) / .7), ease(t / .5), 150), (0, 2))
    seen = ease((t - 1.0) / .5)
    if seen:
        text(d, 76, 34, "OV DJ", 34, 15 * 1)
        text(d, 76, 54, word, 15, 9, "Medium")
        # comes in from the left
        d.rectangle((76 + seen * 180, 0, W, H), fill=0)
    return im


def blend(a, b, t):
    return Image.blend(a, b, ease(t))


def level(i, seed, lo=.45, hi=.92):
    beat = max(0, 1 - (i % 12) / 9)
    return max(0, min(1, lo + (hi - lo) * beat + .06 * math.sin(i * 1.7 + seed)))


def saver(i):
    im, _ = page()
    # slowly, from side to side; no dot is lit for long
    x = (W - 44) * (.5 - .5 * math.cos(i / 260 * math.pi))
    y = (H - 44) * (.5 - .5 * math.cos(i / 71 * math.pi))
    im.paste(logo(44, i / 120 % 1, 1, .42), (round(x), round(y)))
    return im


EN = dict(ready="Ready", starting="Starting …", screens="2 screens", none="no network", press="Press again to shut down", music="Music plays", game="A game is on", down="Shutting down …",
    keep="Do not switch off the power", safe="Safe to switch off", may="", again="Press the button to start again", upd="Updating …", mins="It takes some minutes", nos="No sound", usb="The USB sound card is missing",
    nor="Not running", nor2="Switch the power off and on", res="Restarting …", waits="A new version is waiting", shut="Shut down?", shut2="Press again within 4 seconds")
SV = dict(ready="Klar", starting="Startar …", screens="2 skärmar", none="inget nätverk", press="Tryck igen för att stänga av", music="Musik spelas", game="Match pågår", down="Stänger av …",
    keep="Stäng inte av strömmen", safe="Avstängd", may="Nu kan du bryta strömmen", again="Tryck på knappen för att starta", upd="Uppdaterar …", mins="Det tar några minuter", nos="Inget ljud", usb="USB-ljudkortet saknas",
    nor="Går inte", nor2="Slå av och på strömmen", res="Startar om …", waits="En ny version väntar", shut="Stänga av?", shut2="Tryck igen inom 4 sekunder")


def main():
    song = ("Knock Me Off My Feet", "Åke Öström", 81, 217)
    for lang, w in (("en", EN), ("sv", SV)):
        foot = f"ovdj.local   ·   {w['screens']}"
        t = lambda en, sv: en if lang == "en" else sv
        sheet(f"normal-{lang}", [
            (t("1  Starting (moves, see the animation)", "1  Startar (rör sig, se animationen)"), start_frame(60, w["starting"])),
            (t("2  Ready: nothing plays", "2  Klar: inget spelas"), ready(word=w["ready"], foot="10.42.0.1")),
            (t("3  A song with a cover (a long title moves)", "3  En låt med omslag (en lång titel rör sig)"), playing(*song, art=True, l=.78, r=.7, peaks=(.95, .87), foot=foot)),
            (t("4  A song without one, or from Spotify", "4  En låt utan, eller från Spotify"), playing(*song, l=.62, r=.7, peaks=(.8, .8), foot=foot)),
            (t("5  A new version is waiting", "5  En ny version väntar"), ready(word=w["ready"], foot=w["waits"])),
            (t("6  After 10 minutes with nothing on: dimmed", "6  Efter 10 minuter utan något: nedtonad"), ready(.4, word=w["ready"], foot="10.42.0.1")),
        ])
        sheet(f"states-{lang}", [
            (t("7  The button, while music plays", "7  Knappen, medan musik spelas"), big(w["music"], w["press"], mark="off")),
            (t("8  The button, in a game", "8  Knappen, under match"), big(w["game"], w["press"], mark="off")),
            (t("9  Shutting down", "9  Stänger av"), big(w["down"], w["keep"], mark="wait")),
            (t("10  Off: the power may be cut", "10  Av: strömmen får brytas"), big(w["safe"], *filter(None, (w["may"], w["again"])), mark="ok")),
            (t("11  Updating", "11  Uppdaterar"), big(w["upd"], w["keep"], w["mins"], mark="wait")),
            (t("12  Restarting", "12  Startar om"), big(w["res"], "OV DJ Engine", mark="wait")),
            (t("13  No sound", "13  Inget ljud"), big(w["nos"], w["usb"], "ovdj.local", mark="bad")),
            (t("14  The engine does not run", "14  OV DJ Engine går inte"), big(w["nor"], "OV DJ Engine", w["nor2"], mark="bad")),
            (t("15  The button, when the display sleeps", "15  Knappen, när displayen sover"), big(w["shut"], w["shut2"], mark="off")),
        ])
    r = ready()
    s = [start_frame(i) for i in range(100)]
    # the record turns on; one text goes out before the other comes in
    over = []
    for i in range(24):
        im = start_frame(100 + i)
        new = (i >= 12)
        words = (r if new else im).crop((66, 0, W, H)).point(lambda v, k=ease((i - 12) / 11 if new else 1 - i / 11): int(v * k))
        im.paste(words, (66, 0))
        over.append(im)
    gif("start", s + over + [r] * 50)
    long = "The Longest Song Title Anyone Ever Put On a Goal Shortcut"
    room = 220 - 54
    over = font(18).getlength(long) - room
    frames, peak, now = [], [0, 0], [0, 0]
    n = int(50 + over / 1.2 + 40)
    for i in range(n):
        # up at once, down in a short fall, as on a desk
        now = [max(level(i, 0), now[0] - .05), max(level(i * 1.02, 2, .4, .86), now[1] - .05)]
        peak = [max(v, p - .012) for v, p in zip(now, peak)]
        frames.append(playing(long, "Åke Öström", 81 + i / 25, 217, True, *now, peak, max(0, min(over, (i - 50) * 1.2))))
    gif("plays", frames)
    gif("saver", [saver(i * 2) for i in range(260)], 60)
    # what the display itself shows, dot for dot
    row = [ready(), playing(*song, art=True, l=.78, r=.7, peaks=(.95, .87)), big(EN["safe"], EN["again"], mark="ok")]
    out = Image.new("L", (W * 3 + 40, H + 20), 52)
    for i, im in enumerate(row):
        out.paste(sixteen(im), (10 + i * (W + 10), 10))
    out.save(UX / "532-m-dots.png")


if __name__ == "__main__":
    main()
