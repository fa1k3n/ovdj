#!/usr/bin/env python3
"""How long from a command, or a press in OV DJ Desktop, until the sound at the output changes (#274).

    bench/latency/measure.py --host nuc                 measure on two silent outputs made for it, add the rows
    bench/latency/measure.py --host nuc --dry           the same, and add nothing
    bench/latency/measure.py --host laptop --loop SINK SOURCE
                                                        through a cable from the card's output SINK into its input SOURCE

Needs PipeWire (pactl, pw-record), and the server and the desk built: cargo build --release -p ovdj-engine --features server,spotify and
cmake --build clients/qt/build. OVDJ and OVDJ_DESKTOP name other ones. It starts its own server and desk, with their own
settings, and plays only on its own outputs (with --loop: on SINK).

A sound with a sharp start, or a tone whose samples are all as loud, is played; the output is recorded, and the first sample that
is another than before is found. A sample's time is when PipeWire gives it to the output: its cycle's start and the sample's place
in the cycle. What a real card adds after that is only in --loop.
"""
import argparse, array, csv, datetime, json, os, pathlib, random, shutil, socket, statistics, subprocess, sys, tempfile, threading, time, wave

ROOT = pathlib.Path(__file__).resolve().parents[2]
RESULTS = ROOT / "bench/latency/results.csv"
COLUMNS = ["date", "commit", "host", "path", "action", "median_ms", "p95_ms", "worst_ms", "runs", "cycle_frames"]
RATE = 48000
LANE = "1-10"
OFFSET = "pfl after arena, same song"  # a difference, near 0, not a latency


def sh(*a):
    return subprocess.run(a, check=True, capture_output=True, text=True).stdout.strip()


