#!/usr/bin/python3
"""Tests the display, the lamp and the button of the kit's box (#532) with files for the hardware and a stand-in for the engine.
Requirements: RP-208, RP-209, RP-213, RP-214, RP-215, RP-217, RP-227, RP-234."""

import base64, importlib.util, importlib.machinery, io, json, os, pathlib, signal, socketserver, struct, subprocess, sys, tempfile, threading, time, types, unittest

HERE = pathlib.Path(__file__).resolve().parent / "hardware"
PANEL = HERE / "ovdj-panel"
loader = importlib.machinery.SourceFileLoader("panel", str(PANEL))
sys.dont_write_bytecode = True
panel = importlib.util.module_from_spec(importlib.util.spec_from_loader("panel", loader))
loader.exec_module(panel)
ART = panel.Art(panel.ART)

READY = {"engine": {"screens": 2, "playing": None, "sound": True}, "waited": 0, "update": None, "card": True, "addresses": ["10.42.0.1"]}


CODE = [f"{'1' * 7}0{i * 7919 % 131072:017b}" for i in range(25)]  # what Engine gives has 25 rows of 25
LINK = lambda kind, bars=None, internet=False, lost=False: {"kind": kind, "bars": bars, "internet": internet, "lost": lost}


class Glass:
    """What an SSD1322 shows of all that was sent to it so far: its dots, and whether it is on."""

    def __init__(self):
        self.clear()

    def clear(self):
        self.read, self.commands, self.ram, self.on, self.columns, self.rows, self.pictures = 0, 0, [bytes(128)] * 64, False, None, None, 0
        self.last = None

    def feed(self, path):
        with open(path, "rb") as f:
            f.seek(self.read)
            sent, i = f.read(), 0
        while i + 3 <= len(sent):
            data, n = struct.unpack_from("=BH", sent, i)
            if i + 3 + n > len(sent):
                break  # in the middle of a picture
            some, i = sent[i + 3:i + 3 + n], i + 3 + n
            if not data:
                self.last, self.commands = some[0], self.commands + 1
                if self.commands <= len(panel.Display.START):
                    assert panel.Display.START[self.commands - 1][0] == self.last
                if self.last in (0xAE, 0xAF):
                    self.on = self.last == 0xAF
            elif self.commands <= len(panel.Display.START):
                assert tuple(some) == panel.Display.START[self.commands - 1][1:]
            elif self.last == 0x15:
                self.columns = tuple(some)
            elif self.last == 0x75:
                self.rows = tuple(some)
            elif self.last == 0x5C:
                # four dots to a column, the glass from column 28 to 91
                first, last = self.rows
                assert self.columns == (28, 91) and len(some) == (last - first + 1) * 128, (self.columns, self.rows, len(some))
                for y in range(first, last + 1):
                    self.ram[y] = some[(y - first) * 128:(y - first + 1) * 128]
                self.pictures += 1
        self.read += i

    def dots(self):
        return [bytes(d for b in line for d in (b >> 4, b & 15)) for line in self.ram]


def rows_of(sent):
    return [bytes(d for b in sent[y * 128:(y + 1) * 128] for d in (b >> 4, b & 15)) for y in range(64)]


def has(rows, text):
    """Whether the text stands there, in one of the display's letters and greys."""
    for font, letters in ART.fonts.items():
        if any(c not in letters for c in text):
            continue
        w, h, _, dots = ART.line(font, text)
        for grey in (15, 11, 10, 9, 8, 7, 6):
            lines = [dots[y * w:(y + 1) * w].translate(panel.GREY[grey]) for y in range(h)]
            a = min(len(l) - len(l.lstrip(b"\0")) for l in lines if any(l))
            b = max(len(l.rstrip(b"\0")) for l in lines)
            lines = [l[a:b] for l in lines]
            for y in range(64 - h + 1):
                x = rows[y].find(lines[0])
                while x >= 0:
                    if all(rows[y + i][x:x + b - a] == l for i, l in enumerate(lines)):
                        return True
                    x = rows[y].find(lines[0], x + 1)
    return False


def texts(page):
    if page["kind"] == "status":
        return [page["foot"], *(t for what, how, name, _ in page["rows"] for t in (what, how.format(name)))]
    return [t for k in ("word", "big", "foot", "title", "artist", "head") if (t := page.get(k))] + list(page.get("rows", ()))


def painted(page, t=2, **more):
    return rows_of(panel.paint(ART, page, t, **more).sent())


class Engine(socketserver.ThreadingTCPServer):
    allow_reuse_address = daemon_threads = True
    status = READY["engine"]
    cover, asked = None, []
    pin, network = "048213", None
    paired, links, heat, said = [], 0, 52.4, []  # how many links it has made, and all that it was asked
    drops, wait = False, 0  # one that has been restarted, one that is slow

    def handle_error(self, *_):
        pass  # the panel gave up on a slow one

    class RequestHandlerClass(socketserver.StreamRequestHandler):
        def handle(self):
            for line in self.rfile:
                if self.server.drops:
                    return
                time.sleep(self.server.wait)
                self.server.said.append(line.decode().strip())
                if line.startswith(b"PAIRED"):
                    self.wfile.write(b"200 PAIRED OK\r\n" + b"".join(json.dumps(d).encode() + b"\r\n" for d in self.server.paired) + b"\r\n")
                elif line.startswith(b"PAIR LINK"):
                    self.server.links += 1
                    self.wfile.write(b"201 PAIR OK\r\n" + json.dumps({"qr": CODE, "seconds": 300}).encode() + b"\r\n" if self.server.network else b"501 PAIR FAILED\r\n")
                elif line.startswith(b"SUBSCRIBE HEALTH"):
                    self.wfile.write(b"201 SUBSCRIBE OK\r\n{}\r\n101 HEALTH\r\n" + json.dumps({"limits": {"temp": [70, 80]}, "hour": {"temp": [40, self.server.heat, None]}}).encode() + b"\r\n")
                elif line.startswith(b"UNSUBSCRIBE"):
                    self.wfile.write(b"202 UNSUBSCRIBE OK\r\n")
                elif line.startswith(b"THUMBNAIL"):
                    self.server.asked.append(line.decode().strip())
                    self.wfile.write(b"404 THUMBNAIL ERROR\r\n" if self.server.cover is None else b"201 THUMBNAIL OK\r\n" + base64.b64encode(self.server.cover) + b"\r\n")
                elif line.startswith(b"PAIR"):
                    self.wfile.write(b"201 PAIR OK\r\n" + json.dumps({"pin": self.server.pin, "seconds": 200}).encode() + b"\r\n")
                elif line.startswith(b"NETWORK"):
                    self.wfile.write(b"201 NETWORK OK\r\n" + json.dumps(self.server.network).encode() + b"\r\n" if self.server.network else b"501 NETWORK FAILED\r\n")
                elif line.startswith(b"HELLO"):
                    self.wfile.write(b"201 HELLO OK\r\n{}\r\n")
                else:
                    self.wfile.write(b"201 STATUS OK\r\n" + json.dumps(self.server.status).encode() + b"\r\n")


