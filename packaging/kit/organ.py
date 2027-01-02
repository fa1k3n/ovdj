"""The kit's arena organ (#1018): a tonewheel organ made from sines, and the cues that it plays. samples.py writes them.

Where each tune comes from is in sounds/CREDITS.md. A tune that is not plainly free to play does not go in here.
"""
import numpy as np

RATE = 44100
# the nine drawbars, as semitones from the key: 16', 5 1/3', 8', 4', 2 2/3', 2', 1 3/5', 1 1/3', 1'
BARS = (-12, 7, 0, 12, 19, 24, 28, 31, 36)
FULL, BRIGHT, MELLOW, BASS = "888653335", "688504230", "838000000", "848200000"
NAMES = {n: i for i, n in enumerate(("C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"))} | {"C#": 1, "D#": 3, "F#": 6, "G#": 8}


def key(name):
    """C4 is 60."""
    return NAMES[name[:-1]] + 12 * (int(name[-1]) + 1)


class Organ:
    def __init__(self, seed, secs):
        self.rng = np.random.default_rng(seed)
        self.x = np.zeros(int((secs + 1.5) * RATE))
        self.beats = np.zeros((len(self.x), 2))  # claps and stomps, which do not go through the speaker

    def play(self, at, secs, notes, bars=FULL, level=1.0, click=True):
        """`notes` (names, with a space between them) held for `secs`. The wheels turn all the time, so a tone starts where its wheel is."""
        a, n = int(at * RATE), int(secs * RATE)
        out = np.arange(n + 260)
        t = (a + out) / RATE
        for note in map(key, notes.split()):
            for bar, semis in zip(bars, BARS):
                if bar == "0":
                    continue
                wheel = note + semis
                while wheel > 114:  # the last wheel: above it the organ goes back an octave
                    wheel -= 12
                f = 440 * 2 ** ((wheel - 69) / 12)
                on = self.rng.integers(0, 130)  # no two contacts of a key close at once, which is the click
                gate = np.clip((out - on) / 45, 0, 1) * np.clip((n + on - out) / 110, 0, 1)
                self.add(a, np.sin(2 * np.pi * f * t) * gate * 10 ** ((int(bar) - 8) * 3 / 20) * level * 0.1)
            if click:
                f = 440 * 2 ** ((note + 19 - 69) / 12)  # the percussion: the third harmonic, struck
                self.add(a, np.sin(2 * np.pi * f * t) * np.exp(-out / RATE * 13) * np.clip(out / 45, 0, 1) * np.clip((n + 200 - out) / 110, 0, 1) * 0.13 * level)
                self.add(a, self.rng.uniform(-1, 1, 180) * np.linspace(1, 0, 180) * 0.05 * level)

    def add(self, a, sound):
        sound = sound[: max(0, len(self.x) - a)]
        self.x[a : a + len(sound)] += sound

    def clap(self, at, level=1.0):
        """Some hundred hands, not all at once."""
        for _ in range(70):
            a = int((at + abs(self.rng.normal(0, 0.011))) * RATE)
            n = int(0.05 * RATE)
            s = self.rng.uniform(-1, 1, n)
            s = band(s, self.rng.uniform(700, 1100), self.rng.uniform(2200, 4200)) * np.exp(-np.arange(n) / RATE * self.rng.uniform(70, 130))
            pan = self.rng.uniform(0.15, 0.85)
            self.beats[a : a + n] += (s * level * 0.11)[:, None] * (1 - pan, pan)

    def stomp(self, at, level=1.0):
        t = np.arange(int(0.35 * RATE)) / RATE
        s = np.sin(2 * np.pi * (52 * t + 3.2 * (1 - np.exp(-t * 30)))) * np.exp(-t * 13)
        a = int(at * RATE)
        self.beats[a : a + len(s)] += s[:, None] * 0.75 * level

    def done(self):
        x = np.tanh(self.x * 1.3)  # the amplifier, driven a little
        both = speaker(x) + self.beats
        both += room(both, self.rng) * 0.22
        last = np.flatnonzero(np.abs(both).max(1) > 0.002)[-1]
        both = both[: last + 1]
        n = min(len(both), int(0.3 * RATE))
        both[-n:] *= np.linspace(1, 0, n)[:, None]
        return both


def band(x, low, high):
    f = np.fft.rfftfreq(len(x), 1 / RATE)
    return np.fft.irfft(np.fft.rfft(x) / np.sqrt(1 + (low / np.maximum(f, 1)) ** 4) / np.sqrt(1 + (f / high) ** 4), len(x))


