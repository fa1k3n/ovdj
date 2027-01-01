#!/usr/bin/env python3
"""A monkey at OV DJ Desktop (#352): clicks, drags, keys and texts at random through its automation port, with no screen, while the engine
goes away and another desk works. After each step the client must live and answer; now and then it must show what the engine says.

    bench/hardening/monkey.py --minutes 60 --jobs 2      new seeds until the time is over
    bench/hardening/monkey.py --seed 7                   one again (what is on the screen is asked, so it may go another way)
    bench/hardening/monkey.py --replay FILE.json         the steps of a fault again

It never opens a browser and never connects anywhere but to its own engine: NEVER names what it leaves alone.
"""
import argparse, concurrent.futures, json, os, random, re, socket, subprocess, threading, time, traceback
from collections import Counter

import fuzz
from engine import ROOT, RUNS, Broken, Client, Engine, KitSays, free_port
from fuzz import START, TEXTS, at_once, changes, evening, played_until, plays, shrink, wait_for_builds
from screen import lanes

EXE = os.environ.get("OVDJ_DESKTOP", str(ROOT / "clients/qt/build/ovdj-desktop"))
NEVER = re.compile(r"server-url|btn-connect|spotify|browse|btn-ovr|admin-save|^game-|quit|splash-server|feed-")
FIELDS = re.compile(r"search|name$|short$|-title|length|break$|over$|from$|to$|field|days|note$|clock-time$")
KEYS = ["Space", "Escape", "Return", "Delete", "Tab", "Backspace", "Up", "Down", "Left", "Right", *[f"F{i}" for i in range(1, 13)], *"0123456789abcdefghijklmnopqrstuvwxyz,.+-/?"]
PAGES = ["in-game", "planning", "tracks", "mixer", "automation", "sessions", "settings"]
# what Qt says when the screen's own code is wrong
WRONG = re.compile(r"TypeError|ReferenceError|RangeError|Cannot (read|assign|call|open)|Binding loop|is not a function|ASSERT|Unable to assign|undefined|conflicting anchors|QList|out of range")

# looked at, and harmless: the page works all the same (Setup's tabs and the lists of Admin, which are right all the same; after full screen and back)
HARMLESS = re.compile(r'OvcpSettingsView: Binding loop detected for property "tab"|AdminPanels: Binding loop detected for property "(games|at|span)"|OvcpTimeline\.qml:\d+:\d+: Unable to assign \[undefined\] to bool')


