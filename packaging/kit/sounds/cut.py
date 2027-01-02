#!/usr/bin/env python3
"""Cuts the kit's recordings out of their sources (#1018). Run by hand, when one is replaced; the FLAC files beside this are what it made.

    packaging/kit/sounds/cut.py FOLDER     FOLDER has the sources, as 528799.mp3: see CREDITS.md

Needs numpy, ffmpeg and flac (or ffmpeg alone).
"""
import subprocess
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import samples  # noqa: E402

# file, title, source, who recorded it, from and to (s), the fade in and the fade out (s)
CUTS = [
    ("goal-cheer", "Cheer", 528799, "D.jones", 4.0, 15.5, 0.06, 5.5),
    ("applause", "Applause", 707871, "SykerOfficial", 0.3, 10.8, 0.01, 3.5),
    ("arena-horn", "Goal horn", 352374, "Kinoton", 12.2, 21.5, 0.02, 3.0),
    ("air-horn", "Air horn", 131930, "mcpable", 0.35, 2.35, 0.005, 0.25),
]

if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    for file, title, source, who, a, b, up, down in CUTS:
        raw = subprocess.run(["ffmpeg", "-v", "error", "-i", f"{sys.argv[1]}/{source}.mp3", "-ac", "2", "-ar", str(samples.RATE), "-f", "f32le", "-"], capture_output=True, check=True).stdout
        x = np.frombuffer(raw, np.float32).reshape(-1, 2).astype(float)[int(a * samples.RATE) : int(b * samples.RATE)]
        x = x * np.clip(np.arange(len(x)) / samples.RATE / up, 0, 1)[:, None]
        n = int(down * samples.RATE)
        x[-n:] *= (np.cos(np.linspace(0, np.pi, n)) / 2 + 0.5)[:, None]
        samples.write(HERE / f"{file}.flac", samples.level(x), title, None, f"{who} (CC0, freesound.org/s/{source})")