class Panel(unittest.TestCase):
    def every(self):
        song = {"title": "A title that is far too long for a display of this size", "artist": "Someone with a name that is much longer than it has any right to be", "position": 5000, "length": 5_999_000}
        busy = READY["engine"] | {"playing": song, "screens": 999}
        new = READY["engine"] | {"screens": 0}
        for sv in (False, True):
            yield from (panel.says(READY | change | {"addresses": ["192.168.100.200"]}, sv, turn)[0] for turn in (0, 1, 2) for change in ({}, {"engine": busy},
                {"engine": new, "wifi": ("OV DJ", "mmmmm-wwwww-mmmmm")}, {"engine": new | {"asking": True}, "pin": "000000"}, {"engine": new | {"asking": True}, "pin": 60},
                {"update": "waiting"}, {"update": "installing"}, {"engine": None}, {"engine": None, "waited": 500}, {"card": False}, {"engine": {"sound": False}}))
            yield from (panel.says(READY | {"turned": "pair", "code": CODE, "pin": pin}, sv)[0] for pin in ("000000", 60))
            every = [LINK("cable", internet=True), LINK("venue", 4), LINK("own")]
            for n, turned in ((1, None), (999, None), (999, "status")):
                yield from (panel.says(READY | {"engine": e | {"screens": n}, "links": every, "turned": turned})[0] for e in (busy, new))
            yield from (panel.says(READY | {"engine": busy, "links": links, "network": on, "heat": heat, "card": card, "wifi": ("M", ""), "turned": "status"}, sv)[0] for links, on, heat, card in (
                (every[1:2], {"wifi": "venue", "venue": "Norrvik", "address": "x"}, (109.6, 70), False), ([LINK("venue", 0, lost=True)], {"wifi": "own", "venue": "Norrvik"}, (52, None), True),
                ([LINK("own", internet=True)], {"wifi": "own"}, (52, 70), True), ([], {}, None, True)))
            yield from (panel.says(READY | {"addresses": []}, sv)[0], panel.asks(busy, sv)[0], panel.asks({"game": True}, sv)[0], panel.asks(None, sv)[0], panel.shuts(sv)[0],
                panel.ended("reboot", sv)[0], panel.ended("poweroff", sv)[0])
            yield from (panel.empties(held, stick, sv, turn)[0] for held in (None, 1, 4.9) for stick in (False, True) for turn in (0, 1, 2))
            yield from (panel.says(READY | {"empty": word}, sv)[0] for word in ("working", "nolog", "notall"))
            yield from (panel.chooses(held, sv)[0] for held in (5, 9.9, 19.9, 20, 70))
            yield from (panel.resets(held, sv, turn)[0] for held in (None, 1, 4.9) for turn in (0, 1))
            yield from (panel.says(READY | {"reset": word}, sv)[0] for word in ("working", "done", "notall", "failed"))

    def test_every_text_fits_in_both_languages_also_a_dot_aside(self):
        for page in [*self.every(), *(panel.tells(l, sv) for l in panel.LEVEL_NAMES for sv in (False, True))]:
            for picture in (None, bytes([15]) * 46 * 46):
                rows = painted(page, picture=picture)
                self.assertFalse(any(rows[63]) or any(r[255] for r in rows), page)
                for text in texts(page):
                    if text not in (page.get("title"), page.get("artist")):
                        self.assertTrue(has(rows, text), text)

    def test_ready(self):
        page, lamp = panel.says(READY)
        self.assertEqual((texts(page), lamp), (["Ready", "10.42.0.1"], "on"), "the address, and not how many screens (the owner)")
        self.assertTrue(has(painted(page), "ovdj.local"))
        self.assertIn("Redo", texts(panel.says(READY, sv=True)[0]))
        self.assertIn("no network", texts(panel.says(READY | {"addresses": []})[0]))
        two = READY | {"addresses": ["10.42.0.1", "192.168.100.200"], "update": "waiting"}
        self.assertEqual([panel.says(two, turn=t)[0]["foot"] for t in range(4)], ["10.42.0.1", "192.168.100.200", "A new version is waiting", "10.42.0.1"])

    def test_it_says_when_the_venues_network_is_not_there(self):
        feet = lambda sv=False, **on: [panel.says(READY | on, sv, t)[0]["foot"] for t in (0, 1)]
        self.assertEqual(feet(network={"wifi": "own", "venue": "Norrvik Arena"}), ["10.42.0.1", "Cannot find Norrvik Arena"])
        self.assertEqual(feet(network={"wifi": "own", "address": "10.42.0.1"}), ["10.42.0.1"] * 2)
        self.assertEqual(feet(True, network={"wifi": "venue", "venue": "Norrvik Arena"}, addresses=[]), ["Ansluter till Norrvik Arena"] * 2)
        self.assertEqual(feet(network={"wifi": "venue", "venue": "Norrvik Arena", "address": "192.168.7.31"}, addresses=["192.168.7.31"]), ["192.168.7.31", "On Norrvik Arena"])
        long = panel.says(READY | {"network": {"wifi": "own", "venue": "M" * 32}}, turn=1)[0]
        self.assertFalse(any(r[255] for r in painted(long)), "a long name is cut")

    def test_whoever_has_only_the_box_sees_how_to_get_in(self):
        """RP-217: the Wi-Fi until there is a screen, and the PIN when one asks for it."""
        new = READY | {"engine": READY["engine"] | {"screens": 0}, "wifi": ("OV DJ", "wkmfr-tbqzd-hnxya")}
        turns = lambda how: [texts(panel.says(how, turn=t)[0]) for t in range(4)]
        self.assertEqual(turns(new), [["Ready", "10.42.0.1"]] * 2 + [["OV DJ", "wkmfr-tbqzd-hnxya", "Password for the Wi-Fi"]] * 2)
        self.assertEqual(turns(READY | {"wifi": new["wifi"]}), [["Ready", "10.42.0.1"]] * 4, "a screen is there: the password is nobody else's")
        self.assertEqual(turns(new | {"wifi": None})[2], ["Ready", "10.42.0.1"], "on the venue's network")
        song = {"playing": {"title": "Mål", "artist": None}}
        asks = lambda **more: panel.says(READY | {"engine": READY["engine"] | {"asking": True} | more, "pin": "048213"})[0]
        self.assertEqual(texts(asks()), ["Pair a phone", "048 213", "PIN for the new device"])
        self.assertEqual(asks(**song)["kind"], "song", "the screen there is can show it")
        self.assertEqual(asks(screens=0, **song)["big"], "048 213")
        self.assertIn("wait 20 min", texts(panel.says(new | {"engine": new["engine"] | {"asking": True}, "pin": 20})[0]))

    def test_a_long_password_is_whole_and_a_long_name_is_cut(self):
        page = {"kind": "ready", "word": "The Ice Hall of Northern Testby 1", "big": "Correct-Horse_Battery 7&", "foot": "x"}
        self.assertTrue(has(painted(page), page["big"]))

    def test_what_plays_and_how_far(self):
        song = {"clip": "a", "title": "Mål", "artist": "Åke", "position": 30_000, "length": 120_000}
        says = lambda **more: panel.says(READY | {"engine": READY["engine"] | {"playing": song | more}})[0]
        rows = painted(says(), 0)
        for text in ("Mål", "Åke", "–1:30", "ovdj.local   ·   2 devices", "L", "R"):
            self.assertTrue(has(rows, text), text)
        self.assertEqual(rows[41][:220], b"\x0f" * 55 + b"\x03" * 165)
        self.assertTrue(has(painted(says(), 10), "–1:20"), "it goes on between two answers of the engine")
        self.assertTrue(has(painted(says(), 500), "–0:00"))
        for length in (None, 0):
            self.assertFalse(any(painted(says(artist=None, length=length))[41][:220]))
        self.assertIn("1 device", panel.says(READY | {"engine": {"screens": 1, "playing": song}})[0]["foot"])

    def test_the_cover_stands_beside_the_title(self):
        page = panel.says(READY | {"engine": READY["engine"] | {"playing": {"title": "Mål", "artist": None}}})[0]
        rows = painted(page, picture=bytes([5]) * 46 * 46)
        self.assertEqual((rows[0][:47], rows[45][:47], any(rows[46][:46])), (b"\x05" * 46 + b"\0", b"\x05" * 46 + b"\0", False))
        self.assertTrue(has(rows, "Mål"))

    def test_a_long_title_moves_to_its_end_and_begins_again(self):
        page = panel.says(READY | {"engine": READY["engine"] | {"playing": {"title": "Början av en titel som är mycket längre än displayen är bred", "artist": None}}})[0]
        over = ART.wide("SemiBold18", page["title"]) - 220
        end = 2 + over / 30 + 0.5
        self.assertEqual([[has(painted(page, t), w) for w in ("Början av", "är bred")] for t in (0, 1.9, end, end + 2)], [[True, False], [True, False], [False, True], [True, False]])

    def test_the_pairing_page(self):
        """RP-234: dark on light, two dots a module, with a light edge; and the PIN for whoever cannot read it."""
        page, lamp = panel.says(READY | {"turned": "pair", "code": CODE, "pin": "482913"})
        self.assertEqual((texts(page), lamp), (["Pair a phone", "482 913", "Scan, or PIN at ovdj.local"], "on"))
        rows = painted(page)
        for y, row in enumerate(CODE):
            for x, dot in enumerate(row):
                self.assertEqual({rows[7 + 2 * y + i][7 + 2 * x + j] for i in (0, 1) for j in (0, 1)}, {0 if dot == "1" else 15}, (x, y))
        self.assertTrue(all(r[:64] == b"\x0f" * 64 for r in rows[:7] + rows[57:63]) and all(r[:7] + r[57:64] == b"\x0f" * 14 for r in rows[:63]))
        song = READY["engine"] | {"playing": {"title": "Mål", "artist": None}}
        says = lambda engine, **more: panel.says(READY | {"engine": engine, "code": CODE, "pin": "482913"} | more)[0]["kind"]
        self.assertEqual(says(song, turned="pair"), "pair", "somebody asked for it")
        self.assertEqual(says(song | {"asking": True}), "song", "the screen there is can show it")
        self.assertEqual([says(READY["engine"] | {"asking": True}), says(song | {"asking": True, "screens": 0})], ["pair", "pair"])
        self.assertEqual(texts(panel.says(READY | {"turned": "pair", "code": CODE, "pin": 20})[0]), ["Pair a phone", "wait 20 min", "Too many wrong PINs"])
        self.assertEqual(says(song, turned="pair", update="installing"), "big", "the update is over it")
        self.assertEqual(says(song, turned="pair", pin=None), "song", "an engine that does not answer")

    def test_the_status_page(self):
        status = lambda sv=False, **how: texts(panel.says(READY | {"turned": "status", "heat": (52.4, 70), "links": [LINK("own")], "network": {"wifi": "own"}, "wifi": ("OV DJ", "x")} | how, sv)[0])
        self.assertEqual(status(), ["2 devices", "Temperature", "52 °C, good", "Wi-Fi", "OV DJ, its own", "Internet", "None", "Sound card", "Works"])
        venue = dict(links=[LINK("cable", internet=True), LINK("venue", 3)], network={"wifi": "venue", "venue": "Norrvik {Ishall}", "address": "192.168.7.31"})
        self.assertEqual(status(True, heat=(71, 70), card=False, **venue), ["2 enheter", "Temperatur", "71 °C, för varmt", "Wi-Fi", "Norrvik {Ishall}", "Internet", "Kabel", "Ljudkort", "Saknas"])
        lost = dict(links=[LINK("venue", 0, lost=True), LINK("own")], network={"wifi": "own", "venue": "Norrvik"})
        self.assertEqual(status(heat=(None, None), engine={"screens": 1, "sound": False}, **lost)[2:], ["–", "Wi-Fi", "Norrvik, lost", "Internet", "None", "Sound card", "No sound"])
        page = panel.says(READY | {"turned": "status", **lost, "network": {"wifi": "own", "venue": "M" * 32}})[0]
        self.assertTrue(has([r[108:] for r in painted(page)], ART.cut("Medium15", "M" * 32, 254 - 108 - ART.wide("Medium15", ", lost")) + ", lost"), "a long name is cut, and not what is said of it")

    def test_how_it_is_connected(self):
        song = READY["engine"] | {"playing": {"title": "Mål", "artist": None}}
        end = lambda *links, engine=song: [r[130:221] if engine is song else r[140:] for r in painted(panel.says(READY | {"engine": engine, "links": links})[0])[51:61]]
        lit = lambda rows: sum(d == 15 for r in rows for d in r)
        self.assertFalse(any(map(any, end())))
        for engine in (song, READY["engine"]):
            own, cable, globe = (end(l, engine=engine) for l in (LINK("own"), LINK("cable"), LINK("cable", internet=True)))
            self.assertTrue(any(map(any, own)) and own != cable)
            self.assertEqual((lit(cable), lit(globe)), (0, sum(r.count("#") for r in panel.SIGNS["globe"])))
            self.assertNotEqual(end(LINK("venue", 2), engine=engine), end(LINK("venue", 3), engine=engine))
            self.assertEqual(lit(end(LINK("venue", 0, lost=True), engine=engine)), 10 if engine is song else 10, "struck through")

    def test_what_the_computer_says_of_its_connections(self):
        said = {}
        was, panel.said = panel.said, lambda *command: said.get(command[0], "")
        self.addCleanup(setattr, panel, "said", was)
        way = lambda dev, metric: {"dst": "default", "dev": dev, "metric": metric}
        venue = {"wifi": "venue", "venue": "Norrvik", "address": "192.168.7.31"}
        said.update(nmcli="end0:ethernet:connected:full\nwlu1:wifi:connected:full\nlo:loopback:connected (externally):unknown\n", ip=json.dumps([way("wlu1", 600), way("end0", 100)]), iw="\tsignal: -58 dBm\n")
        self.assertEqual(panel.connections(venue), [LINK("cable", internet=True), LINK("venue", 3)])
        said["nmcli"] = said["nmcli"].replace("end0:ethernet:connected:full", "end0:ethernet:connected:limited")
        self.assertEqual(panel.connections(venue), [LINK("cable"), LINK("venue", 3, internet=True)], "the cable leads nowhere")
        said["ip"] = "[]"
        self.assertEqual(panel.connections({"wifi": "own", "address": "10.42.0.1"}), [LINK("cable"), LINK("own")])
        said["nmcli"] = "end0:ethernet:unavailable:none\n"
        self.assertEqual(panel.connections({"wifi": "own", "venue": "Norrvik"}), [LINK("venue", 0, lost=True), LINK("own")])
        self.assertEqual(panel.connections({"wifi": "venue", "venue": "Norrvik"}), [LINK("venue", 0, lost=True)])
        said.clear()
        self.assertEqual(panel.connections({}), [], "nothing answers")
        self.assertEqual([panel.bars(d) for d in (-40, -55, -56, -65, -66, -75, -76, -90)], [4, 4, 3, 3, 2, 2, 1, 1])

    def test_who_has_come_in_is_said_with_a_long_name_too(self):
        self.assertTrue(has(painted(panel.came("iPhone 2")), "iPhone 2 is in"))
        rows = painted(panel.came("W" * 60, True))
        self.assertTrue(has(rows, " är inne") and not any(r[255] for r in rows))

    def test_the_meters(self):
        page = panel.says(READY | {"engine": READY["engine"] | {"playing": {"title": "a"}}})[0]
        rows = painted(page, levels=((1, 0.5), (1, 0.75)))
        left, right = [[rows[46 - i * 4 + 1][x] for i in range(12)] for x in (230, 246)]
        self.assertEqual((left, right), ([9] * 9 + [15] * 3, [9] * 6 + [2, 2, 6, 2, 2, 2]))

    def test_it_starts_and_hands_over(self):
        show, start, ready = panel.Show(ART), {"kind": "start", "word": "Starting …"}, panel.says(READY)[0]
        at = lambda page, t, **more: rows_of(show.next(page, t, **more))
        self.assertFalse(any(map(any, at(start, 0))), "out of the dark")
        turns = [at(start, t) for t in (2, 2.4, 3.8)]
        self.assertTrue(has(turns[0], "OV DJ") and has(turns[0], "Starting …"))
        self.assertNotEqual(turns[0], turns[1])
        self.assertEqual(turns[0], turns[2], "a turn is 1.8 s")
        first = at(ready, 3.8)
        self.assertEqual(first, turns[2], "nothing jumps")
        self.assertTrue(has(at(ready, 5), "Ready") and has(at(ready, 5), "10.42.0.1"))
        self.assertEqual(at(ready, 5), at(ready, 9))

    def test_burn_in(self):
        show, ready = panel.Show(ART), panel.says(READY)[0]
        lit = lambda t, idle: rows_of(show.next(ready, t, idle))
        show.next(ready, 0)
        plain = lit(10, 10)
        self.assertEqual(max(map(max, plain)), 15)
        self.assertEqual(max(map(max, lit(20, panel.DIM))), 6)
        aside = lit(190, 10)
        self.assertEqual(aside, [b"\0" + r[:-1] for r in plain])
        self.assertEqual(lit(370, 10), [bytes(256)] + aside[:-1])
        self.assertEqual(lit(730, 10), plain)
        n, seen, most = 0, [0] * (64 * 256), 0
        for t in range(0, 600):
            rows = lit(1000 + t, panel.SAVE + t)
            self.assertFalse(has(rows, "Ready") if t < 3 else False)
            most = max(most, max(map(max, rows)))
            seen = [a + bool(b) for a, b in zip(seen, b"".join(rows))]
        self.assertLessEqual(most, 6)
        self.assertLess(max(seen), 300, "no dot is lit half of the time")

    def test_the_lamp(self):
        for change, lamp in (({"engine": None}, "blink"), ({"engine": None, "waited": 500}, "fault"), ({"update": "installing"}, "blink"), ({"update": "restarting", "engine": None, "waited": 500}, "blink"),
                ({"update": "updated"}, "on"), ({"card": False}, "fault"), ({"engine": {"sound": False}}, "fault")):
            self.assertEqual(panel.says(READY | change)[1], lamp, change)

    def test_a_missing_sound_card_is_said(self):
        self.assertEqual(texts(panel.says(READY | {"card": False})[0]), ["No sound", "The USB sound card is missing", "ovdj.local"])

    def test_an_engine_without_the_command_is_running(self):
        self.assertEqual(panel.says(READY | {"engine": {}})[1], "on")


