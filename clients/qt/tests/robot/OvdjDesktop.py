"""Robot Framework keywords for OV DJ Desktop: an OVCP server (ovdj-engine) or the web screen's fake one, the desktop
client driven through its automation port (DC-15), another OVCP client on the same server (DC-14), the client's
OVCP terminal (DC-16 to DC-20), and the Stream Deck the client drives, a fake one in memory (SD-11 to SD-14, SD-24, SD-25)."""

import functools
import json
import os
import random
import re
import shutil
import threading
import socket
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path

from robot.api import SkipExecution, logger
from robot.utils import timestr_to_secs
from robot.api.deco import keyword, library
from robot.libraries.BuiltIn import BuiltIn

ROOT = Path(__file__).resolve().parents[4]


_given = {}  # the ports given out, the oldest first


# Ports from OVDJ_PORTS ("20000-20999"), so that suites running at the same time never share one; else 20000-32000.
_PORTS = tuple(int(x) + i for i, x in enumerate(os.environ.get("OVDJ_PORTS", "20000-31999").split("-")))


def _free_port():
    """A port nobody has, below those the system hands out itself (32768 up): one of those can be taken by any
    connection between here and the server's start. One not given before if there is one, else the one given longest ago."""
    fresh = [p for p in range(*_PORTS) if p not in _given]
    random.shuffle(fresh)
    for port in fresh + list(_given):
        with socket.socket() as s:
            try:
                s.bind(("127.0.0.1", port))
            except OSError:
                continue
        _given.pop(port, None)
        _given[port] = True
        return port
    raise AssertionError(f"No free port from {_PORTS[0]} to {_PORTS[1] - 1}")


@functools.cache
def _midday():
    """A time zone where it is now 12:xx: a game "in 8 minutes" is on the same day, also when the tests run near midnight (#753).
    As in the web screen's dev/ui.mjs. Etc/GMT-N is UTC+N.
    Chosen once: the server and the desk have the same one, also when a full hour passes between their starts (#781)."""
    off = (12 - time.gmtime().tm_hour + 36) % 24 - 12
    return f"Etc/GMT{'-' if off > 0 else '+'}{abs(off)}"


def _seconds(t):
    if isinstance(t, (int, float)):
        return float(t)
    t = str(t).strip()
    return float(t[:-1]) if t.endswith("s") else float(t)


