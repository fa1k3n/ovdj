#!/usr/bin/env python3
"""The kit's sounds (#1018): all there, as loud as each other, and each one's source and licence written down.

    packaging/kit/test_samples.py OUT     what samples.py made there
"""
import json
import subprocess
import sys
import unittest
from pathlib import Path

import numpy as np

import organ
import samples

OUT = None


def read(path):
    how = ["flac", "-dcs", "--force-raw-format", "--endian=little", "--sign=signed", str(path)] if samples.shutil.which("flac") else ["ffmpeg", "-v", "error", "-i", str(path), "-f", "s16le", "-"]
    return np.frombuffer(subprocess.run(how, capture_output=True, check=True).stdout, "<i2").reshape(-1, 2) / 32768


class Sounds(unittest.TestCase):
    def setUp(self):
        self.game = json.loads((OUT / "kit.json").read_text())
        self.lanes = {lane["name"]: lane for lane in self.game["lanes"]}

    def test_every_sound_of_the_game_is_there_and_none_besides(self):
        named = {c if isinstance(c, str) else c["clip"] for lane in self.game["lanes"] for c in lane["clips"]}
        self.assertEqual(named, {str(f.relative_to(OUT / "music").with_suffix("")) for f in (OUT / "music").rglob("*.flac")})
        self.assertTrue({"Organ", "Goal horn", "Air horn", "Cheer", "Applause"} <= set(self.lanes))
        self.assertEqual(len(self.lanes["Organ"]["clips"]), 8)

    def test_as_loud_as_the_songs_and_no_peak_cut_off(self):
        for file in [f for f, *_ in organ.CUES] + [f for f, _, _, make in samples.EFFECTS if not make]:
            x = read(OUT / "music" / f"{file}.flac")
            self.assertAlmostEqual(samples.loudness(x), samples.LOUD, delta=0.3, msg=file)
            self.assertLess(np.abs(x).max(), 0.9, file)
            self.assertLess(len(x) / samples.RATE, 20, file)

    def test_a_press_is_heard_at_once(self):
        for file in [f for f, *_ in organ.CUES] + [f for f, _, _, make in samples.EFFECTS if not make]:
            x = read(OUT / "music" / f"{file}.flac")
            self.assertGreater(np.sqrt((x[: int(0.25 * samples.RATE)] ** 2).mean()), 0.03, file)

    def test_each_has_its_line_in_the_credits(self):
        said = (OUT / "CREDITS.md").read_text()
        for file, *_ in organ.CUES:
            self.assertIn(file.split("/")[1], said)
        rows = {row.split("`")[1]: row for row in said.splitlines() if row.startswith("| `sfx/")}
        self.assertEqual(set(rows), {f for f, _, _, make in samples.EFFECTS if not make})
        for row in rows.values():
            self.assertRegex(row, r"<https://freesound\.org/s/\d+/>")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    OUT = Path(sys.argv.pop())
    unittest.main()
