#!/usr/bin/env python3
"""A monkey at OV DJ Web (#352), in a headless browser (clients/ovcp-web/dev/browser.mjs says which): as monkey.py is at the desk.

    bench/hardening/web.py --minutes 60 [--jobs 1]      new seeds until the time is over
    bench/hardening/web.py --seed 7                     one again
    bench/hardening/web.py --replay FILE.json           the steps of a fault again
"""
import argparse, json, os, random, re, select, subprocess, time

import monkey
from engine import ROOT, Broken, Client, Engine, KitSays
from fuzz import START, TEXTS, at_once, changes, evening, plays
from screen import lanes

EVIL = ['LANE SET 1-20 NAME "<img src=x onerror=hit=1>"', 'LANE SET 1-60 NAME "\\"><script>hit=1</script>"', 'MATCH SET HOMENAME "<img src=x onerror=hit=1>"', 'SESSION SAVE "<img src=x onerror=hit=1>" OVERWRITE',
        "LANE SET 1-50 NAME \"' onclick='hit=1\"", 'LANE SET 1-40 ICON "M4 4h16v16H4z"']


def state(l):
    f = l.get("foreground")
    if f:
        return "suspended" if f["paused"] else "playing"
    if l.get("suspended"):
        return "suspended"
    return "cued" if any(not s.get("missing") and not s.get("unmatched") for s in [l["background"], *l["waiting"]] if s) else None


