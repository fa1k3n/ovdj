#!/usr/bin/python3
"""How loud the kit's sound card is (#736). Called by ovdj-kit.

    level.py volume LEVEL    the card's volume (0 to 1) for headphones, mic, line-10 or line+4, from the numbers in `levels` beside this
    level.py set VOLUME      every USB sound card there is, and those that come later, get it; in a short fade. As the user whose sound it is
    level.py tone            20 s of 1 kHz at -18 dBFS in both channels, for the multimeter. As the same user"""

import array, json, math, os, subprocess, sys, time

LEVELS = os.path.join(os.path.dirname(os.path.realpath(__file__)), "levels")
FADE, STEPS = 1.0, 20  # s, and how many steps
QUIET = 0.001  # -60 dB: a fade from nothing begins here
RATE = 48000


def numbers(text):
    return {k: float(v) for k, v in (line.split() for line in text.splitlines() if line.strip() and not line.startswith("#"))}


def volume(level, has):
    """What the card is turned down to, 1 for all it has. A level that it cannot reach is 1."""
    return min(1.0, has[level] / has["card"])


def steps(at, to, n=STEPS):
    """Evenly in dB, as it is heard."""
    a, b = max(at, QUIET), max(to, QUIET)
    return [a * (b / a) ** (i / n) for i in range(1, n)] + [to]


def cards(dump):
    """[id, volume now] of each USB sound card's output, of all that PipeWire has (pw-dump)."""
    found = []
    for o in dump:
        info = o.get("info") or {}
        props = info.get("props") or {}
        if o.get("type") == "PipeWire:Interface:Node" and props.get("media.class") == "Audio/Sink" and str(props.get("node.name", "")).startswith("alsa_output.usb-"):
            now = [v for p in (info.get("params") or {}).get("Props") or [] for v in p.get("channelVolumes") or []]
            found.append((o["id"], max(now, default=1.0)))
    return found


def run(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True, timeout=5).stdout


def give(to):
    # first the cards that come later, so that none is louder than what was chosen. Its own memory of each card's volume would be
    run("wpctl", "settings", "device.restore-routes", "false")
    run("wpctl", "settings", "device.routes.default-sink-volume", f"{to:.6f}")
    there = cards(json.loads(run("pw-dump", "--no-colors")))
    fades = [(n, steps(at, to)) for n, at in there if abs(at - to) > 1e-4]
    for i in range(STEPS if fades else 0):
        for n, way in fades:
            run("wpctl", "set-volume", str(n), f"{way[i] ** (1 / 3):.4f}")  # it takes the cube root, as a slider does
        time.sleep(FADE / STEPS)


def tone(seconds=20):
    top = 32767 * 10 ** (-18 / 20)
    one = array.array("h", (v for i in range(RATE // 1000) for v in [round(top * math.sin(2 * math.pi * i / (RATE // 1000)))] * 2))
    subprocess.run(["pw-cat", "--playback", "--raw", "--format", "s16", "--rate", str(RATE), "--channels", "2", "-"], input=one.tobytes() * 1000 * seconds, check=True)


def main(args):
    if len(args) == 2 and args[0] == "volume":
        with open(LEVELS) as f:
            print(f"{volume(args[1], numbers(f.read())):.6f}")
    elif len(args) == 2 and args[0] == "set":
        give(float(args[1]))
    elif args == ["tone"]:
        tone()
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except subprocess.CalledProcessError as e:
        sys.exit(f"{e.cmd[0]}: {(e.stderr or '').strip() or e}")
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as e:
        sys.exit(f"level.py: {e}")