class Desk:
    def __init__(self, engine, host="127.0.0.1"):
        self.host = host
        self.e, self.port, self.proc, self.log, self.told = engine, None, None, engine.dir / "desk.log", 0
        self.hides = False
        self.named = set()  # what a shortcut was called: its own name comes before the lane's (#351)

    def start(self):
        h = self.e.dir / "home"
        (h / "sticks/Stick").mkdir(parents=True, exist_ok=True)
        ini = h / "config/ovdj-desktop/desktop.ini"
        if not ini.exists():  # one of each kind from the start, in Setup › Controllers (#435)
            ini.parent.mkdir(parents=True, exist_ok=True)
            ini.write_text("[General]\ndeck=true\ncontroller=true\nshuttle=true\n")
        env = dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software", QT_FORCE_STDERR_LOGGING="1", HOME=str(h), XDG_CONFIG_HOME=f"{h}/config", LANG="C.UTF-8",
                   OVDJ_PRESETS=f"{h}/presets", OVDJ_STICKS=f"{h}/sticks", OVDJ_DECK_DEVICE="fake", OVDJ_MIDI_DEVICE="fake", OVDJ_SHUTTLE_DEVICE="fake", OVDJ_SOUND="null", BROWSER="true", PATH="/nonexistent")
        for k in ("DISPLAY", "WAYLAND_DISPLAY", "DBUS_SESSION_BUS_ADDRESS"):
            env.pop(k, None)
        self.port = free_port()
        with open(self.log, "a") as log:
            self.proc = subprocess.Popen([EXE, "--automation", str(self.port), "--ovcp", f"{self.host}:{self.e.tcp}"], env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=log)
        end = time.time() + 20
        while time.time() < end:
            try:
                self.sock = socket.create_connection(("127.0.0.1", self.port), 5)
                self.sock.settimeout(15)
                self.io = self.sock.makefile("rw", encoding="utf-8")
                break
            except OSError:
                if self.proc.poll() is not None:
                    raise Broken("desk start", self.tail())
                time.sleep(.1)
        while time.time() < end:
            if "ovcp-nav-planning" in self.names():
                return self
            time.sleep(.1)
        raise Broken("desk start", "no page in 20 s: " + self.tail())

    def tail(self, n=1500):
        return self.log.read_text(errors="replace")[-n:]

    def do(self, **op):
        if op["op"] == "type" and op.get("name") == "shortcut-name":
            self.named.add(str(op["text"]).strip().lower())
        elif (op["op"] == "key" or op.get("name") == "shortcut-save") and (now := self.text("shortcut-name")):  # a key may have changed it since
            self.named.add(now.strip().lower())
        self.hides |= op["op"] != "find" and bool(re.match(r"gt-(show|arrange|file-\d+-start)|arrange|gt-load|gametype-", str(op.get("name", ""))))
        try:
            self.io.write(json.dumps(op) + "\n")
            self.io.flush()
            got = self.io.readline()
        except TimeoutError:
            where = subprocess.run(["gdb", "-p", str(self.proc.pid), "-batch", "-ex", "bt 25"], capture_output=True, text=True).stdout[-3000:]
            raise Broken("desk hangs", f"no answer in 15 s to {json.dumps(op)[:300]}\n{where}")
        except OSError:
            got = ""
        if not got:
            try:
                self.proc.wait(10)
            except subprocess.TimeoutExpired:
                pass
            raise Broken(f"desk crash {self.proc.poll()}", f"at {json.dumps(op)[:400]}\n{self.tail()}")
        return json.loads(got)

    def names(self, prefix=""):
        return self.do(op="names", prefix=prefix)["names"]

    def text(self, name):
        r = self.do(op="find", name=name)
        return r.get("text") if r.get("visible") else None

    def prop(self, name, prop):
        return self.do(op="prop", name=name, prop=prop).get("value")

    def faults(self):
        """What it has said since the last time that means a fault in its own code."""
        with open(self.log, errors="replace") as f:
            f.seek(self.told)
            new = f.read()
            self.told = f.tell()
        for l in new.splitlines():
            if WRONG.search(l) and not HARMLESS.search(l):
                where = re.search(r"(\w+\.qml):(\d+)", l)
                raise Broken(f"desk says {where.group(0) if where else l[:60]}", l[:600])

    def rss(self):
        with open(f"/proc/{self.proc.pid}/statm") as f:
            return int(f.read().split()[1]) * os.sysconf("SC_PAGE_SIZE") / 1e6

    def stop(self):
        if self.proc and self.proc.poll() is None:
            self.proc.kill()
            self.proc.wait()


