"""A sound server of one's own for a test (#591): PipeWire, WirePlumber and its PulseAudio side as on the kit, in a folder of their own and
without any of this computer's sound cards and without a network or Avahi: PipeWire finds AirPlay speakers by itself, and with every card pulled out it
would play on one of them. A card is pulled out and put back, and nothing can ever be heard."""
import array, os, pathlib, shutil, signal, subprocess, threading, time

ROOT = pathlib.Path(__file__).resolve().parents[2]
RATE = 48_000


class SoundServer:
    def __init__(self, folder):
        # a socket's path has room for 108 letters
        self.dir, self.env, self.procs, self.cards = pathlib.Path(folder), {}, [], {}

    def __enter__(self):
        shutil.rmtree(self.dir, ignore_errors=True)
        conf = self.dir / "config/wireplumber/wireplumber.conf.d"
        for d in (conf, self.dir / "run", self.dir / "state"):
            d.mkdir(parents=True)
        (self.dir / "run").chmod(0o700)
        # as the kit has it, and none of this computer's own cards
        shutil.copy(ROOT / "packaging/kit/hardware/wireplumber.conf", conf / "50-ovdj-kit.conf")
        (conf / "99-no-hardware.conf").write_text(
            "wireplumber.profiles = { main = { hardware.audio = disabled, hardware.bluetooth = disabled, hardware.video-capture = disabled } }\n")
        self.env = {"XDG_RUNTIME_DIR": str(self.dir / "run"), "PIPEWIRE_RUNTIME_DIR": str(self.dir / "run"), "PULSE_RUNTIME_PATH": str(self.dir / "run/pulse"),
                    "PULSE_SERVER": f"unix:{self.dir}/run/pulse/native", "DBUS_SESSION_BUS_ADDRESS": "disabled:"}
        own = {**os.environ, **self.env, "DBUS_SYSTEM_BUS_ADDRESS": "unix:path=/nowhere", "XDG_CONFIG_HOME": str(self.dir / "config"), "XDG_STATE_HOME": str(self.dir / "state")}
        try:
            for x in ("pipewire", "wireplumber", "pipewire-pulse"):
                with open(self.dir / f"{x}.log", "w") as log:
                    self.procs.append(subprocess.Popen(["unshare", "--user", "--map-current-user", "--net", x], env=own, stdin=subprocess.DEVNULL, stdout=log, stderr=log))
                time.sleep(.3)
            end = time.monotonic() + 10
            while subprocess.run(["pactl", "info"], env=os.environ | self.env, capture_output=True).returncode:
                if time.monotonic() > end:
                    raise OSError("the sound server does not start")
                time.sleep(.1)
            time.sleep(1)
            self.only_mine()
        except BaseException:
            self.__exit__()
            raise
        return self

    def __exit__(self, *_):
        for p in reversed(self.procs):
            p.terminate()
            try:
                p.wait(5)
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait()
        shutil.rmtree(self.dir, ignore_errors=True)

    def pactl(self, *a):
        return subprocess.run(["pactl", *a], env=os.environ | self.env, check=True, capture_output=True, text=True).stdout.strip()

    def only_mine(self):
        """No output but those of the test: else this stops before a sound is made."""
        if other := [s for s in self.sinks() if s not in self.cards and s not in ("auto_null", "ovdj_spotify")]:
            raise OSError(f"the test's sound server has outputs that are not its own: {other}")

    def plug(self, name, priority=1000):
        self.cards[name] = self.pactl("load-module", "module-null-sink", f"sink_name={name}", "rate=48000", "channels=2", f"sink_properties=priority.session={priority}")

        self.only_mine()

    def pull(self, name):
        self.only_mine()
        self.pactl("unload-module", self.cards.pop(name))

    def sinks(self):
        return [l.split("\t")[1] for l in self.pactl("list", "short", "sinks").splitlines()]


class Ear:
    """What is heard on an output, as (when, how loud 0 to 1) for each 20 ms."""

    def __init__(self, server, card):
        self.heard = []
        self.proc = subprocess.Popen(["parec", f"--device={card}.monitor", "--raw", "--format=s16le", f"--rate={RATE}", "--channels=1", "--latency-msec=10"],
                                     env=os.environ | server.env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        threading.Thread(target=self.listen, daemon=True).start()

    def listen(self):
        while part := self.proc.stdout.read(RATE // 50 * 2):
            self.heard.append((time.monotonic(), max(map(abs, array.array("h", part[:len(part) // 2 * 2])), default=0) / 32768))

    def loud(self, since=0, over=.003):
        """The first time after `since` that something is heard, or None."""
        return next((t for t, v in self.heard if t > since and v > over), None)

    def stop(self):
        self.proc.kill()
        self.proc.wait()
