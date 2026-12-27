"""A screen that goes by the events alone, as `ovcp/src/watch.rs` has one inside the engine's own tests, here over the network. What it
shows is compared with `INFO`, asked on the same connection, so that both are of the same moment."""
import json, time
from collections import Counter

from engine import Broken

LOOK = ("color", "icon", "shuffle", "hold", "shape", "then", "with")
LATE = 0.6  # s: how far a position may be off, as events are timed when they are read here


def only(v, keys):
    return None if v is None else {k: v[k] for k in keys if k in v}


def plain(l):
    p = only(l, ("name", "resume", "auto", "mix", "loop", "volume", "waiting", "played", "starts", "ends", "match", "joins") + LOOK)
    for k in ("foreground", "suspended"):
        p[k] = only(l.get(k), ("clip", "length", "paused", "alongside", "preview", "once"))
    b = l.get("background")
    p["background"] = b and {k: v for k, v in b.items() if k not in ("seq", "rev", "layer", "length")}
    p["delay"] = "delay" in l
    return p


def songs(l):
    """Every song of a lane, wherever it is; one only tried (PREVIEW) or played ONCE is none of its songs."""
    one = [l.get(k) for k in ("foreground", "suspended", "background")]
    return Counter(s["clip"] for s in [s for s in one if s and not s.get("preview") and not s.get("once")] + l["waiting"] + l["played"])


def seconds(clock):
    m, s = (clock or "0:0").split(":")
    return int(m) * 60 + int(s)


def lanes(state):
    return {f"{c}-{n}": l for c, ch in state["channels"].items() for n, l in ch["layers"].items()}


def kept(state):
    """What a restart keeps (RP-33)."""
    chs = {c: {k: v for k, v in ch.items() if k not in ("output", "outputs", "layers")} for c, ch in state["channels"].items()}
    ls = {}
    for a, l in lanes(state).items():
        p = plain(l)
        for k in ("foreground", "suspended", "background", "waiting", "played", "delay", "match", "joins"):
            p.pop(k, None)
        ls[a] = {**p, "songs": dict(songs(l))}
    m = state["match"]
    return {"channels": chs, "lanes": ls, **{k: state.get(k) for k in ("points", "gains", "levels", "master", "session", "sponsors", "card")},
            "match": {k: m.get(k) for k in ("score", "period", "home", "away", "format") + (() if m.get("running") else ("clock",))}}


def differ(a, b, at=""):
    """The first place where two states differ, in words."""
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(set(a) | set(b)):
            d = differ(a.get(k), b.get(k), f"{at}/{k}")
            if d:
                return d
        return None
    return None if a == b else f"{at}: {json.dumps(a, ensure_ascii=False)[:400]} against {json.dumps(b, ensure_ascii=False)[:400]}"


