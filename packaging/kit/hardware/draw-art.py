#!/usr/bin/python3
"""Makes panel.art: the letters and the turning logo of the display on the kit's box (#532), drawn beforehand, so that the display starts early and
needs nothing but Python. Run it by hand after a change (it needs python3-pillow), and commit panel.art. The letters are Barlow (OFL-1.1,
clients/ovcp-web/fonts/OFL.txt); the logo is drawn as in the mockup the owner approved.

panel.art is gzip: a line of JSON, then a byte (0 to 15) for each dot.
    fonts   name: {letter: [advance, left, top, width, height, where]}, top from the base line
    films   name: [width, height, pictures, where]"""

import gzip, importlib.util, json, pathlib
from PIL import Image, ImageDraw, ImageFont

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[2]
spec = importlib.util.spec_from_file_location("mockup", REPO / "design/mockup-532/draw.py")
mockup = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mockup)

LATIN = [chr(c) for r in ((0x20, 0x7F), (0xA0, 0x180), (0x218, 0x21C), (0x2010, 0x2040)) for c in range(*r)] + ["€", "™", "♪"]
PLAIN = [chr(c) for c in range(0x20, 0x7F)] + list("ÅÄÖåäö…")
FONTS = [("SemiBold", n, PLAIN) for n in range(24, 29)] + [("SemiBold", 34, "OV DJ"), ("SemiBold", 25, PLAIN), ("SemiBold", 19, PLAIN), ("SemiBold", 18, LATIN),
    ("Medium", 15, PLAIN + ["°", "–"]), ("Medium", 14, PLAIN), ("Medium", 13, LATIN), ("Medium", 12, PLAIN + ["·"]), ("Medium", 11, "LR")]
TURN = 45  # pictures to a turn of the record: 1.8 s at 25 a second

dots = bytearray()


def put(im):
    at = len(dots)
    dots.extend(round(v / 17) for v in im.convert("L").tobytes())
    return at


def letters(weight, size, some):
    font = ImageFont.truetype(REPO / f"clients/ovcp-web/fonts/Barlow-{weight}.ttf", size, layout_engine=ImageFont.Layout.BASIC)

    def draw(c):
        im = Image.new("L", (size * 3, size * 3))
        ImageDraw.Draw(im).text((size, size * 2), c, fill=255, font=font, anchor="ls")
        return im
    none, out = draw("\U000F0000").tobytes(), {}
    for c in some:
        im = draw(c)
        if im.tobytes() == none:
            continue  # the font does not have it
        box = im.point(lambda v: 255 if v > 8 else 0).getbbox() or (size, size * 2, size, size * 2)
        out[c] = [round(font.getlength(c)), box[0] - size, box[1] - size * 2, box[2] - box[0], box[3] - box[1], put(im.crop(box))]
    return out


def film(pictures):
    pictures = list(pictures)
    at = [put(p) for p in pictures][0]
    return [*pictures[0].size, len(pictures), at]


head = {"fonts": {f"{w}{n}": letters(w, n, some) for w, n, some in {(w, n): (w, n, s) for w, n, s in FONTS}.values()}}
ease, logo = mockup.ease, mockup.logo
head["films"] = {
    "intro": film(logo(60, i / TURN, ease((i / 25 - .5) / .7), ease(i / 25 / .5), 150) for i in range(TURN)),
    "logo": film(logo(60, i / TURN) for i in range(TURN)),
    "record": film(logo(56, i / TURN, 0) for i in range(TURN)),
    "saver": film(logo(44, i / TURN) for i in range(TURN)),
}
data = json.dumps(head, ensure_ascii=False, separators=(",", ":")).encode() + b"\n" + dots
(HERE / "panel.art").write_bytes(gzip.compress(data, 9, mtime=0))
print({k: len(v) for k, v in head["fonts"].items()}, len(data), (HERE / "panel.art").stat().st_size)