def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def write_wav(path, seconds, on):
    """A square wave: every sample is as loud as the first, so the first one that differs is the change."""
    a = array.array("h")
    for i in range(int(RATE * seconds)):
        v = (12000 if (i // 24) % 2 == 0 else -12000) if i < on * RATE else 0
        a.extend((v, v))
    with wave.open(str(path), "wb") as w:
        w.setnchannels(2), w.setsampwidth(2), w.setframerate(RATE)
        w.writeframes(a.tobytes())


class Lost(Exception):
    """The recorder lost samples (a computer with too much to do): their times are not known, and the run is made again."""


class Tape:
    """What an output plays, each sample with its time (time.monotonic)."""

    def __init__(self, node, monitor):
        props = '{ "stream.capture.sink": true }' if monitor else "{}"
        self.monitor, self.node, self.cycle = monitor, node, 0
        self.p = subprocess.Popen(["pw-record", "--target", node, "-P", props, "--raw", "--format", "f32", "--rate", str(RATE),
                                   "--channels", "2", "--latency", "100ms", "-"], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.left = array.array("f")
        self.chunks = []  # (arrival, frames before it, its frames)
        self.lock = threading.Lock()
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        fd, rest = self.p.stdout.fileno(), b""
        while True:
            b = os.read(fd, 1 << 20)
            t = time.monotonic()
            if not b:
                return
            b = rest + b
            n = len(b) // 8 * 8
            b, rest = b[:n], b[n:]
            a = array.array("f", b)
            with self.lock:
                self.chunks.append((t, len(self.left), len(a) // 2))
                self.left.extend(a[::2])

    def look(self):
        """How long the output's cycle is, by PipeWire: what the recorder hands over at a time may be several of them."""
        for line in reversed(sh("pw-top", "-b", "-n", "3").splitlines()):
            w = line.split()
            if self.node in w and len(w) > 3 and w[2].isdigit() and int(w[2]):
                self.cycle = int(w[2])
                return self.cycle
        raise SystemExit(f"pw-top says nothing about {self.node}: does it play?")

    def frame_zero(self, near):
        """When frame 0 was, by the chunks around `near`. A chunk is never early, so the earliest one tells."""
        with self.lock:
            around = [(t, t - (first + n) / RATE) for t, first, n in self.chunks if abs(t - near) < 1]
        before, after = [b for t, b in around if t < near], [b for t, b in around if t >= near]
        if not before or not after:
            raise Lost
        base = min(before + after)
        if abs(min(before) - min(after)) > 0.003:
            raise Lost
        # an output's cycle is read whole as it begins, and then played; an input's has been heard by then
        return base + (self.cycle / RATE if self.monitor else 0)

    def first(self, since, differs, within=1.0):
        """The time of the first sample after `since` that `differs` from before; None when there is none in time."""
        end = since + within
        while True:
            time.sleep(0.05)
            if time.monotonic() < since + 0.25:
                continue
            zero = self.frame_zero(since)
            with self.lock:
                a = max(0, int((since - zero) * RATE))
                part = self.left[a:int((end - zero) * RATE)]
            i = next((i for i, x in enumerate(part) if differs(abs(x))), None)
            if i is not None and a + i == max(0, int((since - zero) * RATE)):
                raise Lost  # changed before the command went out
            if i is not None:
                return zero + (a + i) / RATE
            if time.monotonic() > end + 0.15:
                return None

    def level(self):
        """How loud the last moment was: of a square wave every sample."""
        time.sleep(0.25)
        with self.lock:
            tail = sorted(abs(x) for x in self.left[-4800:])
        return tail[len(tail) // 2] if tail else 0.0

    def close(self):
        self.p.terminate()
        self.p.wait()


class Ovcp:
    def __init__(self, at):
        self.s = socket.create_connection(("127.0.0.1", at), timeout=5)
        self.s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self.f = self.s.makefile("r", encoding="utf-8", newline="\r\n")
        self.seen = []
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        try:
            for line in self.f:
                self.seen.append(line.strip())
        except OSError:
            pass

    def send(self, line):
        """The command goes out; when it did."""
        t = time.monotonic()
        self.s.sendall((line + "\r\n").encode())
        return t

    def ask(self, line, wait=0.12):
        n = len(self.seen)
        self.send(line)
        time.sleep(wait)
        bad = [x for x in self.seen[n:] if x[:1] in "45" and x[1:3].isdigit()]
        if bad:
            raise SystemExit(f"{line}: {bad[0]}")


class Desk:
    def __init__(self, exe, at, tmp):
        self.port = port()
        (tmp / "config/ovdj-desktop").mkdir(parents=True)
        (tmp / "config/ovdj-desktop/desktop.ini").write_text("[General]\ndeck=true\n")
        env = dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software", XDG_CONFIG_HOME=str(tmp / "config"),
                   OVDJ_PRESETS=str(tmp / "presets"), OVDJ_STICKS=str(tmp / "sticks"), OVDJ_DECK_DEVICE="fake", OVDJ_SOUND="null")
        self.log = open(tmp / "desk.log", "w")
        self.p = subprocess.Popen([exe, "--automation", str(self.port), "--ovcp", f"127.0.0.1:{at}"], stdout=self.log, stderr=subprocess.STDOUT, env=env)
        for _ in range(100):
            try:
                self.s = socket.create_connection(("127.0.0.1", self.port), timeout=10)
                break
            except OSError:
                time.sleep(0.2)
        else:
            raise SystemExit("the desk did not start: " + (tmp / "desk.log").read_text()[-600:])
        self.s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self.f = self.s.makefile("r", encoding="utf-8")
        # the deck of the settings above is taken into Setup › Controllers, and is bound to the one that is found (#435)
        for _ in range(100):
            if any(c.get("serial") for c in self.call("controllers")[1]["kept"]):
                break
            time.sleep(0.1)
        else:
            raise SystemExit("the desk found no deck")

    def call(self, op, **a):
        t = time.monotonic()
        self.s.sendall((json.dumps({"op": op, **a}) + "\n").encode())
        r = json.loads(self.f.readline())
        if not r.get("ok"):
            raise SystemExit(f"the desk: {op}: {r.get('error')}")
        return t, r

    def close(self):
        self.p.terminate()
        self.p.wait()


def p95(v):
    return sorted(v)[max(0, -(-len(v) * 95 // 100) - 1)]


def compare(rows, before):
    """What got worse since the last run on the same host and path: by over 20 %, or by over 5 ms (the owner, #274). Under
    1 ms is less than this can tell, and is not said."""
    said = []
    for r in rows:
        old = next((b for b in reversed(before) if (b["host"], b["path"], b["action"]) == (r["host"], r["path"], r["action"])), None)
        if not old:
            continue
        for k in ("median_ms", "p95_ms"):
            a, b = abs(float(old[k])), abs(float(r[k]))
            if b - a > 5 or (b - a >= 1 and b > a * 1.2):
                said.append(f"WORSE: {r['action']}: {k[:-3]} {a:.1f} → {b:.1f} ms (since {old['date']}, {old['commit']})")
    return said


def read_results():
    if not RESULTS.exists():
        return []
    with open(RESULTS, newline="") as f:
        return list(csv.DictReader(f))


def add_results(rows):
    new = not RESULTS.exists()
    with open(RESULTS, "a", newline="") as f:
        w = csv.DictWriter(f, COLUMNS, lineterminator="\n")
        if new:
            w.writeheader()
        w.writerows(rows)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--host", required=True, help="the computer in the results: nuc, laptop, pi")
    ap.add_argument("--runs", type=int, default=50)
    ap.add_argument("--dry", action="store_true", help="add no rows to the results")
    ap.add_argument("--commit", help="the commit that was built, when it is not the tree's own")
    ap.add_argument("--buffer", type=int, help="the server's [sound] buffer; left out: its own")
    ap.add_argument("--no-desk", action="store_true", help="only the commands, not OV DJ Desktop")
    ap.add_argument("--loop", nargs=2, metavar=("SINK", "SOURCE"), help="through a cable from an output into an input")
    a = ap.parse_args()
    server = os.environ.get("OVDJ", str(ROOT / "target/release/ovdj-engine"))
    desk_exe = os.environ.get("OVDJ_DESKTOP", str(ROOT / "clients/qt/build/ovdj-desktop"))
    for x in [server] + ([] if a.no_desk else [desk_exe]):
        if not os.access(x, os.X_OK):
            raise SystemExit(f"not built: {x}")
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="ovdj-latency-"))
    undo = []
    try:
        rows, cycle = measure(a, server, desk_exe, tmp, undo)
    finally:
        for f in reversed(undo):
            try:
                f()
            except Exception as e:  # the others are still to be undone
                print("at the end:", e, file=sys.stderr)
        shutil.rmtree(tmp, ignore_errors=True)
    print(f"\n{'action':<34}{'median':>8}{'p95':>8}{'worst':>8}  ms, of {a.runs}; the output's cycle is {cycle} frames, {cycle / RATE * 1000:.1f} ms")
    for r in rows:
        print(f"{r['action']:<34}{r['median_ms']:>8}{r['p95_ms']:>8}{r['worst_ms']:>8}")
    worse = compare(rows, read_results())
    print("\n" + ("\n".join(worse) if worse else "Nothing got worse since the last run here."))
    if not a.dry:
        add_results(rows)
        print(f"{len(rows)} rows added to {RESULTS.relative_to(ROOT)}")


def measure(a, server, desk_exe, tmp, undo):
    if a.loop:
        arena, source = a.loop
        tape = Tape(source, False)
        path = "cable"
    else:
        me = f"ovdj_latency_{os.getpid()}"
        for n in ("arena", "pfl"):
            i = sh("pactl", "load-module", "module-null-sink", f"sink_name={me}_{n}", f"rate={RATE}", "channels=2")
            undo.append(lambda i=i: sh("pactl", "unload-module", i))
        arena, path = f"{me}_arena", "monitor"
        tape = Tape(arena, True)
    if a.buffer:
        path += f" buffer {a.buffer}"
    undo.append(tape.close)
    ear = None
    if not a.loop:
        ear = Tape(f"{me}_pfl", True)
        undo.append(ear.close)

    media = tmp / "media/lat"
    media.mkdir(parents=True)
    write_wav(media / "click.wav", 3, 0.2)
    write_wav(media / "tone.wav", 120, 120)
    tcp = port()
    conf = (f"[sound]\nbuffer = {a.buffer}\n\n" if a.buffer else "") + f'[[channel]]\nid = 1\noutput = "{arena}"\n' + (f'\n[pfl]\noutputs = [{{ name = "{me}_pfl" }}]\n' if ear else "")
    (tmp / "default.toml").write_text(conf)
    log = open(tmp / "server.log", "w")
    srv = subprocess.Popen([server, "--config", str(tmp / "default.toml"), "--listen", f"127.0.0.1:{tcp}", "--ws", f"127.0.0.1:{port()}",
                            "--data", str(tmp / "data"), "--media", str(tmp / "media"), "--sound"], stdout=log, stderr=subprocess.STDOUT)
    undo.append(lambda: (srv.terminate(), srv.wait()))
    for _ in range(100):
        try:
            ovcp = Ovcp(tcp)
            break
        except OSError:
            time.sleep(0.1)
    else:
        raise SystemExit("the server did not start: " + (tmp / "server.log").read_text()[-600:])
    time.sleep(2)
    ovcp.ask("HELLO 0.1 latency")
    ovcp.ask(f'LANE ADD {LANE} "Latency"')

    loud = lambda x: x > 0.01
    got, lost = {}, []

    def silence():
        ovcp.ask(f"STOP {LANE} MIX 0")
        for _ in range(20):
            if tape.level() < 0.002 and (not ear or ear.level() < 0.002):
                return
        raise SystemExit("the output does not get silent: is something else playing on it?")

    def note(action, t0, t1):
        if t1 is None:
            raise SystemExit(f"{action}: no change was heard within a second. The server says:\n" + (tmp / "server.log").read_text()[-600:])
        got.setdefault(action, []).append((t1 - t0) * 1000)

    def tone():
        ovcp.ask(f"PLAY {LANE} lat/tone", 0.3)
        at = tape.level()
        if at < 0.02:
            raise SystemExit("the tone is not heard")
        return at

    def away():
        time.sleep(random.uniform(0, 0.05))  # never in step with the output's cycle or the server's ticks

    def each(what, f):
        for i in range(a.runs):
            print(f"\r{what}: {i + 1}/{a.runs}   ", end="", file=sys.stderr, flush=True)
            for _ in range(10):
                try:
                    f()
                    break
                except Lost:
                    lost.append(what)
            else:
                raise SystemExit(f"\n{what}: the recorder loses samples all the time: is the computer busy?")
        print(file=sys.stderr)

    # as it is while a song plays: an output that sleeps has no cycle
    ovcp.ask(f"PLAY {LANE} lat/tone", 1)
    cycle = tape.look()
    if ear:
        ovcp.ask(f"MIXER {LANE} PFL ON", 0.5)
        ear.look()
        ovcp.ask(f"MIXER {LANE} PFL OFF")

    def play_cue():
        silence()
        ovcp.ask(f"LOADBG {LANE} lat/click REPLACE", 0.3)
        away()
        note("PLAY lane", *(lambda t: (t, tape.first(t, loud)))(ovcp.send(f"PLAY {LANE}")))

    def play_clip():
        silence()
        away()
        note("PLAY lane clip", *(lambda t: (t, tape.first(t, loud)))(ovcp.send(f"PLAY {LANE} lat/click")))

    def stop():
        at = tone()
        away()
        t = ovcp.send(f"STOP {LANE} MIX 0")
        note("STOP lane", t, tape.first(t, lambda x: x < at * 0.98))
        silence()

    def volume():
        at = tone()
        away()
        t = ovcp.send(f"MIXER {LANE} VOLUME 0.5")
        note("MIXER VOLUME", t, tape.first(t, lambda x: x < at * 0.98))
        ovcp.ask(f"MIXER {LANE} VOLUME 1")

    def pfl():
        ovcp.ask(f"MIXER {LANE} PFL OFF")
        tone()
        if ear.level() > 0.002:
            raise SystemExit("PFL is off, and is heard")
        away()
        t = ovcp.send(f"MIXER {LANE} PFL ON")
        note("MIXER PFL ON", t, ear.first(t, loud))
        silence()
        away()
        t = ovcp.send(f"PLAY {LANE} lat/click")
        x, y = tape.first(t, loud), ear.first(t, loud)
        if x is None or y is None:
            raise SystemExit("the song is not heard on both outputs")
        note(OFFSET, x, y)

    each("PLAY lane", play_cue)
    each("PLAY lane clip", play_clip)
    each("STOP lane", stop)
    each("MIXER VOLUME", volume)
    if ear:
        each("PFL", pfl)
        ovcp.ask(f"MIXER {LANE} PFL OFF")
    if not a.no_desk:
        silence()
        desk = Desk(desk_exe, tcp, tmp)
        undo.append(desk.close)
        time.sleep(4)

        def press(action, op, **k):
            silence()
            ovcp.ask(f"LOADBG {LANE} lat/click REPLACE", 0.4)
            away()
            t, _ = desk.call(op, **k)
            note(action, t, tape.first(t, loud))
            if op == "deck":
                desk.call("deck", key=0, down=False)

        each("desk: F1", lambda: press("desk: F1 to sound", "key", key="F1"))
        each("desk: Stream Deck", lambda: press("desk: Stream Deck to sound", "deck", key=0, down=True))

    tone()
    if tape.look() != cycle:
        raise SystemExit(f"the output's cycle changed while measuring, from {cycle} to {tape.cycle} frames: measure again")
    commit = a.commit or sh("git", "-C", str(ROOT), "rev-parse", "--short=7", "HEAD")
    # what is measured is what is built: with changes of one's own in the sources it is no commit's
    if not a.commit and sh("git", "-C", str(ROOT), "status", "--porcelain", "--", "ovcp", "link", "stretch", "spotify", "store", "clients/qt/src", "clients/qt/qml"):
        commit += "+"
    if lost:
        print(f"{len(lost)} runs were made again, as the recorder had lost samples", file=sys.stderr)
    day = datetime.date.today().isoformat()
    return [dict(zip(COLUMNS, [day, commit, a.host, path, k, *(f"{x:.1f}" for x in (statistics.median(v), p95(v), max(v, key=abs))), len(v), cycle]))
            for k, v in got.items()], cycle


if __name__ == "__main__":
    main()
