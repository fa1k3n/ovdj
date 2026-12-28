#!/usr/bin/python3
"""Tests the display, the lamp and the button of the kit's box (#532) with files for the hardware and a stand-in for the engine.
Requirements: RP-208, RP-209, RP-213."""

import importlib.util, importlib.machinery, json, os, pathlib, signal, socketserver, struct, subprocess, sys, tempfile, threading, time, unittest

HERE = pathlib.Path(__file__).resolve().parent / "hardware"
PANEL = HERE / "ovdj-panel"
loader = importlib.machinery.SourceFileLoader("panel", str(PANEL))
sys.dont_write_bytecode = True
panel = importlib.util.module_from_spec(importlib.util.spec_from_loader("panel", loader))
loader.exec_module(panel)

READY = {"engine": {"screens": 2, "playing": None, "sound": True}, "waited": 0, "update": None, "card": True, "addresses": ["10.42.0.1"]}


def font(path):
    """Each letter's rows are its own number, so that a picture can be read back."""
    letters = [chr(c) for c in range(32, 127)] + list("åäöÅÄÖ…♪")
    table = b"".join(struct.pack("<HH", ord(c), 0xFFFF) for c in letters)
    glyphs = b"".join(bytes([i + 1]) * 16 for i in range(len(letters)))
    path.write_bytes(b"\x36\x04\x02\x10" + glyphs.ljust(256 * 16, b"\0") + table + b"\xff\xff" * (256 - len(letters)))
    return letters


def on_display(sent, letters):
    """What the display would show of the bytes sent to it, as rows of text; and whether it is on."""
    ram, column, on, i = {}, 0, False, 0
    while i < len(sent):
        if sent[i] == 0x40:
            ram[63 - column] = sent[i + 1:i + 17]
            i += 17
        elif sent[i:i + 2] == b"\x00\xb0":
            column = sent[i + 2] | (sent[i + 3] & 0x0F) << 4
            i += 4
        elif sent[i:i + 2] == b"\x00\xaf":
            on, i = True, i + 2
        else:
            assert sent[i:].startswith(b"\x00" + panel.Display.START), sent[i:i + 8]
            i += 1 + len(panel.Display.START)
    back = {int(f"{n + 1:08b}"[::-1], 2): c for n, c in enumerate(letters)} | {0: " "}
    return ["".join(back[b] for b in ram[r * 16 + 5]).rstrip() for r in range(4)], on


class Engine(socketserver.ThreadingTCPServer):
    allow_reuse_address = daemon_threads = True
    status = READY["engine"]

    class RequestHandlerClass(socketserver.StreamRequestHandler):
        def handle(self):
            for line in self.rfile:
                if line.startswith(b"HELLO"):
                    self.wfile.write(b"201 HELLO OK\r\n{}\r\n")
                else:
                    self.wfile.write(b"201 STATUS OK\r\n" + json.dumps(self.server.status).encode() + b"\r\n")


class Panel(unittest.TestCase):
    def test_every_text_fits_in_both_languages(self):
        for text, swedish in panel.SWEDISH.items():
            for t in (text, swedish):
                self.assertLessEqual(len(t.format(999)), panel.LETTERS, t)

    def test_ready(self):
        rows, lamp = panel.says(READY)
        self.assertEqual((rows, lamp), (["OV DJ Engine", "ovdj.local", "10.42.0.1", "2 screens"], "on"))
        self.assertEqual(panel.says(READY, sv=True)[0][3], "2 skärmar")
        self.assertEqual(panel.says(READY | {"engine": {"screens": 1}})[0][3], "1 screen")
        self.assertEqual(panel.says(READY | {"addresses": []})[0][2], "no network")
        two = READY | {"addresses": ["10.42.0.1", "192.168.100.200"]}
        self.assertEqual([panel.says(two, turn=t)[0][2] for t in (0, 1, 2)], ["10.42.0.1", "192.168.100.200", "10.42.0.1"])

    def test_what_plays_takes_turns_with_the_screens(self):
        now = READY | {"engine": READY["engine"] | {"playing": {"title": "A title that is far too long", "artist": "Åke"}}, "update": "waiting"}
        self.assertEqual([panel.says(now, turn=t)[0][3] for t in range(5)], ["2 screens", "♪ A title that…", "Åke", "Update waits", "2 screens"])

    def test_the_lamp(self):
        for change, lamp in (({"engine": None}, "blink"), ({"engine": None, "waited": 500}, "fault"), ({"update": "installing"}, "blink"), ({"update": "restarting", "engine": None, "waited": 500}, "blink"),
                ({"update": "updated"}, "on"), ({"card": False}, "fault"), ({"engine": {"sound": False}}, "fault")):
            self.assertEqual(panel.says(READY | change)[1], lamp, change)

    def test_a_missing_sound_card_is_said(self):
        self.assertEqual(panel.says(READY | {"card": False})[0], ["No sound:", "USB sound card", "is missing", "10.42.0.1"])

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
        quiet, busy, game = {"playing": None, "game": False}, {"playing": {"title": "a"}}, {"playing": None, "game": True}
        for engine, update, first, second in ((quiet, None, "shut", "shut"), (busy, None, "ask", "shut"), (game, None, "ask", "shut"), (busy, "installing", "no", "no"),
                (quiet, "restarting", "no", "no"), (quiet, "waiting", "shut", "shut"), (None, None, "shut", "shut"), ({}, None, "shut", "shut")):
            self.assertEqual((panel.pressed(engine, update, False), panel.pressed(engine, update, True)), (first, second), (engine, update))