class Screen:
    def __init__(self, client):
        self.c, self.seq, self.at, self.again, self.moved = client, None, {}, [], False
        self.had_moved = False  # a song's file got another name before the last check
        client.on_event = self.event
        self.state = client.ask("SUBSCRIBE STATE TIME MATCH").json()
        self.clock = time.monotonic()
        for a in self.state.get("alerts") or []:
            a["at"] = self.clock
        self.positions(self.clock)

    def watch(self, seconds):
        """Take in events for this long, each as it comes."""
        end = time.monotonic() + seconds
        while self.c.read(end - time.monotonic()) or time.monotonic() < end:
            pass

    def positions(self, now):
        self.at = {a: (l[k]["position"], now) for a, l in lanes(self.state).items() for k in ("foreground", "suspended") if l.get(k)}
        self.gaps = {}

    def event(self, name, b, now):
        s = self.state
        if "seq" in b:
            if self.seq is not None and b["seq"] != self.seq + 1:
                raise Broken("seq", f"after event {self.seq} came {b['seq']} ({name})")
            self.seq = b["seq"]
        if name == "STATE":
            s.update({k: v for k, v in b.items() if k not in ("seq", "rev")})
            s["card"] = b.get("card")  # left out when there is none
            self.clock = now
            for a in s.get("alerts") or []:
                a.setdefault("at", now)
            return self.positions(now)
        if name == "MEDIA":
            self.moved = True
            for r in b.get("renamed", []):
                self.rename(r["from"], r["to"])
            return
        if name in ("POINTS", "GAIN", "LEVELS"):
            of, v = {"GAIN": ("gains", b.get("db")), "LEVELS": ("levels", b.get("levels"))}.get(name, ("points", {"in": b.get("in"), "out": b.get("out")}))
            s[of] = {k: x for k, x in s.get(of, {}).items() if k != b["clip"]}
            if v not in (0, [], {"in": None, "out": None}):
                s[of][b["clip"]] = v
            return
        if name == "SPONSOR":
            s["sponsors"] = {k: x for k, x in (s.get("sponsors") or {}).items() if k != b["clip"]}
            if b.get("sponsor"):
                s["sponsors"][b["clip"]] = b["sponsor"]
            return
        if name == "ALERT":
            s["alerts"] = [a for a in s.get("alerts") or [] if a["id"] != b["id"]]
            if not b.get("over"):
                s["alerts"].append({**{k: v for k, v in b.items() if k not in ("seq", "rev")}, "at": now})
            return
        if name == "CARD":
            s["card"] = b["card"]
            return
        if name == "TRANSITION":
            s["transition"] = {k: v for k, v in b.items() if k not in ("seq", "rev")}
            return
        if name == "SESSION":
            s["session"] = {k: v for k, v in b.items() if k not in ("seq", "rev")}
            return
        if name in ("MATCHINFO", "MATCHGAME"):
            s["match"].update({k: v for k, v in b.items() if k not in ("seq", "rev")})
            self.clock = now
            return
        layer = b.get("layer") or ""
        if layer == "PFL" or b.get("property") == "PFL" or b.get("channel") == "PFL":
            return
        if b.get("channel") == "MASTER":
            s["master"]["volume"] = b["level"]
            return
        ch = s["channels"].get(str(b.get("channel") or layer.split("-")[0]))
        if ch is None:
            return
        if not layer:
            p = b.get("property")
            if p in ("LOUDNESS", "CURVE", "MUTE"):
                ch[{"MUTE": "muted"}.get(p, p.lower())] = b[{"LOUDNESS": "target", "CURVE": "curve", "MUTE": "on"}[p]]
            elif p:
                ch[p.lower()] = b["level"]
            return
        n = layer.split("-")[1]
        if name == "LANE":
            if b.get("removed"):
                ch["layers"].pop(n, None)
                return
            l = ch["layers"].setdefault(n, {"foreground": None, "suspended": None, "background": None, "waiting": [], "played": [], "starts": {}, "ends": {}})
            for k in LOOK:
                l.pop(k, None)
            l.update({k: v for k, v in b.items() if k not in ("seq", "rev", "layer")})
            return
        l = ch["layers"].get(n)
        if l is None:
            raise Broken("screen", f"{name} for {layer}, a lane no event told of")
        if b.get("position") is not None:
            self.at[layer] = (b["position"], now + b.get("in", 0) / 1000)
            self.gaps[layer] = getattr(self.c, "gap", 0)
        if name in ("PLAY", "LOADBG", "WAITING"):
            self.again.append((layer, "starts"))
        if name == "ENDPOINT":
            self.again.append((layer, "length"))
        if name == "PLAY":
            self.again.append((layer, "background"))
            l["foreground"] = {"clip": b["clip"], "length": b["length"], "paused": False, **{k: True for k in ("alongside", "preview", "once") if b.get(k)}}
            l.pop("delay", None)
        elif name == "END":
            l["foreground"] = l["suspended"] = None
        elif name == "SUSPEND":
            l["suspended"], l["foreground"] = {**(l["foreground"] or {}), "paused": True}, None
        elif name == "RESUME":
            if l["foreground"] is None:
                l["foreground"], l["suspended"] = l["suspended"] or {}, None
            l["foreground"]["paused"] = b.get("paused") is True
            if b.get("alongside"):
                l["foreground"]["alongside"] = True
        elif name == "PAUSE" and l["foreground"]:
            l["foreground"]["paused"] = True
        elif name == "SEEK" and l["foreground"]:
            l["foreground"]["length"] = b["length"]
        elif name == "DELAY":
            l.pop("delay", None) if b.get("delay") is None else l.update(delay=True)
        elif name == "BEATS":
            for k in ("match", "joins"):
                l.pop(k, None)
                if b.get(k):
                    l[k] = b[k]
        elif name == "LOADBG":
            l["background"] = b if b.get("clip") else None
        elif name == "WAITING":
            l["waiting"], l["played"] = b["waiting"], b["played"]
        elif name == "MIXER":
            l["volume"] = b["level"]
        elif name in ("START", "ENDPOINT"):
            of, v = ("starts", b.get("seek") or None) if name == "START" else ("ends", b.get("end"))
            l[of] = {k: x for k, x in l[of].items() if k != b["clip"]}
            if v is not None:
                l[of][b["clip"]] = v

    def rename(self, old, new):
        def go(v):
            if isinstance(v, dict):
                return {(new if k == old else k): go(x) for k, x in v.items()}
            if isinstance(v, list):
                return [go(x) for x in v]
            return new if v == old else v
        for k in ("channels", "points", "gains", "levels", "sponsors"):
            if k in self.state:
                self.state[k] = go(self.state[k])

    def check(self):
        """What the engine says it is; Broken where the screen shows something else."""
        held = []  # what comes right behind the reply is later than it, and waits
        self.c.on_reply = lambda: setattr(self.c, "on_event", lambda *e: held.append(e))
        try:
            real, now = self.c.ask("INFO").json(), time.monotonic()
        finally:
            self.c.on_reply, self.c.on_event = None, self.event
        self.compare(real, now)
        self.had_moved, self.moved = self.moved, False
        for e in held:
            self.event(*e)
        return real

    def alerts(self, real, now):
        """The same alerts, each with as long left; one that is over in this moment may be on one side only."""
        mine, theirs = {a["id"]: a for a in self.state.get("alerts") or []}, {a["id"]: a for a in real}
        for i in sorted({*mine, *theirs}):
            a, b = mine.get(i), theirs.get(i)
            left = None if a is None or "left" not in a else a["left"] - (now - a["at"]) * 1000
            if a is None or b is None:
                if min(left if left is not None else 1e9, (b or {}).get("left", 1e9)) > 1000 and self.seen_odd(i, now):
                    raise Broken("screen: alerts", f"a screen has {json.dumps(a, ensure_ascii=False)}, the engine {json.dumps(b, ensure_ascii=False)}")
                continue
            self.odd.pop(i, None)
            if any(a.get(k) != b.get(k) for k in ("text", "by", "deck", "chime")) or (left is None) != ("left" not in b) or left is not None and abs(left - b["left"]) > 1000 * (1 + getattr(self.c, "gap", 0)):
                raise Broken("screen: alert", f"a screen has {json.dumps(a, ensure_ascii=False)} with {left} ms left, the engine {json.dumps(b, ensure_ascii=False)}")

    odd = {}

    def seen_odd(self, i, now):
        """Not at once: an alert is told at the engine's next tick, up to 50 ms later."""
        self.odd = {**self.odd, i: self.odd.get(i, now)}
        return now - self.odd[i] > 1

    def compare(self, real, now):
        mine, theirs = lanes(self.state), lanes(real)
        for a, k in self.again:
            if a in mine and a in theirs:
                if k == "length":
                    for f in ("foreground", "suspended"):
                        if mine[a].get(f) and theirs[a].get(f):
                            mine[a][f]["length"] = theirs[a][f]["length"]
                else:
                    mine[a][k] = theirs[a][k]
        self.again = []
        if set(mine) != set(theirs):
            raise Broken("screen: lanes", f"a screen has {sorted(mine)}, the engine {sorted(theirs)}")
        for a in theirs:
            shown, is_ = plain(mine[a]), plain(theirs[a])
            for k in sorted(set(shown) | set(is_)):
                if shown.get(k) != is_.get(k):
                    raise Broken(f"screen: lane {k}", f"{a}: a screen has {differ(shown.get(k), is_.get(k))} (the engine)")
            for f in ("foreground", "suspended"):
                l = theirs[a].get(f)
                if l and a in self.at:
                    p, since = self.at[a]
                    length = l.get("length") or 1 << 62
                    show = min(p if l["paused"] or f == "suspended" else p + max(0, now - since) * 1000, length)
                    if abs(show - l["position"]) > (LATE + self.gaps.get(a, 0)) * 1000:
                        raise Broken("screen: position", f"{a} {l['clip']} is at {l['position']} ms, and a screen shows {show:.0f}")
        for k in ("points", "gains", "levels", "master", "session", "sponsors", "transition", "card"):
            if (self.state.get(k) or {}) != (real.get(k) or {}):
                raise Broken(f"screen: {k}", differ(self.state.get(k), real.get(k), k))
        for c, ch in real["channels"].items():
            for k, v in ch.items():
                if k not in ("layers", "output", "outputs") and self.state["channels"][c].get(k) != v:
                    raise Broken(f"screen: channel {k}", f"channel {c}: a screen has {self.state['channels'][c].get(k)}, the engine {v}")
        self.alerts(real.get("alerts") or [], now)
        mine, is_ = self.state["match"], real["match"]
        runs = bool(mine.get("running"))
        if runs != bool(is_.get("running")):
            raise Broken("screen: match running", f"a screen has {mine.get('running')}, the engine {is_.get('running')}")
        if runs:  # it counts on from the last it was told
            shows, at = seconds(mine["clock"]) + now - self.clock, seconds(is_["clock"])
            if abs(shows - at) > 1.6 + getattr(self.c, "gap", 0):
                raise Broken("screen: match clock runs", f"a screen shows {shows:.0f} s, the engine is at {is_['clock']}: {json.dumps({k: is_.get(k) for k in ('period', 'left', 'format')})}")
        for k in ("score", "period", "home", "away", "format", "final") + (() if runs else ("clock", "left")):
            if self.state["match"].get(k) != real["match"].get(k):
                raise Broken(f"screen: match {k}", differ(self.state["match"].get(k), real["match"].get(k), k))