def speaker(x):
    """The rotating speaker, fast: a horn for the high notes and a drum for the low, each nearer and farther in turn, heard from two sides."""
    f = np.fft.rfftfreq(len(x), 1 / RATE)
    low = np.fft.irfft(np.fft.rfft(x) / (1 + (f / 800) ** 4), len(x))
    high = x - low
    n = np.arange(len(x))
    out = np.zeros((len(x), 2))
    for part, hz, way, loud in ((high, 6.7, 11, 0.38), (low, 5.7, 5, 0.16)):
        for side in (0, 1):
            turn = 2 * np.pi * hz * n / RATE + side * 2.1
            out[:, side] += np.interp(n - 30 - way * np.sin(turn), n, part) * (1 - loud / 2 + loud / 2 * np.cos(turn))
    return out


def room(x, rng, secs=1.3):
    n = int(secs * RATE)
    size = 1 << int(np.ceil(np.log2(len(x) + n)))
    out = np.zeros_like(x)
    for side in (0, 1):
        r = band(rng.normal(0, 1, n), 150, 3200) * np.exp(-np.arange(n) / RATE * 4.5)
        r[: int(0.018 * RATE)] = 0
        r /= np.sqrt((r**2).sum())
        out[:, side] = np.fft.irfft(np.fft.rfft(x[:, side], size) * np.fft.rfft(r, size), size)[: len(x)]
    return out


def line(o, at, beat, notes, bars=FULL, short=0.85, also=None, level=1.0):
    """`notes`: "C5:1 B4:.5 -:2", a note and its beats; `also` is a second voice, so many semitones below."""
    for word in notes.split():
        note, beats = word.split(":")
        beats = float(beats)
        if note != "-":
            o.play(at, beats * beat * short, note.replace("+", " "), bars, level)
        at += beats * beat
    return at


def higher(tune, both=False):
    """The same an octave up; `both`: with the octave that it was in."""
    words = []
    for word in tune.split():
        note, beats = word.split(":")
        up = note if note == "-" else note[:-1] + str(int(note[-1]) + 1)
        words.append(f"{note}+{up}:{beats}" if both and note != "-" else f"{up}:{beats}")
    return " ".join(words)


# The march's first strain, from the piano score of 1897: bars 1-12 and the second ending, 4 beats in a bar
MARCH = """C6:1 B5:1 Bb5:.5 B5:.5 Bb5:.5 A5:.5   Ab5:1 G5:1 F#5:1 G5:1   A5:1 Ab5:1 G5:.5 Ab5:.5 G5:.5 F#5:.5   F5:1 E5:1 D#5:1 E5:1
G4+D5+G5:.5 -:.5 G4+D5+F5:.5 G4+D5+F5:.5 G4+B4+C#5:1 G4+B4+D5:1   G4+D5+G5:.5 -:.5 G4+D5+F5:.5 G4+D5+F5:.5 G4+B4+C#5:1 G4+B4+D5:1
B4:.5 C5:.5 C#5:.5 D5:.5 D#5:.5 E5:.5 F5:.5 F#5:.5   G5:.5 G#5:.5 A5:.5 B5:.5 A5:1 G5:1
C6:1 B5:1 Bb5:.5 B5:.5 Bb5:.5 A5:.5   Ab5:1 G5:1 F#5:1 G5:1   A5:1 Ab5:1 G5:.5 Ab5:.5 G5:.5 F#5:.5   F5:1 E5:1 D#5:1 E5:1
F#4+C5+D5:1 F#4+C5+D5:.5 F#4+C5+D5:.5 A4+C5+A5:1 A4+C5+D5:1   G4+Bb4+Eb5:1 G4+Bb4+Eb5:.5 G4+Bb4+Eb5:.5 Bb4+Bb5:2
B4+B5:.5 D5+D6:.5 C#5+C#6:.5 C5+C6:.5 D5+B5:1 C5+A5:1   B4+D5+G5:1.5"""
CHORD = {"C": ("C2", "G2", "E3 G3 C4"), "G7": ("B2", "G2", "F3 G3 B3"), "G7/D": ("D3", "G2", "F3 G3 B3"), "D7": ("D2", "D2", "F#3 A3 D4"),
         "C#o": ("C#2", "C#2", "G3 Bb3 Eb4"), "G": ("G2", "D2", "G3 B3 D4"), "F": ("F2", "C2", "F3 A3 C4"), "C7": ("C2", "G2", "E3 Bb3 C4"), "D7/A": ("A2", "D2", "F#3 C4 D4")}