class Button(unittest.TestCase):
    def test_a_contact_that_bounces_is_one_press(self):
        s = panel.Steady()
        levels = "000" + "101" + "1111111" + "010" + "0000" + "1" + "0000" + "111"
        self.assertEqual([i for i, c in enumerate(levels) if s.press(c == "1")], [7, 27])

    def test_one_that_is_stuck_from_the_start_is_no_press(self):
        s = panel.Steady()
        self.assertFalse(any(s.press(True) for _ in range(500)))

    def test_what_a_press_does(self):
        does = lambda shown, update=None, asked=None, asleep=False: panel.pressed(update, asked, asleep, shown)
        self.assertEqual([does(k) for k in ("ready", "song", "big", "pair", "status")], ["pair", "pair", "pair", "status", "main"])
        self.assertIsNone(does("ready", asleep=True), "it only wakes the display")
        self.assertEqual([does("big", asked=True, update=u) for u in (None, "waiting", "installing", "restarting")], ["shut", "shut", "no", "no"])

    def test_how_long_it_is_held(self):
        h = panel.Hold()
        self.assertIsNone(h.long(0))
        for t, down in enumerate([1, 1, 0, 1, 1]):  # a bounce is no letting go
            h.see(down, t)
        self.assertEqual((h.long(5), h.first), (5, True))
        for t in (6, 7, 8):
            h.see(0, t)
        self.assertEqual((h.long(9), h.first), (None, False))
        h.see(1, 10)
        self.assertEqual((h.long(12), h.first), (2, False), "held, but not from the start")

    def test_a_long_press_is_told_once(self):
        h = panel.Hold()
        self.assertFalse(any(h.see(1, t) for t in range(20)), "held from the start: that is another question")
        for t in (20, 21, 22):
            h.see(0, t)
        self.assertEqual([h.see(1, t) for t in (30, 32, 33, 34, 50)], [False, False, True, False, False])
        for t in (51, 52, 53):
            h.see(0, t)
        self.assertEqual([h.see(1, t) for t in (60, 63)], [False, True])