@library(scope="SUITE", auto_keywords=False)
class OvdjDesktop:
    def __init__(self):
        self.tmp = None
        self.page_given = ""
        self.client = None
        self.auto_port = None
        self.conn = None
        self.ovcp = None
        self.ovcp_port = None
        self.host = "127.0.0.1"
        self.secure = None  # a box's encrypted ports
        self.headphones = False
        self.scoreboard = False
        self.sys = None
        self.buses = []

    # ---------- the OVCP server ----------

    # The lanes of a normal match, as a screen loading a game type sends them (#47: nothing is built in).
    STANDARD_LANES = [
        'LANE ADD 1-10 "Intermission" RESUME ON AUTO ON LOOP ON',
        'LANE ADD 1-20 "Break music" RESUME ON AUTO ON LOOP ON',
        'LANE ADD 1-30 "Power play"',
        'LANE ADD 1-40 "Penalty"',
        'LANE ADD 1-50 "Away goal"',
        'LANE ADD 1-60 "Home goal"',
        'LANE ADD 2-10 "Crowd SFX"',
    ]

    @keyword
    def make_music_folder(self):
        """A music folder with one song, `test/quiet-then-loud`: 20 s, a quiet half and a loud one, and a cover beside it
        (red over blue)."""
        import array
        import math
        import struct
        import wave
        import zlib
        folder = Path(tempfile.mkdtemp(prefix="ovdj-desktop-music-"))
        (folder / "test").mkdir()
        rate = 8000
        with wave.open(str(folder / "test/quiet-then-loud.wav"), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(rate)
            w.writeframes(array.array("h", (int((6000 if i < 10 * rate else 24000) * math.sin(i / 5) * (0.6 + 0.4 * math.sin(i / 1500)))
                                            for i in range(20 * rate))).tobytes())
        def chunk(kind, data):
            return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
        rows = b"".join(b"\0" + (b"\xc8\x28\x1e" if y < 100 else b"\x1e\x46\xb4") * 200 for y in range(200))
        (folder / "test/quiet-then-loud.png").write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 200, 200, 8, 2, 0, 0, 0))
                                                          + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))
        return str(folder)

    @keyword
    def add_a_song_with_a_beat(self, folder, name="two-a-second", tempo=120):
        """`test/<name>` in the music folder: 40 s, `tempo` thumps a minute, and a louder one every fourth."""
        import array
        import math
        import wave
        rate = 8000
        step = rate * 60 / float(tempo)
        def at(i):
            t = i % step
            return int((26000 if int(i / step) % 4 == 0 else 17000) * math.exp(-t / 500) * math.sin(t / 9))
        with wave.open(f"{folder}/test/{name}.wav", "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(rate)
            w.writeframes(array.array("h", (at(i) for i in range(40 * rate))).tobytes())

    @keyword
    def make_venue_music_folder(self):
        """A venue's music folder with two songs of 20 s that differ: `club/blue-line` and `club/red-line`."""
        import array
        import math
        import wave
        folder = Path(tempfile.mkdtemp(prefix="ovdj-desktop-venue-"))
        (folder / "club").mkdir()
        for name, pitch in (("blue-line", 5), ("red-line", 7)):
            with wave.open(str(folder / f"club/{name}.wav"), "wb") as w:
                w.setnchannels(1)
                w.setsampwidth(2)
                w.setframerate(8000)
                w.writeframes(array.array("h", (int(9000 * math.sin(i / pitch)) for i in range(20 * 8000))).tobytes())
        return str(folder)

    @keyword
    def go_to_computer(self, name):
        """Leave this computer (the client and the server stop) for another, new or used before: each has its own data folders,
        and all have the same USB sticks."""
        if self.tmp is None:
            self.home = tempfile.mkdtemp(prefix="ovdj-desktop-robot-")
        self.stop_client()
        self.stop_ovcp_server()
        self.ovcp_port = None
        self.headphones = False
        self.scoreboard = False
        self.sys = None
        self.buses = []
        self.tmp = f"{self.home}/{name}"
        os.makedirs(f"{self.home}/sticks", exist_ok=True)
        if not os.path.exists(self.tmp):
            os.makedirs(self.tmp)
            os.symlink(f"{self.home}/sticks", f"{self.tmp}/sticks")

    @keyword
    def rename_file(self, was, now):
        os.rename(was, now)

    @keyword
    def give_the_venue_more_buses(self, *names):
        """The server started next has these buses after Music and Effects (#322)."""
        self.buses = list(names)

    @keyword
    def give_the_venue_headphones(self):
        """The server started next has headphones, the PFL bus (#215)."""
        self.headphones = True

    @keyword
    def give_the_venue_headphones_on_desks(self):
        """The server started next has headphones that are heard only over the network. Started with --sound it mixes them
        for real; the arena's output is one that no computer has, so that nothing is ever heard here."""
        self.headphones = "desks"

    @keyword
    def give_the_venue_its_music_on_desks(self):
        """The server started next sends the music's bus over the network alone (#322). Started with --sound it mixes for real,
        and nothing is heard here; the effects' output is one that no computer has."""
        self.headphones = "arena"

    @keyword
    def restart_ovcp_server_as_another_computer(self, *extra):
        """The server again, on this computer's own address on the network instead of 127.0.0.1: to it, a client that comes
        that way is on another computer, and must pair. Skips where there is no such address."""
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
            try:
                s.connect(("192.0.2.1", 9))  # sends nothing: only asks which address would be used
                host = s.getsockname()[0]
            except OSError:
                host = "127.0.0.1"
        if host.startswith("127."):
            raise SkipExecution("This computer has no address on a network")
        self.stop_ovcp_server()
        self.host = host
        self.start_ovcp_server(*extra)

    @keyword
    def what_is_kept_of_the_pairing(self):
        return (Path(self.tmp) / "config/ovdj-desktop/paired.json").read_text()

    @keyword
    def restart_ovcp_server_as_a_box(self, own="yes", new_key="no", lease=""):
        """The server again, with the encrypted ports of a box (#664), on this computer's address on the network. `own`: a client here is
        on the box's own network, where plain text will do too; else on somebody else's. `new_key`: it was wiped. `lease`: for how many
        seconds a device is let in, and after how many away it is forgotten: `5,2`."""
        if self.host.startswith("127."):
            self.restart_ovcp_server_as_another_computer()
        self.stop_ovcp_server()
        if new_key == "yes":
            for f in Path(f"{self.tmp}/ovcp-data").glob("ovcp-secure.json*"):  # its copy too
                f.unlink()
        self.secure = self.secure or (_free_port(), _free_port())
        at = self.host if own == "yes" else "10.42.0.1"
        self.start_ovcp_server(env={**({"OVDJ_LEASE": lease} if lease else {}), "OVDJ_SECURE": "tcp=%s:%d,web=%s:%d,plain=%s/32" % (self.host, self.secure[0], self.host, self.secure[1], at)})

    @keyword
    def another_address_of_the_server(self):
        """HOST:PORT that leads to the suite's server, for a client that has never been there: to it, another server."""
        def carry(a, b):
            try:
                while data := a.recv(65536):
                    b.sendall(data)
            except OSError:
                pass
            for s in (a, b):
                try:
                    s.shutdown(socket.SHUT_RDWR)
                except OSError:
                    pass

        def serve(at):
            while True:
                here, _ = at.accept()
                try:
                    there = socket.create_connection((self.host, self.ovcp_port))
                except OSError:
                    here.close()
                    continue
                for pair in ((here, there), (there, here)):
                    threading.Thread(target=carry, args=pair, daemon=True).start()

        at = socket.create_server(("127.0.0.1", 0))
        threading.Thread(target=serve, args=(at,), daemon=True).start()
        return "%s:%d" % at.getsockname()

    @keyword
    def the_servers_pin(self):
        """The PIN last printed in the server's log."""
        def check():
            pins = re.findall(r"pairing PIN for a new device: (\d+)", Path(f"{self.tmp}/ovcp.log").read_text())
            return (bool(pins), pins[-1] if pins else "none yet")
        return self._wait("The PIN in the server's log", check, "5s")

    @keyword
    def wire_a_scoreboard(self):
        """The server started next has the arena's scoreboard on an input (#533), whose clock stands."""
        if self.tmp is None:
            self.tmp = tempfile.mkdtemp(prefix="ovdj-desktop-robot-")
        self.scoreboard = True
        self.the_scoreboard("0")

    @keyword
    def the_scoreboard(self, says):
        """`1`: the arena's clock runs; `0`: it stands; anything else: the input cannot be read."""
        new = Path(f"{self.tmp}/scoreboard.new")
        new.write_text(str(says))
        new.rename(f"{self.tmp}/scoreboard")

    @keyword
    def start_ovcp_server(self, *extra, env=None):
        """Start ovdj-engine (fake audio, its demo clips) on a free port, with its own data folder and a
        default.toml with channels 1 and 2; `extra` are more options, such as --spotify-sim (which needs the
        server built with the feature spotify). The first start adds the lanes of a normal match, as a screen
        loading a game type does; a restart gets them back from the saved state.

        Restarting keeps the port and the data folder, so the client can reconnect.

        Build it first: cargo build --release -p ovdj-engine --features server,spotify."""
        if self.tmp is None:
            self.tmp = tempfile.mkdtemp(prefix="ovdj-desktop-robot-")
        if self.ovcp_port is None:
            self.ovcp_port = _free_port()
        first = not os.path.exists(f"{self.tmp}/ovcp-data")
        config = f"{self.tmp}/default.toml"
        with open(config, "w") as f:
            out = "alsa_output.ovdj-desktop-test-none" if self.headphones in ("desks", "arena") else "default"
            one = 'outputs = [{ network = "desks" }]' if self.headphones == "arena" else f'output = "{out}"'
            f.write(f'[[channel]]\nid = 1\nname = "Music"\n{one}\n\n[[channel]]\nid = 2\nname = "Effects"\noutput = "{out}"\n')
            for i, name in enumerate(self.buses, 3):
                f.write(f'\n[[channel]]\nid = {i}\nname = "{name}"\noutput = "{out}"\n')
            if self.headphones == "desks":
                f.write('\n[pfl]\noutputs = [{ network = "desks" }]\n')
            elif self.headphones and self.headphones != "arena":
                f.write('\n[pfl]\noutputs = [{ name = "headphones" }]\n')
            if self.scoreboard:
                f.write(f'\n[gametime.gpio]\nfile = "{self.tmp}/scoreboard"\n')
        exe = os.environ.get("OVDJ", str(ROOT / "target/release/ovdj-engine"))
        args = [exe, "--config", config, "--listen", f"{self.host}:{self.ovcp_port}", "--ws", f"127.0.0.1:{_free_port()}",
                "--data", f"{self.tmp}/ovcp-data", "--scripts", f"{self.tmp}/scripts", *[str(x) for x in extra]]
        log = open(f"{self.tmp}/ovcp.log", "a")
        self.ovcp = subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT, env=dict(os.environ, **({"OVDJ_SYS": self.sys} if self.sys else {}), **(env or {})))
        deadline = time.time() + 15
        while time.time() < deadline:
            if self.ovcp.poll() is not None:
                raise AssertionError("The OVCP server stopped: " + self._tail("ovcp.log"))
            try:
                conn = socket.create_connection((self.host, self.ovcp_port), timeout=1)
            except OSError:
                time.sleep(0.1)
                continue
            with conn:
                if first:
                    self._ovcp_lines(conn, self.STANDARD_LANES)
            return
        raise AssertionError("The OVCP server did not start: " + self._tail("ovcp.log"))

    def _ovcp_lines(self, conn, lines):
        """Send OVCP lines on a connection and check each is answered 202."""
        conn.settimeout(5)
        replies = conn.makefile("r", encoding="utf-8", newline="\r\n")
        for line in lines:
            conn.sendall((line + "\r\n").encode())
            got = replies.readline().strip()
            if not got.startswith("202"):
                raise AssertionError(f"{line}: {got}")

    @keyword
    def the_computer_is_a_pi(self, temp=55000, weak=0):
        """The server's computer has a Raspberry Pi's sensors (#737): its heat in thousandths of a degree, and whether its power
        is too weak. Before the server's start; after it, what they say now."""
        if self.tmp is None:
            self.tmp = tempfile.mkdtemp(prefix="ovdj-desktop-robot-")
        self.sys = f"{self.tmp}/sys"
        for i, (name, file, value) in enumerate([("cpu_thermal", "temp1_input", temp), ("rpi_volt", "in0_lcrit_alarm", weak)]):
            at = Path(self.sys, f"class/hwmon/hwmon{i}")
            at.mkdir(parents=True, exist_ok=True)
            for f, text in (("name", name), (file, value)):
                (at / f"{f}.new").write_text(f"{text}\n")
                (at / f"{f}.new").rename(at / f)

    @keyword
    def seed_streaming_tracks(self, fixture):
        """Put a fixture (clients/qt/tests/fixtures/NAME) as the OVCP server's streaming tracks learned before
        (DATA/ovcp-streaming-tracks.json, #42): with no Spotify, the server knows them as after a restart. Takes effect
        at the server's next start."""
        if self.tmp is None:
            self.tmp = tempfile.mkdtemp(prefix="ovdj-desktop-robot-")
        os.makedirs(f"{self.tmp}/ovcp-data", exist_ok=True)
        shutil.copyfile(ROOT / "clients/qt/tests/fixtures" / fixture, f"{self.tmp}/ovcp-data/ovcp-streaming-tracks.json")

    @keyword
    def start_ovcp_server_without_lanes(self, *extra):
        """Start ovdj-engine as a new user has it: no game type loaded, no shortcuts (#295), and nothing kept from one before (#910)."""
        if self.tmp:
            shutil.rmtree(f"{self.tmp}/ovcp-data", ignore_errors=True)
        lanes, self.STANDARD_LANES = self.STANDARD_LANES, []
        try:
            self.start_ovcp_server(*extra)
        finally:
            self.STANDARD_LANES = lanes

    @keyword
    def write_script(self, name, text):
        """An automation script of the venue's own (#335): the server reads it within some seconds."""
        os.makedirs(f"{self.tmp}/scripts", exist_ok=True)
        Path(f"{self.tmp}/scripts/{name}").write_text(text, encoding="utf-8")

    @keyword
    def stop_ovcp_server(self):
        if self.ovcp:
            self.ovcp.terminate()
            try:
                self.ovcp.wait(5)
            except subprocess.TimeoutExpired:
                self.ovcp.kill()
            self.ovcp = None

    # ---------- the fake OVCP server (clients/ovcp-web/dev/fake.mjs): a game from OVR with invented names ----------

    @keyword
    def start_fake_ovcp(self):
        """Start the web screen's fake OVCP server with OVCP over TCP: lanes, sound-effect pads, a game followed from OVR
        with events, line-ups and penalties (invented names), and test hooks (`Fake`)."""
        if self.tmp is None:
            self.tmp = tempfile.mkdtemp(prefix="ovdj-desktop-robot-")
        self.fake_http, self.ovcp_port = _free_port(), _free_port()
        log = open(f"{self.tmp}/fake.log", "a")
        self.fake_proc = subprocess.Popen(["node", str(ROOT / "clients/ovcp-web/dev/fake.mjs"), "--port", str(self.fake_http), "--tcp", str(self.ovcp_port)],
                                     stdout=log, stderr=subprocess.STDOUT, env=dict(os.environ, TZ=_midday()))
        deadline = time.time() + 10
        while True:
            try:
                socket.create_connection(("127.0.0.1", self.ovcp_port), timeout=1).close()
                return
            except OSError:
                if time.time() > deadline:
                    raise AssertionError("The fake OVCP server did not start: " + self._tail("fake.log"))
                time.sleep(0.1)

    @keyword
    def stop_fake_ovcp(self):
        if getattr(self, "fake_proc", None):
            self.fake_proc.terminate()
            self.fake_proc.wait(5)
            self.fake_proc = None

    @keyword
    def fake(self, path):
        """A test hook of the fake server, such as /fake/goal or /fake/storm?ms=50&for=10000."""
        with urllib.request.urlopen(f"http://127.0.0.1:{self.fake_http}{path}", timeout=5) as r:
            r.read()

    @keyword
    def fake_commands(self, prefix=""):
        """The commands the fake server received (without REQ tags) that start with `prefix`."""
        with urllib.request.urlopen(f"http://127.0.0.1:{self.fake_http}/fake/log", timeout=5) as r:
            got = json.loads(r.read())["received"]
        return [x["cmd"] for x in got if x["cmd"].startswith(prefix)]

    @keyword
    def fake_should_have_received(self, command, timeout="3s"):
        self._wait(f"The fake server did not receive {command!r}", lambda: (command in self.fake_commands(), self.fake_commands()[-5:]), timeout)

    # ---------- the desktop client ----------

    @keyword
    def choose_emergency_songs(self, goal, *breaks):
        """The songs this computer plays when the box is gone (#404), of 2 s each, chosen before the client starts; `~` before a
        name: that file is not there. The files' folder."""
        import wave
        folder = Path(self.tmp) / "emergency"
        folder.mkdir()
        for n in (goal, *breaks):
            if n.startswith("~"):
                continue
            with wave.open(str(folder / f"{n}.wav"), "wb") as w:
                w.setnchannels(2)
                w.setsampwidth(2)
                w.setframerate(44100)
                w.writeframes(bytes(2 * 44100 * 4))
        file = lambda n: str(folder / f"{n.lstrip('~')}.wav")
        ini = Path(self.tmp) / "config/ovdj-desktop/desktop.ini"
        ini.parent.mkdir(parents=True, exist_ok=True)
        with open(ini, "a") as f:
            f.write(f"[General]\nlocal-goal={file(goal)}\nlocal-breaks={', '.join(map(file, breaks))}\n")

    @keyword
    def write_client_settings(self, *values):
        """The client's settings file, anew, with these `key=value`: as an earlier version left it. The client is not running."""
        ini = Path(self.tmp) / "config/ovdj-desktop/desktop.ini"
        ini.parent.mkdir(parents=True, exist_ok=True)
        ini.write_text("[General]\n" + "".join(f"{v}\n" for v in values))

    @keyword
    def start_client(self, *extra):
        """Start ovdj-desktop headless, connected to the OVCP server (or the fake one) started before, with its own
        settings folder; `extra` are more options, such as --ovcp-terminal."""
        exe = os.environ.get("OVDJ_DESKTOP", str(ROOT / "clients/qt/build/ovdj-desktop"))
        self.auto_port = _free_port()
        env = dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software", QT_FORCE_STDERR_LOGGING="1",
                   XDG_CONFIG_HOME=f"{self.tmp}/config", OVDJ_PRESETS=f"{self.tmp}/presets", OVDJ_STICKS=f"{self.tmp}/sticks", LANG="C.UTF-8")
        # the controllers that can be added: fake ones in memory, never a real one on this computer
        env.setdefault("OVDJ_DECK_DEVICE", "fake")
        env.setdefault("OVDJ_MIDI_DEVICE", "fake")
        env.setdefault("OVDJ_SHUTTLE_DEVICE", "fake")
        # the display of this computer is left alone
        env.setdefault("OVDJ_AWAKE", "fake")
        # the headphones on this computer: played by the clock, never on a real output
        env.setdefault("OVDJ_SOUND", "null")
        log = open(f"{self.tmp}/client.log", "a")
        if not self.ovcp_port:
            raise AssertionError("Start the OVCP server (or the fake one) before the client")
        if getattr(self, "fake_proc", None):
            env["TZ"] = _midday()
        self.client = subprocess.Popen([exe, "--automation", str(self.auto_port), "--ovcp", f"{self.host}:{self.ovcp_port}", *[str(x) for x in extra]],
                                       stdout=log, stderr=subprocess.STDOUT, env=env)
        deadline = time.time() + 20
        while time.time() < deadline:
            if self.client.poll() is not None:
                raise AssertionError("The client stopped: " + self._tail("client.log"))
            try:
                self._connect()
                return
            except OSError:
                time.sleep(0.2)
        raise AssertionError("The client did not open its automation port: " + self._tail("client.log"))

    @keyword
    def plug_in_usb_stick(self, name):
        """A folder that the client takes for a USB stick; never a real one on this computer."""
        os.makedirs(f"{self.tmp}/sticks/{name}")

    @keyword
    def put_song_list_on_stick(self, name, venue, days_old=2):
        """A venue's list as MEDIA EXPORT makes it: one of the demo server's own songs, and two it does not have."""
        songs = [{"clip": "goals/rock-the-rink", "title": "Rock The Rink", "length": 95000, "mark": "a1"},
                 {"clip": "goals/arena-horn", "title": "Arena Horn", "artist": "The Zambonis", "length": 61000, "mark": "b2", "isrc": "SEABC1234567"},
                 {"clip": "x/unknown", "title": "Unknown Anthem", "length": 90000, "mark": "c3"}]
        text = {"format": "ovdj-songs", "version": 1, "venue": venue, "made": int(time.time()) - int(days_old) * 86400, "songs": songs}
        Path(f"{self.tmp}/sticks/{name}/{venue} songs.json").write_text(json.dumps(text))

    @keyword
    def usb_stick_song_list(self, name):
        """The one song list on the stick, read."""
        files = list(Path(f"{self.tmp}/sticks/{name}").glob("*.json"))
        if len(files) != 1:
            raise AssertionError(f"Not one file on the stick: {files}")
        return json.loads(files[0].read_text())

    @keyword
    def stop_client(self):
        if self.client:
            try:
                self._call("quit")
            except Exception:
                pass
            try:
                self.client.wait(5)
            except subprocess.TimeoutExpired:
                self.client.kill()
            self.client = None
            self.conn = None

    @keyword
    def kill_client(self):
        """Stop the client as a crash would: SIGKILL, with no chance to stop what it started."""
        if self.client:
            self.client.kill()
            self.client.wait(5)
            self.client = None
            self.conn = None

    @keyword
    def stop_everything(self):
        """Stop the client, the other OVCP client and the servers; keep their logs in the output folder. Fails when the
        client logged an error of its screens' own code (#312), or any binding loop (#694, #974)."""
        wrong = []
        self.stop_client()
        if getattr(self, "other", None):
            self.other.close()
            self.other = None
        self.stop_ovcp_server()
        self.stop_fake_ovcp()
        if self.tmp:
            out = Path(BuiltIn().get_variable_value("${OUTPUT DIR}", "."))
            suite = BuiltIn().get_variable_value("${SUITE NAME}", "suite").replace(" ", "_")
            # where each test has an app of its own (#436) it has logs of its own too
            if test := BuiltIn().get_variable_value("${TEST NAME}"):
                suite += "-" + re.sub(r"\W+", "_", test)
            for name in ("client.log", "ovcp.log", "fake.log"):
                if os.path.exists(f"{self.tmp}/{name}"):
                    shutil.copy(f"{self.tmp}/{name}", out / f"{suite}-{name}")
            if os.path.exists(f"{self.tmp}/client.log"):
                wrong = [x for x in Path(f"{self.tmp}/client.log").read_text(errors="replace").splitlines()
                         if re.search(r"qml.*Error:|Binding loop", x)]
            shutil.rmtree(self.tmp, ignore_errors=True)
            if getattr(self, "home", None):
                shutil.rmtree(self.home, ignore_errors=True)
                self.home = None
            self.tmp = None
            self.ovcp_port = None
        if wrong:
            raise AssertionError("The client logged errors: " + " | ".join(sorted(set(wrong))[:5]))

    def _tail(self, name, lines=15):
        try:
            return "\n" + "".join(open(f"{self.tmp}/{name}").readlines()[-lines:])
        except OSError:
            return "(no log)"

    def _connect(self):
        self.conn = socket.create_connection(("127.0.0.1", self.auto_port), timeout=10).makefile("rw", encoding="utf-8")

    def _call(self, op, **args):
        if not self.client:
            raise AssertionError("The client is not running")
        try:
            if not self.conn:
                self._connect()
            self.conn.write(json.dumps({"op": op, **args}) + "\n")
            self.conn.flush()
            line = self.conn.readline()
        except BaseException:
            # stopped before the answer came, by the test's timeout (#525): it must not be read as the next question's
            self.conn = None
            raise
        if not line:
            raise AssertionError("The client closed its automation port" + self._tail("client.log"))
        r = json.loads(line)
        if not r.get("ok"):
            raise AssertionError(r.get("error", "failed"))
        return r

    def _wait(self, what, check, timeout):
        deadline = time.time() + _seconds(timeout)
        last = None
        while True:
            try:
                ok, last = check()
                if ok:
                    return last
            except AssertionError as e:
                last = str(e)
            if time.time() > deadline:
                raise AssertionError(f"{what}; last seen: {last!r}")
            time.sleep(0.1)

    def _stays(self, what, check, during):
        """`check` holds for the whole of `during`, polled every 0.1 s: for what must not happen (a key that
        does nothing, a press not held long enough yet), where there is no event to wait for."""
        deadline = time.time() + _seconds(during)
        while True:
            ok, last = check()
            if not ok:
                raise AssertionError(f"{what}; seen: {last!r}")
            if time.time() > deadline:
                return
            time.sleep(0.1)

    @keyword
    def keyword_should_keep_succeeding(self, during, name, *args):
        """Run the keyword every 0.1 s for `during`; it must succeed every time."""
        def check():
            try:
                BuiltIn().run_keyword(name, *args)
                return True, None
            except AssertionError as e:
                return False, str(e)
        self._stays(f"{name} failed within {during}", check, during)

    # ---------- what the user sees and does ----------

    @keyword
    def click(self, name, button="left", at=0.5, down=0.5):
        """Click the item with this objectName, waiting up to 5 s for it to be there; `at` of the way along it and `down` it (0 to 1)."""
        self._wait(f"Cannot click {name}", lambda: (self._call("click", name=name, button=button, at=float(at), down=float(down)) is not None, None), 5)

    @keyword
    def wait_until_still(self, name, timeout="5s"):
        """Wait until the item no longer moves or changes size: the same place four times, 50 ms apart. For a lane that slides
        back or a list that opens, before the next click or picture. (What only fades is not seen: ask for its opacity.)"""
        deadline = time.time() + _seconds(timeout)
        last, same = None, 0
        while same < 3:
            try:
                p = self._call("place", name=name)
                now = tuple(round(p[k], 1) for k in "xywh")
            except AssertionError as e:
                now = str(e)
            same = same + 1 if now == last and isinstance(now, tuple) else 0
            last = now
            if time.time() > deadline:
                raise AssertionError(f"{name} is not still after {timeout}; last seen: {last!r}")
            time.sleep(0.05)

    @keyword
    def press_and_hold(self, name, seconds):
        """Hold the mouse button down on the item for `seconds`, then let go (the 3 s undo)."""
        self._call("press", name=name)
        time.sleep(_seconds(seconds))
        self._call("release", name=name)

    @keyword
    def has_the_keys(self, name):
        """Whether the item, or something in it, has the keyboard's focus."""
        return self._call("place", name=name)["keys"]

    @keyword
    def should_not_overlap(self, one, other):
        a, b = self._call("place", name=one), self._call("place", name=other)
        if a["x"] < b["x"] + b["w"] and b["x"] < a["x"] + a["w"] and a["y"] < b["y"] + b["h"] and b["y"] < a["y"] + a["h"]:
            raise AssertionError(f"{one} {a} lies over {other} {b}")

    @keyword
    def hold_finger_on(self, name, seconds=0.6, at=0.5, down=0.5):
        """A finger on the item for so long, without a move, on a touch screen."""
        self._call("finger", name=name, ms=int(float(seconds) * 1000), at=float(at), down=float(down))

    @keyword
    def press(self, name):
        """The mouse button goes down on the item, and stays down until Release."""
        self._call("press", name=name)

    @keyword
    def release(self, name):
        self._call("release", name=name)

    @keyword
    def another_desk_talks(self, name, seconds):
        """Another desk's microphone goes to the arena for `seconds` (#158): packets without a voice in them."""
        def frame(kind, data):
            return bytes([0x80 | kind, 0x80 | len(data), 0, 0, 0, 0]) + data
        with socket.create_connection(("127.0.0.1", self.ovcp_port), timeout=5) as c:
            c.sendall(b"HELLO 0.1 robot\r\n")
            lines = c.makefile("r", encoding="utf-8", newline="\r\n")
            lines.readline()
            port = json.loads(lines.readline())["sound"]
        s = socket.create_connection(("127.0.0.1", port), timeout=5)
        s.sendall(b"GET /sound HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                  b"Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: AAAAAAAAAAAAAAAAAAAAAA==\r\n\r\n")
        s.sendall(frame(1, json.dumps({"name": name, "voice": True}).encode()) + frame(1, b'{"talk":true}'))

        def speak():
            until = time.time() + _seconds(seconds)
            while time.time() < until:
                s.sendall(frame(2, bytes([3, 0, 0, 0, 0])))
                time.sleep(0.05)
            s.close()
        threading.Thread(target=speak, daemon=True).start()

    @keyword
    def drag(self, name, to, at=0.5, down=0.5):
        """Drag the item with this objectName onto the item `to`, `at` of the way along it and `down` it, as a hand does (press, move, let go)."""
        self._wait(f"Cannot drag {name} to {to}", lambda: (self._call("drag", name=name, to=to, at=float(at), down=float(down)) is not None, None), 5)

    @keyword
    def drag_and_hold(self, name, to, at=0.5, begin=0.5):
        """Drag the item, taken `begin` of the way along it (0 to 1), onto the item `to`, `at` of the way along it, and keep holding it."""
        self._wait(f"Cannot drag {name} to {to}", lambda: (self._call("drag", name=name, to=to, at=float(at), begin=float(begin), hold=True) is not None, None), 5)

    @keyword
    def hold_then_drag(self, name, to, seconds=0.7):
        """Hold the item still for so long, drag it onto the item `to`, and keep holding it (#1027)."""
        self._wait(f"Cannot drag {name} to {to}", lambda: (self._call("drag", name=name, to=to, hold=True, wait=int(float(seconds) * 1000)) is not None, None), 5)

    @keyword
    def drag_along(self, name, begin, end):
        """Drag along the item itself, from `begin` to `end` of the way along it (0 to 1), and let go."""
        self._wait(f"Cannot drag along {name}", lambda: (self._call("drag", name=name, to=name, begin=float(begin), at=float(end)) is not None, None), 5)

    @keyword
    def carry(self, to, at=0.5):
        """Take what `Drag And Hold` holds on to the item `to`, and keep holding it."""
        self._call("carry", name=to, at=float(at))

    @keyword
    def let_go(self, over, at=0.5):
        """Let go of what `Drag And Hold` holds, over the item `over`."""
        self._call("drop", name=over, at=float(at))

    @keyword
    def scroll(self, name, by, modifier="", fingers=False, at=0.5):
        """The wheel over the item, `by` notches up, with `modifier` (ctrl or shift) held; `fingers`: two fingers on a touchpad."""
        self._call("wheel", name=name, by=float(by), modifier=modifier, fingers=bool(fingers), at=float(at))

    @keyword
    def a_double_tap_is(self, ms):
        """How soon after the first a press of a shortcut is a double tap, in ms; 0: never, for a test that presses faster than anybody."""
        self._call("twice", ms=int(ms))

    @keyword
    def pinch(self, name, by, at=0.5):
        """Two fingers on a touchpad over the item, `by` times as far apart as they began."""
        self._call("pinch", name=name, by=float(by), at=float(at))

    @keyword
    def resize_window(self, width, height):
        self._call("resize", w=int(width), h=int(height))
        time.sleep(0.5)

    @keyword
    def double_click(self, name):
        self._call("click", name=name, double=True)

    @keyword
    def right_click(self, name):
        self.click(name, "right")

    @keyword
    def time_to_page(self, view):
        """Click a page in the menu: ms until the first frame that has it."""
        r = self._call("timed", name=f"ovcp-nav-{view}", view="ovcp-ingame" if view == "in-game" else f"view-{view}", after=100)
        logger.info(f"{view}: {r}")
        return r["frame"]

    @keyword
    def press_key(self, key, modifiers="", item=""):
        """F1–F12, Space, Escape, Return, Tab, Backspace, Up, Down or a letter; `modifiers` such as ctrl+shift;
        `item` the item (in any window) that gets it, the main window without it."""
        args = {"key": key}
        if modifiers:
            args["modifiers"] = [m for m in str(modifiers).lower().split("+") if m]
        if item:
            args["name"] = item
        self._call("key", **args)

    @keyword
    def hold_key(self, key, repeats=10, item=""):
        """The key held down: one press, and then as many repeats as the system would send."""
        self._call("key", key=key, repeats=int(repeats), **({"name": item} if item else {}))

    @keyword
    def type_into(self, name, text):
        self._wait(f"Cannot type into {name}", lambda: (self._call("type", name=name, text=text) is not None, None), 5)

    @keyword
    def get_text(self, name):
        return self._call("text", name=name)["text"]

    @keyword
    def text_should_be(self, name, expected, timeout="3s"):
        """Wait until the item's text is `expected` (DC-14 allows a second)."""
        self._wait(f"{name} is not {expected!r}", lambda: (lambda t: (t == str(expected), t))(self.get_text(name)), timeout)

    @keyword
    def text_should_contain(self, name, expected, timeout="3s"):
        self._wait(f"{name} does not contain {expected!r}", lambda: (lambda t: (str(expected) in t, t))(self.get_text(name)), timeout)

    @keyword
    def text_should_not_contain(self, name, unexpected, timeout="3s"):
        self._wait(f"{name} still contains {unexpected!r}", lambda: (lambda t: (str(unexpected) not in t, t))(self.get_text(name)), timeout)

    @keyword
    def should_be_visible(self, name, timeout="3s"):
        self._wait(f"{name} is not visible", lambda: (lambda r: (r["visible"], r))(self._call("find", name=name)), timeout)

    @keyword
    def should_not_be_visible(self, name, timeout="3s"):
        self._wait(f"{name} is visible", lambda: (lambda r: (not r["visible"], r))(self._call("find", name=name)), timeout)

    @keyword
    def should_be_disabled(self, name):
        r = self._call("find", name=name)
        if not r["exists"] or r["enabled"]:
            raise AssertionError(f"{name} is not disabled: {r}")

    @keyword
    def get_property(self, name, prop):
        return self._call("prop", name=name, prop=prop)["value"]

    @keyword
    def save_through_dialog(self, name, title, ending):
        """The file dialog `name` opens with `title` and a file name with `ending`: save through it, and give what was written (#431)."""
        def opened():
            d = self._call("dialog", name=name)
            return d["open"] and d["title"] == title and d["file"].endswith(ending), d
        self._wait(f"{name} does not open to {title!r}", opened, "5s")
        path = Path(f"{self.tmp}/saved{ending}")
        path.unlink(missing_ok=True)
        self._call("dialog", name=name, save=str(path))
        self._wait(f"{name} saves nothing", lambda: (path.exists() and path.stat().st_size > 0, str(path)), "5s")
        self._wait(f"{name} stays open", lambda: (lambda d: (not d["open"], d))(self._call("dialog", name=name)), "5s")
        return path.read_text(encoding="utf-8-sig")

    @keyword
    def item_property_should_be(self, name, prop, expected, timeout="3s"):
        """Wait until an element's property, as text, is `expected` (true/false for a boolean)."""
        def check():
            v = self.get_property(name, prop)
            got = str(v).lower() if isinstance(v, bool) else str(v)
            return got == str(expected), got
        self._wait(f"{name}.{prop} is not {expected!r}", check, timeout)

    @keyword
    def visible_names(self, prefix):
        return self._call("names", prefix=prefix)["names"]

    @keyword
    def display_should_be_kept_on(self, on=True, timeout="8s"):
        """Whether the app holds the display (#767): it looks every 5 s."""
        want = str(on).lower() == "true"
        self._wait(f"the display is {'not ' if want else ''}kept on", lambda: (self._call("state")["awake"] == want, None), timeout)

    @keyword
    def client_setting_should_be(self, key, expected, timeout="3s"):
        """Waits a moment: a click is handled after the automation call returns, so the setting can lag (flaky on CI)."""
        last = {}
        def check():
            last["got"] = self._call("settings")[key]
            return (str(last["got"]).lower() == str(expected).lower(), None)
        try:
            self._wait(f"setting {key} is not {expected!r}", check, timeout)
        except AssertionError:
            raise AssertionError(f"setting {key} is {last.get("got")!r}, not {expected!r}") from None

    @keyword
    def client_should_be_connected(self, timeout="5s"):
        """The client's OVCP connection to the server is up."""
        self._wait("The client is not connected", lambda: (lambda r: (r["connected"], r["connected"]))(self._call("state")), timeout)

    @keyword
    def client_should_be_disconnected(self, timeout="5s"):
        self._wait("The client is still connected", lambda: (lambda r: (not r["connected"], r["connected"]))(self._call("state")), timeout)

    @keyword
    def ovcp_address(self):
        """The address of the OVCP server started for the suite, HOST:PORT."""
        return f"{self.host}:{self.ovcp_port}"

    @keyword
    def client_opened_page(self, timeout="5s"):
        """The last web page the client would have opened in the browser (the client opens none under test). It waits for one:
        a login's address comes from the server, later on a busy computer. The page that it gave last is not given again: that one is
        of an earlier login (#729)."""
        def check():
            page = self._call("state")["opened"]
            if page == self.page_given:
                return False, f"still {page!r}"
            return bool(page), page
        self.page_given = self._wait("no other page was opened", check, timeout)
        return self.page_given

    @keyword
    def take_screenshot(self, name="screenshot", item=""):
        """Save the client's window (or the window with `item`, such as the OVCP terminal) in the output folder and show it in the log."""
        out = Path(BuiltIn().get_variable_value("${OUTPUT DIR}", "."))
        test = BuiltIn().get_variable_value("${TEST NAME}", "") or BuiltIn().get_variable_value("${SUITE NAME}", "")
        fn = f"{test}-{name}".replace(" ", "_").replace("/", "_") + ".png"
        self._call("shot", path=str(out / fn), **({"name": item} if item else {}))
        logger.info(f'<img src="{fn}" width="800">', html=True)

    # ---------- the OVCP connection and its terminal ----------

    # ---------- the Stream Deck (SD-11 to SD-14, SD-24, SD-25) ----------

    @keyword
    def stream_deck(self, key, nth=1):
        """A value of the client's Stream Deck, the n-th in its list: enabled, ovcp, deck (plugged in), error, its settings, keys."""
        return self._call("deck", **({"nth": int(nth) - 1} if int(nth) > 1 else {})).get(key)

    @keyword
    def stream_deck_should_be(self, key, expected, timeout="5s", nth=1):
        def check():
            v = self.stream_deck(key, nth)
            return (str(v) == str(expected) or json.dumps(v) == str(expected)), v
        self._wait(f"the Stream Deck's {key} is not {expected}", check, timeout)

    @keyword
    def deck_key_should_be(self, index, field, expected, timeout="5s", nth=1):
        """What key `index` (0-31, row by row) shows: label, sub, big, icon, color, lit, gray, hold, press."""
        def check():
            keys = self.stream_deck("keys", nth) or []
            v = keys[int(index)].get(field) if int(index) < len(keys) else None
            return (str(v) == str(expected) or json.dumps(v) == str(expected)), v
        self._wait(f"deck key {index}'s {field} is not {expected}", check, timeout)

    @keyword
    def plug_in_deck_model(self, model):
        """Another Stream Deck model plugged in, in place of the fake XL: xl, mk2, neo, mini, pedal."""
        self._call("deck", model=model)

    @keyword
    def unplug_the_deck(self):
        """The fake Stream Deck is pulled out; `Plug In Deck Model` puts one back."""
        self._call("deck", unplug=True)

    @keyword
    def press_deck_key(self, index, hold="0s"):
        """Press key `index` as the deck would, keep it down for `hold`, and let go."""
        self._call("deck", key=int(index), down=True)
        time.sleep(timestr_to_secs(hold))
        self._call("deck", key=int(index), down=False)

    @keyword
    def found_controller(self, kind, timeout="5s"):
        """The place in "Add a controller", from 1, of the first one of `kind`: deck, midi or shuttle."""
        def check():
            kinds = [f["kind"] for f in self._call("controllers")["found"]]
            return kind in kinds, kinds
        self._wait(f"no {kind} is offered", check, timeout)
        return [f["kind"] for f in self._call("controllers")["found"]].index(kind) + 1

    @keyword
    def plug_in_controller(self, kind, serial, name, model=""):
        """Another controller in memory, known by its serial number, plugged into this computer."""
        self._call("controllers", plug={"kind": kind, "serial": serial, "name": name, "model": model})

    @keyword
    def pull_out_controller(self, kind, serial):
        self._call("controllers", pull={"kind": kind, "serial": serial})

    @keyword
    def kept_controllers(self):
        """The controllers as the client keeps them in its settings, a dictionary each."""
        return self._call("controllers")["kept"]

    @keyword
    def controller_sends(self, status, a, b):
        """A message from the (fake) DJ controller, as `Controller Sends  0x90  11  127`."""
        self._call("controller", midi=[int(str(status), 0), int(a), int(b)])

    @keyword
    def shuttle_says(self, *reports):
        """Reports from the (fake) ShuttlePRO, five bytes in hex each: the ring, the jog, nothing, the buttons."""
        for r in reports:
            self._shuttle_at = r[:4]
            self._call("shuttle", report=r)

    @keyword
    def shuttle_button(self, button):
        """Button 1 to 15 pressed and let go, with the ring and the jog where they are."""
        bits, at = 1 << (int(button) - 1), getattr(self, "_shuttle_at", "0000")
        self.shuttle_says(f"{at}00{bits & 0xff:02x}{bits >> 8:02x}", f"{at}000000")

    @keyword
    def shuttle_is_plugged(self, on):
        self._call("shuttle", plug=str(on).lower() == "true")

    @keyword
    def controller_is_plugged(self, on):
        self._call("controller", plug=str(on).lower() == "true")

    @keyword
    def controller_light_should_be(self, control, expected, timeout="5s"):
        """What the light of `control` ("note:0:11") was told last: 127 on, 0 off."""
        def check():
            v = (self._call("controller").get("lights") or {}).get(control)
            return str(v) == str(expected), v
        self._wait(f"the light of {control} is not {expected}", check, timeout)

    @keyword
    def client_child_processes(self):
        """The command lines of the processes the client started."""
        found = []
        for stat in Path("/proc").glob("[0-9]*/stat"):  # not pgrep: a small container may lack it
            try:
                # "pid (name) state ppid ...": the name may hold spaces and brackets
                if int(stat.read_text().rpartition(")")[2].split()[1]) == self.client.pid:
                    found.append((stat.parent / "cmdline").read_bytes().replace(b"\0", b" ").decode(errors="replace").strip() or stat.parent.name)
            except (FileNotFoundError, ProcessLookupError):
                pass  # it ended meanwhile
        return found

    @keyword
    def deck_pictures(self, name="deck"):
        """Write the 32 key pictures to the output folder and show them in the log as the deck would."""
        out = Path(BuiltIn().get_variable_value("${OUTPUT DIR}", "."))
        folder = out / name
        folder.mkdir(parents=True, exist_ok=True)
        got = self._call("deck", png=str(folder))
        # as many keys as the model plugged in has (#88)
        cols = {"xl": 8, "mk2": 5, "neo": 4, "mini": 3, "pedal": 3}.get(got.get("model") or "xl", 8)
        count = len(got.get("keys") or []) or 32
        rows = []
        for r in range((count + cols - 1) // cols):
            rows.append("".join(f'<img src="{name}/key-{r * cols + c:02d}.png" width="72" style="margin:2px">' for c in range(cols) if r * cols + c < count))
        logger.info("<div style='background:#333;padding:4px;display:inline-block'>" + "<br>".join(rows) + "</div>", html=True)

    @keyword
    def process_should_be_gone(self, pid, timeout="5s"):
        """No process `pid` any more (a zombie waiting to be reaped counts as gone)."""
        def check():
            try:
                with open(f"/proc/{int(pid)}/stat") as f:
                    state = f.read().rsplit(")", 1)[1].split()[0]
                return state == "Z", f"state {state}"
            except (FileNotFoundError, ProcessLookupError):
                # gone, also when it goes while /proc is read
                return True, None
        self._wait(f"process {pid} still runs", check, timeout)

    @keyword
    def process_command_line(self, pid):
        """The command line of process `pid`, its arguments separated by spaces."""
        with open(f"/proc/{int(pid)}/cmdline", "rb") as f:
            return f.read().replace(b"\0", b" ").decode().strip()

    @keyword
    def ovcp_should_be_connected(self, timeout="5s"):
        self._wait("The client's OVCP connection is not up", lambda: (lambda r: (r["connected"], r))(self._call("state")["ovcp"]), timeout)

    @keyword
    def ovcp_name(self):
        return self._call("state")["ovcp"]["name"]

    @keyword
    def ovcp_log(self):
        """The latest 200 messages the OVCP terminal lists (with its filter), as text."""
        return self._call("state")["ovcp"]["log"]

    @keyword
    def ovcp_log_should_contain(self, expected, timeout="3s"):
        self._wait(f"The OVCP terminal does not show {expected!r}", lambda: (lambda t: (str(expected) in t, t[-2000:]))(self.ovcp_log()), timeout)

    @keyword
    def ovcp_log_should_not_contain(self, unexpected):
        t = self.ovcp_log()
        if str(unexpected) in t:
            raise AssertionError(f"The OVCP terminal shows {unexpected!r}: {t[-2000:]}")

    @keyword
    def ovcp_log_count(self, text):
        return self.ovcp_log().count(str(text))

    @keyword
    def ovcp_log_should_count(self, text, at_least, timeout="3s"):
        """Wait until the OVCP terminal shows `text` at least `at_least` times."""
        self._wait(f"The OVCP terminal does not show {text!r} {at_least} times",
                   lambda: (lambda n: (n >= int(at_least), n))(self.ovcp_log().count(str(text))), timeout)

    @keyword
    def ovcp_send(self, line):
        """Type a line into the OVCP terminal and press Return."""
        self.type_into("term-input", line)
        self.press_key("Return", item="term-input")

    @keyword
    def automation_should_refuse_other_addresses(self):
        """DC-15: the automation port answers on 127.0.0.1 only."""
        addrs = set()
        try:
            out = subprocess.run(["hostname", "-I"], capture_output=True, text=True, timeout=5).stdout.split()
            addrs.update(a for a in out if "." in a and not a.startswith("127."))
        except OSError:
            pass
        if not addrs:
            logger.warn("No address but 127.0.0.1 to try")
        for a in addrs:
            try:
                socket.create_connection((a, self.auto_port), timeout=1).close()
            except OSError:
                continue
            raise AssertionError(f"The automation port answers on {a}")

    # ---------- another OVCP client on the same server (DC-14) ----------

    @keyword
    def other_client_sends(self, line):
        """Send an OVCP line as another client of the server (the web screen, a Stream Deck, Companion) would, and
        return its reply line."""
        for _ in range(2):
            if not getattr(self, "other", None):
                self.other = socket.create_connection((self.host, self.ovcp_port), timeout=5)
                self.other_replies = self.other.makefile("r", encoding="utf-8", newline="\r\n")
            try:
                self.other.sendall((str(line) + "\r\n").encode())
                reply = self.other_replies.readline().strip()
            except ConnectionError:
                reply = ""
            if reply:
                break
            # the server closes a client that has been silent for 15 s, and has not read this line: once more, on a new connection
            self.other.close()
            self.other = None
        # 201 has one line more, which would else be the next command's reply
        self.other_read = self.other_replies.readline().strip() if reply.split(" ")[0] == "201" else ""
        return reply

    @keyword
    def other_client_reads(self, line):
        """The JSON that an OVCP line of another client is answered with (201)."""
        self.other_client_sends(line)
        return self.other_read
