#!/usr/bin/env python3
"""What goes wrong at a venue, not only the happy path (#591): the sound card is pulled out, Spotify drops, the power goes, the desk's network goes.
Each attack is one of the issue's acceptance criteria, against the real engine, desk and kit programs.

    bench/hardening/failures.py                every one of them
    bench/hardening/failures.py output         those whose name has one of the words
"""
import array, contextlib, fcntl, hashlib, json, math, os, pathlib, random, re, signal, subprocess, sys, time, wave

import attacks, monkey, power
from attacks import Box
from engine import RUNS, Broken, Client, Engine
from soundserver import Ear, SoundServer
from kit_network import Kit
from game_sites import Sites, recorded
from spotify_net import Spotify

ROOT = pathlib.Path(__file__).resolve().parents[2]
RUN = pathlib.Path(os.environ["XDG_RUNTIME_DIR"])
FAILURES = []
# known to fail: the issues, and what each line of the fault looks like. Whoever mends one takes it away here
KNOWN = {"entered_late": ("#689", r"late: the scripts hear")}


def fail(kind, bad):
    if bad:
        raise Broken(kind, f"{len(bad)}:\n  " + "\n  ".join(b.replace("\n  ", "\n") for b in bad))


def failure(f):
    FAILURES.append(f)
    return f


def go(c, *lines):
    for l in lines:
        end = time.monotonic() + 15
        # an engine that has just started is still reading its music folder
        while not (r := c.ask(l)).ok and "is not in the music folder" in r.head and time.monotonic() < end:
            time.sleep(.2)
        if not r.ok:
            raise Broken("setup", f"{l}: {r.head}")


def listen(ear, seconds, until=None):
    """Reads what the engine tells for so long, or until something is so."""
    end = time.monotonic() + seconds
    while time.monotonic() < end and not (until and until()):
        ear.read(.02)


USB, HDMI = "alsa_output.usb-Test_S3-00.analog-stereo", "alsa_output.platform-hdmi.hdmi-stereo"


def output_lost(name, others, turns):
    """What was not as the issue wants it, when the card is pulled out in a song and put back, so many times over."""
    bad = []
    with SoundServer(RUN / "ovdj-failures") as s:
        for o in others:
            s.plug(o)
        s.plug(USB, 3000)
        e = Engine("f-output", output=name)
        e.env = dict(s.env)
        with e:
            c, ear, told, box = Client(e, "desk"), Client(e, "ear"), [], None
            ear.on_event = lambda n, b, at: told.append((at, b)) if n == "OUTPUT" and b["channel"] == 1 else None
            ear.ask("SUBSCRIBE")
            go(c, 'LANE ADD 1-10 "Music" AUTO ON LOOP ON', 'LOADBG 1-10 "beat/a"', 'LOADBG 1-10 "beat/b"', "PLAY 1-10")
            a = Ear(s, USB)
            try:
                box = Box(e, "f-output-box")
                listen(ear, 3, a.loud)
                if not a.loud():
                    raise Broken("setup", "the song is not heard on the card")
                box.fine()
                for turn in range(turns):
                    listen(ear, .5 + turn * .37 % 1)  # not always at the same place in the engine's own rounds
                    a.stop()
                    t = time.monotonic()
                    s.pull(USB)
                    (box.w / "cards").write_text("--- no soundcards ---\n")
                    down = lambda: next((at for at, b in told if at > t and b["output"] != "ok"), None)
                    shown = lambda: "No sound" in box.rows()
                    listen(ear, 3, lambda: down() and shown())
                    if not down():
                        bad.append(f"pulled out: no event in 3 s, and STATUS says sound: {json.dumps(c.ask('STATUS').json()['sound'])}")
                    elif down() - t > 1:
                        bad.append(f"pulled out: told after {down() - t:.1f} s")
                    if not shown():
                        bad.append(f"pulled out: after 3 s the display says {box.rows()}")
                    if not e.alive():
                        raise Broken("crash", e.tail())
                    listen(ear, 1 + turn * .53 % 2), c.ask("PING")
                    s.plug(USB, 3000)
                    (box.w / "cards").write_text(" 1 [S3 ]: USB-Audio - x\n")
                    t = time.monotonic()
                    a = Ear(s, USB)
                    listen(ear, 5, lambda: a.loud(t))
                    back = a.loud(t) and a.loud(t) - t
                    print(f"    {name}, beside {others or 'nothing'}: heard again after {f'{back:.2f} s' if back else 'more than 5 s'}", flush=True)
                    if not back or back > 2:
                        bad.append(f"put back: heard after {f'{back:.2f} s' if back else 'more than 5 s'}")
                    c.ask("PING"), ear.ask("PING")
                    box.fine()
            finally:
                a.stop()
                if box:
                    box.stop()
    return bad


def output(name, turns):
    bad = [f"beside {others or 'no other output'}: {b}" for others in ([HDMI], []) for b in output_lost(name, others, turns)]
    fail("output lost", bad)


@failure
def output_lost_named():
    """The USB card is pulled out in a song, and `default.toml` names it: told at once, on the box's display too, no crash, and heard within 2 s when it is back."""
    output(USB, 10)


@failure
def output_lost_default():
    """The same as the kit is set up: its output is "default", and PipeWire moves the song to whatever other output there is."""
    output("default", 3)