class Sound(unittest.TestCase):
    def dump(self, on, chosen):
        node = lambda i, **p: {"id": i, "type": "PipeWire:Interface:Node", "info": {"props": {k.replace("_", "."): v for k, v in p.items()}}}
        # as pw-dump had them on 2026-12-28, with the engine on one of two outputs
        return [{"id": 8, "type": "PipeWire:Interface:Client", "info": None}, {"id": 9, "type": "PipeWire:Interface:Node", "info": None},
            node(30, media_class="Audio/Sink", node_name="hdmi"), node(31, media_class="Audio/Sink", node_name="usb"), node(40, media_class="Stream/Output/Audio", node_name="cpal-pulseaudio-2873832"),
            node(41, media_class="Stream/Output/Audio", node_name="Chromium"), {"id": 60, "type": "PipeWire:Interface:Link", "info": {"output-node-id": 41, "input-node-id": 30}},
            *({"id": 61 + i, "type": "PipeWire:Interface:Link", "info": {"output-node-id": 40, "input-node-id": n}} for i, n in enumerate(on)),
            {"id": 90, "type": "PipeWire:Interface:Metadata", "metadata": [{"key": "default.audio.sink", "value": {"name": chosen}}]}]

    def test_it_is_the_output_the_engine_plays_on(self):
        self.assertEqual([panel.sink(self.dump(*a)) for a in (([31], "hdmi"), ([30], "usb"), ([30, 31], "usb"), ([], "usb"))], ["usb", "hdmi", "usb", None])

    def test_up_at_once_and_down_in_a_short_fall(self):
        l = panel.Levels()
        l.now, l.at = (1.0, 10 ** (-18 / 20)), time.monotonic()
        (left, right), _ = l.draws()
        self.assertEqual((left, round(right, 2)), (1, 0.5))
        l.at -= 1
        l.drawn -= 0.4
        (left, right), (peak, _) = l.draws()
        self.assertTrue(0.4 < left < 0.55 and right < 0.05 and 0.8 < peak < 0.9, (left, right, peak))