class Web:
    def __init__(self, e):
        self.log = open(e.dir / "web.log", "a")
        self.p = subprocess.Popen(["node", str(ROOT / "bench/hardening/web.mjs"), f"http://127.0.0.1:{e.ws}/"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.log, text=True)
        self.read()

    def read(self):
        if not select.select([self.p.stdout], [], [], 40)[0]:
            raise Broken("web hangs", "the browser does not answer in 40 s")
        l = self.p.stdout.readline()
        if not l:
            raise Broken("web browser", "the browser is gone")
        return json.loads(l)

    def do(self, **op):
        self.p.stdin.write(json.dumps(op) + "\n")
        self.p.stdin.flush()
        r = self.read()
        for f in r["faults"]:
            raise Broken(f"web {f['kind']}: {f['what'].splitlines()[0][:70]}", f"at {json.dumps(op)[:300]}\n{f['what']}")
        if "no answer from the page" in r.get("error", ""):
            raise Broken("web hangs", f"{json.dumps(op)[:300]}: {r['error']}")
        return r

    def stop(self):
        self.p.stdin.close()
        try:
            self.p.wait(10)
        except subprocess.TimeoutExpired:
            self.p.kill()
        self.log.close()


def agree(web, other):
    end, wrong = time.time() + 6, None
    while time.time() < end:
        look, info = web.do(op="look"), other.ask("INFO").json()
        ls = lanes(info)
        wrong = None
        if look.get("hit"):
            raise Broken("web script", "a name is run as code")
        if look.get("nodes", 0) > 20000:
            raise Broken("web memory", f"{look['nodes']} elements on the page")
        if not look.get("up"):
            wrong = ("connected", f"the page is not connected, and the engine is there: {look}")
        elif look.get("pads") is not None:
            if set(look["pads"]) != set(ls):
                wrong = ("pads", f"the page has {sorted(look['pads'])}, the engine {sorted(ls)}")
            else:
                for a, l in ls.items():
                    st, name = look["pads"][a]
                    if state(l) and st != state(l):
                        wrong = ("pad state", f"{a} is {st} on the page, and {state(l)} in the engine: {json.dumps(l)[:600]}")
                    if " ".join(name.split()) != " ".join(l["name"].split()):
                        wrong = ("pad name", f"{a} is {name!r} on the page, {l['name']!r} in the engine")
        if wrong is None and "armed" in look:
            sounds = [a for a, l in ls.items() if l["foreground"] and not l["foreground"].get("preview")]
            if look["armed"] != [info["transition"]["kind"]]:
                wrong = ("transition", f"the page shows {look['armed']} as armed, the engine {info['transition']}")
            elif sounds and look["quiet"]:
                wrong = ("bar gone", f"{sounds} play or are paused, and the page has no bar to stop them with")
            elif sounds and look["over"]:
                wrong = ("bar covered", f"{sounds} play or are paused, and Stop now cannot be pressed: {look['over']}")
        if wrong is None:
            return
        time.sleep(.25)
    raise Broken(f"web: {wrong[0]}", wrong[1])


def next_step(d):
    r, x = d.random(), lambda: round(d.random(), 4)
    if monkey.KIT and d.random() < .12:
        return {"op": "kit", "state": KitSays.next(d)}
    if r < .52:
        return {"op": "click", "n": x(), "times": d.choice([1, 1, 1, 1, 2, 5]), "touch": d.random() < .4}
    if r < .60:
        return {"op": "drag", "x": x(), "y": x(), "X": x(), "Y": x(), **({"key": "Escape"} if d.random() < .3 else {})}
    if r < .67:
        return {"op": "key", "key": d.choice(["Escape", "Enter", "Tab", "Space", "Delete", "ArrowDown", "ArrowLeft", "F5" if d.random() < .1 else "a", "Control+z", "1", "5"])}
    if r < .74:
        return {"op": "type", "n": x(), "text": d.choice(TEXTS + ["<img src=x onerror=hit=1>", "goals", "12"])}
    if r < .77:
        return {"op": "resize", "w": d.choice([240, 390, 820, 1280, 2560]), "h": d.choice([200, 600, 844, 1400])}
    if r < .95:
        return {"op": "engine", "line": d.choice(EVIL) if d.random() < .08 else d.choice([plays, plays, changes, evening, evening])(d)}
    return d.choice([{"op": "reload"}, {"op": "offline", "ms": d.choice([200, 6000])}, {"op": "restart", "away": d.choice([0, 0, 3])}, {"op": "wait", "ms": 1500}])


class Run:
    def __init__(self, name):
        self.e, self.done = Engine(name, args=["--web", str(ROOT / "clients/ovcp-web")]), []
        self.kit = KitSays(self.e) if monkey.KIT else None

    def connect(self):
        self.other = Client(self.e, "other desk")
        self.other.on_event = lambda *_: None

    def step(self, op):
        self.done.append(op)
        if op["op"] == "wait":
            time.sleep(op["ms"] / 1000)
        elif op["op"] == "kit":
            self.kit.say(op["state"])
        elif op["op"] == "engine":
            self.other.ask(at_once(op["line"]))
        elif op["op"] == "restart":
            time.sleep(.3)
            self.e.stop()
            time.sleep(op["away"])
            self.e.start()
            self.connect()
        else:
            self.web.do(**op)
        if not self.e.alive():
            raise Broken("crash", f"the engine is gone at {op}: {self.e.tail()}")

    def run(self, steps=None, seed=0, length=200):
        d = random.Random(seed)
        steps = steps if steps is not None else [next_step(d) for _ in range(length)]
        with self.e:
            self.connect()
            for l in START:
                self.other.ask(l)
            self.web = Web(self.e)
            try:
                self.web.do(op="open")
                for i, op in enumerate(steps):
                    self.step(op)
                    self.other.ask("PING")
                    if i % 8 == 7 or i == len(steps) - 1:
                        agree(self.web, self.other)
            finally:
                self.web.stop()
                if self.kit:
                    self.kit.stop()


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--seed", type=int), p.add_argument("--minutes", type=float, default=0), p.add_argument("--jobs", type=int, default=1), p.add_argument("--replay")
    p.add_argument("--kit", action="store_true", help="as with monkey.py")
    a = p.parse_args()
    monkey.Run, monkey.PREFIX, monkey.KIT = Run, "web", a.kit  # what is found is written down and made small as the desk's is
    if a.replay:
        print(monkey.again(json.loads(open(a.replay).read())["steps"], f"web-replay-{os.getpid()}") or "nothing broke")
        return
    monkey.runs(a, "web")


if __name__ == "__main__":
    os.nice(19 - os.nice(0))
    main()