class Whole(unittest.TestCase):
    """The program itself, with files for the bus, the lamp and the button."""

    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.t = pathlib.Path(t.name)
        self.letters = font(self.t / "font")
        self.lamp = self.t / "leds/ACT"
        self.lamp.mkdir(parents=True)
        self.bus = self.t / "bus"
        self.bus.write_bytes(b"")
        (self.t / "cards").write_text(" 1 [S3 ]: USB-Audio - Sound Blaster Play! 3\n")
        self.engine = Engine(("127.0.0.1", 0), Engine.RequestHandlerClass)
        threading.Thread(target=self.engine.serve_forever, daemon=True).start()
        self.addCleanup(self.engine.server_close)
        self.addCleanup(self.engine.shutdown)
        self.button = self.t / "button"
        self.button.write_text("0")
        self.env = os.environ | {"OVDJ_PANEL_BUTTON": str(self.button), "OVDJ_PANEL_POWEROFF": f"touch {self.t}/down",
            "OVDJ_PANEL_BUS": str(self.bus), "OVDJ_PANEL_GPIO": str(self.t / "none"), "OVDJ_PANEL_LAMPS": str(self.t / "leds"), "OVDJ_PANEL_FONT": str(self.t / "font"),
            "OVDJ_PANEL_CARDS": str(self.t / "cards"), "OVDJ_UPDATE_STATE": str(self.t / "update"), "OVDJ_KIT_COUNTRY": str(self.t / "country"), "OVDJ_KIT_PORT": str(self.engine.server_address[1])}

    def start(self):
        p = subprocess.Popen([sys.executable, PANEL], env=self.env, stdout=subprocess.PIPE, text=True)
        self.addCleanup(lambda: (p.kill(), p.wait(), p.stdout.close()))
        return p

    def shows(self, *rows, within=15):
        end = time.monotonic() + within
        while True:
            try:
                now = on_display(self.bus.read_bytes(), self.letters)
            except (KeyError, IndexError):
                now = None  # in the middle of a picture
            if now and now[1] and all(r in now[0] for r in rows):
                return
            self.assertLess(time.monotonic(), end, f"{rows} are not on the display: {now}")
            time.sleep(0.05)

    def push(self):
        time.sleep(0.2)  # it has to be seen up first, also by a panel that has just started
        for held in "10":
            new = self.t / "button.new"
            new.write_text(held)
            new.rename(self.button)
            time.sleep(0.15)

    def test_a_press_shuts_down_when_nothing_plays(self):
        self.start()
        self.shows("ovdj.local")
        self.push()
        self.shows("Shutting down …", "Do not switch")
        self.assertTrue((self.t / "down").exists())
        time.sleep(2.5)
        self.shows("Shutting down …", within=1)

    def test_a_press_in_a_game_asks_for_a_second(self):
        self.engine.status = READY["engine"] | {"playing": {"title": "Mål", "artist": None}, "game": True}
        self.start()
        self.shows("ovdj.local")
        self.push()
        self.shows("Music plays", "Press again", "to shut down", within=2)
        # nobody does: all is as before, and the next one is a first press again
        self.shows("ovdj.local", within=5.5)
        self.engine.status = READY["engine"] | {"game": True}
        self.push(), self.push()  # a double tap
        self.shows("A game is on", within=2)
        time.sleep(1)
        self.assertFalse((self.t / "down").exists())
        self.push()
        self.shows("Shutting down …", within=2)
        self.assertTrue((self.t / "down").exists())

    def test_a_press_while_it_updates_does_nothing(self):
        (self.t / "update").write_text('{"state":"installing"}')
        self.start()
        self.shows("Updating")
        self.push()
        time.sleep(2.5)
        self.shows("Updating", within=1)
        self.assertFalse((self.t / "down").exists())

    def test_a_shutdown_that_fails_is_no_end(self):
        self.env["OVDJ_PANEL_POWEROFF"] = "false"
        p = self.start()
        self.shows("ovdj.local")
        self.push()
        self.shows("ovdj.local", within=5)
        self.assertIsNone(p.poll())

    def last(self, why):
        self.bus.write_bytes(b"")
        subprocess.run([sys.executable, PANEL, "off", why], env=self.env, check=True)

    def test_it_follows_the_engine(self):
        p = self.start()
        self.shows("OV DJ Engine", "ovdj.local", "2 screens")
        self.assertEqual((self.lamp / "trigger").read_text(), "none")
        (self.t / "update").write_text('{"state":"installing"}')
        self.shows("Updating", "Do not switch", "off")
        (self.t / "update").write_text('{"state":"updated"}')
        (self.t / "cards").write_text("--- no soundcards ---\n")
        self.shows("USB sound card", "is missing")
        (self.t / "cards").write_text(" 1 [S3 ]: USB-Audio - Sound Blaster Play! 3\n")
        self.engine.status = {"screens": 0, "playing": {"title": "Mål", "artist": None}, "sound": True}
        self.shows("♪ Mål")
        # stopped at the end of the day, it leaves the display for what comes last
        p.send_signal(signal.SIGTERM)
        p.wait()
        (self.t / "country").write_text("options cfg80211 ieee80211_regdom=SE\n")
        self.last("poweroff")
        self.shows("Nu kan du", "stänga av")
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
        self.bus.write_bytes(b"")
        self.shows("ovdj.local")
        self.assertIsNone(p.poll())


if __name__ == "__main__":
    unittest.main()
