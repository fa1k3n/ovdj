"""An engine of our own to break (#352), and connections to it. Nothing here reaches another engine: its port, its settings, its music
and its data are its own, in a folder under RUNS."""
import array, base64, json, math, os, pathlib, random, shutil, signal, socket, struct, subprocess, threading, time, wave

ROOT = pathlib.Path(__file__).resolve().parents[2]
EXE = os.environ.get("OVDJ", str(ROOT / "target/release/ovdj-engine"))
# not in /tmp: it is small on the computer this runs on, and shared
RUNS = pathlib.Path(os.environ.get("OVDJ_HARDENING", pathlib.Path.home() / ".cache/ovdj-hardening"))

MUSIC = RUNS / "music-2"  # another number when SONGS changes
# name → seconds; names as a club has them, and as nobody should
SONGS = {
    "goals/a": 2.0, "goals/b": 5.0, "break/a": 3.0, "break/b": 8.0, "break/c": 20.0, "sfx/horn": 0.4,
    "Åäö/Mål för Öster": 4.0, "odd/it's \"quoted\" & 100% <b>": 3.0, "odd/日本語 🏒": 2.5, "odd/a  two spaces": 2.0,
    "beat/a": 16.0, "beat/b": 14.0,
}
BEATS = {"beat/a": 120, "beat/b": 124}  # these have a drum at so many a minute, so that they can meet (#529)
BROKEN = {"broken/empty.mp3": b"", "broken/noise.mp3": bytes(random.Random(1).randbytes(5000)), "broken/half.wav": b"RIFF\xff\xff\xff\xffWAVEfmt "}