def gladiators():
    beat = 60 / 232
    o = Organ(31, 64 * beat)
    line(o, 0, beat, MARCH, BRIGHT, 0.7)
    for bar, c in enumerate("C C C C G7 G7 G7/D G7/D C C C C D7 C#o".split()):
        bass, other, chord = CHORD[c]
        for q in range(4):
            o.play((bar * 4 + q) * beat, beat * 0.5, (bass, chord, other, chord)[q], MELLOW if q % 2 else BASS, 0.5 if q % 2 else 0.9, click=False)
    for q, notes in enumerate(("D2", "G3 B3 D4", "D2", "C4 D4 F#4")):
        o.play((56 + q) * beat, beat * 0.5, notes, MELLOW if q % 2 else BASS, 0.5 if q % 2 else 0.9, click=False)
    o.play(60 * beat, beat * 1.5, "G2 G3 B3 D4", FULL, 0.6)
    return o.done()


def hat_dance():
    o = Organ(32, 17.5)
    tune = ("D5:1 B4:1 Bb4:1 B4:1 G4:1 F#4:1  G4:1 D4:2 -:1 B3:1 C4:1  D4:1 E4:1 F#4:1 G4:1 A4:1 B4:1  C5:1 A4:2 -:1 C5:1 B4:1 "
            "C5:1 A4:1 Ab4:1 A4:1 F#4:1 F4:1  F#4:1 D4:2 -:1 D5:1 C#5:1  D5:1 E5:1 D5:1 C5:1 B4:1 A4:1  G4:2 -:2")
    at = 0.0
    # twice, the second time faster and an octave up
    for quick, way in ((60 / 132 / 3, str), (60 / 160 / 3, higher)):
        at = line(o, at, quick, way("D5:1 C#5:1"), BRIGHT, 0.8)
        line(o, at, quick, way(tune), BRIGHT, 0.8)
        for bar, c in enumerate("G G G D7/A D7/A D7/A D7/A G".split()):
            bass, other, chord = CHORD[c]
            for half in range(2 if bar < 7 else 1):
                b = at + (bar * 6 + half * 3) * quick
                o.play(b, quick * 1.6, other if half else bass, BASS, 0.9, click=False)
                o.play(b + 2 * quick, quick * 0.7, chord, MELLOW, 0.5, click=False)
        at += 46 * quick
    o.play(at, 0.18, "D4 F#4 C5 D5")
    o.play(at + 0.3, 0.45, "G2 G4 B4 D5 G5")
    return o.done()


def cucaracha():
    beat = 60 / 176
    o = Organ(33, 51 * beat)
    tune = ("F4:1 A4:.5 C4:.5 C4:.5 C4:.5  F4:1 A4:2  F4:.5 F4:.5 E4:.5 E4:.5 D4:.5 D4:.5  C4:1.5 C4:.5 C4:.5 C4:.5 "
            "E4:1 G4:.5 C4:.5 C4:.5 C4:.5  E4:1 G4:2  C5:.5 D5:.5 C5:.5 Bb4:.5 A4:.5 G4:.5 ")
    at = line(o, 0, beat, "C4:.5 C4:.5 C4:.5", BRIGHT, 0.8)
    again = line(o, at, beat, tune + "F4:1.5 C4+C5:.5 C4+C5:.5 C4+C5:.5", BRIGHT, 0.8)
    line(o, again, beat, higher(tune, both=True) + " A4+C5+F5:1 C5+E5+G5:1 C5+F5+A5:1", BRIGHT, 0.8)
    for bar, c in enumerate("F F F C7 C7 C7 C7 F".split() * 2):
        bass, other, chord = CHORD[c]
        o.play(at + bar * 3 * beat, beat * 0.7, other if bar % 2 else bass, BASS, 0.9, click=False)
        for q in (1, 2):
            if bar < 15:
                o.play(at + (bar * 3 + q) * beat, beat * 0.45, chord, MELLOW, 0.5, click=False)
    return o.done()


# Our own, from here
def rise():
    """A fanfare that climbs by steps, three notes and a long one each time."""
    beat = 60 / 138
    o = Organ(34, 17 * beat)
    at = 0.0
    for a, b, c, under in (("F4", "G4", "A4", "F3 C4"), ("G4", "A4", "Bb4", "G3 Bb3 D4"), ("A4", "Bb4", "C5", "A3 C4 F4"), ("Bb4", "C5", "D5", "Bb3 D4 F4")):
        for i, n in enumerate((a, a, b)):
            o.play(at + i * beat / 3, beat * 0.24, n, FULL)
        o.play(at + beat, beat * 0.8, f"{c} {under}", FULL)
        at += 2 * beat
    for i, n in enumerate("C5 D5 E5 F5 G5 A5".split()):
        o.play(at + i * beat / 3, beat * 0.26, n + " C4 E4", FULL)
    at += 2 * beat
    for i in range(14):  # the chord, shaken
        o.play(at + i * beat / 4, beat * 0.24, "F4 C5 F5" if i % 2 else "F2 A4 C5 A5", FULL, 0.9, click=i == 0)
    o.play(at + 3.75 * beat, beat * 0.9, "F2 F3 C4 F4 A4 C5 F5", FULL)
    return o.done()