class Pressed(unittest.TestCase):
    """What the engine said last holds for a press while it does not answer (#582), and not for ever."""

    def test_an_engine_that_is_gone(self):
        e, game = panel.Engine(), {"game": True}
        e.ask = lambda patience: None
        self.assertIsNone(e.for_a_press(), "never heard")
        e.last = game
        self.assertEqual(e.for_a_press(), game)
        e.heard -= panel.RECENT
        self.assertIsNone(e.for_a_press())
        answers = iter([None, {"game": False}])
        e.ask = lambda patience: next(answers)
        self.assertEqual(e.for_a_press(), {"game": False}, "on a new connection")


class Whole(unittest.TestCase):
    """The program itself, with files for the bus, the lamp and the button."""

    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.t = pathlib.Path(t.name)
        self.glass = Glass()
        self.fakes = self.t / "bin"
        self.fakes.mkdir()
        self.fake("pw-dump", "echo [] ")
        self.fake("pw-cat", "sleep 60")
        Engine.asked.clear(), Engine.said.clear()
        for name in ("nmcli", "ip", "iw"):
            self.fake(name, "")
        self.lamp = self.t / "leds/ACT"
        self.lamp.mkdir(parents=True)
        self.bus = self.t / "spidev0.0"
        self.bus.write_bytes(b"")
        (self.t / "cards").write_text(" 1 [S3 ]: USB-Audio - Sound Blaster Play! 3\n")
        self.engine = Engine(("127.0.0.1", 0), Engine.RequestHandlerClass)
        threading.Thread(target=self.engine.serve_forever, daemon=True).start()
        self.addCleanup(self.engine.server_close)
        self.addCleanup(self.engine.shutdown)
        self.button = self.t / "button"
        self.button.write_text("0")
        for d in ("devices/spi0.0", "drivers/spidev"):
            (self.t / "spi" / d).mkdir(parents=True)
        self.env = os.environ | {"OVDJ_PANEL_WHO": "", "OVDJ_PANEL_SPI_DEVICES": str(self.t / "spi"), "OVDJ_PANEL_BUTTON": str(self.button), "OVDJ_PANEL_POWEROFF": f"touch {self.t}/down",
            "OVDJ_PANEL_EMPTIES": f"touch {self.t}/emptied", "OVDJ_PANEL_EARLY": "1e12", "OVDJ_EMPTY_STATE": str(self.t / "empty"),
            "OVDJ_PANEL_RESETS": f"touch {self.t}/reset-asked", "OVDJ_RESET_STATE": str(self.t / "reset"), "OVDJ_USB_RUN": str(self.t / "usb"),
            "OVDJ_PANEL_SPI": str(self.bus), "OVDJ_PANEL_GPIO": str(self.t / "none"), "OVDJ_PANEL_LAMPS": str(self.t / "leds"), "PATH": f"{self.fakes}:{os.environ['PATH']}",
            "OVDJ_PANEL_CARDS": str(self.t / "cards"), "OVDJ_UPDATE_STATE": str(self.t / "update"), "OVDJ_NETWORK_STATE": str(self.t / "network"), "OVDJ_LEVEL_STATE": str(self.t / "level"), "OVDJ_KIT_COUNTRY": str(self.t / "country"), "OVDJ_KIT_PORT": str(self.engine.server_address[1])}

    def fake(self, name, does):
        (self.fakes / name).write_text(f"#!/bin/sh\n{does}\n")
        (self.fakes / name).chmod(0o755)

    def start(self):
        p = subprocess.Popen([sys.executable, PANEL], env=self.env, stdout=subprocess.PIPE, text=True)
        self.addCleanup(lambda: (p.kill(), p.wait(), p.stdout.close()))
        return p

    def shows(self, *texts, within=15, no=()):
        end = time.monotonic() + within
        while True:
            self.glass.feed(self.bus)
            rows = self.glass.dots()
            if self.glass.on and all(has(rows, t) for t in texts) and not any(has(rows, t) for t in no):
                return rows
            self.assertLess(time.monotonic(), end, f"{texts} are not on the display:\n" + "\n".join("".join(" .:*#"[(d + 3) // 4] for d in r[:200]) for r in rows[::2]))
            time.sleep(0.05)

    def push(self, wait=0.2):
        time.sleep(wait)  # it has to be seen up first, also by a panel that has just started
        for held in "10":
            new = self.t / "button.new"
            new.write_text(held)
            new.rename(self.button)
            time.sleep(0.15)

    def hold_long(self):
        """Until it asks; and it is let go."""
        time.sleep(0.2)
        self.hold(True)
        time.sleep(panel.HELD + 0.6)
        self.hold(False)

    def test_a_hold_asks_and_a_press_then_shuts_down(self):
        self.start()
        self.shows("ovdj.local")
        self.hold_long()
        self.shows("Shut down?", "Yes: press within 4 seconds", within=2)
        self.assertFalse((self.t / "down").exists())
        # nobody does: all is as before, and a press turns the page
        self.shows("ovdj.local", within=6)
        self.push()
        self.shows("Pair a phone", within=3)
        self.assertFalse((self.t / "down").exists())
        self.hold_long()
        self.shows("Shut down?", within=2)
        self.push()
        self.shows("Shutting down …", "Do not switch off the power", within=2)
        self.assertTrue((self.t / "down").exists())
        time.sleep(2.5)
        self.shows("Shutting down …", within=1)

    def test_a_press_before_the_question_is_on_the_display_is_no_yes(self):
        self.start()
        self.shows("ovdj.local")
        self.engine.wait = 1.6  # it is waited for, twice, before there is a question
        time.sleep(1)
        self.hold_long()
        self.push(0)
        self.shows("Shut down?", within=8)
        self.shows("ovdj.local", within=12)
        self.assertFalse((self.t / "down").exists())

    def test_a_press_turns_the_page_and_never_shuts_down(self):
        self.env["OVDJ_PANEL_PAGES"] = "4,3"
        self.engine.network = {"wifi": "own", "own": "OV DJ", "password": "wkmfr-tbqzd-hnxya"}
        (self.t / "network").write_text("wifi own\naddress 10.42.0.1\n")
        self.engine.status = READY["engine"] | {"playing": {"title": "Mål", "artist": None}, "game": True}
        self.start()
        self.shows("Mål")
        self.push()
        self.shows("Pair a phone", "048 213", within=2)
        self.push()
        self.shows("Temperature", "52 °C, good", "OV DJ, its own", "Works", "2 devices", within=3)
        self.assertIn("UNSUBSCRIBE HEALTH", self.engine.said, "else it would count as a device")
        self.push()
        self.shows("Mål", within=2)
        # back by itself
        self.push()
        self.shows("Pair a phone", within=2)
        self.shows("Mål", within=6)
        self.push(), self.push(0)  # a double tap
        self.shows("Temperature", within=3)
        self.shows("Mål", within=5)
        self.assertEqual(self.engine.links, 1, "the same code, while it is good")
        self.assertFalse((self.t / "down").exists())

    def test_a_phone_that_uses_the_code_is_said_and_the_next_one_gets_another(self):
        self.engine.network = {"wifi": "own", "own": "OV DJ", "password": "wkmfr-tbqzd-hnxya"}
        old = {"name": "Laptop", "paired": 1}
        self.engine.paired = [old]
        self.start()
        self.shows("ovdj.local")
        time.sleep(panel.SETTLED)  # before that there is no code
        self.push()
        self.shows("Pair a phone", within=2)
        time.sleep(1.5)
        self.engine.paired = [old, {"name": "iPad", "paired": 5, "by": "Laptop"}]
        time.sleep(1.5)
        self.shows("Pair a phone", within=1)  # that one came by the laptop's code
        self.engine.paired = [old, {"name": "iPhone", "paired": 9}]
        self.shows("iPhone is in", "Press for the next one", within=3)
        self.shows("Ready", within=6)
        self.push()
        self.shows("Pair a phone", within=2)
        self.assertEqual(self.engine.links, 2)
        # an engine that starts again has forgotten the code
        self.engine.drops = True
        time.sleep(1.5)
        self.engine.drops = False
        self.shows("Pair a phone", within=4)
        time.sleep(panel.SETTLED + 1.5)
        self.assertGreater(self.engine.links, 2)

    def hold(self, down):
        (self.t / "button.new").write_text("1" if down else "0")
        (self.t / "button.new").rename(self.button)

    def test_held_from_the_start_and_then_again_deletes_everything(self):
        self.hold(True)
        self.start()
        self.shows("Reset logins?", "Let go now for this", within=10)
        self.shows("Delete it all?", "Let go now for this", "It asks once more", within=20)
        # still the same long press: that is no yes
        time.sleep(6)
        self.shows("Delete it all?", "Let go now for this")
        self.assertFalse((self.t / "emptied").exists())
        self.hold(False)
        self.shows("Delete it all?", "Yes: hold the button for 5 s")
        (self.t / "usb").mkdir()
        (self.t / "usb" / "sda1").write_text("/home/ovdj/Music/USB/A")
        self.shows("The play log is saved first,", within=13)
        self.hold(True)
        self.shows("Keep holding: 4", "Let go, and nothing is deleted", within=3)
        self.shows("Deleting …", "Do not switch off the power", within=6)
        self.assertTrue((self.t / "emptied").exists())
        self.hold(False)
        (self.t / "empty").write_text("nolog\n")
        self.shows("Not deleted", "The play log was not saved", within=4)
        self.assertFalse((self.t / "down").exists() or (self.t / "reset-asked").exists())

    def test_held_for_five_seconds_and_then_again_resets_the_logins(self):
        self.hold(True)
        begun = time.monotonic()
        self.start()
        self.shows("Reset logins?", "Let go now for this", "Delete it all: hold 13 s more", within=12)
        self.assertGreater(time.monotonic() - begun, panel.LOGINS)
        self.hold(False)
        self.shows("Reset logins?", "Passwords, users, devices", "Yes: hold the button for 5 s", within=3)
        self.shows("Songs, games and Wi-Fi stay", "No: press it once, or wait", within=6)
        self.hold(True)
        self.shows("Keep holding: 4", "Let go, and nothing is reset", within=3)
        self.assertFalse((self.t / "reset-asked").exists())
        self.shows("Resetting …", within=6)
        self.assertTrue((self.t / "reset-asked").exists())
        self.hold(False)
        (self.t / "reset").write_text("working\n")
        time.sleep(1)
        self.shows("Resetting …", within=1)
        self.engine.status = READY["engine"] | {"screens": 0}
        (self.t / "reset").write_text("done\n")
        self.shows("Logins are reset", "Pair a device now:", "the first one is the Admin", within=4)
        self.push()
        self.shows("Pair a phone", within=3)
        self.shows("ovdj.local", within=panel.PAIR + 5)  # longer than the word about the reset stays
        (self.t / "reset").write_text("failed\n")
        self.shows("Not reset", "The logins are as before", within=4)
        self.assertFalse((self.t / "emptied").exists() or (self.t / "down").exists())

    def test_everything_stays_after_a_press_or_a_hold_that_is_too_short(self):
        for held in (0.15, 3):
            self.hold(True)
            p = self.start()
            self.shows("Reset logins?", within=10)
            self.hold(False)
            time.sleep(0.5)
            self.hold(True)
            time.sleep(held)
            self.hold(False)
            self.shows("ovdj.local", within=5)
            p.kill(), p.wait()
            self.bus.write_bytes(b"")
            self.glass.clear()
        self.assertFalse((self.t / "emptied").exists() or (self.t / "reset-asked").exists() or (self.t / "down").exists())

    def test_after_a_reset_the_first_device_gets_its_pin_at_once(self):
        fresh = READY | {"reset": "done", "engine": READY["engine"] | {"screens": 0}}  # nobody is in
        asks = fresh | {"pin": "123456", "engine": fresh["engine"] | {"asking": True}}
        for word in ("done", "notall", "failed"):
            for how in (asks, asks | {"turned": "pair"}, READY | {"pin": "123456", "turned": "pair"}):
                self.assertEqual(panel.says(how | {"reset": word}, False)[0], panel.says(how | {"reset": None}, False)[0], word)
        self.assertEqual(panel.says(asks | {"reset": "working"}, False)[0]["kind"], "big", "there is no Engine then")
        # the first one is in: nobody else becomes the Admin by pairing now
        self.assertEqual(panel.says(READY | {"reset": "done", "engine": READY["engine"] | {"screens": 1}}, False)[0]["kind"], "ready")
        # no PIN yet, or nobody who asks: what has happened
        for how in (asks | {"pin": None}, fresh, fresh | {"engine": None}):
            self.assertEqual(panel.says(how, False)[0]["head"], "Logins are reset")

    def test_how_a_reset_ended_is_told_as_long_whatever_the_clock_is_set_to(self):
        file, was = self.t / "word", (panel.RESET_STATE, panel.time)
        clock = types.SimpleNamespace(monotonic=lambda: self.at, time=lambda: self.day)
        try:
            panel.RESET_STATE, panel.time = str(file), clock
            for word, long in (("done", 45), ("notall", 120), ("failed", 120)):
                file.unlink(missing_ok=True)
                file.write_text(word + "\n")
                self.at, self.day = 1000, 0
                self.assertEqual(panel.resetting(), word)
                self.at, self.day = 1000 + long - 1, 4e9
                self.assertEqual(panel.resetting(), word)
                self.at, self.day = 1000 + long + 1, 0
                self.assertIsNone(panel.resetting())
            file.write_text("working\n")
            self.at = 1e6
            self.assertEqual(panel.resetting(), "working")
        finally:
            panel.RESET_STATE, panel.time = was

    def test_let_go_before_it_asks_is_nothing(self):
        self.hold(True)
        self.start()
        time.sleep(panel.LOGINS - 1.5)
        self.hold(False)
        self.shows("ovdj.local")
        time.sleep(3)
        self.shows("ovdj.local", within=1, no=("Reset logins?",))

    def test_it_never_asks_to_delete_when_the_computer_has_been_on_for_a_while(self):
        self.env["OVDJ_PANEL_EARLY"] = "0"  # the panel has started again, in a game
        self.hold(True)
        self.start()
        self.shows("ovdj.local")
        time.sleep(7)
        self.shows("ovdj.local", within=1, no=("Reset logins?", "Delete it all?"))

    def test_one_that_is_stuck_asks_nothing(self):
        self.env["OVDJ_PANEL_EARLY"] = "0"
        self.hold(True)
        self.start()
        self.shows("ovdj.local")
        end = time.monotonic() + 5
        while time.monotonic() < end:
            self.shows("ovdj.local", within=1, no=("Shut down?",))
            time.sleep(0.2)

    def test_a_hold_in_a_game_also_when_the_engine_has_just_restarted_or_is_slow(self):
        self.engine.status = READY["engine"] | {"game": True}
        self.start()
        self.shows("ovdj.local")
        self.engine.drops = True
        self.hold_long()
        self.shows("A game is on", "Press to shut down", within=4)
        self.engine.drops, self.engine.wait = False, 20
        time.sleep(4.5)
        self.hold_long()
        self.shows("A game is on", within=8)
        self.assertFalse((self.t / "down").exists())

    def test_a_press_while_it_updates_does_nothing(self):
        (self.t / "update").write_text('{"state":"installing"}')
        self.start()
        self.shows("Updating …")
        self.push()
        self.hold_long()
        time.sleep(1)
        self.shows("Updating …", within=1)
        self.assertFalse((self.t / "down").exists())

    def test_a_shutdown_that_fails_is_no_end(self):
        self.env["OVDJ_PANEL_POWEROFF"] = "false"
        p = self.start()
        self.shows("ovdj.local")
        self.hold_long()
        self.shows("Shut down?", within=2)
        self.push()
        self.shows("ovdj.local", within=5)
        self.assertIsNone(p.poll())

    def last(self, why):
        self.bus.write_bytes(b"")
        self.glass.clear()
        subprocess.run([sys.executable, PANEL, "off", why], env=self.env, check=True)

    def test_it_follows_the_engine(self):
        self.engine.drops = True  # it is not there yet
        p = self.start()
        self.shows("OV DJ", "Starting …")
        self.engine.drops = False
        self.shows("Ready", "ovdj.local")
        self.assertEqual((self.lamp / "trigger").read_text(), "none")
        (self.t / "update").write_text('{"state":"installing"}')
        self.shows("Updating …", "Do not switch off the power")
        (self.t / "update").write_text('{"state":"updated"}')
        (self.t / "cards").write_text("--- no soundcards ---\n")
        self.shows("No sound", "The USB sound card is missing")
        (self.t / "cards").write_text(" 1 [S3 ]: USB-Audio - Sound Blaster Play! 3\n")
        self.engine.status = {"screens": 0, "playing": {"title": "Mål", "artist": None}, "sound": True}
        self.shows("Mål", "ovdj.local   ·   0 devices")
        # stopped at the end of the day, it leaves the display for what comes last
        p.send_signal(signal.SIGTERM)
        p.wait()
        (self.t / "country").write_text("options cfg80211 ieee80211_regdom=SE\n")
        self.last("poweroff")
        self.shows("Avstängd", "Nu kan du bryta strömmen", "Tryck på knappen för att starta")
        self.assertEqual((self.lamp / "brightness").read_text(), "0")
        self.last("reboot")
        self.shows("Startar om …")

    def test_a_display_that_comes_later_is_found_and_the_lamp_goes_on_without_it(self):
        self.bus.unlink()
        p = self.start()
        end = time.monotonic() + 10
        while not (self.lamp / "brightness").exists() or (self.lamp / "brightness").read_text() != "1":
            self.assertLess(time.monotonic(), end)
            time.sleep(0.05)
        # the kernel's driver was told to take the Pi's SPI
        self.assertEqual([(self.t / "spi" / f).read_text() for f in ("devices/spi0.0/driver_override", "drivers/spidev/bind")], ["spidev", "spi0.0"])
        self.bus.write_bytes(b"")
        self.shows("ovdj.local")
        self.assertIsNone(p.poll())

    def test_a_song_with_its_cover_and_what_is_heard(self):
        # a sound of -7 dBFS on the left and -18 on the right, for ever
        self.fake("pw-cat", f"""echo "$@" >{self.t}/args; exec {sys.executable} -c '
import array, sys, time
some = array.array("h", [14636, -4000] * 1920).tobytes()
while True:
    sys.stdout.buffer.write(some); sys.stdout.flush(); time.sleep(0.04)'""")
        try:
            from PIL import Image
            wide = Image.new("RGB", (300, 150), (0, 0, 0))
            wide.paste((255, 255, 255), (150, 0, 300, 150))
            out = io.BytesIO()
            wide.save(out, "PNG")
            self.engine.cover = out.getvalue()
        except ImportError:
            print("python3-pillow is not here: the cover is not tested", file=sys.stderr)
        self.start()
        self.shows("Ready")
        self.engine.status = READY["engine"] | {"playing": {"clip": 'my "best"/å 1', "title": "Mål", "artist": "Åke", "position": 0, "length": 60_000}}
        self.shows("Mål", "Åke")
        time.sleep(1.5)
        rows = self.shows("Mål", "L", "R")
        # 3 dB a step: 10 of 12, and 6
        self.assertEqual([[rows[46 - i * 4 + 1][x] for i in range(12)] for x in (230, 246)], [[9] * 9 + [15, 2, 2], [9] * 6 + [2] * 6])
        self.assertIn("stream.capture.sink=true", (self.t / "args").read_text())
        self.assertEqual(self.engine.asked, ['THUMBNAIL RETRIEVE "my \\"best\\"/å 1"'], "once")
        if self.engine.cover:
            # whole, in the middle, black to the left and white to the right
            self.assertEqual([rows[y][5] for y in (0, 23, 45)] + [rows[y][40] for y in (0, 23, 45)], [0, 0, 0, 0, 15, 0])

    @unittest.skipIf(os.geteuid(), "only root becomes somebody else")
    def test_the_picture_and_the_sound_are_not_opened_as_root(self):
        was, panel.WHO = panel.WHO, "nobody"
        self.addCleanup(setattr, panel, "WHO", was)
        out = subprocess.run([sys.executable, "-I", "-c", "import os; print(os.getuid(), os.getgid(), os.getgroups(), os.environ['XDG_RUNTIME_DIR'])"], capture_output=True, text=True, **panel.as_who())
        uid = panel.pwd.getpwnam("nobody").pw_uid
        self.assertEqual(out.stdout.split(), [str(uid), str(panel.pwd.getpwnam("nobody").pw_gid), "[]", f"/run/user/{uid}"], out.stderr)

    def test_a_cover_that_is_no_picture_is_none(self):
        self.engine.cover = b"\xff\xd8 not a picture"
        self.engine.status = READY["engine"] | {"playing": {"clip": "a", "title": "Mål", "artist": None}}
        p = self.start()
        self.shows("Mål")
        time.sleep(1)
        self.assertFalse(any(map(any, [r[60:215] for r in self.shows("Mål")[36:46]])))
        self.assertIsNone(p.poll())

    def test_the_screen_saver_and_a_press_that_wakes_it(self):
        self.env |= {"OVDJ_PANEL_DIM": "2", "OVDJ_PANEL_SAVE": "4"}
        self.start()
        self.shows("Ready")
        time.sleep(1)
        self.assertEqual(max(map(max, self.shows("ovdj.local"))), 15)
        time.sleep(2)
        self.shows("ovdj.local")
        self.assertEqual(max(map(max, self.glass.dots())), 6)
        time.sleep(2)
        self.shows(no=("ovdj.local", "Ready"), within=2)
        self.push()
        self.shows("Ready", within=2)
        self.push()
        self.shows("Pair a phone", within=3)

    def test_a_screen_that_asks_wakes_it_and_gets_its_pin(self):
        self.env |= {"OVDJ_PANEL_DIM": "1", "OVDJ_PANEL_SAVE": "2"}
        self.engine.network = {"wifi": "own", "own": "OV DJ", "password": "wkmfr-tbqzd-hnxya"}
        self.engine.status = READY["engine"] | {"screens": 0}
        self.start()
        time.sleep(4)
        self.shows(no=("ovdj.local", "wkmfr-tbqzd-hnxya"), within=2)
        self.engine.status = READY["engine"] | {"screens": 0, "asking": True}
        self.assertEqual(max(map(max, self.shows("048 213", "Pair a phone", within=3))), 15)
        self.engine.pin = None
        self.shows("Too many wrong PINs", "wait 4 min", within=3)
        self.engine.status = READY["engine"] | {"screens": 1}
        self.shows("Ready", "ovdj.local", within=3)

    def test_the_wifi_is_shown_until_there_is_a_screen(self):
        self.engine.network = {"wifi": "own", "own": "OV DJ", "password": "wkmfr-tbqzd-hnxya"}
        self.engine.status = READY["engine"] | {"screens": 0}
        self.start()
        self.shows("wkmfr-tbqzd-hnxya", "Password for the Wi-Fi", within=20)

    def test_status_has_the_name_that_the_wifi_has_now(self):
        self.engine.network = {"wifi": "own", "own": "OV DJ", "password": "wkmfr-tbqzd-hnxya"}
        (self.t / "network").write_text("wifi own\naddress 10.42.0.1\n")
        self.engine.status = READY["engine"] | {"screens": 0}
        self.start()
        self.shows("wkmfr-tbqzd-hnxya", within=20)
        # from a phone, which comes back on the new one: the file says nothing of it
        self.engine.network = {"wifi": "own", "own": "Norrvik", "password": "wkmfr-tbqzd-hnxya"}
        self.engine.status = READY["engine"] | {"screens": 1}
        time.sleep(2)  # the display has seen that there is one
        self.shows("Ready", no=("Password for the Wi-Fi",))
        self.push(), self.push()
        self.shows("Norrvik, its own", within=3)
        # and while the page is there
        self.engine.network = {"wifi": "own", "own": "Rink 2", "password": "wkmfr-tbqzd-hnxya"}
        self.shows("Rink 2, its own", within=13)
        # the page opened again, sooner than it asks by itself
        self.engine.network = {"wifi": "own", "own": "Rink 4", "password": "wkmfr-tbqzd-hnxya"}
        self.push(), self.push(), self.push()
        self.shows("Rink 4, its own", within=3)
        # from the venue's to its own: at once
        self.engine.network = {"wifi": "own", "own": "Rink 3", "password": "wkmfr-tbqzd-hnxya"}
        (self.t / "network").write_text("wifi own\naddress 10.42.0.1\nvenue Norrvik\n")
        self.shows("Rink 3, its own", within=3)

    def test_ready_has_the_new_name_when_the_last_device_has_gone(self):
        self.engine.network = {"wifi": "own", "own": "OV DJ", "password": "wkmfr-tbqzd-hnxya"}
        self.engine.status = READY["engine"] | {"screens": 0}
        self.start()
        self.shows("wkmfr-tbqzd-hnxya", within=20)
        self.engine.status = READY["engine"] | {"screens": 1}
        time.sleep(2)  # the display has seen that there is one
        self.shows("Ready", no=("Password for the Wi-Fi",))
        self.engine.network = {"wifi": "own", "own": "Norrvik", "password": "bcdfg-hjkmn-pqrst"}
        self.engine.status = READY["engine"] | {"screens": 0}
        self.shows("Norrvik", "bcdfg-hjkmn-pqrst", within=20)

    def test_no_code_for_the_network_that_it_was_on(self):
        """Engine looks at the network every other second, and makes its links for the one that it knows (#840)."""
        self.engine.network = {"wifi": "own", "own": "OV DJ", "password": "wkmfr-tbqzd-hnxya"}
        (self.t / "network").write_text("wifi own\naddress 10.42.0.1\n")
        self.start()
        self.shows("ovdj.local")
        self.push()
        self.shows("Pair a phone", "048 213", within=2)
        time.sleep(panel.SETTLED + 1)
        self.assertEqual(self.engine.links, 1)
        (self.t / "network").write_text("wifi venue\nvenue Norrvik\naddress 192.168.7.31\n")
        time.sleep(3)
        self.assertEqual(self.engine.links, 1, "not before Engine knows")
        without = sum(d > 0 for r in self.shows("Pair a phone", "048 213", within=1) for d in r)
        time.sleep(3)
        self.assertEqual(self.engine.links, 2)
        again = self.engine.links
        self.assertGreater(sum(d > 0 for r in self.shows("Pair a phone", "048 213", within=1) for d in r), without + 200, "the code is there again")
        # an Engine that starts again does not know it yet either
        self.engine.drops = True
        self.shows(no=("Pair a phone",), within=10)
        self.engine.drops = False
        self.shows("Pair a phone", within=5)
        time.sleep(1)
        self.assertEqual(self.engine.links, again)
        time.sleep(panel.SETTLED + 1)
        self.assertEqual(self.engine.links, again + 1)

    def test_the_venues_network_that_is_gone_wakes_it(self):
        self.env |= {"OVDJ_PANEL_DIM": "1", "OVDJ_PANEL_SAVE": "2"}
        self.start()
        self.shows("Ready")
        time.sleep(3)
        self.shows(no=("ovdj.local",), within=1)
        (self.t / "network").write_text("wifi own\nvenue Läktaren 2\naddress 10.42.0.1\n")
        self.shows("Ready", within=3)

    def test_a_new_output_level_is_shown_for_a_moment(self):
        self.start()
        self.shows("Ready", no=("Output level",))
        (self.t / "level").write_text("headphones\n")
        self.shows("Headphones", "Output level", within=3)
        self.shows("Ready", no=("Output level",), within=8)
        self.engine.status = {"screens": 1, "playing": {"title": "Mål", "artist": None}, "sound": True}
        self.shows("Mål")
        (self.t / "level").write_text("line-10\n")
        self.shows("Line (-10)", "Output level", within=3)
        self.shows("Mål", within=8)
        # what is wrong is not covered
        (self.t / "cards").write_text("--- no soundcards ---\n")
        self.shows("No sound")
        (self.t / "level").write_text("mic\n")
        time.sleep(2)
        self.shows("No sound", no=("Output level",))

    def test_a_song_wakes_it(self):
        self.env |= {"OVDJ_PANEL_DIM": "1", "OVDJ_PANEL_SAVE": "2"}
        self.start()
        self.shows("Ready")
        time.sleep(3)
        self.shows(no=("ovdj.local",), within=1)
        self.engine.status = READY["engine"] | {"playing": {"title": "Mål", "artist": None}}
        self.shows("Mål", within=2.5)
        self.engine.status = READY["engine"] | {"game": True}
        self.shows("Ready", within=2.5)
        time.sleep(3)
        self.assertEqual(max(map(max, self.shows("Ready"))), 15, "a game keeps it awake")


if __name__ == "__main__":
    unittest.main()
