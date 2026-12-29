#!/usr/bin/env python3
"""How hard OV DJ Engine works on this computer (#146): songs, crossfades, hand-overs on the beat and screens, and the same while
the music folder is measured. On a kit: sudo ovdj-kit load. Elsewhere:

    packaging/kit/load.py --engine target/release/ovdj-engine --songs KIT/music [--output NAME | --silent] [--seconds 30]

It starts an engine of its own, with its own folders and ports, and plays the kit's songs on the output; the engine that runs already
is left alone. --silent makes an output of its own that nobody hears (needs pactl). At the end is a table for the issue. It ends with 2
when the sound had a gap, its output was gone for a while, the answers were slow or the computer had too much to do, and with 1 when it could not be measured. Only Python's own library.
"""
import argparse, json, os, pathlib, shutil, socket, subprocess, sys, tempfile, threading, time, urllib.request

BREAK, GOAL = "1-20", "1-60"
SCREENS = 3
SLOW_MS = 100  # an answer that takes longer is felt
BUSY = 0.75    # of all cores


def ticks(stat):
    """utime + stime of a /proc/PID/stat; the program's name may hold spaces and brackets."""
    f = stat.rpartition(")")[2].split()
    return int(f[11]) + int(f[12])


def cpu(samples, hz):
    """Mean and highest share of one core, in percent, of (time, ticks)."""
    if len(samples) < 2:
        return 0, 0
    share = lambda a, b: (b[1] - a[1]) / hz / (b[0] - a[0]) * 100
    return share(samples[0], samples[-1]), max(share(a, b) for a, b in zip(samples, samples[1:]))


def gaps(info):
    return sum(o.get("dropouts", 0) for c in info["channels"].values() for o in c.get("outputs", []))