def agree(desk, other):
    """What the page shows, against the engine; it may take a moment."""
    end, wrong = time.time() + 4, None
    while time.time() < end:
        s = other.ask("INFO").json()
        ls, names = lanes(s), desk.names()
        wrong = None
        if not desk.do(op="state")["connected"]:
            wrong = ("connected", "the desk is not connected, and the engine is there")
        elif "ovcp-ingame" in names:
            pads = {n[9:] for n in names if re.fullmatch(r"ovcp-pad-\d+-\d+", n)}
            # a lane may be left out of In-game on purpose (Game type)
            over = not pads and "ovcp-sheet" in names and desk.prop("ovcp-sheet", "mode") == "max"  # the Game sheet, made as large as it goes
            if not over and (not pads <= set(ls) or pads != set(ls) and not desk.hides):
                wrong = ("pads", f"In-game has {sorted(pads)}, the engine {sorted(ls)}")
            for a, l in ls.items():
                if wrong is None and (shown := desk.text(f"ovcp-pad-name-{a}")) is not None and shown.strip().lower() not in desk.named | {l["name"].lower()}:
                    wrong = ("pad name", f"{a} is {shown!r}, the engine has {l['name']!r}")
            armed = s.get("transition") or {}
            for kind in ("cut", "crossfade", "beat"):  # the button of another kind is never lit; the one of the same may have another length (#419)
                if wrong is None and f"ovcp-{kind}" in names and desk.prop(f"ovcp-{kind}", "lit") and armed.get("kind") != kind:
                    wrong = ("transition", f"{kind} is lit, the engine has {armed}")
            if wrong is None and armed == {"kind": "cut"} and "ovcp-cut" in names and not desk.prop("ovcp-cut", "lit"):
                wrong = ("transition", "cut is armed and not lit")
            said = re.search(r"(\d+) of (\d+)", desk.text("ovcp-match-now") or "")  # the card is the desk's own: the engine knows nothing of it (#453)
            if wrong is None and said and not 1 <= int(said[1]) <= int(said[2]):
                wrong = ("card", f"In-game says {said[0]}")
            for side in ("home", "away"):
                if wrong is None and (shown := desk.text(f"ovcp-score-{side}")) not in (None, "", str(s["match"]["score"][side])):
                    wrong = ("score", f"{side} is {shown}, the engine has {s['match']['score'][side]}")
        elif "view-planning" in names:
            rows = {n[5:] for n in names if re.fullmatch(r"plan-\d+-\d+", n) and f"{n}-head" in names}
            if rows and rows != set(ls):
                wrong = ("plan lanes", f"the Set list has {sorted(rows)}, the engine {sorted(ls)}")
        elif "view-mixer" in names:
            for c, ch in s["channels"].items():
                shown = desk.text(f"mixer-{c}-name")
                if wrong is None and shown is not None and shown != ch["name"]:
                    wrong = ("mixer name", f"bus {c} is {shown!r}, the engine has {ch['name']!r}")
        elif "view-check" in names:  # each line as the engine tells it, and the count is that of the lines to look at (#401)
            answer = other.ask("CHECK").json()["checks"]
            for c in answer:
                says, shown = " ".join(x["text"] for x in c["says"]), desk.text(f"check-{c['check']}")
                if wrong is None and shown is not None and not shown.startswith(says):
                    wrong = ("check", f"{c['check']} is {shown!r}, the engine says {c['is']}, {says!r}")
            title, n = desk.text("check-title") or "", sum(c["is"] in ("bad", "warn") for c in answer)
            said = re.match(r"\d+", title)
            own = 4  # the desk's own lines: Stream Deck, DJ controller, ShuttlePRO, microphone
            if wrong is None and not n <= (int(said[0]) if said else 0) <= n + own:
                wrong = ("check title", f"{title!r}, the engine has {n} to look at")
        if KIT and wrong is None and (title := desk.text("engine-update-title")) is not None:
            u = other.ask("UPDATE").json()
            want = {"checking": "OV DJ Engine is getting an update", "installing": "OV DJ Engine is being updated", "restarting": "OV DJ Engine is being updated",
                    "waiting": f"The USB stick has OV DJ {u.get('version')}" if u.get("by") == "stick" else f"{u.get('version')} is on OV DJ Engine, and waits"}.get(u["state"], title)
            if title != want:
                wrong = ("kit", f"the panel says {title!r}, the engine {u}")
        if wrong is None and (bar := desk.prop("now-bar", "shown")) is not None:  # on every page, only while something is heard: a fade too (#419)
            heard = [a for a, l in ls.items() if l.get("foreground")]
            if bar != bool(heard) and not (bar and (desk.text("now-bar-state") or "FADES OUT") == "FADES OUT"):
                wrong = ("bar", f"the bar is {'' if bar else 'not '}shown, and {', '.join(heard) or 'nothing'} is heard")
        if wrong is None:
            return
        time.sleep(.2)
    raise Broken(f"desk: {wrong[0]}", wrong[1])