def clap_along():
    """The organ asks in three, three and two; the hands answer with the same."""
    beat = 60 / 126
    o = Organ(35, 33 * beat)
    at = 0.0
    for chords in (("G3 D4 G4 B4", "F3 C4 F4 A4", "C4 E4 G4 C5"), ("G3 D4 B4 D5", "F3 C4 A4 C5", "C4 E4 G4 E5")) * 2:
        for when, c in zip((0, 1.5, 3), chords):
            o.play(at + when * beat, beat * 0.55, c, FULL)
            o.play(at + when * beat, beat * 0.55, {"G": "G2", "F": "F2", "C": "C2"}[c[0]], BASS, 0.9, click=False)
        for when in (4, 5.5, 7):
            o.clap(at + when * beat)
        for q in range(8):
            o.stomp(at + q * beat, 0.35)
        at += 8 * beat
    o.play(at, beat * 0.9, "G2 G3 D4 G4 B4 G5", FULL)
    return o.done()


def defence():
    """Two chords, heavy, and two stomps, a step higher each time."""
    beat = 60 / 104
    o = Organ(36, 26 * beat)
    for i, (first, second) in enumerate((("A2 A3 C4 E4 A4", "D2 A3 D4 F4"), ("A2 A3 C4 E4 A4", "D2 A3 D4 F4"), ("B2 B3 D4 F#4 B4", "E2 B3 E4 G4"), ("B2 B3 D4 F#4 B4", "E2 B3 E4 G4"),
                                         ("C3 C4 Eb4 G4 C5", "F2 C4 F4 Ab4"), ("C3 C4 Eb4 G4 C5", "F2 C4 F4 Ab4"))):
        at = i * 4 * beat
        o.play(at, beat * 0.8, first, FULL)
        o.play(at + beat, beat * 0.9, second, FULL)
        for q in (2, 3):
            o.stomp(at + q * beat)
            o.clap(at + q * beat, 0.8)
    o.play(24 * beat, beat * 1.2, "C2 C3 G3 C4 Eb4 G4 C5", FULL)
    return o.done()


def power_play():
    """Shaken chords that climb by half a step and come quicker and quicker."""
    o = Organ(37, 14)
    at, step = 0.0, 0.17
    names = list(NAMES)[:12]
    name = lambda n: names[n % 12] + str(n // 12 - 1)
    for i in range(13):
        root = 52 + i
        for s in range(6):
            o.play(at, step * 0.95, " ".join(name(root + d) for d in ((0, 7) if s % 2 else (4, 12))), FULL, 0.75, click=s == 0)
            o.play(at, step * 0.5, name(root - 12 - 12 * (s % 2)), BASS, 0.8, click=False)
            if s % 3 == 0:
                o.stomp(at, 0.3 + 0.05 * i)
            at += step
        step *= 0.925
    for when, secs, c in ((0, 0.14, "E3 B3 E4 G#4 B4"), (0.22, 0.14, "F#3 C#4 F#4 A4 C#5"), (0.44, 1.1, "E2 G#3 B3 E4 G#4 B4 E5")):
        o.play(at + when, secs, c, FULL)
    return o.done()


def sting():
    o = Organ(38, 3)
    for i, n in enumerate("Bb5 G5 F5 D5 C5 Bb4".split()):
        o.play(i * 0.085, 0.08, n, FULL)
    o.play(0.62, 0.14, "Ab2 Ab3 C4 Eb4 Gb4 Ab4", FULL)
    o.play(0.95, 0.75, "Bb2 Bb3 D4 F4 Ab4 D5", FULL)
    return o.done()


CUES = [
    ("organ/entry-of-the-gladiators", "Entry of the Gladiators", gladiators),
    ("organ/mexican-hat-dance", "Mexican Hat Dance", hat_dance),
    ("organ/la-cucaracha", "La Cucaracha", cucaracha),
    ("organ/rise", "Rise", rise),
    ("organ/clap-along", "Clap Along", clap_along),
    ("organ/defence", "Defence", defence),
    ("organ/power-play-build", "Power Play Build", power_play),
    ("organ/sting", "Sting", sting),
]
