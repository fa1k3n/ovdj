# The two resets (#846) on the box's display, drawn with its own program and letters: panel-en-N.png and panel-sv-N.png.
import importlib.machinery, importlib.util, pathlib, sys
from PIL import Image
here = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
at = str(here.parent.parent / "packaging/kit/hardware/ovdj-panel")
loader = importlib.machinery.SourceFileLoader("panel", at)
p = importlib.util.module_from_spec(importlib.util.spec_from_loader("panel", loader))
p.__file__ = at
loader.exec_module(p)
art = p.Art(p.ART)
PAGES = {
    "en": [("Reset logins?", "Let go now for this", "Delete it all: hold 15 s more"), ("Delete it all?", "Let go now for this", "It asks once more"),
           ("Reset logins?", "Passwords, users, devices", "Yes: hold the button for 5 s"), ("Reset logins?", "Songs, games and Wi-Fi stay", "No: press it once, or wait"),
           ("Reset logins?", "Keep holding: 4", "Let go, and nothing is reset"), ("Logins are reset", "Pair a device now:", "the first one is the Admin")],
    "sv": [("Nollställa login?", "Släpp nu för detta", "Radera allt: håll 15 s till"), ("Radera allt?", "Släpp nu för detta", "Du får en fråga till"),
           ("Nollställa login?", "Lösenord, användare, enheter", "Ja: håll knappen i 5 s"), ("Nollställa login?", "Låtar, matcher, Wi-Fi är kvar", "Nej: tryck en gång, eller vänta"),
           ("Nollställa login?", "Fortsätt hålla: 4", "Släpp, så nollställs inget"), ("Login nollställt", "Parkoppla en enhet nu:", "den första blir Admin")]}
for sv, pages in PAGES.items():
    for i, (head, *rows) in enumerate(pages):
        dots = p.paint(art, p.notice("ok" if i == 5 else "bad", head, *rows), 2).dots
        Image.frombytes("L", (p.WIDTH, p.HEIGHT), bytes(d * 17 for d in dots)).save(here / f"panel-{sv}-{i}.png")
