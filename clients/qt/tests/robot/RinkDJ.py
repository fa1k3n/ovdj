"""Robot Framework keywords for RinkDJ: a fresh engine, the desktop client driven through its
automation port (DC-15), a second controller on the engine's WebSocket (DC-14), an RCP server
(rinkdj-rcp) for the client's RCP connection and its terminal (DC-16 to DC-20), and the Stream Deck helper
(rinkdj-deck) the client starts (SD-11, SD-12)."""

import json
import os
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path

import websocket  # websocket-client
from robot.api import logger
from robot.api.deco import keyword, library
from robot.libraries.BuiltIn import BuiltIn

ROOT = Path(__file__).resolve().parents[4]


def _free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def _seconds(t):
    if isinstance(t, (int, float)):
        return float(t)
    t = str(t).strip()
    return float(t[:-1]) if t.endswith("s") else float(t)


@library(scope="SUITE", auto_keywords=False)
class RinkDJ:
    def __init__(self):
        self.tmp = None
        self.engine = None
        self.engine_port = None
        self.client = None
        self.auto_port = None
        self.conn = None
        self.controller = None
        self.controller_state = None
        self.rcp = None
        self.rcp_port = None

    # ---------- the engine ----------

    @keyword
    def start_engine(self, demo=True, *extra):
        """Start rinkdj-engine with the demo game, no sound and its own data folder; `extra` are more options, such as --spotify-sim.

        Restarting keeps the port and the data folder, so the client can reconnect to the same game."""
        if self.tmp is None:
            self.tmp = tempfile.mkdtemp(prefix="rinkdj-robot-")
        if self.engine_port is None:
            self.engine_port = _free_port()
        exe = os.environ.get("RINKDJ_ENGINE", str(ROOT / "target/release/rinkdj-engine"))
        args = [exe, "--listen", f"127.0.0.1:{self.engine_port}", "--data", f"{self.tmp}/data", "--no-audio", "--no-demo-audio", "--no-deck"]
        if demo in (True, "True", "true", "${True}"):
            args.append("--demo")
        args += [str(x) for x in extra]
        log = open(f"{self.tmp}/engine.log", "a")
        self.engine = subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT)
        deadline = time.time() + 15
        while time.time() < deadline:
            try:
                with urllib.request.urlopen(f"http://127.0.0.1:{self.engine_port}/health", timeout=1) as r:
                    if r.status == 200:
                        return
            except OSError:
                time.sleep(0.1)
        raise AssertionError("The engine did not start: " + self._tail("engine.log"))

    @keyword
    def stop_engine(self):
        if self.engine:
            self.engine.terminate()
            try:
                self.engine.wait(5)
            except subprocess.TimeoutExpired:
                self.engine.kill()
            self.engine = None

    # ---------- the RCP server ----------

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
    def start_rcp_server(self):
        """Start rinkdj-rcp (fake audio, its demo clips) on a free port, with its own data folder and a
        default.toml with channels 1 and 2. The first start adds the lanes of a normal match, as a screen loading a
        game type does; a restart gets them back from the saved state.

        Restarting keeps the port and the data folder, so the client can reconnect.

        Build it first: cargo build --release -p rinkdj-rcp --features server."""
        if self.tmp is None:
            self.tmp = tempfile.mkdtemp(prefix="rinkdj-robot-")
        if self.rcp_port is None:
            self.rcp_port = _free_port()
        first = not os.path.exists(f"{self.tmp}/rcp-data")
        config = f"{self.tmp}/default.toml"
        with open(config, "w") as f:
            f.write('[[channel]]\nid = 1\noutput = "default"\n\n[[channel]]\nid = 2\noutput = "default"\n')
        exe = os.environ.get("RINKDJ_RCP", str(ROOT / "target/release/rinkdj-rcp"))
        args = [exe, "--config", config, "--listen", f"127.0.0.1:{self.rcp_port}", "--ws", f"127.0.0.1:{_free_port()}",
                "--data", f"{self.tmp}/rcp-data"]
        log = open(f"{self.tmp}/rcp.log", "a")
        self.rcp = subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT)
        deadline = time.time() + 15
        while time.time() < deadline:
            if self.rcp.poll() is not None:
                raise AssertionError("The RCP server stopped: " + self._tail("rcp.log"))
            try:
                conn = socket.create_connection(("127.0.0.1", self.rcp_port), timeout=1)
            except OSError:
                time.sleep(0.1)
                continue
            with conn:
                if first:
                    self._rcp_lines(conn, self.STANDARD_LANES)
            return
        raise AssertionError("The RCP server did not start: " + self._tail("rcp.log"))

    def _rcp_lines(self, conn, lines):
        """Send RCP lines on a connection and check each is answered 202."""
        conn.settimeout(5)
        replies = conn.makefile("r", encoding="utf-8", newline="\r\n")
        for line in lines:
            conn.sendall((line + "\r\n").encode())
            got = replies.readline().strip()
            if not got.startswith("202"):
                raise AssertionError(f"{line}: {got}")

    @keyword
    def seed_streaming_tracks(self, fixture):
        """Put a fixture (clients/qt/tests/fixtures/NAME) as the RCP server's streaming tracks learned before
        (DATA/rcp-streaming-tracks.json, #42): with no Spotify, the server knows them as after a restart. Takes effect
        at the server's next start."""
        if self.tmp is None:
            self.tmp = tempfile.mkdtemp(prefix="rinkdj-robot-")
        os.makedirs(f"{self.tmp}/rcp-data", exist_ok=True)
        shutil.copyfile(ROOT / "clients/qt/tests/fixtures" / fixture, f"{self.tmp}/rcp-data/rcp-streaming-tracks.json")

    @keyword
    def stop_rcp_server(self):
        if self.rcp:
            self.rcp.terminate()
            try:
                self.rcp.wait(5)
            except subprocess.TimeoutExpired:
                self.rcp.kill()
            self.rcp = None

    @keyword
    def kill_engine(self):
        """Stop the engine as a crash would: SIGKILL, with no chance to save on the way out."""
        if self.engine:
            self.engine.kill()
            self.engine.wait(5)
            self.engine = None

    # ---------- the fake RCP server (clients/rcp-web/dev/fake.mjs): a game from OVR with invented names ----------

    @keyword
    def start_fake_rcp(self):
        """Start the web screen's fake RCP server with RCP over TCP: lanes, sound-effect pads, a game followed from OVR
        with events, line-ups and penalties (invented names), and test hooks (`Fake`)."""
        if self.tmp is None:
            self.tmp = tempfile.mkdtemp(prefix="rinkdj-robot-")
        self.fake_http, self.rcp_port = _free_port(), _free_port()
        log = open(f"{self.tmp}/fake.log", "a")
        self.fake_proc = subprocess.Popen(["node", str(ROOT / "clients/rcp-web/dev/fake.mjs"), "--port", str(self.fake_http), "--tcp", str(self.rcp_port)],
                                     stdout=log, stderr=subprocess.STDOUT)
        deadline = time.time() + 10
        while True:
            try:
                socket.create_connection(("127.0.0.1", self.rcp_port), timeout=1).close()
                return
            except OSError:
                if time.time() > deadline:
                    raise AssertionError("The fake RCP server did not start: " + self._tail("fake.log"))
                time.sleep(0.1)

    @keyword
    def stop_fake_rcp(self):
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
    def start_client(self, *extra):
        """Start rinkdj-desktop headless, connected to the engine, with its own settings folder; `extra` are more
        options, such as --rcp-terminal.

        Its RCP connection goes to the RCP server (or the fake one) when one was started, and In-game is then the RCP
        screen (#14); else it has none (`--rcp off`), so a test never reaches a real server on this computer."""
        exe = os.environ.get("RINKDJ_DESKTOP", str(ROOT / "clients/qt/build/rinkdj-desktop"))
        self.auto_port = _free_port()
        env = dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software", QT_FORCE_STDERR_LOGGING="1",
                   XDG_CONFIG_HOME=f"{self.tmp}/config", LANG="C.UTF-8")
        # the Stream Deck helper the client starts when its setting is on (build: cargo build --release -p rinkdj-deck)
        env.setdefault("RINKDJ_DECK", str(ROOT / "target/release/rinkdj-deck"))
        log = open(f"{self.tmp}/client.log", "a")
        rcp = f"127.0.0.1:{self.rcp_port}" if self.rcp_port else "off"
        self.client = subprocess.Popen([exe, "--engine", f"127.0.0.1:{self.engine_port}", "--automation", str(self.auto_port), "--rcp", rcp, *[str(x) for x in extra]],
                                       stdout=log, stderr=subprocess.STDOUT, env=env)
        deadline = time.time() + 20
        while time.time() < deadline:
            if self.client.poll() is not None:
                raise AssertionError("The client stopped: " + self._tail("client.log"))
            try:
                self.conn = socket.create_connection(("127.0.0.1", self.auto_port), timeout=10).makefile("rw", encoding="utf-8")
                return
            except OSError:
                time.sleep(0.2)
        raise AssertionError("The client did not open its automation port: " + self._tail("client.log"))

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
        """Stop the client, the controller and the engine; keep their logs in the output folder."""
        self.stop_client()
        if self.controller:
            self.controller.close()
            self.controller = None
        self.stop_engine()
        self.stop_rcp_server()
        self.stop_fake_rcp()
        if self.tmp:
            out = Path(BuiltIn().get_variable_value("${OUTPUT DIR}", "."))
            suite = BuiltIn().get_variable_value("${SUITE NAME}", "suite").replace(" ", "_")
            for name in ("engine.log", "client.log", "rcp.log", "fake.log"):
                if os.path.exists(f"{self.tmp}/{name}"):
                    shutil.copy(f"{self.tmp}/{name}", out / f"{suite}-{name}")
            shutil.rmtree(self.tmp, ignore_errors=True)
            self.tmp = None
            self.engine_port = None
            self.rcp_port = None

    def _tail(self, name, lines=15):
        try:
            return "\n" + "".join(open(f"{self.tmp}/{name}").readlines()[-lines:])
        except OSError:
            return "(no log)"

    def _call(self, op, **args):
        if not self.conn:
            raise AssertionError("The client is not running")
        self.conn.write(json.dumps({"op": op, **args}) + "\n")
        self.conn.flush()
        line = self.conn.readline()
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
    def click(self, name, button="left"):
        """Click the item with this objectName, waiting up to 5 s for it to be there."""
        self._wait(f"Cannot click {name}", lambda: (self._call("click", name=name, button=button) is not None, None), 5)

    @keyword
    def press_and_hold(self, name, seconds):
        """Hold the mouse button down on the item for `seconds`, then let go (the 3 s undo)."""
        self._call("press", name=name)
        time.sleep(_seconds(seconds))
        self._call("release", name=name)

    @keyword
    def resize_window(self, width, height):
        self._call("resize", w=int(width), h=int(height))
        time.sleep(0.5)

    @keyword
    def right_click(self, name):
        self.click(name, "right")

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
        self._wait("The client is not connected", lambda: (lambda r: (r["connected"], r["connected"]))(self._call("state")), timeout)

    @keyword
    def client_opened_page(self):
        """The last web page the client would have opened in the browser (the client opens none under test)."""
        return self._call("state")["opened"]

    @keyword
    def client_should_be_disconnected(self, timeout="5s"):
        self._wait("The client is still connected", lambda: (lambda r: (not r["connected"], r["connected"]))(self._call("state")), timeout)

    @keyword
    def take_screenshot(self, name="screenshot", item=""):
        """Save the client's window (or the window with `item`, such as the RCP terminal) in the output folder and show it in the log."""
        out = Path(BuiltIn().get_variable_value("${OUTPUT DIR}", "."))
        test = BuiltIn().get_variable_value("${TEST NAME}", "") or BuiltIn().get_variable_value("${SUITE NAME}", "")
        fn = f"{test}-{name}".replace(" ", "_").replace("/", "_") + ".png"
        self._call("shot", path=str(out / fn), **({"name": item} if item else {}))
        logger.info(f'<img src="{fn}" width="800">', html=True)

    # ---------- the RCP connection and its terminal ----------

    # ---------- the Stream Deck helper (SD-11, SD-12) ----------

    @keyword
    def deck_helper(self, key):
        """A value of the client's Stream Deck helper: enabled, running, pid, rcp, deck, error, program, skin, brightness."""
        return self._call("deck").get(key)

    @keyword
    def deck_helper_should_be(self, key, expected, timeout="5s"):
        def check():
            v = self.deck_helper(key)
            return (str(v) == str(expected) or json.dumps(v) == str(expected)), v
        self._wait(f"the deck helper's {key} is not {expected}", check, timeout)

    @keyword
    def deck_helper_config_should_be(self, key, expected, timeout="3s"):
        """A value in the helper's own settings file, deck.json."""
        def check():
            with open(self.deck_helper("config")) as f:
                v = json.load(f).get(key)
            return str(v) == str(expected), v
        self._wait(f"deck.json's {key} is not {expected}", check, timeout)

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
    def rcp_should_be_connected(self, timeout="5s"):
        self._wait("The client's RCP connection is not up", lambda: (lambda r: (r["connected"], r))(self._call("state")["rcp"]), timeout)

    @keyword
    def rcp_name(self):
        return self._call("state")["rcp"]["name"]

    @keyword
    def rcp_log(self):
        """The latest 200 messages the RCP terminal lists (with its filter), as text."""
        return self._call("state")["rcp"]["log"]

    @keyword
    def rcp_log_should_contain(self, expected, timeout="3s"):
        self._wait(f"The RCP terminal does not show {expected!r}", lambda: (lambda t: (str(expected) in t, t[-2000:]))(self.rcp_log()), timeout)

    @keyword
    def rcp_log_should_not_contain(self, unexpected):
        t = self.rcp_log()
        if str(unexpected) in t:
            raise AssertionError(f"The RCP terminal shows {unexpected!r}: {t[-2000:]}")

    @keyword
    def rcp_log_should_count(self, text, at_least, timeout="3s"):
        """Wait until the RCP terminal shows `text` at least `at_least` times."""
        self._wait(f"The RCP terminal does not show {text!r} {at_least} times",
                   lambda: (lambda n: (n >= int(at_least), n))(self.rcp_log().count(str(text))), timeout)

    @keyword
    def rcp_send(self, line):
        """Type a line into the RCP terminal and press Return."""
        self.type_into("term-input", line)
        self.press_key("Return", item="term-input")

    @keyword
    def engine_address(self):
        return f"127.0.0.1:{self.engine_port}"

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

    # ---------- another controller, on the engine's WebSocket ----------

    @keyword
    def connect_controller(self):
        self.controller_last = {}
        self.controller = websocket.create_connection(f"ws://127.0.0.1:{self.engine_port}/ws", timeout=5)
        self._drain(1.0)

    def _drain(self, wait=0.2):
        self.controller.settimeout(wait)
        try:
            while True:
                m = json.loads(self.controller.recv())
                if m.get("type") == "state":
                    self.controller_state = m
                elif m.get("type") == "deck":
                    self.controller_deck = m
                self.controller_last[m.get("type")] = m
                self.controller.settimeout(0.05)
        except (websocket.WebSocketTimeoutException, TimeoutError):
            pass

    @keyword
    def controller_sends(self, command):
        """Send a command as JSON, as another controller (a phone, a Stream Deck) would."""
        self.controller.send(command if isinstance(command, str) else json.dumps(command))
        self._drain()

    @keyword
    def engine_state(self, path):
        """A value of the engine's state as another controller sees it, such as `score.home` or `slots.0.next`."""
        self._drain()
        v = self.controller_state
        for k in str(path).split("."):
            v = v[int(k)] if isinstance(v, list) else v.get(k)
        return v

    @keyword
    def engine_message(self, type_, path):
        """A value of the last message of a type the engine sent another controller, such as `spotify` `state`."""
        self._drain()
        v = self.controller_last.get(type_, {})
        for k in str(path).split("."):
            v = v[int(k)] if isinstance(v, list) else (v or {}).get(k)
        return v

    @keyword
    def engine_message_should_be(self, type_, path, expected, timeout="3s"):
        def check():
            v = self.engine_message(type_, path)
            return str(v) == str(expected), v
        self._wait(f"engine {type_} {path} is not {expected}", check, timeout)

    @keyword
    def engine_state_should_be(self, path, expected, timeout="3s"):
        def check():
            v = self.engine_state(path)
            return (str(v) == str(expected) or json.dumps(v) == str(expected)), v
        self._wait(f"engine {path} is not {expected}", check, timeout)

    @keyword
    def engine_state_should_stay(self, path, expected, during="1s"):
        """The value stays `expected` for the whole of `during` (for what must not change)."""
        def check():
            v = self.engine_state(path)
            return (str(v) == str(expected) or json.dumps(v) == str(expected)), v
        self._stays(f"engine {path} did not stay {expected}", check, during)

    @keyword
    def engine_state_should_change(self, path, before, timeout="3s"):
        """Wait until the value differs from `before` (a slot's tracks after a reshuffle)."""
        def check():
            v = self.engine_state(path)
            return json.dumps(v) != json.dumps(before), v
        self._wait(f"engine {path} did not change", check, timeout)

    @keyword
    def engine_message_should_reach(self, type_, path, minimum, timeout="5s"):
        """Wait until a number in the engine's last message of a type is at least `minimum` (a playhead)."""
        def check():
            v = self.engine_message(type_, path)
            return v is not None and float(v) >= float(minimum), v
        return self._wait(f"engine {type_} {path} did not reach {minimum}", check, timeout)

    @keyword
    def engine_deck_should_be(self, path, expected, timeout="3s"):
        """A value of the engine's last `deck` message, such as `connected` or `keys.0.label` (SD-02, SD-08)."""
        def check():
            self._drain()
            v = getattr(self, "controller_deck", {})
            for k in str(path).split("."):
                v = v[int(k)] if isinstance(v, list) else (v or {}).get(k)
            return (str(v) == str(expected) or json.dumps(v) == str(expected)), v
        self._wait(f"engine deck {path} is not {expected}", check, timeout)
