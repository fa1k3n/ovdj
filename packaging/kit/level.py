#!/usr/bin/python3
"""How loud the kit's sound card is (#736). Called by ovdj-kit.

    level.py volume LEVEL    the card's volume (0 to 1) for headphones, mic, line-10 or line+4, from the numbers in `levels` beside this
    level.py set VOLUME      every USB sound card there is, and those that come later, get it; in a short fade. As the user whose sound it is
    level.py tone            20 s of 1 kHz at -18 dBFS in both channels, for the multimeter. As the same user"""

import array, json, math, os, subprocess, sys, time

LEVELS = os.path.join(os.path.dirname(os.path.realpath(__file__)), "levels")
FADE, STEPS = 1.0, 20  # s, and how many steps
PATIENCE = 5.0  # s, until a setting has to be there
RESTORE, LATER = "device.restore-routes", "device.routes.default-sink-volume"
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


def state():
    """The cards as in cards(), and WirePlumber's settings as they are."""
    dump = json.loads(run("pw-dump", "--no-colors"))
    return cards(dump), {m["key"]: m.get("value") for o in dump if (o.get("props") or {}).get("metadata.name") == "sm-settings" for m in o.get("metadata") or []}


def same(is_now, value):
    if type(value) is bool or type(is_now) not in (int, float):
        return is_now is value
    return abs(is_now - value) < 1e-5


def keep(settings):
    """Set them, until they are so: on a busy computer wpctl may say that it has, and has not (#757)."""
    end = time.monotonic() + PATIENCE
    while True:
        now = state()[1]
        wrong = {k: v for k, v in settings.items() if not same(now.get(k), v)}
        if not wrong:
            return
        if time.monotonic() > end:
            raise OSError("WirePlumber does not take " + ", ".join(wrong))
        for k, v in wrong.items():
            try:
                run("wpctl", "settings", k, str(v).lower() if type(v) is bool else f"{v:.6f}")
            except subprocess.CalledProcessError:
                time.sleep(0.1)  # it did not find it yet


def turn(n, to):
    """False: the card has been pulled."""
    for last in (False, False, True):
        try:
            run("wpctl", "set-volume", str(n), f"{to ** (1 / 3):.4f}")  # it takes the cube root, as a slider does
            return True
        except subprocess.CalledProcessError:
            if n not in dict(state()[0]):
                return False
            if last:
                raise


def fade(there, to):
    fades = {n: steps(at, to) for n, at in there if abs(at - to) > 1e-3 * to}
    for i in range(STEPS):
        fades = {n: way for n, way in fades.items() if turn(n, way[i])}
        if not fades:
            return
        time.sleep(FADE / STEPS)


def give(to):
    there, before = state()
    # WirePlumber's own memory of each card's volume would be stronger than what was chosen
    later = {RESTORE: False, LATER: to}
    old = {k: before[k] for k in later if k in before}
    # a card that comes in the middle of this is never louder than what was, or what is chosen
    first = to <= before.get(LATER, 1.0)
    try:
        if first:
            keep(later)
        fade(there, to)
        if not first:
            keep(later)
        fade(state()[0], to)  # and one that came meanwhile
    except (OSError, ValueError, subprocess.SubprocessError):
        # it is refused: all is as it was (#758)
        for n, at in there:
            try:
                turn(n, at)
            except (OSError, ValueError, subprocess.SubprocessError):
                pass  # the others all the same
        keep(old)
        raise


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
