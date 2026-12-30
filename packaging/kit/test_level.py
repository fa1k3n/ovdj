#!/usr/bin/python3
"""How loud the kit's sound card is (#736, RP-LEVEL): the numbers, and what PipeWire is told, with stand-ins for its programs."""

import json, math, os, pathlib, subprocess, sys, tempfile, unittest

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import level


def sink(n, name, *volumes):
    return {"id": n, "type": "PipeWire:Interface:Node", "info": {"props": {"media.class": "Audio/Sink", "node.name": name}, "params": {"Props": [{"channelVolumes": list(volumes)}, {}]}}}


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

    def test_only_usb_cards_are_turned_and_the_later_ones_first(self):
        with tempfile.TemporaryDirectory() as t:
            t = pathlib.Path(t)
            (t / "dump").write_text(json.dumps([sink(30, "alsa_output.usb-Creative.analog-stereo", 1.0, 1.0), sink(31, "alsa_output.platform-hdmi", 1.0), {"id": 1, "type": "PipeWire:Interface:Core"}]))
            for name, more in (("wpctl", ""), ("pw-dump", 'cat "$T/dump"')):
                (t / name).write_text(f'#!/bin/sh\necho "{name} $*" >>"$T/log"\n{more}\n')
                (t / name).chmod(0o755)
            subprocess.run([sys.executable, HERE / "level.py", "set", "0.064"], check=True, env=os.environ | {"T": str(t), "PATH": f"{t}:{os.environ['PATH']}"})
            log = (t / "log").read_text().splitlines()
        self.assertEqual(log[:2], ["wpctl settings device.restore-routes false", "wpctl settings device.routes.default-sink-volume 0.064000"])
        turned = [l.split() for l in log if "set-volume" in l]
        self.assertEqual({l[2] for l in turned}, {"30"})
        self.assertEqual(turned[-1][3], "0.4000")

    def test_without_pipewire_it_fails_and_says_so(self):
        r = subprocess.run([sys.executable, HERE / "level.py", "set", "1"], env={"PATH": "/nowhere"}, capture_output=True, text=True)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("wpctl", r.stderr)


if __name__ == "__main__":
    unittest.main()