def steps_for(d, desk):
    """The next thing the monkey does, as one or more operations that can be done again."""
    r, names = d.random(), [n for n in desk.names() if not NEVER.search(n)]
    if not names:
        return [{"op": "wait", "ms": 300}]
    if r < .10:
        return [{"op": "click", "name": f"ovcp-nav-{p}"} for p in d.sample(PAGES, d.choice([1, 1, 1, 6]))]
    if KIT and d.random() < .12:
        return [{"op": "kit", "state": KitSays.next(d)}] + d.choice([[], [{"op": "click", "name": "ovcp-nav-settings"}, {"op": "click", "name": "setup-tab-server"}]])
    if CHECK and d.random() < .35:
        if "view-check" not in names:
            return [{"op": "click", "name": "ovcp-nav-in-game"}, {"op": "wait", "ms": 200}, {"op": "click", "name": d.choice(["check-card-look", "check-card-look", "check-card-test"])}]
        if d.random() < .5:
            return [{"op": "engine", "line": d.choice(UPSETS)}]
        return [{"op": "click", "name": d.choice([n for n in names if n.startswith("check-")])}]
    inside = [n for n in names if not n.startswith(("ovcp-nav", "footer", "status"))] or names
    of_card = [n for n in inside if re.match(r"card-|person|someone|ovcp-(some|next)|match-|plan-view-card|ovcp-pad-entrance", n)] if SHOW else []
    some = lambda: d.choice(of_card if of_card and d.random() < .4 else inside)
    if r < .50:
        op = {"op": "click", "name": some()}
        if d.random() < .2:
            op.update(at=round(d.random(), 2), down=round(d.random(), 2))
        if d.random() < .1:
            op["button"] = "right"
        if d.random() < .1:
            op["double"] = True
        return [op] * d.choice([1, 1, 1, 1, 2, 5])
    if r < .66:
        songs = [n for n in inside if re.search(r"song-\d+$|plan-\d+-\d+-\d+$|grip|knob|part|level|chip", n)]
        op = {"op": "drag", "name": d.choice(songs) if songs and d.random() < .8 else some(), "to": d.choice(names), "begin": round(d.random(), 2), "at": round(d.random(), 2)}
        if d.random() < .3:  # something happens in the middle of it
            mid = d.choice([{"op": "key", "key": "Escape"}, {"op": "key", "key": "z", "modifiers": ["ctrl"]}, {"op": "carry", "name": some()}, {"op": "click", "name": "ovcp-nav-" + d.choice(PAGES)},
                            {"op": "engine", "line": plays(d)}, {"op": "engine", "line": "LANE REMOVE 1-60"}, {"op": "resize", "w": 1100, "h": 720}, {"op": "restart", "away": 0}])
            return [{**op, "hold": True}, mid, {"op": "drop", "name": d.choice(names)}]
        return [op]
    if r < .78:
        mods = d.choice([[], [], [], ["ctrl"], ["ctrl"], ["ctrl", "shift"], ["alt"], ["shift"]])
        key = d.choice(["z", "z", "s", "a", "Delete", "c", "v", "f", "n"]) if mods and d.random() < .6 else d.choice(KEYS)
        if key == "q" and mods:
            key = "z"
        return [{"op": "key", "key": key, **({"modifiers": mods} if mods else {})}] * d.choice([1, 1, 1, 4])
    if r < .86:
        # only where a hand can type: setting the text of a label would be a fault of ours
        fields = [n for n in inside if FIELDS.search(n) and desk.do(op="prop", name=n, prop="cursorPosition")["ok"]]
        if not fields:
            return [{"op": "click", "name": some()}]
        n = d.choice(fields)
        return [{"op": "type", "name": n, "text": d.choice([t for t in TEXTS + ["Final 3", "goals", "12", "15:00", "0"]])}] + d.choice([[], [{"op": "key", "key": "Return", "name": n}]])
    if r < .89:
        return [{"op": "resize", "w": d.choice([1100, 1366, 1920, 3840]), "h": d.choice([720, 768, 1080, 2160])}]
    if r < .97:
        return [{"op": "engine", "line": d.choice([plays, plays, changes, evening, evening])(d)}]
    if r < .975:
        return [{"op": "pinch", "name": some(), "by": d.choice([.1, .5, 2, 20]), "at": round(d.random(), 2)}]
    if r < .983:  # a MIDI controller and a ShuttlePRO, also with what none of them sends
        return [{"op": "controller", "midi": [d.choice([0x90, 0x80, 0xB0, 0xE0, 0xFF, 0]), d.randrange(256), d.choice([0, 1, 64, 127, 255])]}] * d.choice([1, 1, 6])
    if r < .989:
        return d.choice([[{"op": k, "plug": on} for on in (False, True)] for k in ("controller", "shuttle")] + [[{"op": "deck", "unplug": True}, {"op": "deck", "model": d.choice(["mini", "original", "xl", "plus", "neo"])}]] + 2 * [[{"op": "shuttle", "report": d.choice([
            f"{d.choice([0, 1, 7, 249, 255]):02x}{d.randrange(256):02x}00{d.randrange(256):02x}{d.randrange(256):02x}", "0000000000", "00", ""])} for _ in range(4)]])
    if r < .994:
        return [{"op": "deck", "key": d.randrange(32), "down": b} for b in (True, False)]
    return [{"op": "restart", "away": d.choice([0, 0, 2])}]