def p95(v):
    return sorted(v)[max(0, -(-len(v) * 95 // 100) - 1)]


def throttled(said):
    """vcgencmd get_throttled, in words: the bits since the start."""
    try:
        bits = int(said.strip().partition("=")[2], 16)
    except ValueError:
        return []
    return [w for bit, w in ((16, "its power supply was too weak"), (18, "it was too hot, and slowed down")) if bits >> bit & 1]


def undervolted(sys=pathlib.Path("/sys")):
    """Whether the Pi's power is too weak now; None on another computer. The kernel asks the Pi every other second and keeps only that answer."""
    for d in sys.glob("class/hwmon/hwmon*"):
        try:
            if (d / "name").read_text().strip() == "rpi_volt":
                return (d / "in0_lcrit_alarm").read_text().strip() == "1"
        except OSError:
            pass
    return None


def degrees(sys=pathlib.Path("/sys")):
    """How hot the processor is, °C; None where nobody says."""
    try:
        return int((sys / "class/thermal/thermal_zone0/temp").read_text()) / 1000
    except (OSError, ValueError):
        return None


class Pi:
    """Its power and its heat, for as long as the load test runs: the kit's system has no vcgencmd (#652)."""

    def __init__(self, sys=pathlib.Path("/sys")):
        self.sys, self.weak, self.hottest = sys, False, None

    def look(self):
        self.weak = self.weak or bool(undervolted(self.sys))
        now = degrees(self.sys)
        if now is not None:
            self.hottest = max(now, self.hottest or 0)

    def follow(self):
        while True:
            self.look()
            time.sleep(1)

    def said(self):
        # a Pi slows itself down from 80 °C
        hot = undervolted(self.sys) is not None and (self.hottest or 0) >= 80
        return (["its power supply was too weak"] if self.weak else []) + (["it was too hot, and slowed down"] if hot else [])


def verdict(rows, cores, power):
    said = []
    for r in rows:
        if r["gone"]:
            said.append(f"{r['what']}: the sound output was gone for {max(r['gone'], 0.1):.1f} s: look at its plug and cable, and at the power supply")
        if r["gaps"]:
            said.append(f"{r['what']}: {r['gaps']} gaps in the sound")
        if r["p95"] > SLOW_MS:
            said.append(f"{r['what']}: an answer took {r['p95']:.0f} ms (p95)")
        if r["cpu"] > cores * 100 * BUSY:
            said.append(f"{r['what']}: the computer is busy, {r['cpu']:.0f} % of {cores * 100} %")
    return said + power


def table(rows):
    return "\n".join(["| | CPU, of one core | highest | gaps | output gone | answer, p95 | worst |", "|---|---|---|---|---|---|---|"] +
                     [f"| {r['what']} | {r['cpu']:.0f} % | {r['top']:.0f} % | {r['gaps']} | {r['gone']:.1f} s | {r['p95']:.0f} ms | {r['worst']:.0f} ms |" for r in rows])


def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class Screen:
    """One screen; a name of its own, as a new one of the same name takes its place. ask() sends a command and gives what comes back; events are read and passed over."""

    def __init__(self, at, name="load"):
        self.s = socket.create_connection(("127.0.0.1", at), timeout=15)
        self.s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        self.f = self.s.makefile("r", encoding="utf-8", newline="\r\n")
        self.n = 0
        self.ask(f"HELLO 0.1 {name}")

    def ask(self, line, body=False):
        self.n += 1
        self.s.sendall(f"REQ {self.n} {line}\r\n".encode())
        for got in self.f:
            if got.startswith(f"RES {self.n} "):
                got = got.strip().split(" ", 2)[2]
                if got[0] != "2":
                    raise SystemExit(f"{line}: {got}")
                return json.loads(self.f.readline()) if body else got
        raise SystemExit("the engine went away")


def stay(s):
    """The engine closes a screen that says nothing for 15 s: a word now and then."""
    def ping():
        try:
            while True:
                time.sleep(5)
                s.s.sendall(b"PING\r\n")
        except OSError:
            pass  # it is closed
    s.s.settimeout(None)
    threading.Thread(target=ping, daemon=True).start()


def follow(at, name):
    """A screen that is open: it hears every event, and the picture of the sound."""
    s = Screen(at, name)
    s.ask("SUBSCRIBE"), s.ask("SUBSCRIBE SPECTRUM")
    stay(s)
    try:
        while s.s.recv(1 << 16):
            pass
    except OSError:
        pass


class Output:
    """When channel 1's output did not play. The engine says so as it happens: one that is back at once is seen too (#557)."""

    def __init__(self):
        self.times = []  # [from, to]; to is None while it is gone
        self.over = False  # nobody listens any more

    def heard(self, name, body, now):
        if name != "OUTPUT" or body.get("channel") != 1:
            return
        ok = all(o.get("state") == "ok" for o in body.get("outputs", []))
        if self.times and self.times[-1][1] is None:
            if ok:
                self.times[-1][1] = now
        elif not ok:
            self.times.append([now, None])

    def gone(self, began, ended):
        """How long it was gone in that time, s."""
        return sum(max(0.0, min(ended if b is None else b, ended) - max(a, began)) for a, b in list(self.times))

    def follow(self, at):
        try:
            s = Screen(at, "load-output")
            s.ask("SUBSCRIBE")
            stay(s)
            for line in s.f:
                # 101 NAME, then its JSON on a line
                if line.startswith("101 "):
                    self.heard(line.split()[1], json.loads(s.f.readline()), time.monotonic())
        except OSError:
            pass  # the engine is stopped
        finally:
            self.over = True


def measured(info):
    l = info.get("loudness") or {"measured": 0, "of": 0}
    return l["measured"], l["of"]


def wait_measured(s, n, within):
    """Until `n` songs are in the folder and measured; how long that took."""
    began = time.monotonic()
    while time.monotonic() - began < within:
        done, of = measured(s.ask("INFO", True))
        if of >= n and done >= of:
            return time.monotonic() - began
        time.sleep(0.25)
    raise SystemExit(f"{n} songs were not measured in {within} s")


def run(a, tmp, undo):
    if a.silent:
        output = f"ovdj_load_{os.getpid()}"
        made = subprocess.run(["pactl", "load-module", "module-null-sink", f"sink_name={output}", "rate=48000", "channels=2"], check=True, capture_output=True, text=True).stdout.strip()
        undo.append(lambda: subprocess.run(["pactl", "unload-module", made], check=True))
    else:
        output = a.output
    media = tmp / "media"
    shutil.copytree(a.songs, media)
    songs = [p for p in sorted(media.rglob("*")) if p.is_file()]
    beats = {p.stem: p.relative_to(media).with_suffix("").as_posix() for p in songs}
    goal, on = beats["one-man-up"], beats["fresh-ice"]
    tcp, ws = port(), port()
    (tmp / "default.toml").write_text(f'[[channel]]\nid = 1\nname = "Music"\noutput = {json.dumps(output)}\n')
    log = open(tmp / "engine.log", "w")
    engine = subprocess.Popen([a.engine, "--config", str(tmp / "default.toml"), "--listen", f"127.0.0.1:{tcp}", "--ws", f"127.0.0.1:{ws}", "--data", str(tmp / "data"),
                               "--media", str(media), "--sound"] + (["--web", str(a.web)] if a.web else []), stdout=log, stderr=subprocess.STDOUT)
    undo.append(lambda: (engine.terminate(), engine.wait(20)))
    for _ in range(150):
        try:
            s = Screen(tcp)
            break
        except OSError:
            if engine.poll() is not None:
                break
            time.sleep(0.2)
    else:
        engine.poll()
    if "s" not in locals():
        raise SystemExit("the engine did not start: " + (tmp / "engine.log").read_text()[-800:])
    alone = wait_measured(s, len(songs), 900)
    s.ask(f'LANE ADD {BREAK} "Break music" AUTO ON MIX 2000 LOOP ON')
    s.ask(f'LANE ADD {GOAL} "Home goal"')

    hz, stat = os.sysconf("SC_CLK_TCK"), pathlib.Path(f"/proc/{engine.pid}/stat")
    rows, sound = [], Output()
    threading.Thread(target=sound.follow, args=(tcp,), daemon=True).start()

    def part(what, step=None, every=3.0, until=None):
        """`step` is done every so often, while the CPU, the answers and the gaps are noted."""
        print(f"{what} …", file=sys.stderr, flush=True)
        before, began, due = gaps(s.ask("INFO", True)), time.monotonic(), 0.0
        used, took = [(began, ticks(stat.read_text()))], []
        while (now := time.monotonic()) - began < a.seconds or (until and not until()):
            if now - began > 900:
                raise SystemExit(f"{what}: it does not end")
            if step and now - began >= due:
                step()
                due += every
            t = time.monotonic()
            s.ask("MIXER 1 LOUDNESS")
            took.append((time.monotonic() - t) * 1000)
            if t - used[-1][0] >= 0.5:
                used.append((t, ticks(stat.read_text())))
            time.sleep(0.05)
        info = s.ask("INFO", True)
        state = {o.get("state") for o in info["channels"]["1"].get("outputs", [])}
        if state != {"ok"}:
            raise SystemExit(f"{what}: the output {output} does not play ({', '.join(map(str, state)) or 'none'}): ovdj-engine --list-outputs")
        if sound.over:
            raise SystemExit(f"{what}: the engine no longer said how the output is")
        mean, top = cpu(used, hz)
        rows.append(dict(what=what, cpu=mean, top=top, gaps=gaps(info) - before, gone=sound.gone(began, time.monotonic()), p95=p95(took), worst=max(took)))

    others = [c for c in beats.values() if c.startswith("break/")]
    turn = [0]

    def crossfade():
        turn[0] += 1
        s.ask(f"PLAY {BREAK} {others[turn[0] % len(others)]} MIX 2500")

    def hand_over():
        # the goal song, and from it on the beat to the other: both sound, one of them stretched
        s.ask(f"LOADBG {BREAK} {on} REPLACE")
        s.ask(f"PLAY {GOAL} {goal}")
        time.sleep(3)
        s.ask(f"PLAY {GOAL} THEN {BREAK} BEAT 8")

    part("nothing plays")
    s.ask(f"PLAY {BREAK} {others[0]}")
    part("a song")
    part("crossfades, one after another", crossfade)
    part("hand-overs on the beat", hand_over, 12.0)
    for i in range(SCREENS):
        threading.Thread(target=follow, args=(tcp, f"load-screen-{i + 1}"), daemon=True).start()
    page = (lambda: (crossfade(), urllib.request.urlopen(f"http://127.0.0.1:{ws}/", timeout=10).read())) if a.web else crossfade
    part(f"crossfades and {SCREENS} screens", page)
    more = [p for _, p in zip(range(a.more), songs * a.more)]
    for i, p in enumerate(more):
        (media / "more").mkdir(exist_ok=True)
        shutil.copy(p, media / "more" / f"{i:03}{p.suffix}")
    began = time.monotonic()
    ended = []

    def all_measured():
        done, of = measured(s.ask("INFO", True))
        if of >= len(songs) + len(more) and done >= of and not ended:
            ended.append(time.monotonic() - began)
        return bool(ended)

    part("the same, while the folder is measured", page, until=all_measured)
    while not all_measured():
        time.sleep(0.25)
    rss = next(int(l.split()[1]) // 1024 for l in pathlib.Path(f"/proc/{engine.pid}/status").read_text().splitlines() if l.startswith("VmHWM"))
    return rows, dict(alone=alone, songs=len(songs), more=len(more), took=ended[0], rss=rss, output=output)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--engine", default="ovdj-engine")
    ap.add_argument("--songs", type=pathlib.Path, default=pathlib.Path("/usr/share/ovdj/kit/music"), help="the kit's songs")
    ap.add_argument("--web", type=pathlib.Path, help="the web screen's folder")
    ap.add_argument("--output", default="default", help="as in default.toml; ovdj-engine --list-outputs shows them")
    ap.add_argument("--silent", action="store_true", help="an output that nobody hears")
    ap.add_argument("--seconds", type=float, default=30, help="how long each part is")
    ap.add_argument("--more", type=int, default=40, help="how many songs are put in the folder at the end")
    a = ap.parse_args()
    if a.web is None and pathlib.Path("/usr/share/ovdj/ovcp-web").is_dir():
        a.web = pathlib.Path("/usr/share/ovdj/ovcp-web")
    pi = Pi()
    threading.Thread(target=pi.follow, daemon=True).start()
    tmp, undo = pathlib.Path(tempfile.mkdtemp(prefix="ovdj-load-")), []
    try:
        rows, more = run(a, tmp, undo)
    except BaseException:
        if (tmp / "engine.log").exists():
            print("The engine said last:\n" + (tmp / "engine.log").read_text()[-1500:], file=sys.stderr)
        raise
    finally:
        for f in reversed(undo):
            try:
                f()
            except Exception as e:  # the others are still to be undone
                print("at the end:", e, file=sys.stderr)
        shutil.rmtree(tmp, ignore_errors=True)
    try:
        power = throttled(subprocess.run(["vcgencmd", "get_throttled"], capture_output=True, text=True).stdout)
    except OSError:
        power = []
    power += [w for w in pi.said() if w not in power]
    model = pathlib.Path("/proc/device-tree/model")
    name = model.read_text().strip("\0\n") if model.exists() else os.uname().machine
    print(f"\n{name}, {os.cpu_count()} cores, output {more['output']}\n\n{table(rows)}\n")
    print(f"The {more['songs']} songs were measured in {more['alone']:.0f} s while nothing played, {more['more']} more in {more['took']:.0f} s beside the last part. Most memory: {more['rss']} MB.")
    if pi.hottest is not None:
        print(f"The hottest: {pi.hottest:.0f} °C.")
    said = verdict(rows, os.cpu_count(), power)
    print("\n" + ("\n".join("- " + x for x in said) if said else "It keeps up."))
    sys.exit(2 if said else 0)


if __name__ == "__main__":
    main()
