#!/usr/bin/env python3
"""The kit's sample songs (#147), made here from nothing but arithmetic, so they are ours to give away.

    packaging/kit/samples.py OUT      writes OUT/music/…/*.flac and OUT/kit.json, the game that plays them

The same songs come out every time. Needs numpy, and flac (or ffmpeg) for the files.
"""
import json
import shutil
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

import numpy as np

RATE = 44100
MINOR, MAJOR = [0, 3, 5, 7, 10], [0, 2, 4, 7, 9]  # the five notes a melody walks on


def hz(note):
    return 440.0 * 2 ** ((note - 69) / 12)


def env(n, attack, fall):
    t = np.arange(n) / RATE
    return np.minimum(1, t / attack) * np.exp(-t * fall)


def soft(x, width):
    """A plain low pass: the mean over `width` samples, twice."""
    k = np.ones(width) / width
    return np.convolve(np.convolve(x, k, "same"), k, "same")


def saw(note, secs, spread=0.0):
    t = np.arange(int(secs * RATE)) / RATE
    return sum(2 * ((hz(note) * (1 + d) * t) % 1) - 1 for d in (-spread, 0, spread)) / 3


class Song:
    def __init__(self, seed, secs):
        self.rng = np.random.default_rng(seed)
        self.mix = np.zeros((int(secs * RATE), 2))

    def put(self, at, sound, level, pan=0.0):
        a = int(at * RATE)
        sound = sound[: max(0, len(self.mix) - a)]
        self.mix[a : a + len(sound), 0] += sound * level * (1 - max(0, pan))
        self.mix[a : a + len(sound), 1] += sound * level * (1 + min(0, pan))

    def noise(self, secs):
        return self.rng.uniform(-1, 1, int(secs * RATE))

    def done(self, tail=0.4):
        n = int(tail * RATE)
        self.mix[-n:] *= np.linspace(1, 0, n)[:, None]
        x = np.tanh(self.mix * 1.2)
        return x / np.abs(x).max() * 0.85