# Holds up what the engine reads of a stick, for that engine alone: a stick that stops answering without being gone. While $STICK_DEAD is there.
DEAD_STICK = r"""
#define _GNU_SOURCE
#include <dlfcn.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/types.h>
#include <unistd.h>
static void wait_for(const char *p) { const char *f = getenv("STICK_DEAD"); while (p && f && strstr(p, "/USB/") && !access(f, F_OK)) usleep(10000); }
static void wait_fd(int fd) { char at[64], to[4096]; snprintf(at, sizeof at, "/proc/self/fd/%d", fd); ssize_t n = readlink(at, to, sizeof to - 1); if (n > 0) { to[n] = 0; wait_for(to); } }
ssize_t read(int fd, void *b, size_t n) { static ssize_t (*real)(int, void *, size_t); if (!real) real = dlsym(RTLD_NEXT, "read"); wait_fd(fd); return real(fd, b, n); }
int open64(const char *p, int flags, ...) { static int (*real)(const char *, int, ...); if (!real) real = dlsym(RTLD_NEXT, "open64");
    va_list a; va_start(a, flags); int mode = va_arg(a, int); va_end(a); wait_for(p); return real(p, flags, mode); }
"""


@failure
def stick_stops_answering():
    """A USB stick stops answering while its song plays, without being gone (#638): a short stop is not heard, after a long one the song ends `FAILED` and people are
    told why, and songs of the computer's own disk are heard at once all the while, also after another song of the stick is pressed, or ten (#650)."""
    bad = []
    with SoundServer(RUN / "ovdj-failures") as s:
        s.plug(USB, 3000)
        e = Engine("f-stick", output=USB)
        lib, dead, stick = e.dir / "dead-stick.so", e.dir / "dead", e.dir / "media/USB/RINK"
        subprocess.run(["cc", "-shared", "-fPIC", "-x", "c", "-", "-o", str(lib), "-ldl"], input=DEAD_STICK, text=True, check=True)
        e.env = s.env | {"LD_PRELOAD": str(lib), "STICK_DEAD": str(dead)}
        stick.mkdir(parents=True)
        for name in [f"s{i}" for i in range(12)]:
            with wave.open(str(stick / f"{name}.wav"), "wb") as w:
                w.setnchannels(2), w.setsampwidth(2), w.setframerate(44100)
                w.writeframes(array.array("h", (int(9000 * math.sin(i // 2 / 9)) for i in range(44100 * 2 * (60 if name in ("s0", "s1") else 5)))).tobytes())
        with e:
            c, ear, ends, said, a = Client(e, "desk"), Client(e, "ear"), [], [], Ear(s, USB)

            def event(n, b, at):
                if n == "END":
                    ends.append((at, b["layer"], b["reason"]))
                elif n == "WARNING":
                    said.append((at, json.dumps(b)))
            ear.on_event = event
            ear.ask("SUBSCRIBE")

            def wait(seconds, until=None):
                end = time.monotonic() + seconds
                while (left := end - time.monotonic()) > 0 and not (until and until()):
                    listen(ear, min(1, left), until), c.ask("PING"), ear.ask("PING")
            failed = lambda lane, t: next((at - t for at, l, why in ends if l == lane and at > t and why == "FAILED"), None)
            told = lambda t: any(at > t and "does not answer" in x for at, x in said)

            def silent(t):
                """The longest silence since `t`."""
                on = [t] + [x for x, v in a.heard if x > t and v > .003] + [a.heard[-1][0]]
                return max(y - x for x, y in zip(on, on[1:]))

            def own(when, line):
                t = time.monotonic()
                go(c, line)
                wait(2, lambda: a.loud(t))
                if not (at := a.loud(t)) or at - t > 1:
                    bad.append(f"{when}: a song of the computer's own is heard after {f'{at - t:.1f} s' if at else 'more than 2 s'}")
                if (took := time.monotonic() - t) and not c.ask("PING").ok:
                    bad.append(f"{when}: no answer after {took:.1f} s")
            try:
                go(c, 'LANE ADD 1-20 "Break music"', 'LANE ADD 1-30 "Penalty"', 'LANE ADD 2-20 "Effects"', "PLAY 1-20 USB/RINK/s0")
                wait(3, a.loud)
                wait(1.5)
                t = time.monotonic()
                dead.touch()
                wait(1.5)
                dead.unlink()
                wait(2)
                print(f"    1.5 s without the stick: at most {silent(t):.2f} s of silence", flush=True)
                if silent(t) > .1:
                    bad.append(f"the stick stops for 1.5 s: {silent(t):.1f} s of silence")
                t = time.monotonic()
                dead.touch()
                wait(15, lambda: failed("1-20", t) and told(t))
                if failed("1-20", t) is None:
                    bad.append(f"the stick stops for good: after 15 s its song has not failed, and it has been silent for {silent(t):.0f} s")
                else:
                    print(f"    without the stick: the song has failed after {failed('1-20', t):.1f} s", flush=True)
                if not told(t):
                    bad.append("the stick stops for good: nobody is told")
                own("the stick is dead, another channel", "PLAY 2-20 beat/a")
                go(c, "STOP 2-20 MIX 0")
                wait(1)
                own("the stick is dead", "PLAY 1-30 beat/a")
                go(c, "STOP 1-30 MIX 0")
                wait(1)
                t = time.monotonic()
                go(c, "PLAY 1-20 USB/RINK/s1")
                own("another song of the dead stick is pressed", "PLAY 2-20 beat/a")
                wait(10, lambda: failed("1-20", t))
                if failed("1-20", t) is None:
                    bad.append("another song of the dead stick is pressed: after 10 s it has not failed")
                # a horn, that is over before its disk has been waited for (#676)
                t = time.monotonic()
                go(c, "PLAY 1-30 USB/RINK/s2")
                wait(10, lambda: failed("1-30", t) and told(t))
                if failed("1-30", t) is None or not told(t):
                    bad.append(f"a song of 5 s of the dead stick is pressed: {'it has not failed' if failed('1-30', t) is None else 'nobody is told'} (#676)")
                go(c, "STOP 2-20 MIX 0")
                wait(6)  # the wait for that one is forgotten
                t = time.monotonic()
                go(c, *(f"PLAY 1-20 USB/RINK/s{i}" for i in range(2, 12)))
                go(c, "PLAY 2-20 beat/a")
                wait(5, lambda: a.loud(t))
                late = (a.loud(t) or math.inf) - t
                print(f"    after ten songs of the dead stick, one of the computer's own is heard after {late:.2f} s", flush=True)
                if late > .8:
                    bad.append(f"ten songs of the dead stick are pressed: one of the computer's own is heard after {late:.1f} s (#650)")
                go(c, "STOP 2-20 MIX 0")
                dead.unlink()
                wait(1)
                own("the stick is back, its own song", "PLAY 1-20 USB/RINK/s0")
                if not e.alive():
                    raise Broken("crash", e.tail())
            finally:
                dead.unlink(missing_ok=True)
                a.stop()
    fail("a dead stick", bad)


@failure
def spotify_drops():
    """The internet goes in a Spotify song, and Spotify's player says so in either of its two ways: the song ends `FAILED` soon after it is silent, one pressed
    meanwhile too, the desk says why, a song of this computer still plays, and Spotify does when the internet is back."""
    first, second = "spotify:track:4uLU6hMCjMI75M1A2tKUQC", "spotify:track:7ouMYWpwJ422jRcDASZB7P"
    within, bad = 15, []  # s: a load that hangs is given 10 s by the player's page
    if not os.path.exists(monkey.EXE):
        raise Broken("setup", "there is no desktop (OVDJ_DESKTOP)")
    for how in "not_ready", "playback_error":
        with SoundServer(RUN / "ovdj-failures") as s:
            s.plug(USB, 3000)
            e = Engine("f-spotify", output=USB)
            e.env = dict(s.env)
            net, desk, a = Spotify(e, RUNS / "f-spotify-net"), None, None
            try:
                with e:
                    c, ear, ends, ready = Client(e, "desk"), Client(e, "ear"), [], []

                    def event(n, b, at):
                        if n == "END":
                            ends.append((at, b["layer"], b["reason"]))
                        elif n == "STREAMING":
                            ready.append((at, b.get("state")))
                    ear.on_event = event
                    ear.ask("SUBSCRIBE")

                    def wait(seconds, until=None):
                        end = time.monotonic() + seconds
                        while time.monotonic() < end and not (until and until()):
                            listen(ear, 1, until), c.ask("PING"), ear.ask("PING")
                    failed = lambda lane, t: next((at - t for at, l, why in ends if l == lane and at > t and why == "FAILED"), None)
                    wait(10, lambda: any(x == "ready" for _, x in ready))
                    go(c, 'LANE ADD 1-10 "Music"', 'LANE ADD 1-20 "Break music"', 'LANE ADD 1-30 "Penalty"', 'LOADBG 1-10 "beat/a"', f"LOADBG 1-20 {first}", f"LOADBG 1-30 {second}")
                    wait(1)
                    desk = monkey.Desk(e)
                    desk.start()
                    a = Ear(s, USB)
                    go(c, "PLAY 1-20")
                    wait(4)
                    if not a.loud():
                        raise Broken("setup", f"the made-up Spotify is not heard: {e.tail()}")

                    def says(what):
                        end = time.monotonic() + 2  # the reason comes after the song's end, and the desk has to draw it
                        while True:
                            seen = [desk.text(x) for x in ("ovcp-warning", "toast")]
                            if any(x and "potify" in x for x in seen) or time.monotonic() > end:
                                break
                            time.sleep(.1)
                        if not any(x and "potify" in x for x in seen):
                            bad.append(f"{how}: {what}, and the desk does not say why: {seen}, at the bottom {desk.text('status-spotify')!r}")

                    t = time.monotonic()
                    net.net(how)
                    wait(3 + within, lambda: failed("1-20", t))
                    if failed("1-20", t) is None:
                        silent = max(x for x, v in a.heard if v > .003) - t
                        now = json.loads(c.ask("INFO 1-20").body[0])["foreground"]
                        bad.append(f"{how}: silent {silent:.0f} s after the internet went, and {3 + within} s after it the song still plays, at {now and now['position']} ms")
                    says("the song is silent")
                    c.ask("STOP 1-20 MIX 0")
                    t = time.monotonic()
                    if c.ask("PLAY 1-30").ok:
                        wait(within, lambda: failed("1-30", t))
                        if failed("1-30", t) is None:
                            bad.append(f"{how}: another song of Spotify is pressed without the internet, and after {within} s it has not failed")
                        says("another is pressed")
                        c.ask("STOP 1-30 MIX 0")
                    wait(1)
                    t = time.monotonic()
                    go(c, "PLAY 1-10")
                    wait(2, lambda: a.loud(t))
                    if not a.loud(t):
                        bad.append(f"{how}: a song of this computer is not heard")
                    go(c, "STOP 1-10 MIX 0")
                    t = time.monotonic()
                    net.net("up")
                    wait(5, lambda: any(at > t and x == "ready" for at, x in ready))
                    go(c, f"PLAY 1-20 {first}")
                    wait(3)
                    t = time.monotonic()
                    wait(1)
                    if not a.loud(t):
                        bad.append(f"{how}: Spotify is not heard again when the internet is back")
                    if not e.alive():
                        raise Broken("crash", e.tail())
            finally:
                for x in (desk, a, net):
                    if x:
                        x.stop()
    fail("spotify drops", bad)


class Network:
    """The engine's network and the desk's, joined by a cable that can go: two network namespaces in a user namespace of this test's own, so nothing of this
    computer's network is touched. This program has to run in the engine's (`in_own_network`)."""
    BOX, DESK = "10.77.0.1", "10.77.0.2"

    def __enter__(self):
        ip = lambda *a: subprocess.run(["ip", *a], check=True)
        self.far = subprocess.Popen(["unshare", "--net", "sleep", "infinity"], stdout=subprocess.DEVNULL)
        self.home, self.away = os.open("/proc/self/ns/net", os.O_RDONLY), None
        try:
            end = time.monotonic() + 5
            while os.readlink(f"/proc/{self.far.pid}/ns/net") == os.readlink("/proc/self/ns/net"):
                if time.monotonic() > end:
                    raise Broken("setup", "no network for the desk")
                time.sleep(.02)
            self.away = os.open(f"/proc/{self.far.pid}/ns/net", os.O_RDONLY)
            ip("link", "set", "lo", "up"), ip("link", "add", "box", "type", "veth", "peer", "name", "desk", "netns", str(self.far.pid))
            ip("addr", "add", self.BOX + "/24", "dev", "box"), ip("link", "set", "box", "up")
            with self.desk():
                ip("link", "set", "lo", "up"), ip("addr", "add", self.DESK + "/24", "dev", "desk"), ip("link", "set", "desk", "up")
        except BaseException:
            self.__exit__()
            raise
        return self

    def __exit__(self, *_):
        # the desk's end goes with it; else the name is taken for a while
        subprocess.run(["ip", "link", "del", "box"], stderr=subprocess.DEVNULL)
        self.far.kill(), self.far.wait()
        for ns in self.home, self.away:
            if ns is not None:
                os.close(ns)

    @contextlib.contextmanager
    def desk(self):
        """What is started and connected in here is on the desk's side."""
        os.setns(self.away, os.CLONE_NEWNET)
        try:
            yield
        finally:
            os.setns(self.home, os.CLONE_NEWNET)

    def lose(self, how):
        """`down`: the desk's Wi-Fi is gone, and its computer knows. `silent`: it is out of range, and nothing gets through either way."""
        with self.desk():
            subprocess.run(["ip", "link", "set", "desk", "down"] if how == "down" else ["tc", "qdisc", "add", "dev", "desk", "root", "netem", "loss", "100%"], check=True)
        if how == "silent":
            subprocess.run(["tc", "qdisc", "add", "dev", "box", "root", "netem", "loss", "100%"], check=True)

    def back(self, how):
        with self.desk():
            subprocess.run(["ip", "link", "set", "desk", "up"] if how == "down" else ["tc", "qdisc", "del", "dev", "desk", "root"], check=True)
        if how == "silent":
            subprocess.run(["tc", "qdisc", "del", "dev", "box", "root"], check=True)


def in_own_network(f):
    """Runs an attack in a user and network namespace of its own: this program again, for that one."""
    def run():
        if os.environ.get("OVDJ_OWN_NETWORK"):
            return f()
        code = f"import sys; sys.path.insert(0, {str(ROOT / 'bench/hardening')!r}); import failures\ntry: failures.{f.__name__}()\nexcept failures.Broken as x: sys.exit('BROKEN ' + str(x))"
        r = subprocess.run(["unshare", "--user", "--map-root-user", "--net", sys.executable, "-B", "-u", "-c", code], env=os.environ | {"OVDJ_OWN_NETWORK": "1"}, stderr=subprocess.PIPE, text=True)
        if r.returncode:
            if r.stderr.startswith("BROKEN "):
                raise Broken("network", r.stderr[7:].strip())
            raise RuntimeError(r.stderr)
    run.__name__, run.__doc__ = f.__name__, f.__doc__
    return run


def network_lost(how, seconds, press=None):
    """What was wrong when the desk's network goes for so long in a game. `press`: a goal is pressed on the desk so long after it went."""
    bad = []
    with Network() as net, SoundServer(RUN / "ovdj-f-net") as s:
        s.plug(USB, 3000)
        e = Engine("f-network", output=USB, listen="0.0.0.0")
        e.env = dict(s.env)
        with e:
            c, desk, a = Client(e, "another desk"), monkey.Desk(e, net.BOX), None
            go(c, 'LANE ADD 1-10 "Intermission" AUTO ON LOOP ON', 'LANE ADD 1-20 "Break music" AUTO ON LOOP ON', 'LANE ADD 1-60 "Home goal"', 'LOADBG 1-10 "beat/a"', 'LOADBG 1-10 "beat/b"', 'LOADBG 1-20 "beat/b"',
               'LOADBG 1-20 "beat/a"', 'LOADBG 1-60 "goals/a"', "MATCH SET PERIOD 1 CLOCK 5:00 RUN ON", "PLAY 1-10")
            try:
                with net.desk():
                    desk.start()
                # another computer's desk is paired first, with the PIN the engine has said
                desk.do(op="click", name="ovcp-offline"), time.sleep(1), c.ask("PING")
                pin = re.findall(r"pairing PIN for a new screen: (\d+)", e.log.read_text(errors="replace"))[-1]
                desk.do(op="type", name="pair-pin", text=pin), desk.do(op="click", name="pair-go"), time.sleep(1), c.ask("PING")
                desk.do(op="click", name="ovcp-nav-in-game")
                a = Ear(s, USB)
                time.sleep(2)
                monkey.agree(desk, c)
                t = time.monotonic()
                net.lose(how)
                known = None
                changed = pressed = False
                while (now := time.monotonic() - t) < seconds:
                    time.sleep(.2)
                    c.ask("PING")
                    if known is None and not desk.do(op="state")["connected"]:
                        known = now
                    if press and not pressed and now > press:
                        pressed = True
                        desk.do(op="click", name="ovcp-pad-1-60")
                    if not changed and now > seconds / 2:  # another desk goes on meanwhile
                        changed = True
                        go(c, "MATCH SET SCORE 3 1", "PLAY 1-20", 'LANE ADD 1-30 "Penalty"', 'LANE SET 1-10 NAME "Pause"')
                goal = lambda: any("goals/a" in l and "audio: Start" in l for l in e.log.read_text(errors="replace").splitlines())
                played = goal()
                back = time.monotonic()
                net.back(how)
                took = None
                while took is None and time.monotonic() < back + 30:
                    c.ask("PING")
                    with contextlib.suppress(Broken):
                        if desk.do(op="state")["connected"]:
                            monkey.agree(desk, c)
                            took = time.monotonic() - back
                    time.sleep(.1)
                time.sleep(3), c.ask("PING")
                loud = [x for x, v in a.heard if v > .003]
                gap = max((y - x for x, y in zip(loud, loud[1:])), default=99)
                print(f"    {how}, {seconds} s: the desk knew after {known and round(known, 1)} s, had the true state {took and round(took, 1)} s after the network was back; longest silence {gap:.2f} s", flush=True)
                if known is None and seconds >= 20:
                    bad.append("the desk never said that it was offline")
                if gap > 1:
                    bad.append(f"the music was silent for {gap:.1f} s")
                if took is None:
                    bad.append(f"30 s after the network was back the desk is {'connected, and shows something else than the engine has' if desk.do(op='state')['connected'] else 'not connected'}")
                if press and goal() and not played:
                    bad.append(f"a goal pressed {press} s after the network went is played when it is back, {seconds - press:.0f} s late")
                desk.faults()
            finally:
                desk.stop()
                if a:
                    a.stop()
    return [f"{how}, {seconds} s: {b}" for b in bad]


@failure
@in_own_network
def network_lost_in_a_game():
    """The desk's Wi-Fi goes for 30 s in a game: the music plays on, the desk connects again by itself and shows what is true, also what another desk did meanwhile."""
    bad = [b for how in ("down", "silent") for b in network_lost(how, 30)]
    fail("network lost", bad)


@failure
@in_own_network
def network_lost_and_a_goal_pressed():
    """A goal pressed on a desk whose network has just gone is never played when the network is back: by then the game goes on."""
    bad = [b for how, seconds in (("silent", 4), ("silent", 8), ("down", 8), ("down", 20)) for b in network_lost(how, seconds, .5)]
    fail("late goal", bad)


def machine(seed):
    if why := power.can():
        raise Broken("setup", f"no virtual machine here: {why}")
    return power.Machine(RUNS / f"f-power-{os.getpid()}", os.environ.get("OVDJ", ROOT / "target/release/ovdj-engine"), seed)


def plays_in(log):
    """How many plays the play log has, and what is wrong with its chain. A line that a power cut left unfinished is no entry."""
    n, prev, bad = 0, None, []
    for l in log.splitlines():
        digest, _, entry = l.partition(" ")
        if hashlib.sha256(entry.encode()).hexdigest() != digest:
            bad.append(f"no entry: {l[:80]!r}")
            continue
        e = json.loads(entry)
        if prev is not None and e["prev"] != prev:
            bad.append(f"entry {e['n']} does not follow the one before it")
        prev = digest
        n += e["kind"] == "play"
    return n, bad


@failure
def power_cut_in_play(cuts=8, seed=None):
    """The power goes while songs play and lanes change, eight times over: the engine is there again by itself, with everything in its state and its play log that was said more
    than 1 s before."""
    seed = seed or int(time.time())
    d, bad, m = random.Random(seed), [], machine(seed)
    try:
        m.start()
        c = Client(m, "desk")
        go(c, 'LANE ADD 1-10 "0"', 'LANE ADD 1-60 "Goal"')
        n = plays = harmed = 0
        for cut in range(cuts):
            t, said, end = time.monotonic(), [], d.uniform(2.5, 5)  # what the engine said yes to, and when
            while time.monotonic() < t + end:
                n += 1
                go(c, f'LANE SET 1-10 NAME "{n}"')
                if n % 4 == 0:
                    go(c, f'PLAY 1-60 "goals/{d.choice("ab")}"')
                    plays += 1
                said.append((time.monotonic(), n, plays))
                time.sleep(d.choice([.01, .05, .1]))
            careless = int(m.file("/run/careless") or 0)
            at = time.monotonic()
            lost, of = m.cut()
            _, sure, sure_plays = [x for x in said if x[0] < at - 1][-1]
            t = time.monotonic()
            m.start()
            took = time.monotonic() - t
            c = Client(m, "desk")
            ls = attacks.lanes(c.ask("INFO").json())
            has, (logged, wrong) = int(ls["1-10"]["name"]), plays_in(m.file("/data/ovdj/ovcp-play-log.txt") or "")
            kept = (m.file("/run/before") or "").strip()
            kept = int(kept) if kept.isdecimal() else 0  # it may be there, and full of zeros
            harmed += kept < careless - 5
            print(f"    cut {cut + 1}: {lost} of {of} blocks on their way were lost; back after {took:.0f} s with change {has} of {n} (at least {sure}), {logged} plays of {plays} (at least {sure_plays}); the careless file has {kept} of {careless}", flush=True)
            if not sure <= has <= n:
                bad.append(f"cut {cut + 1}: the state has change {has}, and {sure} was made more than 1 s before the cut")
            if not sure_plays <= logged <= plays:
                bad.append(f"cut {cut + 1}: the play log has {logged} plays, and {sure_plays} were made more than 1 s before the cut")
            if any("does not follow" in w for w in wrong):
                bad.append(f"cut {cut + 1}: the play log's chain is broken: {wrong}")
            if set(ls) != {"1-10", "1-60"}:
                bad.append(f"cut {cut + 1}: the lanes are {sorted(ls)}")
            n, plays = max(n, has), logged
        if not harmed:
            raise Broken("setup", "a file that nobody asked to be safe has survived every cut: these cuts prove nothing")
    finally:
        m.stop()
    fail(f"power cut, seed {seed}", bad)


@failure
def power_cut_in_update(seed=None):
    """The power goes in each part of an update: the box starts by itself on a version that is whole, with its lanes, and the update that was asked for goes on
    by itself to its end, once."""
    seed = seed or int(time.time())
    d, bad = random.Random(seed), []
    # the word of the updater that is waited for, and how long after it the power goes: an update takes about 5 s here, and is the version that starts 1 s after "restarting"
    for word, after in ("checking", 0), ("waiting", 1), ("waiting", 7), ("installing", .3), ("installing", d.uniform(1, 2)), ("restarting", d.uniform(0, .8)), ("restarting", d.uniform(1.2, 1.5)):
        m = machine(seed)
        try:
            m.update(), m.start()
            c = Client(m, "desk")
            go(c, 'LANE ADD 1-10 "Music" AUTO ON LOOP ON', 'LOADBG 1-10 "beat/a"', 'LOADBG 1-10 "beat/b"')
            if word == "waiting":
                go(c, "PLAY 1-10")
            time.sleep(1.5)
            told = lambda: json.loads(m.file("/run/ovdj-update.json") or "{}").get("state")
            m.run("/work/ovdj-update take /work/u.ovdj-update && /work/ovdj-update install")
            end = time.monotonic() + 30
            while told() != word:
                if time.monotonic() > end:
                    raise Broken("setup", f"the update never says {word!r}, but {told()!r}: {m.tail()}")
                time.sleep(.02)
            time.sleep(after)
            lost, of = m.cut()
            boots = m.log.read_text(errors="replace").count("BOOT version")
            m.start()
            # one that was asked for goes on; one that was only being read is as if it had never come
            ends, end = ("none",) if word == "checking" else ("updated",), time.monotonic() + 60
            while told() not in ends and time.monotonic() < end and not (word == "restarting" and told() == "back"):
                time.sleep(.2)
            time.sleep(4)  # it stays so, or it restarts once more
            m.wait()
            state, version = told(), (m.file("/data/version") or "").strip()
            starts = m.log.read_text(errors="replace").count("BOOT version") - boots
            has = sorted(attacks.lanes(Client(m, "desk").ask("INFO").json()))
            print(f"    cut {after:.1f} s into {word!r}: {lost} of {of} blocks lost; then {state!r}, version {version}, after {starts} start(s)", flush=True)
            if state not in ends or version != ("1.0" if word == "checking" else "1.1") or starts > 2 or has != ["1-10"]:
                bad.append(f"cut {after:.1f} s into {word!r}: {state!r}, version {version!r}, {starts} starts, lanes {has}")
        except Broken as x:
            bad.append(f"cut {after:.1f} s into {word!r}: {x}")
        finally:
            m.stop()
    fail(f"power cut in an update, seed {seed}", bad)


CHANGES = ("own", "", ""), ("own", "Ny", "nyttnytt1"), ("join", "Other", "hejhej123"), ("join", "Other", "wrongwrong"), ("join", "Nowhere", "hejhej123")


@failure
def power_cut_in_a_change_of_network():
    """The power goes at each step of a change of the kit's network, and the kit starts again, with the venue's network there or gone: it always has a network, as nobody reaches it else."""
    kit, bad, tried = Kit(RUNS / "f-kit-net"), [], 0
    for venue in False, True:
        kit.new()
        if venue:
            kit.ask("join", "Arena", "hejhej123")
            if kit.air.active != "OV DJ venue":
                raise Broken("setup", f"the kit does not join the venue's network: {kit.air.active!r}")
        kit.keep("before")
        for change in CHANGES:
            for step in range(1, 100):
                for side in "before", "after":
                    kit.again("before")
                    if not (died := kit.ask(*change, dies=f"{step} {side}")):
                        break
                    kit.keep("died")
                    for there in True, False:
                        kit.again("died")
                        if not there:
                            (kit.w / "air").write_text("")
                        tried += 1
                        if not kit.boot():
                            bad.append(f"no network: on {'a venue' if venue else 'its own'}, asked for {' '.join(change)}, the power gone {died[:100]}, the venue's network {'there' if there else 'gone'}")
                if not died:
                    break
    print(f"    {tried} places and starts, {len(bad)} without a network", flush=True)
    if tried < 100:
        raise Broken("setup", f"only {tried} places: these cuts prove nothing")
    fail("power cut in a change of network", bad)


@failure
def kit_without_its_watcher():
    """A kit that was updated with dnf, where nobody has turned on the service that an update brought, or where it cannot be turned on: on a venue's network that is gone after a start, it makes its own."""
    kit, bad = Kit(RUNS / "f-kit-net"), []
    for is_ in "off", "stuck":
        kit.new()
        kit.watcher(is_)
        kit.ask("join", "Arena", "hejhej123")
        if kit.air.active != "OV DJ venue":
            raise Broken("setup", f"the kit does not join the venue's network: {kit.air.active!r}")
        (kit.w / "air").write_text("")
        if not kit.boot():
            bad.append(f"no network: the service is {is_}, the venue's network is gone, and the kit's own does not start")
    fail("kit without its watcher", bad)


def followed(site, game, now, pages, odd, restart=False):
    """A game is followed on a site that gives one odd answer at a time, each followed by good ones: what is wrong of it. `restart`: the engine is killed before each."""
    e, bad = Engine(f"f-game-{site.lower()}"), []
    (e.dir / "scripts/hear.lua").write_text("return { name='hear', params={}, run=function(p) for _, n in ipairs({'goal','penalty','period_start','period_end'}) do "
                                            "ovdj.on(n, function() ovdj.log('hears ' .. n) end) end end }")
    s = Sites(e, RUNS / f"f-game-{site.lower()}-net", (200, now), pages)
    try:
        with e:
            told = []

            def desk():
                c = Client(e, "desk")
                c.on_event = lambda n, b, _: told.append(n) if n in ("MATCH", "MATCHINFO") else None
                return c
            c = desk()
            for l in ("SUBSCRIBE MATCH", f"MATCH GAMETIME {site}", f"MATCH MATCHDATA {site}", "AUTOMATION ADD hear ON", f"MATCH GAME {game}"):
                if not c.ask(l).ok:
                    raise Broken("setup", l)

            def reads(n, most=60):
                """The engine has read the game `n` more times, and has done with what it was told."""
                until, end = s.read + n, time.monotonic() + most
                while s.read < until:
                    if time.monotonic() > end:
                        raise Broken("game sites", f"1:\n  {site}: the game is not read any more")
                    c.ask("PING"), time.sleep(.2)
                time.sleep(1), c.ask("PING")

            def shown():
                i = c.ask("MATCH INFO").json()
                return f"{i['score']['home']}-{i['score']['away']}, period {i['period']}, {len(i['events'])} events"

            reads(2)
            was = shown()
            if not c.ask("MATCH INFO").json()["connected"] or was.startswith("0-0"):
                raise Broken("setup", f"the game is not followed: {was}: {e.tail()}")
            for what, answer in odd.items():
                heard, s.answer = len(c.ask("AUTOMATION LOG").body), answer
                if restart:
                    e.stop(signal.SIGKILL)
                    e.start()
                    c, heard = desk(), 0  # its log is a new one
                del told[:]
                reads(1)
                if answer[0] == "hangs":
                    time.sleep(8)  # the engine waits so long
                meanwhile, slow, s.answer = shown(), max(c.ask("PING").took for _ in range(5)), (200, now)
                reads(1)
                after, heard = shown(), [json.loads(l)["text"] for l in c.ask("AUTOMATION LOG").body[heard:]]
                if restart:  # what it shows until the site is well is its own affair, and so is that it tells of the game then
                    ok = after == was and not any("hears" in l for l in heard) and slow < .5
                else:
                    ok = (meanwhile, after, told, heard) == (was, was, [], []) and slow < .5
                print(f"    {site}, {what}: {'nothing changes' if ok and not restart else f'{meanwhile}; then {after}; {len(told)} events; the scripts: {heard}'}", flush=True)
                if not ok:
                    bad.append(f"{site}, {what}: the game goes from {was} to {meanwhile}, then {after}; {len(told)} events, the scripts: {heard}, PING {slow * 1000:.0f} ms")
    finally:
        s.stop()
    return bad


@failure
def game_sites_answer_badly():
    """A game is followed on Genius Sports, and one on Profixio, and the site gives one bad answer: the game stays as it was, and no script hears of it again."""
    odd = {"404 once": (404, ""), "403 once": (403, ""), "500 once": (500, ""), "not JSON": (200, "<html>"), "another JSON": (200, "{}"), "a deep one": (200, "[" * 1_000_000),
           "sent elsewhere": (302, ""), "no answer": ("hangs", 12)}
    schedule, match = recorded("genius-schedule.html"), recorded("profixio-match.html")
    bad = followed("GENIUS", "8000001", recorded("genius-live-1.json"), lambda _: (200, schedule), odd | {"no events once": (200, recorded("genius-live-1.json", pbp=[]))})
    bad += followed("PROFIXIO", "7000001", recorded("profixio-live.json"), lambda _: (200, match), odd | {"no events once": (200, recorded("profixio-live.json", events=[]))})
    fail("game sites", bad)


@failure
def restart_while_a_game_site_answers_badly():
    """The engine is killed in a game that is followed, and the first answer after its start is a bad one: when the site is well again the game is as before,
    and no script hears its old goals as new (#629)."""
    schedule, match, bad = recorded("genius-schedule.html"), recorded("profixio-match.html"), []
    odd = {"403": (403, ""), "404": (404, ""), "500": (500, ""), "another JSON": (200, "{}")}
    for site, game, name, pages, nothing in (("GENIUS", "8000001", "genius-live-1.json", lambda _: (200, schedule), "pbp"), ("PROFIXIO", "7000001", "profixio-live.json", lambda _: (200, match), "events")):
        bad += followed(site, game, recorded(name), pages, odd | {"no events": (200, recorded(name, **{nothing: []}))}, restart=True)
    fail("restart in a game", bad)


@failure
def entered_late():
    """The table enters a foul or a suspension after one with a later game time: the scripts hear of the new one, and of whom it is on (#689). The foul was entered so in the recorded game."""
    schedule, match, bad = recorded("genius-schedule.html"), recorded("profixio-match.html"), []
    for site, game, name, pages, events, key, id_, want in (
            ("GENIUS", "8000001", "genius-live-2.json", lambda _: (200, schedule), "pbp", "actionNumber", 186, "foul away 9"),
            ("PROFIXIO", "7000001", "profixio-live.json", lambda _: (200, match), "events", "id", 1004, "penalty home 8")):
        e = Engine(f"f-late-{site.lower()}")
        (e.dir / "scripts/hear.lua").write_text("return { name='hear', params={}, run=function(p) for _, n in ipairs({'penalty','foul'}) do "
                                                "ovdj.on(n, function(e) ovdj.log('hears ' .. n .. ' ' .. tostring(e.side) .. ' ' .. tostring(e.number)) end) end end }")
        all_ = json.loads(recorded(name))[events]
        s = Sites(e, RUNS / f"f-late-{site.lower()}-net", (200, recorded(name, **{events: [x for x in all_ if x[key] != id_]})), pages)
        try:
            with e:
                c = Client(e, "desk")
                for l in (f"MATCH GAMETIME {site}", f"MATCH MATCHDATA {site}", "AUTOMATION ADD hear ON", f"MATCH GAME {game}"):
                    if not c.ask(l).ok:
                        raise Broken("setup", l)
                for answer in None, recorded(name):
                    if answer:
                        s.answer = (200, answer)
                    until, end = s.read + 2, time.monotonic() + 60
                    while s.read < until and time.monotonic() < end:
                        c.ask("PING"), time.sleep(.2)
                    time.sleep(1)
                heard = [t[6:] for t in (json.loads(l)["text"] for l in c.ask("AUTOMATION LOG").body) if t.startswith("hears ")]
                if s.read < 4:
                    raise Broken("setup", f"{site}: the game is not read")
                if heard != [want]:
                    bad.append(f"{site}, {want!r} is entered late: the scripts hear {heard}")
        finally:
            s.stop()
    fail("entered late", bad)


@failure
def one_league_does_not_answer():
    """The day's games are asked for while one of Genius Sports' leagues does not answer: those of the others are listed."""
    schedule = recorded("genius-schedule.html")
    e = Engine("f-leagues", "[genius]\ncompetitions = [1, 2]\n")
    s = Sites(e, RUNS / "f-leagues-net", (404, ""), lambda path: (500, "") if "/2/" in path else (200, schedule))
    try:
        with e:
            c = Client(e, "desk")
            c.ask("MATCH GAMETIME GENIUS")
            r = c.ask("MATCH GAMES 2026-12-27", timeout=30)
            fail("leagues", [] if r.ok and "8000001" in "".join(r.body) else [f"one league answers 500: no games of the other: {r.head}"])
    finally:
        s.stop()


if __name__ == "__main__":
    os.nice(19 - os.nice(0))
    RUNS.mkdir(parents=True, exist_ok=True)
    alone = open(RUNS / "failures.lock", "w")
    fcntl.flock(alone, fcntl.LOCK_EX)  # two runs at once would share their folders: the second waits
    attacks.main(FAILURES, KNOWN)
