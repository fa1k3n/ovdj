#!/usr/bin/env python3
"""The kit's sample songs (#147) and its organ (organ.py, #1018), made here from nothing but arithmetic, so they are ours to give away;
and the crowd and the horns, which are recordings that are free to give away: sounds/CREDITS.md.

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

import organ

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


def drum_roll():
    s = Song(2, 3.0)
    n = s.noise(0.12)
    hit = (n - soft(n, 9)) * env(len(n), 0.001, 30)
    for i in range(46):
        s.put(i * 0.055, hit, 0.15 + 0.5 * i / 46, 0.2 * (-1) ** i)
    s.put(2.55, s.noise(0.4) * env(int(0.4 * RATE), 0.001, 9), 0.9)
    return s.done(0.2)


def loudness(x):
    """In LUFS, as ITU-R BS.1770 has it: weighted as the ear does, in blocks of 0.4 s, without the quiet ones."""
    size = 1 << len(x).bit_length()
    f = np.fft.rfftfreq(size, 1 / RATE)
    z = np.exp(-2j * np.pi * np.minimum(f, 23999) / 48000)
    shelf = (1.53512485958697 - 2.69169618940638 * z + 1.19839281085285 * z**2) / (1 - 1.69065929318241 * z + 0.73248077421585 * z**2)
    highpass = (1 - 2 * z + z**2) / (1 - 1.99004745483398 * z + 0.99007225036621 * z**2)
    y = np.fft.irfft(np.fft.rfft(x, size, axis=0) * (shelf * highpass)[:, None], axis=0)[: len(x)]
    block, step = int(0.4 * RATE), int(0.1 * RATE)
    power = np.array([(y[a : a + block] ** 2).mean(0).sum() for a in range(0, max(1, len(y) - block + 1), step)])
    lufs = lambda p: -0.691 + 10 * np.log10(p + 1e-12)
    power = power[lufs(power) > -70]
    return lufs(power[lufs(power) > lufs(power.mean()) - 10].mean())


LOUD = -11.0  # LUFS: in the middle of what the songs are


def level(x):
    """As loud as the songs: louder by so much, with the peaks rounded off below 0.85."""
    low, high = -30.0, 40.0
    for _ in range(12):
        mid = (low + high) / 2
        y = np.tanh(x * 10 ** (mid / 20)) * 0.85
        low, high = (low, mid) if loudness(y) > LOUD else (mid, high)
    return y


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
# file, title, its shortcut's icon, and how it is made: None is a recording, in sounds/
EFFECTS = [
    ("sfx/arena-horn", "Goal horn", "horn", None),
    ("sfx/air-horn", "Air horn", "horn", None),
    ("sfx/goal-cheer", "Cheer", "crowd", None),
    ("sfx/applause", "Applause", "crowd", None),
    ("sfx/drum-roll", "Drum roll", "drum", drum_roll),
]
SOUNDS = Path(__file__).parent / "sounds"
ARTIST = "OV DJ samples"


def write(path, samples, title, genre, artist=ARTIST):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as d:
        raw = Path(d) / "a.wav"
        with wave.open(str(raw), "wb") as w:
            w.setnchannels(2), w.setsampwidth(2), w.setframerate(RATE)
            w.writeframes((samples * 32767).astype("<i2").tobytes())
        tags = {"TITLE": title, "ARTIST": artist, **({"GENRE": genre} if genre else {})}
        if shutil.which("flac"):
            cmd = ["flac", "--silent", "--force", "--best", *(f"--tag={k}={v}" for k, v in tags.items()), "-o", str(path), str(raw)]
        else:
            cmd = ["ffmpeg", "-loglevel", "error", "-y", "-i", str(raw), *(x for k, v in tags.items() for x in ("-metadata", f"{k}={v}")), str(path)]
        subprocess.run(cmd, check=True)


def lane(addr, name, color, icon, clips, loop=False, pad=False, rounds=False):
    return {"lane": addr, "name": name, "color": color, "icon": icon, "resume": loop, "auto": loop, "mix": 2000 if loop else 0, "loop": loop or rounds, "pad": pad, "clips": clips}


def main(out):
    hook = {}
    for file, title, genre, *how in SONGS:
        samples, hook[file] = tune(*how)
        write(out / "music" / f"{file}.flac", samples, title, genre)
    for file, title, make in organ.CUES:
        write(out / "music" / f"{file}.flac", level(make()), title, "Organ")
    for file, title, _, make in EFFECTS:
        if make:
            write(out / "music" / f"{file}.flac", make(), title, None)
        else:
            (out / "music" / "sfx").mkdir(parents=True, exist_ok=True)
            shutil.copyfile(SOUNDS / f"{Path(file).name}.flac", out / "music" / f"{file}.flac")
    shutil.copyfile(SOUNDS / "CREDITS.md", out / "CREDITS.md")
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
            # under the goals and over the rest. Break and intermission music go on after it; a penalty or power play song ends. A press plays the next cue
            lane("1-45", "Organ", "#8fc7f5", "music", [f for f, *_ in organ.CUES], rounds=True),
            lane("1-50", "Away goal", "#5fe0d4", "net", folder("away")),
            lane("1-60", "Home goal", "#f0a050", "puck", [at(f) for f in folder("goals")]),
            *(lane(f"2-{10 * (i + 1)}", title, "#f08a6a", icon, [file], pad=True) for i, (file, title, icon, _) in enumerate(EFFECTS)),
        ],
    }
    (out / "kit.json").write_text(json.dumps(game, indent=2) + "\n")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(Path(sys.argv[1]))