def tune(seed, bpm, key, chords, scale, bars, intro, drive, drums=True):
    """A song: `intro` bars of chords alone, then all of it. Gives its samples and where the hook starts (ms)."""
    beat = 60 / bpm
    bar = 4 * beat
    s = Song(seed, bars * bar + 0.6)
    t = np.arange(int(0.3 * RATE)) / RATE
    kick = np.sin(2 * np.pi * (48 * t + 9 * (1 - np.exp(-t * 32)))) * np.exp(-t * 11)
    n = s.noise(0.22)
    snare = (n - soft(n, 9)) * env(len(n), 0.001, 20) + 0.5 * np.sin(2 * np.pi * 190 * np.arange(len(n)) / RATE) * env(len(n), 0.001, 28)
    n = s.noise(0.07)
    hat = (n - soft(n, 4)) * env(len(n), 0.001, 70)
    # two bars of melody, sung again and again, with another ending every other time
    steps = [int(s.rng.integers(0, 5))]
    for _ in range(15):
        steps.append(int(np.clip(steps[-1] + s.rng.integers(-2, 3), 0, 8)))
    rests = s.rng.random(16) < 0.28
    rests[0] = False
    for b in range(bars):
        at, root = b * bar, key + chords[b % len(chords)]
        full = b >= intro
        third = 3 if (chords[b % len(chords)] in (0, 5)) == (scale is MINOR) else 4
        for i, note in enumerate((0, third, 7, 12)):
            c = soft(saw(root + 12 + note, bar, 0.004), 22 if full else 40)
            s.put(at, c * env(len(c), 0.02, 0.5), 0.16, (-0.5, 0.5, -0.2, 0.2)[i])
        if not full:
            continue
        for e in range(8):
            x = soft(saw(root - 12 + (12 if drive > 1 and e % 4 == 3 else 0), beat / 2), 16)
            s.put(at + e * beat / 2, x * env(len(x), 0.004, 5), 0.5)
            i = (b % 2) * 8 + e
            if not rests[i]:
                step = steps[i] + (2 if b % 4 == 3 and e > 4 else 0)
                note = key + 24 + 12 * (step // 5) + scale[step % 5]
                x = soft(np.sign(np.sin(2 * np.pi * hz(note) * np.arange(int(beat * 0.9 * RATE)) / RATE)), 7)
                s.put(at + e * beat / 2, x * env(len(x), 0.006, 4.5), 0.17, 0.15)
                s.put(at + e * beat / 2 + beat * 0.75, x * env(len(x), 0.006, 6), 0.05, -0.6)
        if drums:
            for q in range(4):
                s.put(at + q * beat, kick, 0.8 if drive > 1 or q % 2 == 0 else 0.45)
                if q % 2:
                    s.put(at + q * beat, snare, 0.5)
                for h in range(2):
                    s.put(at + (q + h / 2) * beat, hat, 0.16 if h else 0.1, 0.3)
            if b % 4 == 3:
                for r in range(4):
                    s.put(at + (3 + r / 4) * beat, snare, 0.2 + 0.1 * r)
    return s.done(), round(intro * bar * 1000)


def horn():
    s = Song(1, 2.6)
    for note, pan in ((46, -0.3), (50, 0.3), (53, 0)):
        x = soft(saw(note, 2.4, 0.006), 12)
        s.put(0, x * np.minimum(1, np.arange(len(x)) / RATE / 0.05), 0.5, pan)
    return s.done(0.25)


def drum_roll():
    s = Song(2, 3.0)
    n = s.noise(0.12)
    hit = (n - soft(n, 9)) * env(len(n), 0.001, 30)
    for i in range(46):
        s.put(i * 0.055, hit, 0.15 + 0.5 * i / 46, 0.2 * (-1) ** i)
    s.put(2.55, s.noise(0.4) * env(int(0.4 * RATE), 0.001, 9), 0.9)
    return s.done(0.2)


def cheer():
    s = Song(3, 5.0)
    n = s.noise(5)
    t = np.arange(len(n)) / RATE
    crowd = soft(n, 24) - soft(n, 90)
    s.put(0, crowd * np.minimum(1, t / 0.7) * np.exp(-np.maximum(0, t - 2.5) * 0.9), 3.0)
    for _ in range(260):
        c = s.noise(0.02)
        s.put(float(s.rng.uniform(0.3, 4.3)), (c - soft(c, 5)) * env(len(c), 0.001, 200), 0.3, float(s.rng.uniform(-0.8, 0.8)))
    return s.done(1.2)


# file, title, genre, then tune()'s: seed, tempo, key, chords, scale, bars, intro, drive
SONGS = [
    ("goals/red-light", "Red Light", "Rock", 11, 138, 40, (0, 8, 3, 10), MINOR, 22, 4, 2),
    ("goals/top-shelf", "Top Shelf", "Rock", 12, 146, 43, (0, 5, 8, 7), MINOR, 22, 4, 2),
    ("away/quiet-bench", "Quiet Bench", "Electronic", 13, 96, 45, (0, 5, 0, 7), MINOR, 10, 1, 1),
    ("penalty/two-minutes", "Two Minutes", "Rock", 14, 112, 38, (0, 0, 5, 3), MINOR, 12, 2, 1),
    ("powerplay/one-man-up", "One Man Up", "Electronic", 15, 128, 41, (0, 3, 8, 10), MINOR, 18, 2, 2),
    ("break/blue-line", "Blue Line", "Electronic", 16, 120, 45, (0, 9, 5, 7), MAJOR, 20, 0, 2),
    ("break/fresh-ice", "Fresh Ice", "Rock", 17, 126, 43, (0, 7, 9, 5), MAJOR, 22, 0, 2),
    ("break/line-change", "Line Change", "Electronic", 18, 118, 40, (0, 5, 9, 7), MAJOR, 20, 0, 1),
    ("intermission/zamboni", "Zamboni", "Electronic", 19, 92, 41, (0, 9, 2, 7), MAJOR, 26, 2, 1),
    ("intermission/warm-coffee", "Warm Coffee", "Electronic", 20, 84, 38, (0, 4, 5, 7), MAJOR, 22, 2, 1),
]
EFFECTS = [("sfx/goal-horn", "Goal horn", horn), ("sfx/drum-roll", "Drum roll", drum_roll), ("sfx/cheer", "Cheer", cheer)]
ARTIST = "OV DJ samples"


def write(path, samples, title, genre):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as d:
        raw = Path(d) / "a.wav"
        with wave.open(str(raw), "wb") as w:
            w.setnchannels(2), w.setsampwidth(2), w.setframerate(RATE)
            w.writeframes((samples * 32767).astype("<i2").tobytes())
        tags = {"TITLE": title, "ARTIST": ARTIST, **({"GENRE": genre} if genre else {})}
        if shutil.which("flac"):
            cmd = ["flac", "--silent", "--force", "--best", *(f"--tag={k}={v}" for k, v in tags.items()), "-o", str(path), str(raw)]
        else:
            cmd = ["ffmpeg", "-loglevel", "error", "-y", "-i", str(raw), *(x for k, v in tags.items() for x in ("-metadata", f"{k}={v}")), str(path)]
        subprocess.run(cmd, check=True)


def lane(addr, name, color, icon, clips, loop=False, pad=False):
    return {"lane": addr, "name": name, "color": color, "icon": icon, "resume": loop, "auto": loop, "mix": 2000 if loop else 0, "loop": loop, "pad": pad, "clips": clips}


def main(out):
    hook = {}
    for file, title, genre, *how in SONGS:
        samples, hook[file] = tune(*how)
        write(out / "music" / f"{file}.flac", samples, title, genre)
    for file, title, make in EFFECTS:
        write(out / "music" / f"{file}.flac", make(), title, None)
    # a goal, a penalty and a power play start where the song takes off, not at its intro
    at = lambda f: {"clip": f, "seek": hook[f]} if hook[f] else f
    folder = lambda d: [f for f, *_ in SONGS if f.startswith(d + "/")]
    game = {
        "format": "rinkdj-game-type", "version": 1, "name": "OV DJ kit",
        "description": "A normal match with the kit's sample songs. Put your own songs in the lanes in Media.",
        "lanes": [
            lane("1-10", "Intermission", "#4ad07a", "loop", folder("intermission"), loop=True),
            lane("1-20", "Break music", "#a99cf0", "pause", folder("break"), loop=True),
            lane("1-30", "Power play", "#f0c94a", "bolt", [at(f) for f in folder("powerplay")]),
            lane("1-40", "Penalty", "#e58bb7", "whistle", [at(f) for f in folder("penalty")]),
            lane("1-50", "Away goal", "#5fe0d4", "net", folder("away")),
            lane("1-60", "Home goal", "#f0a050", "puck", [at(f) for f in folder("goals")]),
            *(lane(f"2-{10 * (i + 1)}", title, "#f08a6a", icon, [file], pad=True)
              for i, ((file, title, _), icon) in enumerate(zip(EFFECTS, ("horn", "drum", "crowd")))),
        ],
    }
    (out / "kit.json").write_text(json.dumps(game, indent=2) + "\n")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(Path(sys.argv[1]))