PREFIX = "desk"
CHECK = False  # the check before a game is what the monkey goes for, and the engine has real sound, on a sink nobody hears (#401)
UPSETS = [f"MIXER {l}" for l in ("1 MUTE ON", "1 MUTE OFF", "2 MUTE ON", "2 MUTE OFF", "1 MASTERVOLUME 0", "1 MASTERVOLUME 1", "MASTER VOLUME 0", "MASTER VOLUME 1", "1-60 VOLUME 0", "1-60 VOLUME 1")] + \
    ["CLEAR 1", "CLEAR 2", "STOP 1-20 MIX 0", "MATCH SET RUN ON", "MATCH SET RUN OFF", "MATCH SET CLOCK 00:00", "SESSION NEW"]
KIT = False  # the engine is on a portable kit, which says that it is being updated (#490)
SHOW = False  # the games are a wrestling show with its card (#453)


def begin_show(desk, other):
    """The game type Professional wrestling, as a click on it loads it, with songs for its wrestlers."""
    desk.do(op="click", name="ovcp-nav-sessions")
    for n in ("gt-file-3-start", "gametype-confirm", "gametype-cancel"):
        end = time.time() + 5
        while not desk.do(op="find", name=n).get("visible"):
            if time.time() > end:
                raise Broken("harness: show", f"there is no {n}")
            time.sleep(.1)
        time.sleep(.3)
        desk.do(op="click", name=n)
        time.sleep(.5)
    for l in ("LOADBG 1-20 sfx/horn", "LOADBG 1-20 goals/a AUTO", "LOADBG 1-30 break/a", "LOADBG 1-40 break/b", "LOADBG 1-70 goals/b"):
        if not (r := other.ask(l)).ok:
            raise Broken("harness: show", f"{l}: {r.head}")
    desk.do(op="click", name="ovcp-nav-in-game")
    desk.hides = True


class Run:
    def __init__(self, name):
        self.e, self.done = Engine(name, output=fuzz.OUTPUT) if CHECK else Engine(name), []
        self.kit = KitSays(self.e) if KIT else None

    def connect(self):
        self.other = Client(self.e, "other desk")
        self.other.on_event = lambda *_: None

    def step(self, op):
        self.done.append(op)
        kind = op["op"]
        if kind == "wait":
            time.sleep(op["ms"] / 1000)
        elif kind == "kit":
            self.kit.say(op["state"])
        elif kind == "engine":
            self.other.ask(at_once(op["line"]))
        elif kind == "restart":
            time.sleep(.3)
            self.e.stop()
            time.sleep(op["away"])
            self.e.start()
            self.connect()
        else:
            self.desk.do(**op)
        self.desk.faults()
        if not self.e.alive():
            raise Broken("crash", f"the engine is gone at {op}: {self.e.tail()}")

    def run(self, steps=None, seed=0, length=250):
        d = random.Random(seed)
        with self.e:
            self.connect()
            for l in START:
                self.other.ask(l)
            self.desk = Desk(self.e)
            try:
                self.desk.start()
                if SHOW:
                    begin_show(self.desk, self.other)
                first = self.desk.rss()
                if steps is not None:
                    for i, op in enumerate(steps):
                        self.step(op)
                        if i % 10 == 9:
                            agree(self.desk, self.other)
                else:
                    n = 0
                    while len(self.done) < length:
                        for op in steps_for(d, self.desk):
                            self.step(op)
                        n += 1
                        self.other.ask("PING")
                        if n % 8 == 0:
                            agree(self.desk, self.other)
                        if d.random() < .3:
                            self.step({"op": "wait", "ms": d.randrange(400)})
                agree(self.desk, self.other)
                self.desk.faults()
                if self.desk.rss() > first + 700:
                    raise Broken("desk memory", f"from {first:.0f} MB to {self.desk.rss():.0f} MB")
            finally:
                self.desk.stop()
                if self.kit:
                    self.kit.stop()


