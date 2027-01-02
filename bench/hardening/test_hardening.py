"""python3 bench/hardening/test_hardening.py: the harness itself, with no engine: the framing, the screen that goes by events, the
shrinking, and that a seed is the same game every time (#352)."""
import contextlib, copy, io, sys, time, unittest
from unittest import mock

sys.dont_write_bytecode = True
import attacks, fuzz
from engine import Broken, Client, quote
from screen import Screen, kept


def client():
    c = Client.__new__(Client)
    c.web, c.buf, c.n, c.events, c.replies, c.loose, c.partial, c.on_event, c.on_reply, c.tag = False, b"", 0, [], {}, [], None, None, None, "t"
    return c


def lane(**more):
    return {"name": "Goal", "resume": False, "auto": False, "mix": 0, "loop": False, "volume": 1.0, "foreground": None, "suspended": None, "background": None, "waiting": [], "played": [],
            "starts": {}, "ends": {}, **more}


STATE = {"channels": {"1": {"name": "Music", "duck": 1.0, "layers": {"60": lane()}}}, "points": {}, "gains": {}, "levels": {}, "master": {"volume": 1.0}, "session": {"name": None, "modified": False}, "match": {}}


def screen():
    s = Screen.__new__(Screen)
    s.c, s.seq, s.at, s.again, s.moved, s.gaps, s.state = client(), None, {}, [], False, {}, copy.deepcopy(STATE)
    return s


class Framing(unittest.TestCase):
    def test_replies_events_and_lists(self):
        c = client()
        for l in ["RES a 201 INFO OK", "{}", "101 PLAY", '{"layer":"1-60"}', "RES b 200 CLS OK", "goals/a 1", "", "RES c 403 PLAY ERROR no", "400 ERROR", "FOO", "RES d 202 PLAY OK"]:
            c.line(l)
        self.assertEqual([c.replies[k][1] for k in "abcd"], [["{}"], ["goals/a 1"], [], []])
        self.assertEqual((c.events[0][0], c.loose), ("PLAY", [("400 ERROR", ["FOO"])]))

    def test_what_is_no_line_of_ovcp_is_a_fault(self):
        with self.assertRaises(Broken):
            client().line("hello")
        c = client()
        c.line("101 LANE")
        with self.assertRaises(Broken):
            c.line("not JSON")

    def test_quotes(self):
        self.assertEqual(quote('a "b"\\\n'), '"a \\"b\\"\\\\\\n"')


class OneScreen(unittest.TestCase):
    def test_a_song_from_its_press_to_its_end(self):
        s, now = screen(), time.monotonic()
        s.event("PLAY", {"seq": 1, "layer": "1-60", "clip": "goals/a", "position": 0, "length": 2000}, now)
        real = copy.deepcopy(STATE)
        real["channels"]["1"]["layers"]["60"]["foreground"] = {"clip": "goals/a", "length": 2000, "paused": False, "position": 500}
        s.compare(real, now + .5)
        with self.assertRaisesRegex(Broken, "position"):
            s.compare(real, now + 1.8)
        s.gaps["1-60"] = 1  # the event lay unread for up to a second
        s.compare(real, now + 1.8)
        s.event("END", {"seq": 2, "layer": "1-60"}, now)
        s.compare(copy.deepcopy(STATE), now)

    def test_a_change_nobody_was_told_of_and_an_event_that_is_lost(self):
        s, real = screen(), copy.deepcopy(STATE)
        real["channels"]["1"]["layers"]["60"]["name"] = "Other"
        with self.assertRaisesRegex(Broken, "lane name"):
            s.compare(real, 0)
        s.event("GAIN", {"seq": 1, "clip": "goals/a", "db": 1}, 0)
        with self.assertRaisesRegex(Broken, "seq"):
            s.event("GAIN", {"seq": 3, "clip": "goals/a", "db": 2}, 0)

    def test_what_a_restart_keeps_is_where_a_song_is_no_more_than_that_it_is_there(self):
        a, b = copy.deepcopy(STATE), copy.deepcopy(STATE)
        a["channels"]["1"]["layers"]["60"]["foreground"] = {"clip": "goals/a", "length": 1, "paused": False}
        b["channels"]["1"]["layers"]["60"]["background"] = {"clip": "goals/a", "seek": 0}
        self.assertEqual(kept(a), kept(b))


class Games(unittest.TestCase):
    def test_a_seed_is_one_game(self):
        self.assertEqual(fuzz.game(7), fuzz.game(7))
        self.assertNotEqual(fuzz.game(7), fuzz.game(8))

    def test_shrinking_leaves_what_it_takes(self):
        steps = [{"line": str(i), "wait": 5} for i in range(40)]
        left = fuzz.shrink(steps, lambda s: {"7", "31"} <= {x["line"] for x in s}, 200)
        self.assertEqual(left, [{"line": "7", "wait": 0}, {"line": "31", "wait": 0}])

class Known(unittest.TestCase):
    def test_only_a_fault_that_is_listed_does_not_fail_the_run(self):
        def pulls():
            raise Broken("lost", "1:\n  no event in 3 s")
        for known, word, fails in ({}, "BROKEN", True), ({"pulls": ("#1", "no event")}, "KNOWN", False), ({"pulls": ("#1", "too late")}, "BROKEN", True):
            with mock.patch.object(sys, "argv", ["x"]), mock.patch.object(attacks, "wait_for_builds"), contextlib.redirect_stdout(io.StringIO()) as out, self.assertRaises(SystemExit) as e:
                attacks.main([pulls], known)
            self.assertEqual((out.getvalue().split()[0], e.exception.code), (word, fails))

    def test_a_run_of_games_fails_on_a_new_fault_and_not_on_one_that_has_an_issue(self):
        for played, fails in (({"games": 9}, False), ({"games": 9, "restart: here": 1}, False), ({"games": 9, "restart: here": 1, "crash": 1}, True), ({"games": 9, "harness": 1}, True), ({}, True)):
            with mock.patch.object(fuzz, "OPEN", {"restart: here": "#1"}), contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(fuzz.verdict(fuzz.Counter(played)), fails, played)


if __name__ == "__main__":
    unittest.main()
