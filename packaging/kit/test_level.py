#!/usr/bin/python3
"""How loud the kit's sound card is (#736, RP-230): the numbers, and what PipeWire is told, with stand-ins for its programs."""

import json, math, os, pathlib, subprocess, sys, tempfile, unittest

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import level


# In the place of wpctl and pw-dump. `lost`: so many settings are said to be taken and are not. `pulled`, `stuck`: after so many turns the
# first card is gone, or refuses.
PIPEWIRE = """import json, os, sys
at = os.environ["T"] + "/state"
s = json.load(open(at)); a = sys.argv[1:]; bad = 0
if sys.argv[0].endswith("pw-dump"):
    sink = lambda n, name, v: {"id": n, "type": "PipeWire:Interface:Node", "info": {"props": {"media.class": "Audio/Sink", "node.name": name}, "params": {"Props": [{"channelVolumes": [v, v]}, {}]}}}
    print(json.dumps([sink(int(n), "alsa_output.usb-Creative.analog-stereo", v) for n, v in s["cards"].items()] + [sink(31, "alsa_output.platform-hdmi", 1.0), {"id": 1, "type": "PipeWire:Interface:Core"},
        {"id": 33, "type": "PipeWire:Interface:Metadata", "props": {"metadata.name": "sm-settings"}, "metadata": [{"key": "device.restore-routes", "value": s["restore"]}, {"key": "device.routes.default-sink-volume", "value": s["later"]}]}]))
else:
    s["log"].append(" ".join(a))
    if a[0] == "settings":
        if s["lost"]: s["lost"] -= 1
        else: s["later" if "sink-volume" in a[1] else "restore"] = json.loads(a[2])
    else:
        s["turns"] += 1
        if s["turns"] == s.get("pulled"): s["cards"].pop("30")
        if a[1] not in s["cards"] or (a[1] == "30" and s["turns"] >= s.get("stuck", 10**9)): bad = 3; print(f"Object '{a[1]}' not found", file=sys.stderr)
        else: s["cards"][a[1]] = float(a[2]) ** 3
json.dump(s, open(at, "w")); sys.exit(bad)
"""


class Level(unittest.TestCase):
    has = level.numbers((HERE / "levels").read_text())

    def test_each_choice_is_louder_than_the_one_before(self):
        v = {k: level.volume(k, self.has) for k in ("mic", "headphones", "line-10", "line+4")}
        self.assertLess(v["mic"], v["line-10"])
        self.assertLess(v["headphones"], v["line-10"] / 5)
        self.assertLessEqual(v["line-10"], v["line+4"])
        self.assertEqual(v["line+4"], 1)

    def test_the_levels_are_those_that_gear_prints(self):
        self.assertAlmostEqual(20 * math.log10(self.has["mic"]), -40, delta=0.1)
        self.assertAlmostEqual(20 * math.log10(self.has["line-10"]), -10, delta=0.1)
        self.assertAlmostEqual(20 * math.log10(self.has["line+4"] / 0.7746), 4, delta=0.1)

    def test_a_card_that_can_is_turned_down_to_it(self):
        self.assertAlmostEqual(level.volume("line-10", self.has | {"card": 0.632}), 0.5)

    def test_a_fade_goes_all_the_way_and_never_past(self):
        for at, to in ((1, 0.08), (0.08, 1), (0, 0.5)):
            way = level.steps(at, to)
            self.assertEqual((len(way), way[-1]), (level.STEPS, to))
            self.assertEqual(way, sorted(way, reverse=at > to))

    def give(self, to, now=1.0, later=0.5, **faults):
        """level.py with a made-up PipeWire: two USB cards at `now`. Its exit code, what it did, and how it all is after."""
        with tempfile.TemporaryDirectory() as t:
            t = pathlib.Path(t)
            (t / "state").write_text(json.dumps({"cards": {"30": now, "32": now}, "later": later, "restore": True, "log": [], "turns": 0, "lost": 0} | faults))
            for name in ("wpctl", "pw-dump"):
                (t / name).write_text(f"#!{sys.executable}\n" + PIPEWIRE)
                (t / name).chmod(0o755)
            r = subprocess.run([sys.executable, HERE / "level.py", "set", str(to)], capture_output=True, text=True, env=os.environ | {"T": str(t), "PATH": f"{t}:{os.environ['PATH']}"})
            return r, json.loads((t / "state").read_text())

    def test_only_usb_cards_are_turned_and_the_later_ones_first(self):
        r, s = self.give(0.064)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(s["log"][:2], ["settings device.restore-routes false", "settings device.routes.default-sink-volume 0.064000"])
        self.assertEqual({l.split()[1] for l in s["log"] if "set-volume" in l}, {"30", "32"})
        self.assertEqual(s["log"][-1], "set-volume 32 0.4000")
        self.assertEqual((s["later"], s["restore"]), (0.064, False))

    def test_when_it_gets_louder_the_later_ones_are_last(self):
        r, s = self.give(1.0, now=0.08, later=0.08)
        self.assertEqual((r.returncode, s["later"]), (0, 1.0), r.stderr)
        self.assertIn("settings", s["log"][-1])

    def test_a_setting_that_is_lost_is_set_again(self):
        r, s = self.give(0.064, lost=3)
        self.assertEqual((r.returncode, s["later"], s["restore"]), (0, 0.064, False), r.stderr)

    def test_a_setting_that_is_never_taken_is_refused_and_all_is_as_it_was(self):
        r, s = self.give(1.0, now=0.08, later=0.08, lost=10**6)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("does not take", r.stderr)
        self.assertEqual((s["later"], s["restore"]), (0.08, True))
        for v in s["cards"].values():
            self.assertAlmostEqual(v, 0.08, delta=0.001)

    def test_a_card_that_is_pulled_in_the_fade_is_passed_over(self):
        for to, was in ((1.0, 0.08), (0.08, 1.0)):
            r, s = self.give(to, now=was, later=was, pulled=14)
            self.assertEqual((r.returncode, list(s["cards"]), s["later"]), (0, ["32"], to), r.stderr)
            self.assertAlmostEqual(s["cards"]["32"], to, delta=0.001)

    def test_a_card_that_refuses_puts_all_back(self):
        for to, was in ((1.0, 0.08), (0.08, 1.0)):
            r, s = self.give(to, now=was, later=was, stuck=14)
            self.assertNotEqual(r.returncode, 0)
            self.assertEqual((s["later"], s["restore"]), (was, True))
            self.assertAlmostEqual(s["cards"]["32"], was, delta=0.001)

    def test_without_pipewire_it_fails_and_says_so(self):
        r = subprocess.run([sys.executable, HERE / "level.py", "set", "1"], env={"PATH": "/nowhere"}, capture_output=True, text=True)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("pw-dump", r.stderr)


if __name__ == "__main__":
    unittest.main()