def again(steps, name):
    r = Run(name)
    try:
        r.run(steps)
    except Broken as e:
        return e
    return None


def record(seed, steps, fault, known):
    f = RUNS / "faults" / (PREFIX + "-" + re.sub(r"[^A-Za-z0-9.]+", "-", fault.kind).strip("-")[:80] + ".json")
    with fuzz.LOCK:
        known[fault.kind] += 1
        if known[fault.kind] > 1:
            return
        if f.exists():  # from an earlier run, and this one may be another fault
            f = f.with_name(f"{f.stem}-{seed}.json")
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(json.dumps({"kind": fault.kind, "seed": seed, "what": fault.what, "again": "not tried yet", "steps": steps}, indent=1, ensure_ascii=False))
    print(f"seed {seed}: {fault}"[:900], flush=True)
    name, seen = f"{PREFIX}-shrink-{seed}", [fault]

    def fails(s):
        wait_for_builds()
        e = again(s, name)
        if e is not None and e.kind == fault.kind:
            seen[0] = e
            return True
        return False
    times = sum(fails(steps) for _ in range(2))
    small = shrink(steps, fails, 60) if times else steps
    f.write_text(json.dumps({"kind": fault.kind, "seed": seed, "what": seen[0].what, "again": f"{times} of 2", "steps": small}, indent=1, ensure_ascii=False))
    print(f"  {fault.kind}: again {times} of 2, {len(steps)} steps made {len(small)}: {f}", flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--seed", type=int), p.add_argument("--minutes", type=float, default=0), p.add_argument("--jobs", type=int, default=1), p.add_argument("--replay")
    p.add_argument("--show", action="store_true", help="each is a wrestling show with its card (#453); also with --replay")
    p.add_argument("--kit", action="store_true", help="the engine is on a portable kit, and its update does this and that (#490); also with --replay")
    p.add_argument("--check", action="store_true", help="the check before a game (#401) is gone for, with real sound that nobody hears; also with --replay")
    a = p.parse_args()
    global SHOW, KIT, CHECK
    SHOW, KIT, CHECK = a.show, a.kit, a.check
    if CHECK:
        with fuzz.Silence() as fuzz.OUTPUT:
            return go(a)
    go(a)


def go(a):
    if a.replay:
        print(again(json.loads(open(a.replay).read())["steps"], f"desk-replay-{os.getpid()}") or "nothing broke")
        return
    runs(a, "desk")


def runs(a, name):
    """Runs of new seeds until the time is over."""
    first, over, known, lock, n = a.seed if a.seed is not None else int(time.time()), played_until(a.minutes), Counter(), threading.Lock(), Counter()

    def work(job):
        while True:
            with lock:
                seed, n["runs"] = first + n["runs"], n["runs"] + 1
            wait_for_builds()
            r = Run(f"{name}-{first}-{job}")
            try:
                r.run(seed=seed)
            except Broken as e:
                record(seed, list(r.done), e, known)
            except Exception:
                n["harness"] += 1
                traceback.print_exc()
            if over():
                return

    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        list(pool.map(work, range(a.jobs)))
    print(f"seeds from {first}: {dict(n)}, faults {dict(known)}")


if __name__ == "__main__":
    os.nice(19 - os.nice(0))
    main()