def make_music(folder):
    for name, seconds in SONGS.items():
        f = folder / (name + ".wav")
        f.parent.mkdir(parents=True, exist_ok=True)
        pitch = 3 + len(name) % 9
        with wave.open(str(f), "wb") as w:
            w.setnchannels(1), w.setsampwidth(2), w.setframerate(8000)
            every = 8000 * 60 / BEATS.get(name, .001)
            drum = lambda i: 14000 * math.exp(-(i % every) / 300) * math.sin(i % every / (6 if i // every % 4 else 3)) if name in BEATS else 0
            w.writeframes(array.array("h", (int((2000 if name in BEATS else 9000) * math.sin(i / pitch) + drum(i)) for i in range(int(seconds * 8000)))).tobytes())
    for name, data in BROKEN.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_bytes(data)


class Silence:
    """An output of PipeWire's that nobody hears, for as long as this lasts (as bench/latency/measure.py has)."""

    def __enter__(self):
        self.name = f"ovdj_hardening_{os.getpid()}"
        self.module = subprocess.run(["pactl", "load-module", "module-null-sink", f"sink_name={self.name}", "rate=48000", "channels=2"], check=True, capture_output=True, text=True).stdout.strip()
        return self.name

    def __exit__(self, *_):
        subprocess.run(["pactl", "unload-module", self.module])


def free_port():
    while True:
        p = random.SystemRandom().randrange(12000, 19999)
        with socket.socket() as s:
            try:
                s.bind(("127.0.0.1", p))
                return p
            except OSError:
                pass


class KitSays:
    """What makes an engine think that it is on a portable kit (#490): a socket that says ok to everything, and a file with what the kit's update is doing."""
    STATES = ("none", "checking", "ready", "waiting", "installing", "restarting", "updated", "back", "refused")

    def __init__(self, engine):
        self.told, at = engine.dir / "told", engine.dir / "kit.sock"
        self.say({"state": "none", "running": "1.0", "arch": "x86_64"})
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.bind(str(at)), self.sock.listen(20)
        engine.env |= {"OVDJ_KIT_SOCKET": str(at), "OVDJ_UPDATE_STATE": str(self.told)}
        threading.Thread(target=self.answer, daemon=True).start()

    def say(self, state):
        new = self.told.with_suffix(".new")
        new.write_text(json.dumps(state)), new.rename(self.told)

    def answer(self):
        while True:
            try:
                q, _ = self.sock.accept()
                q.recv(200), q.sendall(b"ok\ndone\n"), q.close()
            except OSError:
                if self.sock.fileno() < 0:
                    return

    def stop(self):
        self.sock.shutdown(socket.SHUT_RDWR), self.sock.close()

    @classmethod
    def next(cls, d):
        s = {"state": d.choice(cls.STATES), "running": d.choice(["1.0", "1.0", "1.1"]), "arch": "x86_64"}
        if s["state"] != "none":
            s |= {"version": d.choice(["1.1", "1.2", "1.10", "2", "1.0.0.20270101"]), "from": "1.0", "by": d.choice(["screen", "stick"]), "at": 1800000000 + d.randrange(5)}
        if s["state"] == "refused":
            s["why"] = d.choice(["signature", "kind", "damaged", "nightly", "arch", "same", "older", "space", "failed-before", "install", "busy", "", "<b>new"])
            del s["version"]
        return s


class Engine:
    def __init__(self, name, extra_config="", args=(), limits=None, log_apart=False, output=None, listen="127.0.0.1"):
        self.dir, self.listen = RUNS / name, listen
        shutil.rmtree(self.dir, ignore_errors=True)
        for d in ("home", "data", "scripts", "media"):
            (self.dir / d).mkdir(parents=True)
        if output:  # with another home the sound server is found by its cookie
            for c in ("home/config/pulse", "home/.config/pulse"):
                (self.dir / c).mkdir(parents=True)
                (self.dir / c / "cookie").symlink_to(pathlib.Path.home() / ".config/pulse/cookie")
        shared = MUSIC
        if not shared.exists():
            tmp = RUNS / f"{MUSIC.name}-{os.getpid()}-{threading.get_ident()}"
            make_music(tmp)
            try:
                tmp.rename(shared)
            except OSError:
                shutil.rmtree(tmp)
        shutil.copytree(shared, self.dir / "media", dirs_exist_ok=True)
        self.tcp, self.ws = free_port(), free_port()
        (self.dir / "default.toml").write_text(
            f'[[channel]]\nid = 1\nname = "Music"\noutput = "{output or "default"}"\n[[channel]]\nid = 2\nname = "Effects"\noutput = "{output or "default"}"\n' + extra_config)
        args = [*args, *(["--sound"] if output else [])]
        self.started, self.env = False, {}
        self.proxy = "http://127.0.0.1:9"  # its way out: nobody there
        self.args, self.limits, self.proc, self.log = list(args), limits, None, self.dir / "engine.log"
        self.log_apart = log_apart  # written by another program, as the journal is: it has room when the engine has none

    def start(self, wait=15):
        for again in range(5):
            from_here = self.log.stat().st_size if self.log.exists() else 0
            try:
                return self.launch(wait)
            except Broken:
                # another run's engine took the port since it was found free: other ones at first, the same later, as the screens know them
                if again == 4 or "AddrInUse" not in self.log.read_text(errors="replace")[from_here:]:
                    raise
                if not self.started:
                    self.tcp, self.ws = free_port(), free_port()
                time.sleep(.5)

    def launch(self, wait):
        home = self.dir / "home"
        env = {**os.environ, "HOME": str(home), "XDG_CONFIG_HOME": f"{home}/config", "XDG_DATA_HOME": f"{home}/data", "RUST_BACKTRACE": "1", **self.env}
        # nothing out on the network is ever reached, whatever a game says: OVR's site and Spotify are behind a proxy that is not there
        env |= {k: self.proxy for k in ("HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy")} | {"NO_PROXY": "127.0.0.1", "no_proxy": "127.0.0.1"}
        cmd = [EXE, "--config", self.dir / "default.toml", "--media", self.dir / "media", "--data", self.dir / "data",
               "--scripts", self.dir / "scripts", "--listen", f"{self.listen}:{self.tcp}", "--ws", f"{self.listen}:{self.ws}", *self.args]
        with open(self.log, "a") as log:
            cat = self.log_apart and subprocess.Popen(["cat"], stdin=subprocess.PIPE, stdout=log)
            out = cat.stdin if cat else log
            self.proc = subprocess.Popen([str(c) for c in cmd], stdin=subprocess.DEVNULL, stdout=out, stderr=out, env=env, preexec_fn=self.limits)
            if cat:
                cat.stdin.close()
        end = time.time() + wait
        while time.time() < end and self.alive():
            try:
                socket.create_connection(("127.0.0.1", self.tcp), 1).close()
                time.sleep(.02)
                if not self.alive():
                    break  # it was somebody else's
                self.started = True
                return self
            except OSError:
                time.sleep(0.02)
        raise Broken("start", f"the engine does not start: {self.tail()}")

    def alive(self):
        return self.proc is not None and self.proc.poll() is None

    def stop(self, sig=signal.SIGTERM):
        if self.alive():
            self.proc.send_signal(sig)
            try:
                self.proc.wait(10)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()
                raise Broken("stop", "the engine did not stop in 10 s after SIGTERM")

    def rss(self):
        """MB in memory."""
        with open(f"/proc/{self.proc.pid}/statm") as f:
            return int(f.read().split()[1]) * os.sysconf("SC_PAGE_SIZE") / 1e6

    def cpu(self):
        """Seconds of processor time so far."""
        with open(f"/proc/{self.proc.pid}/stat") as f:
            t = f.read().rsplit(")", 1)[1].split()
        return (int(t[11]) + int(t[12])) / os.sysconf("SC_CLK_TCK")

    def tail(self, n=1200):
        return self.log.read_text(errors="replace")[-n:] if self.log.exists() else ""

    def __enter__(self):
        return self.start()

    def __exit__(self, *_):
        try:
            self.stop()
        except Broken:
            pass


class Broken(Exception):
    """Something that should not happen: its kind (for telling two faults apart) and what was seen."""

    def __init__(self, kind, what):
        super().__init__(f"{kind}: {what}")
        self.kind, self.what = kind, what


class Reply:
    def __init__(self, head, body, took):
        self.head, self.body, self.took = head, body, took
        w = head.split(" ")
        self.code = int(w[0]) if w[0].isdigit() else 0
        self.ok = 200 <= self.code < 300

    def json(self):
        return json.loads(self.body[0])


def quote(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


class Client:
    """A connection over TCP, or over the WebSocket. Used from one thread; events are kept in `events` as they come."""

    def __init__(self, engine, name=None, web=False, timeout=10, host="127.0.0.1", path="/ovcp"):
        self.web, self.buf, self.n, self.events, self.replies, self.loose = web, b"", 0, [], {}, []
        self.lines = path == "/ovcp"  # /sound has none: what comes stays in `buf`
        self.partial, self.on_event, self.on_reply, self.timeout = None, None, None, timeout
        self.tag = os.urandom(3).hex()  # a reply is remembered by its REQ and the screen's name, also over a reconnect
        self.sock = socket.create_connection((host, engine.ws if web else engine.tcp), 5)
        self.sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        if web:
            self.frames = b""
            key = base64.b64encode(os.urandom(16)).decode()
            self.sock.sendall(f"GET {path} HTTP/1.1\r\nHost: {host}:{engine.ws}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                              f"Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n".encode())
            head = b""
            while b"\r\n\r\n" not in head:
                got = self.sock.recv(4096)
                if not got:
                    raise Broken("websocket", "closed during the upgrade")
                head += got
            head, self.frames = head.split(b"\r\n\r\n", 1)
            if b" 101 " not in head.split(b"\r\n")[0]:
                raise Broken("websocket", head.decode(errors="replace"))
        if name:
            self.ask(f"HELLO 0.1 {quote(name)}")

    def frame(self, data, op=1):
        mask, n = os.urandom(4), len(data)
        size = bytes([0x80 | n]) if n < 126 else b"\xfe" + struct.pack(">H", n) if n < 65536 else b"\xff" + struct.pack(">Q", n)
        whole = int.from_bytes(data, "big") ^ int.from_bytes((mask * (n // 4 + 1))[:n], "big") if n else 0
        self.sock.sendall(bytes([0x80 | op]) + size + mask + whole.to_bytes(n, "big"))

    def raw(self, data):
        """These bytes as they are (in one text message on a WebSocket)."""
        self.frame(data) if self.web else self.sock.sendall(data)

    def send(self, line):
        self.n += 1
        req = f"{self.tag}-{self.n}"
        self.raw(f"REQ {req} {line}\r\n".encode())
        return req, time.monotonic()

    def ask(self, line, timeout=None):
        """Send a command and wait for its reply."""
        req, t = self.send(line)
        end = t + (timeout or self.timeout)
        while req not in self.replies:
            if not self.read(end - time.monotonic()):
                raise Broken("no reply", f"{line[:300]!r} was not answered in {timeout or self.timeout} s")
        head, body, at = self.replies.pop(req)
        return Reply(head, body, at - t)

    def read(self, wait=0):
        """Take in what has come, waiting at most `wait` s for something. False when nothing came."""
        self.sock.settimeout(max(wait, 0.001))
        before, self.read_at = getattr(self, "read_at", 0), time.monotonic()
        self.gap = self.read_at - before  # s that nobody read: what comes now may be as old as this
        try:
            got = self.sock.recv(1 << 20)
        except (TimeoutError, BlockingIOError):
            self.read_at = time.monotonic()
            return False
        except OSError as e:
            raise Closed(str(e))
        if not got:
            raise Closed("the engine closed the connection")
        if self.web:
            self.frames += got
            self.unframe()
        else:
            self.buf += got
        self.read_at = time.monotonic()
        if not self.lines:
            return True
        *lines, self.buf = self.buf.split(b"\r\n")
        for l in lines:
            self.line(l.decode("utf-8", "surrogateescape"))
        return True

    def unframe(self):
        while len(self.frames) >= 2:
            op, n, at = self.frames[0] & 15, self.frames[1] & 127, 2
            if n == 126:
                n, at = int.from_bytes(self.frames[2:4], "big"), 4
            elif n == 127:
                n, at = int.from_bytes(self.frames[2:10], "big"), 10
            if len(self.frames) < at + n:
                return
            data, self.frames = self.frames[at:at + n], self.frames[at + n:]
            if op == 8:
                raise Closed(f"the engine closed the WebSocket: {data!r}")
            if op == 9:
                self.frame(data, 10)
            elif op in (0, 1, 2):
                self.buf += data

    def line(self, l):
        """One line: the framing of ovcp/README.md. 200 is a list to an empty line, 201 one line more, 400 the line sent."""
        if self.partial:
            kind, head, body, req = self.partial
            if kind == "list" and l != "":
                body.append(l)
                return
            if kind == "one":
                body.append(l)
            self.partial = None
            return self.whole(head, body, req)
        req, head = None, l
        if l.startswith("RES "):
            _, req, head = l.split(" ", 2)
        code = head[:3]
        if not code.isdigit():
            raise Broken("framing", f"not a reply and not an event: {l[:300]!r}")
        if code == "200":
            self.partial = ("list", head, [], req)
        elif code in ("101", "201") or head == "400 ERROR":
            self.partial = ("one", head, [], req)
        else:
            self.whole(head, [], req)

    def whole(self, head, body, req):
        if head.startswith("101 "):
            try:
                e = (head[4:], json.loads(body[0]), time.monotonic())
            except ValueError:
                raise Broken("framing", f"an event that is not JSON: {head} {body[0][:300]!r}")
            self.on_event(*e) if self.on_event else self.events.append(e)
        elif req:
            self.replies[req] = (head, body, time.monotonic())
            if self.on_reply:
                self.on_reply()
        else:
            self.loose.append((head, body))

    def close(self, rudely=False):
        if rudely:  # RST: as a computer that is gone
            self.sock.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack("ii", 1, 0))
        self.sock.close()


class Closed(Broken):
    def __init__(self, what):
        super().__init__("closed", what)
