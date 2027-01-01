#!/usr/bin/env python3
"""Attacks on the engine that are no game of commands (#352): connections, files, scripts, MCP. Each has an engine of its own.

    bench/hardening/attacks.py                every one of them
    bench/hardening/attacks.py deaf broken    those whose name has one of the words
"""
import contextlib, http.client, http.server, json, os, pathlib, random, re, resource, shutil, signal, socket, struct, subprocess, sys, tarfile, threading, time, traceback, types

from engine import RUNS, Broken, Client, Closed, Engine, Silence, quote
import fuzz
from fuzz import KNOWN, START, at_once, changes, files, plays, wait_for_builds
from screen import differ, kept, lanes

ATTACKS = []


def attack(f):
    ATTACKS.append(f)
    return f


def ready(e, name="desk"):
    c = Client(e, name)
    c.on_event = lambda *_: None
    for l in START:
        if not c.ask(l).ok:
            raise Broken("setup", l)
    return c


def quick(c, what, most=1.0):
    """The engine still answers another desk, and soon."""
    worst = max(c.ask("PING").took for _ in range(20))
    if worst > most:
        raise Broken("slow", f"{what}: PING took {worst * 1000:.0f} ms")
    return worst


@attack
def broken_utf8():
    """A line that is not UTF-8 is refused as any other that is not understood, and the connection stays."""
    with Engine("a-utf8") as e:
        c = ready(e)
        c.raw("PLAY 1-60 mål\r\n".encode("latin-1"))
        try:
            c.ask("PING")
        except Closed as x:
            raise Broken("utf-8", f"a Latin-1 å in a line, and {x}; loose replies: {c.loose}")


@attack
def open_quote():
    """A refusal has the number of its command also when the line cannot be split into words: else a desk waits for ever."""
    with Engine("a-quote") as e:
        c, lost = ready(e), []
        for l in ('GAMETYPE LOAD {"format":"rinkdj-game-type","name":"cut of', 'SESSION SAVE "Final 3', 'PLAY 1-60 "goals/a'):
            try:
                c.ask(l, 1)
            except Broken:
                lost.append(f"{l}: came as {c.loose[-1:]}")
        if lost:
            raise Broken("no number", f"sent with REQ, answered without RES: {lost}")


@attack
def line_breaks():
    """What a command says of itself in its refusal never makes a line more: a screen would take that for an event."""
    with Engine("a-breaks") as e:
        c, name, bad = ready(e), '"x\r\\n101 LANE\r\\n{}"', []
        for l in ("AUTOMATION SCRIPT %s", "AUTOMATION ADD %s", 'AUTOMATION ADD hand-over PARAMS {"%s":1}', "SESSION LOAD %s", "SESSION SAVE %s", "SESSION DELETE %s", "LANE ADD 1-70 %s", "LANE SET 1-20 NAME %s",
                  "PLAY 1-20 %s", "LOADBG 1-20 %s", "CINF %s", "VENUE USE %s", "UNPAIR %s", "ADMIN %s ON", "MATCH FORMAT USE %s", "MATCH FORMAT REMOVE %s", "MATCH SET HOMENAME %s", "PING %s", "GAMETYPE GET %s",
                  "MATCH READ %s", "STREAMING LINK %s", "MEDIA EXPORT %s", "START 1-20 %s", "LANE SET 1-20 ICON %s", "PLAYLOG VERIFY %s", "INFO", "SESSION LIST", "LANE LIST", "MEDIA LIST", "MATCH FORMAT"):
            told = len(c.loose)
            try:
                events = []
                c.on_event = lambda n, b, _: events.append(n)
                r = c.ask(l.replace("%s", name), 2)
                if events or len(c.loose) > told or any("\n" in x or "\r" in x for x in [r.head, *r.body]):
                    raise Broken("line", f"events {events}")
            except Broken as x:
                bad.append(f"{l}: {x}")
                c = Client(e, "again")
        if bad:
            raise Broken("framing", "; ".join(bad))


@attack
def deaf():
    """A subscribed screen that never reads (a phone asleep) while the others work: the engine's memory stays."""
    with Engine("a-deaf") as e:
        c = ready(e)
        d = [Client(e, f"deaf {i}") for i in range(5)]
        for x in d:
            x.sock.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 4096)
            x.ask("SUBSCRIBE STATE TIME MATCH")
        before, t, last = e.rss(), time.time(), time.time()
        n = 0
        while time.time() < t + 25:
            c.ask(f'LANE SET 1-60 NAME "name {n}"')
            c.ask(f"LOADBG 1-60 goals/a") if n % 50 == 0 else None
            n += 1
            if time.time() > last + 5:  # they still send, so silence does not close them
                last = time.time()
                for x in list(d):
                    try:
                        x.send("PING")
                    except OSError:  # closed, as it is far behind (#360)
                        d.remove(x)
        after = e.rss()
        print(f"    {n} changes, 5 deaf screens, {len(d)} not closed yet: {before:.0f} MB, then {after:.0f} MB")
        quick(c, "deaf screens")
        if after > before + 60:
            raise Broken("memory", f"5 screens that do not read, {n} changes in 25 s: from {before:.0f} MB to {after:.0f} MB")


@attack
def asks_and_never_reads():
    """One connection sends 20 000 INFO and reads no reply: what waits for it has a limit."""
    with Engine("a-asks") as e:
        c = ready(e)
        before, s = e.rss(), socket.create_connection(("127.0.0.1", e.tcp))
        s.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 4096)
        s.settimeout(20)
        try:
            for _ in range(20):
                s.sendall(b"INFO\r\n" * 1000)
        except OSError as x:
            print(f"    {x}")
        worst, end = 0, time.time() + 12
        while time.time() < end and e.rss() < 3000:
            worst = max(worst, c.ask("PING").took)
            time.sleep(.05)
        after = e.rss()
        s.close()
        time.sleep(2)
        print(f"    20000 INFO, 120 kB sent: {before:.0f} MB, then {after:.0f} MB, {e.rss():.0f} MB when it is gone; PING at most {worst * 1000:.0f} ms")
        if after > before + 60:
            raise Broken("memory", f"20 000 INFO (120 kB) from one connection that does not read: from {before:.0f} MB to {after:.0f} MB; {e.rss():.0f} MB when it is gone")


@attack
def endless_line():
    """A line that never ends is refused before it fills the memory."""
    with Engine("a-line") as e:
        c = ready(e)
        before = e.rss()
        s = socket.create_connection(("127.0.0.1", e.tcp))
        s.settimeout(3)
        sent = 0
        try:
            while sent < 600 << 20:
                s.sendall(b"A" * (1 << 20))
                sent += 1 << 20
        except OSError as x:
            print(f"    closed after {sent >> 20} MB: {x}")
        after = e.rss()
        print(f"    {sent >> 20} MB on one line: {before:.0f} MB, then {after:.0f} MB")
        quick(c, "an endless line")
        if after > before + 100:
            raise Broken("memory", f"{sent >> 20} MB without a line's end from one connection: from {before:.0f} MB to {after:.0f} MB")


@attack
def many_connections():
    """More connections than the engine may have files open: it does not stop, and is there again when they are gone."""
    def few():
        resource.setrlimit(resource.RLIMIT_NOFILE, (1024, 1024))  # what systemd gives a service
    with Engine("a-many", limits=few) as e:
        c, socks = ready(e), []
        resource.setrlimit(resource.RLIMIT_NOFILE, (4096, resource.getrlimit(resource.RLIMIT_NOFILE)[1]))
        try:
            for i in range(1200):
                socks.append(socket.create_connection(("127.0.0.1", e.tcp), 2))
        except OSError as x:
            print(f"    after {len(socks)} connections: {x}")
        time.sleep(1)
        if not e.alive():
            raise Broken("crash", f"{len(socks)} connections stop the engine (exit {e.proc.returncode}): {e.tail(200)}")
        quick(c, "1200 connections")
        for s in socks:
            s.close()
        time.sleep(1)
        ready_again = Client(e, "after")
        ready_again.ask("PING")


@attack
def replies_kept():
    """A desk that asks a lot with REQ: replies are kept 60 s, and each takes about its own size. By the reply, as a fast computer has more of them in the time."""
    with Engine("a-req") as e:
        c, n, t = ready(e), 0, time.time()
        for i in range(60):
            c.ask(f"LOADBG 1-30 break/b")
        before = e.rss()
        while time.time() < t + 20:
            size = len("".join(map(str, c.ask("INFO").body)))
            n += 1
        after = e.rss()
        each = (after - before) * 1e6 / n
        print(f"    {n} INFO in 20 s: {before:.0f} MB, then {after:.0f} MB: {each:.0f} bytes for each reply of {size}")
        if each > 2 * size + 1000:
            raise Broken("memory", f"{n} INFO with REQ from one screen in 20 s: from {before:.0f} MB to {after:.0f} MB, {each:.0f} bytes for each reply of {size}")


@attack
def full_disk():
    """No room for the state (a file may not grow past 2 kB): it is said, the music goes on, and it is saved when there is room."""
    def small():
        signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
    e = Engine("a-disk", limits=small, log_apart=True)
    e.start()
    try:
        c, told = ready(e), []
        c.on_event = lambda name, b, _: told.append(b.get("message")) if name == "WARNING" else None
        c.ask("SUBSCRIBE STATE")
        time.sleep(1)
        resource.prlimit(e.proc.pid, resource.RLIMIT_FSIZE, (2000, resource.RLIM_INFINITY))
        c.ask("PLAY 1-20")
        for i in range(20):
            c.ask(f"LOADBG 1-60 goals/b")
        r = c.ask('SESSION SAVE "no room"')
        time.sleep(1.5)
        c.ask("PING")
        if not e.alive():
            raise Broken("crash", "the engine stops when it cannot write")
        print(f"    SESSION SAVE: {r.head}; warnings: {told}")
        if not told:
            raise Broken("silent", "the state cannot be written, and no screen is told")
        if r.ok:
            raise Broken("lie", f"SESSION SAVE with no room: {r.head}")
        resource.prlimit(e.proc.pid, resource.RLIMIT_FSIZE, (resource.RLIM_INFINITY, resource.RLIM_INFINITY))
        c.ask("LOADBG 1-60 goals/a")
        before = kept(c.ask("INFO").json())
        time.sleep(1)
        e.stop()
        e.start()
        after = kept(Client(e, "again").ask("INFO").json())
        before.pop("session"), after.pop("session")
        if d := differ(before, after):
            raise Broken("lost", f"room again, then a restart: before {d} after")
    except Closed:
        time.sleep(.3)
        raise Broken("crash", f"the engine is gone (exit {e.proc.poll()}) when it cannot write") if not e.alive() else Broken("closed", "at a full disk")
    finally:
        if e.alive():
            e.stop(signal.SIGKILL)


def spoil(d, text):
    """A file somebody has edited, or a disk has broken."""
    kind = d.randrange(6)
    if kind == 0:
        return text[:d.randrange(len(text))]
    if kind == 1:
        i = d.randrange(len(text))
        return text[:i] + d.choice(["\x00", "{", "}", '"', ",", "9" * 30, "å"]) + text[i + 1:]
    v = json.loads(text)
    places = []

    def walk(x):
        for k in list(x) if isinstance(x, dict) else range(len(x)) if isinstance(x, list) else ():
            places.append((x, k))
            walk(x[k])
    walk(v)
    for _ in range(d.choice([1, 1, 3])):
        x, k = d.choice(places)
        if isinstance(x, dict) and k not in x or isinstance(x, list) and k >= len(x):
            continue
        if kind == 2:
            x.pop(k) if isinstance(x, dict) else x.__setitem__(k, None)
        else:
            x[k] = d.choice([None, -1, 0, 1 << 63, (1 << 64) - 1, 1e308, "", "x" * 5000, [], {}, True, "1-20", [x[k]] if kind == 3 else "\u0000", x[k] if kind == 4 else -0.5])
    return json.dumps(v, ensure_ascii=False)


def filled(e, c):
    """A show with something of everything."""
    for l in ("LANE SET 1-60 THEN 1-20 MIX 2000", "LANE SET 1-60 WITH 2-10", 'LANE SET 1-50 COLOR #aabbcc ICON bolt', "START 1-60 goals/b 1000", "ENDPOINT 1-60 goals/b 4000", "GAIN goals/a -3",
              "LEVELS goals/a 0 0 1000 -5", "POINTS goals/b IN 500 OUT 4500", "MIXER 1 LOUDNESS -18", "LOADBG 1-40 goals/b SEEK 100 LENGTH 900", "LOADBG 1-40 goals/b SEEK 2000 LENGTH 900 AUTO MIX 200",
              "MATCH SET HOME 2", 'MATCH SET HOMENAME "Testby HC"', "MIXER 1-20 VOLUME 0.7", "PLAY 1-60", "STOP 1-60 MIX 0", 'MATCH FORMAT SAVE "Ours" PERIODS 2 LENGTH 12:00',
              'VENUE IMPORT {"format":"ovdj-songs","version":1,"venue":"V","made":1,"songs":[{"clip":"goals/a","title":"A","length":2000,"mark":"m1"}]}',
              'AUTOMATION ADD "goal-song" ON PARAMS {"home":"1-60"}', 'SESSION SAVE "one"'):
        r = c.ask(l)
        if not r.ok:
            raise Broken("setup", f"{l}: {r.head}")


@attack
def broken_state_files():
    """Whatever the files in the data folder hold, the engine starts, or says why not, and its state can be read."""
    d, e = random.Random(352), Engine("a-files")
    with e:
        filled(e, ready(e))
        time.sleep(1)
    data = e.dir / "data"
    good = {f.relative_to(data): f.read_bytes() for f in data.rglob("*") if f.is_file()}
    print("    files:", ", ".join(sorted(map(str, good))))
    texts = [f for f in good if f.suffix == ".json"]
    failed = {}
    for i in range(400):
        f = d.choice(texts + [t for t in texts if "state" in t.name] * 2)
        bad = spoil(d, good[f].decode())
        for g, b in good.items():
            (data / g).write_bytes(b)
        (data / f).write_text(bad)
        for extra in set(p for p in data.rglob("*") if p.is_file()) - {data / g for g in good}:
            extra.unlink()
        try:
            e.start(8)
            c = Client(e, "look")
            c.on_event = lambda *_: None
            c.ask("INFO").json()
            for l in ("SESSION LIST", 'SESSION LOAD "one"', "PLAY 1-60", "PLAY 1-40", "GAMETYPE GET", "MEDIA LIST", "AUTOMATION LIST", "VENUE LIST", "PAIRED", "PLAYLOG VERIFY", "PLAYLOG GAMES", "MATCH INFO", "INFO"):
                c.ask(l)
            time.sleep(.1)
            c.ask("PING")
        except (Broken, OSError, ValueError) as x:
            time.sleep(.2)
            what = e.tail(700) if not e.alive() else str(x)
            key = f.name + ": " + (what.split("panicked at ")[-1][:160] if "panicked" in what else str(x)[:120])
            if key not in failed:
                failed[key] = i
                (RUNS / "faults").mkdir(exist_ok=True)
                (RUNS / "faults" / f"file-{len(failed)}-{f.name}").write_text(bad)
                print(f"    #{i} {f}: {key[:500]}")
        finally:
            e.stop(signal.SIGKILL)
    if failed:
        raise Broken("files", f"{len(failed)} kinds: {json.dumps(failed, ensure_ascii=False)[:3000]}")


@attack
def out_and_in():
    """What is taken for a lane can be saved as a game type and loaded again; a name that is no session's is 404, however long."""
    with Engine("a-out") as e:
        c, bad = ready(e), []
        for l in ("LANE SET 1-60 MIX 60001", "LANE SET 1-60 THEN 1-20 MIX 60001", "LOADBG 1-60 goals/b AUTO DELAY 9000000000", "LOADBG 1-60 goals/b LENGTH 99999"):
            before, r = c.ask("GAMETYPE GET x").body[0], c.ask(l)
            again = c.ask("GAMETYPE LOAD " + c.ask("GAMETYPE GET x").body[0])
            if r.ok and not again.ok:
                bad.append(f"{l}: {r.head}, then {again.head}")
            c.ask("GAMETYPE LOAD " + before)
        for l in ("LOAD", "DELETE"):
            r = c.ask(f"SESSION {l} {'x' * 300}")
            if r.code != 404:
                bad.append(f"SESSION {l} of 300 letters: {r.head}")
        if bad:
            raise Broken("out and in", "; ".join(bad))


@attack
def broken_game_types():
    """A game type or a venue's list with anything in it is loaded or refused with the reason, and the lanes can be read after."""
    d = random.Random(352)
    with Engine("a-gametype") as e:
        c = ready(e)
        filled(e, c)
        good, seen = c.ask("GAMETYPE GET x").body[0], {}
        mute = 0
        for i in range(3000):
            bad = spoil(d, good).replace("\n", " ").replace("\r", " ")
            if bad.count('"') % 2:
                continue  # an open quote: attacks.open_quote
            r = c.ask("GAMETYPE LOAD " + bad)
            if not r.ok and len(r.head.split(" ", 3)) < 4 and r.code != 400:
                mute += 1
                seen.setdefault(r.head, bad[:300])
            c.ask("INFO").json()
            c.ask("PLAY 1-60"), c.ask("PLAY 1-40")
            for l in ("1-60", "1-40", "1-20", "2-10"):
                c.ask(f"CLEAR {l}")
            again = c.ask("GAMETYPE GET x")
            if r.ok and not c.ask("GAMETYPE LOAD " + again.body[0]).ok:
                raise Broken("game type", f"loaded {bad[:800]}, and then what GET gives is refused: {c.ask('GAMETYPE LOAD ' + again.body[0]).head}")
        if mute:
            raise Broken("no reason", f"{mute} refusals without a reason: {seen}")


SCRIPTS = {
    "loop": "while true do end", "recursion": "local function f() return 1 + f() end f()", "memory": "local t = {} while true do t[#t+1] = ('x'):rep(1000) end",
    "string": "local s = ('x'):rep(1e9)", "format": "local s = ('%99999d'):format(1)", "error": "error({})", "nil": "local x = nil; x.y = 1", "sort": "table.sort({3,1,2,5,4,8,7}, function() return true end)",
    "flood": "for i = 1, 100000 do ovdj.send('PLAY 1-20') end", "timers": "for i = 1, 100000 do ovdj.after(0, function() end) end",
    "forever": "local function f() ovdj.after(0, f) end f()", "echo": "ovdj.log(('x'):rep(3e6))", "concat": "local t = {} for i = 1, 100 do t[i] = ('x'):rep(30000) end return table.concat(t)",
    "newline": "ovdj.send('PING a\\r\\nSESSION NEW')", "session": "ovdj.send('SESSION NEW')", "huge": "ovdj.send(('x'):rep(3e6))", "on": "for i = 1, 100000 do ovdj.on('song_start', function() end) end",
    "coroutine": "if coroutine then local c = coroutine.wrap(function() while true do end end) c() end", "close": "local t <close> = nil; goto x; ::x::", "state": "for i = 1, 100000 do ovdj.state() end",
}


@attack
def wicked_scripts():
    """Scripts that loop, fail, flood and answer themselves: they are off with the reason, the music plays on and the desk is answered."""
    e = Engine("a-scripts")
    for n, body in SCRIPTS.items():
        (e.dir / "scripts" / f"{n}.lua").write_text(f"return {{ name = '{n}', params = {{}}, run = function(p) ovdj.on('pressed', function(ev) {body} end) end }}")
        (e.dir / "scripts" / f"{n}-now.lua").write_text(f"return {{ name = '{n}', params = {{}}, run = function(p) {body} end }}")
    (e.dir / "scripts" / "own.lua").write_text("return { name='own', params={}, run=function(p) ovdj.on('song_start', function(ev) ovdj.play('1-30') ovdj.play('1-40') end) ovdj.on('song_end', function() ovdj.play('1-30') end) end }")
    for n, t in {"empty": "", "binary": "\x1bLua\x53\x00", "deep": "return " + "{" * 50000, "top": "while true do end", "text": "return 'x'", "params": "return {name=1,params={a={type='lane',of=5,min={}}},run=1}"}.items():
        (e.dir / "scripts" / f"{n}.lua").write_text(t)
    failed = []
    with e:
        c = ready(e)
        c.ask("LANE SET 1-60 LOOP ON"), c.ask("LOADBG 1-30 sfx/horn"), c.ask("LOADBG 1-40 sfx/horn"), c.ask("LANE SET 1-30 LOOP ON"), c.ask("LANE SET 1-40 LOOP ON")
        got = c.ask("AUTOMATION SCRIPTS")
        print(f"    {len(got.body)} scripts read")
        for n in [x for k in SCRIPTS for x in (k, k + "-now")] + ["own"]:
            c.ask("PLAY 1-20")
            r = c.ask(f'AUTOMATION ADD "{n}" ON', timeout=30)
            if not r.ok:
                failed.append(f"{n}: ADD: {r.head}")
                continue
            i, before = r.json()["id"], e.rss()
            press = max(c.ask(l, timeout=30).took for l in ("PLAY 1-60", "PING", "STOP 1-60 MIX 0", "PING"))
            time.sleep(.6)
            slow = max(r.took, press, *(c.ask("PING", timeout=30).took for _ in range(5)))
            is_ = next(json.loads(x) for x in c.ask("AUTOMATION LIST").body if json.loads(x)["id"] == i)
            plays = lanes(c.ask("INFO").json())["1-20"]["foreground"]
            print(f"    {n:16} {'on ' if is_['on'] else 'off'} slowest {slow * 1000:5.0f} ms  +{e.rss() - before:.0f} MB  {str(is_['error'])[:110]}")
            if slow > .5:
                failed.append(f"{n}: the desk waits {slow * 1000:.0f} ms")
            if e.rss() > before + 60:
                failed.append(f"{n}: {e.rss() - before:.0f} MB more")
            if not plays:
                failed.append(f"{n}: the break music stopped")
            c.ask(f"AUTOMATION REMOVE {i}")
    if failed:
        raise Broken("scripts", "; ".join(failed))


@attack
def secrets():
    """A token and a wrong PIN are in no log, no event and no list."""
    with Engine("a-secret") as e:
        a, told = Client(e, "bench"), []
        a.on_event = lambda n, b, _: told.append(json.dumps(b))
        a.ask("SUBSCRIBE STATE TIME MATCH")
        pin = a.ask("PAIR").json()["pin"]
        r = Client(e).ask(f"PAIR {pin} tablet")
        token = r.json()["token"]
        x = Client(e)
        x.ask(f"HELLO 0.1 tablet TOKEN {token}"), x.ask(f"HELLO 0.1 other TOKEN {token}x"), x.ask(f"XHELLO 0.1 tablet TOKEN {token}")
        lists = "".join(str(a.ask(l).body) for l in ("INFO", "PAIRED", "PLAYLOG", "AUTOMATION LOG"))
        for where, text in ("the log", e.log.read_text()), ("an event", "".join(told)), ("a list", lists):
            if token in text or token[:16] in text:
                raise Broken("secret", f"the token is in {where}")
        mode = [oct(f.stat().st_mode & 0o777) for f in (e.dir / "data").glob("ovcp-screens.json")]
        if mode != ["0o600"]:
            raise Broken("secret", f"ovcp-screens.json has mode {mode}")


@attack
def web_port():
    """The WebSocket's port with what is no WebSocket, and frames that are no text."""
    with Engine("a-web") as e:
        c = ready(e)
        for b in (b"\x00" * 1000, b"GET /ovcp HTTP/1.1\r\n\r\n", b"GET /" + b"a" * 200000 + b" HTTP/1.1\r\n\r\n", b"POST /ovcp HTTP/1.1\r\nHost: x\r\nContent-Length: 99999999999\r\n\r\n",
                  b"GET /../../etc/passwd HTTP/1.1\r\nHost: x\r\n\r\n", b"GET /spotify/player HTTP/1.1\r\nHost: evil.example\r\nOrigin: http://evil.example\r\n\r\n"):
            s = socket.create_connection(("127.0.0.1", e.ws))
            s.settimeout(1)
            try:
                s.sendall(b)
                got = s.recv(3000)
                if b"root:" in got:
                    raise Broken("files", "the web port gives files outside its folder")
            except OSError:
                pass
            s.close()
        for op, data in ((2, b"\xff\x00"), (1, b"\xff\xff"), (1, b""), (0, b"x"), (9, b"p" * 126), (3, b"x"), (1, b"PING " + b"x" * (20 << 20))):
            w = Client(e, "w", web=True)
            try:
                w.frame(data, op)
                w.ask("PING", 5)
            except (Broken, OSError) as x:
                print(f"    frame {op} of {len(data)}: {str(x)[:120]}")
            w.close(True)
            quick(c, f"frame {op}")
        if not e.alive():
            raise Broken("crash", e.tail())


def apart(name):
    """Runs an attack in a network of its own, where 10.9.9.1 is another computer to the engine. Nothing of it is on the real network."""
    if os.environ.get("OVDJ_APART"):
        return True
    r = subprocess.run(["unshare", "-Urn", "sh", "-c", 'ip link set lo up && ip link add d0 type dummy && ip addr add 10.9.9.1/24 dev d0 && ip link set d0 up && exec "$@"', "sh",
                        sys.executable, __file__, name], env={**os.environ, "OVDJ_APART": "1"}, capture_output=True, text=True)
    if r.returncode:
        raise Broken("apart", (r.stdout + r.stderr)[-3400:])
    print("\n".join(l for l in r.stdout.splitlines() if l.startswith("    ")), flush=True)
    return False


OUT = "10.9.9.1"


@attack
def silent_web():
    """Four addresses take every place on the web port and on MCP's with half a request, and send no more (#864, #865). The places come free by themselves."""
    if not apart("silent_web"):
        return
    from engine import free_port
    for n in range(2, 7):
        subprocess.run(["ip", "addr", "add", f"10.9.9.{n}/24", "dev", "d0"], check=True)
    mcp = free_port()
    with Engine("a-silent", f'[mcp]\nenabled = true\naddress = "0.0.0.0"\nport = {mcp}\n', listen="0.0.0.0") as e:
        c = ready(e)

        def half(n, port):
            s = socket.create_connection((OUT, port), 5, (f"10.9.9.{n}", 0))
            s.sendall(b"GET / HTTP/1.1\r\n")
            return s

        def another():
            """Whether one more device is answered."""
            try:
                s = half(6, e.ws)
                s.sendall(f"Host: {OUT}\r\n\r\n".encode())
                s.settimeout(3)
                return s.recv(100).startswith(b"HTTP/1.1")
            except OSError:
                return False

        files = lambda: len(os.listdir(f"/proc/{e.proc.pid}/fd"))
        before = files()
        held = [half(n, port) for n in range(2, 6) for port in [e.ws] * 32 + [mcp] * 32]
        # and far more on MCP's than there is room for
        more = [half(6, mcp) for _ in range(900)]
        time.sleep(1)
        print(f"    {len(held) + len(more)} connections, {files() - before} files open; another device: {'answered' if another() else 'no room'}", flush=True)
        if files() - before > 300:
            raise Broken("files", f"{files() - before} files open for other computers")
        for _ in range(9):
            quick(c, "with every place taken")
            time.sleep(2)
        if not another():
            raise Broken("places", "the places of silent connections do not come free")
        print(f"    after 18 s: {files() - before} files open, another device is answered", flush=True)
        quick(c, "after it")


@attack
def outsider():
    """A computer on the arena's network: not paired, read only, or paired and no admin. It gets and changes no more than it may."""
    if not apart("outsider"):
        return
    e = Engine("a-outsider", '[pfl]\noutputs = [{ network = "desks" }]\n', args=["--web", str(RUNS / "a-outsider/media"), "--sound"], listen="0.0.0.0")
    (e.dir / "media/index.html").write_text("<p>here")
    with e:
        c, d, bad = ready(e), random.Random(5), []
        c.ask("AUTOMATION ADD one-minute ON PARAMS {}"), c.ask("SESSION SAVE mine"), c.ask("MATCH SET PERIOD 1 CLOCK 5:00"), c.ask("POINTS goals/a IN 100 OUT 1500")
        # a song that came with a venue's plan is to be checked (#179)
        c.ask('VENUE IMPORT {"format":"ovdj-songs","version":1,"venue":"V","made":1,"songs":[{"clip":"goals/b","title":"B","length":4000,"mark":"m"}]}')

        def is_():
            i = c.ask("INFO").json()
            for k in ("seq", "rev", "time", "now"):
                i.pop(k, None)
            more = [c.ask(l).body for l in ("AUTOMATION LIST", "SESSION LIST", "VENUE LIST", "SESSION INFO", "TRANSITION", "MATCH INFO")]
            paired = [{k: v for k, v in json.loads(p).items() if k not in ("last_seen", "connected")} for p in c.ask("PAIRED").body]
            return {**i, "more": more, "paired": paired, "files": sorted(str(f) for f in (e.dir / "data/sessions").rglob("*"))}

        def lines():
            hand = ["PLAY 1-20", "STOP", "CLEAR 1-20", "POINTS goals/a CHECKED", "POINTS goals/a IN 5", "MIXER 1 VOLUME 0.1", "MIXER MASTER VOLUME 0", "MIXER 1 MUTE ON", "MIXER 1 TEST", "MIXER 1 OUTPUT 1 TEST",
                    "MIXER 1-20 PFL ON", "MIXER PFL BLEND 1", "TRANSITION ARM BEAT", "SESSION SAVE", "SESSION NEW", "SESSION RESTART", "SESSION DELETE mine", "SESSION PRIVATE ON", "PLAYLOG", "ADMIN x ON", "PAIR", "PAIRED",
                    "UNPAIR other", "LANE SHUFFLE 1-20", "SHUFFLE 1-20", "MATCH READ x", "MATCH GAMETIME OVR", "MATCH OVR ON", "MATCH FORMAT", "MATCH FORMAT USE Handball", "MATCH GAMES", "AUTOMATION RUN 1", "AUTOMATION SET 1 OFF",
                    "AUTOMATION LOG", "AUTOMATION SCRIPT alert", "STREAMING SPOTIFY LOGIN", "STREAMING SPOTIFY LOGOUT", "STREAMING LINK https://open.spotify.com/track/1uLU6hMCjMI75M1A2tKUQC", "NETWORK", "NETWORK SCAN",
                    'NETWORK JOIN "x" "y"', "OUTPUTLEVEL MIC", "PLAY PFL goals/a", "CLEAR PFL", "GAMETYPE LOAD {}", "VENUE USE V", "VENUE REMOVE V", "LEVELS goals/a NONE", "GAIN goals/a 3", "play 1-20", " PLAY 1-20", "UPDATE", "RESTART"]
            return hand + [at_once(d.choice([plays, changes, files, fuzz.evening])(d)) for _ in range(3000)]

        def tries(who, s, may):
            was, took = is_(), {}
            for l in lines():
                l = l.replace("\n", " ").replace("\r", " ")
                if l.split(" ")[0].upper() in ("HELLO", "PAIR", "BYE", "BEGIN") and l != "PAIR" or len(l) > 9000:
                    continue
                r = s.ask(l)
                if r.head[:1] == "2" and l.split(" ")[0].upper() not in ("PING", "VERSION", "MESSAGES"):
                    word = " ".join(l.split(" ")[:2] if l.split(" ")[0] in ("SESSION", "AUTOMATION", "MATCH", "STREAMING", "PLAYLOG") else l.split(" ")[:1])
                    if not may:
                        bad.append(f"{who} got {r.head} for {l[:200]}")
                    took[word] = took.get(word, 0) + 1
                    if x := differ(was, now := is_()):
                        bad.append(f"{who} changed something with {l[:200]}: {x[:300]}")
                        was = now
            print(f"    {who}: answered {took}", flush=True)

        pin = lambda: c.ask("PAIR").json()["pin"]
        s = Client(e, "board", host=OUT)
        tries("one that is not paired", s, False)
        got = []
        s.on_event = lambda *x: got.append(x)
        s.raw(b"SUBSCRIBE\r\nREQ a SUBSCRIBE STATE\r\n"), c.ask("MATCH SET HOME 3"), s.read(.5)
        if got:
            bad.append(f"one that is not paired is told {got[0]}")
        for l in ("PLAY 1-20\r\n", "PING\r\nPLAY 1-20\r\n", "REQ 1 REQ 2 PLAY 1-20\r\n"):
            s.raw(l.encode())
        s.read(.3)
        if lanes(c.ask("INFO").json())["1-20"].get("foreground"):
            bad.append("one that is not paired played a song")
        r = Client(e, host=OUT)
        ro = r.ask(f"PAIR {pin()} board READONLY").json()["token"]
        tries("a read-only one", r, True)
        # the first one that may do more than look is an Admin (#924); this one is a DJ
        Client(e, host=OUT).ask(f"PAIR {pin()} first")
        p = Client(e, host=OUT)
        dj_pin = c.ask("PAIR ROLE DJ").json()["pin"]
        full = p.ask(f"PAIR {dj_pin} tablet").json()["token"]
        for l in ("PLAYLOG", "PLAYLOG GAMES", "PLAYLOG EXPORT AS CSV", "playlog verify", "SESSION PRIVATE ON", "SESSION PRIVATE OFF", "ADMIN tablet ON", "ADMIN board ON"):
            if p.ask(l).ok:
                bad.append(f"a paired one that is no admin may {l}")

        # another's token, a token's part, a name with a token's screen
        for l in (f"HELLO 0.1 board TOKEN {full}", f"HELLO 0.1 tablet TOKEN {full[:-1]}", f"HELLO 0.1 tablet TOKEN {full.upper() if full != full.upper() else full.lower()}", "HELLO 0.1 tablet TOKEN \"\"", "HELLO 0.1 tablet"):
            x = Client(e, host=OUT)
            x.ask(l)
            if x.ask("INFO").ok:
                bad.append(f"let in with {l.replace(full, '<token>').replace(full[:-1], '<part>')}")
        if not p.ask("INFO").ok:
            bad.append("the paired one was put out by one that said its name")

        # what the web port gives
        for path in ("/../data/ovcp-screens.json", "/%2e%2e/data/ovcp-screens.json", "/..%2fdata/ovcp-screens.json", "/%2e%2e%2fdata%2fovcp-screens.json", "//etc/passwd", "/%5c..%5cdata%5covcp-screens.json", "/./../default.toml", "/goals/../../default.toml"):
            q = socket.create_connection((OUT, e.ws), 5)
            q.sendall(f"GET {path} HTTP/1.1\r\nHost: {OUT}:{e.ws}\r\nConnection: close\r\n\r\n".encode())
            text = b""
            while got := q.recv(1 << 16):
                text += got
            if b"token" in text or b"root:" in text or b"[[channel]]" in text:
                bad.append(f"the web port gives {path}: {text[:200]}")
        for path in ("/ovcp", "/rcp", "/sound"):
            for origin, host in (("http://evil.example", f"{OUT}:{e.ws}"), (f"http://evil.example:{e.ws}", f"evil.example:{e.ws}"), ("null", f"{OUT}:{e.ws}"), (f"http://{OUT}.evil.example", f"{OUT}:{e.ws}"), (f"http://localhost.evil.example:{e.ws}", f"localhost.evil.example:{e.ws}")):
                q = socket.create_connection(("127.0.0.1", e.ws), 5)  # as a page in this computer's own browser would
                q.sendall(f"GET {path} HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n".encode())
                if b" 101 " in q.recv(4096).split(b"\r\n")[0]:
                    bad.append(f"{path} is open to the web page {origin} as {host}")

        # sound
        def sound(first):
            w = Client(e, web=True, host=OUT, path="/sound")
            w.frame(json.dumps(first).encode())
            try:
                w.read(2), w.read(.3)
            except Closed:
                pass
            return w
        for first in ({}, {"token": ""}, {"token": ro}, {"token": full[:-1]}, {"token": None, "voice": True, "name": "tablet"}, {"token": ro, "voice": True}, [], "x", {"token": [full]}):
            if b'"ok":true' in (w := sound(first)).buf:
                bad.append(f"/sound lets in {str(first).replace(full, '<token>').replace(ro, '<read-only token>')}")
        w = sound({"token": full})
        if b'"ok":true' not in w.buf:
            bad.append(f"/sound keeps a paired desk out: {w.buf[:200]}")

        # forgotten: out at once, everywhere
        c.ask("UNPAIR tablet")
        try:
            if p.ask("INFO").ok:
                bad.append("a forgotten screen still gets the state")
        except Closed:
            pass
        x = Client(e, host=OUT)
        if x.ask(f"HELLO 0.1 tablet TOKEN {full}").ok or x.ask("INFO").ok:
            bad.append("a forgotten token lets in")
        end, gone = time.time() + 4, False
        while time.time() < end and not gone:
            try:
                w.frame(b"\x02\0\0\0\0", 2), w.read(.2)
            except (Closed, OSError):
                gone = True
        if not gone:
            bad.append("a forgotten desk still listens 4 s later")

        # the PIN: guessed by many at once, five are heard
        right = pin()
        wrong = [f"{n:06}" for n in range(1000) if f"{n:06}" != right][:120]
        them = [Client(e, host=OUT) for _ in range(40)]
        heads = []

        def guess(i):
            for g in wrong[i::len(them)]:
                heads.append(them[i].ask(f"PAIR {g} x{i}").head)
        ts = [threading.Thread(target=guess, args=(i,)) for i in range(len(them))]
        [t.start() for t in ts], [t.join() for t in ts]
        heard = sum(h.startswith("403") for h in heads)
        if heard > 5 or them[0].ask(f"PAIR {right} thief").ok:
            bad.append(f"{heard} of {len(heads)} wrong PINs were heard, and the right one after them {'was' if heard <= 5 else 'may be'} taken")
        print(f"    {heard} of {len(heads)} guesses were heard", flush=True)
        quick(c, "after all of it")
        if not e.alive():
            bad.append(f"the engine is gone: {e.tail()}")
        if bad:
            raise Broken("outsider", f"{len(bad)}:\n" + "\n".join(dict.fromkeys(bad)))


@attack
def voice():
    """The sound socket with what is no sound, and microphones that vanish, fall silent or come two at a time: the music always comes back."""
    with Silence() as out, Engine("a-voice", '[pfl]\noutputs = [{ network = "desks" }]\n', output=out) as e:
        c, d, bad = ready(e), random.Random(7), []
        heard = []
        c.on_event = lambda n, b, _: n == "TALK" and heard.append(b.get("screen"))
        c.ask("SUBSCRIBE STATE"), c.ask("LANE SET 1-20 LOOP ON"), c.ask("PLAY 1-20 break/a")

        def desk(first):
            w = Client(e, web=True, path="/sound")
            w.frame(first if isinstance(first, bytes) else json.dumps(first).encode())
            return w

        def says(w, what):
            w.frame(json.dumps(what).encode())

        def packet(n, opus, kind=3):
            return bytes([kind]) + (n % (1 << 32)).to_bytes(4, "little") + opus
        quiet = b"\xf0\xff\xfe"  # 10 ms of nothing, one side
        talks = lambda: c.ask("INFO").json().get("talking")
        duck = lambda: c.ask("INFO").json()["channels"]["1"].get("duck")

        def back(what, most=2.5):
            """Nobody talks, and the music is as loud as before."""
            end = time.time() + most
            while time.time() < end:
                if not talks() and duck() in (None, 1, 1.0):
                    return
                time.sleep(.1)
            bad.append(f"{what}: {most} s later talking is {talks()} and the music is at {duck()}")

        def speak(w, name, how=0.2, n=0, packets=5):
            says(w, {"talk": True, "duck": how})
            for i in range(packets):
                w.frame(packet(n + i, quiet), 2)
                time.sleep(.01)
            if not (t := talks()) or t["screen"] != name:
                bad.append(f"{name} asked to talk, and talking is {t}")

        def told(w, most=.6):
            """All that has come to it."""
            end = time.time() + most
            while time.time() < end:
                w.read(.1)
            return w.buf

        # a voice, and each way it may end
        for way in ("said", "gone", "rude", "silent"):
            w = desk({"voice": True, "name": "mic"})
            speak(w, "mic")
            if way == "said":
                if duck() not in (.2, 0.2):
                    time.sleep(.4)
                if not (x := duck()) or x > .5:
                    bad.append(f"the music is at {x} while somebody talks")
                says(w, {"talk": False})
            elif way != "silent":
                w.close(way == "rude")
            back(f"a microphone that is {way}")

        # two at once, by other names and by the same
        a, b = desk({"voice": True, "name": "one"}), desk({"voice": True, "name": "two"})
        speak(a, "one", packets=2), says(b, {"talk": True}), a.frame(packet(2, quiet), 2)
        keep = threading.Event()  # the first one goes on meanwhile, or it is silent and out
        go = lambda x, n: [(x.frame(packet(n + i, quiet), 2), time.sleep(.02)) for i in range(2000) if not keep.is_set()]
        t = threading.Thread(target=go, args=(a, 3))
        t.start()
        if b'"by":"one"' not in told(b):
            bad.append(f"a second one is told {b.buf[-100:]} while the first talks")
        b.close(True)
        if (talks() or {}).get("screen") != "one":
            bad.append("the second one's end ended the first one's talk")
        keep.set(), t.join(), a.close(), back("two names")
        a, b = desk({"voice": True, "name": "same"}), desk({"voice": True, "name": "same"})
        speak(a, "same", packets=2), says(b, {"talk": True}), b.read(.1)
        b.close(True)
        for i in range(20):
            a.frame(packet(10 + i, quiet), 2)
            time.sleep(.02)
        if not talks():
            bad.append("two connections of one name: the end of the second ended the first one's talk, which goes on")
        a.close(), back("one name twice")

        # what is no voice
        w = desk({"voice": True, "name": "mic"})
        for what in ({"talk": True, "duck": -5}, {"talk": True, "duck": 1e300}, {"talk": True, "duck": "x"}, {"talk": True, "channel": 99}, {"talk": True, "channel": -1}, {"talk": True, "channel": 1 << 40},
                     {"talk": True, "channel": 0}, {"talk": "yes"}, {"talk": None}, [], 5):
            says(w, what)
            for _ in range(3):
                w.frame(packet(d.randrange(1 << 32), d.randbytes(d.randrange(60))), 2)
            t, x = talks(), duck()
            if x is not None and not 0 <= x <= 1:
                bad.append(f"{what} made the duck {x}")
            says(w, {"talk": False})
        says(w, {"talk": True})
        for i in range(3000):  # sizes, kinds and numbers of all sorts
            w.frame(packet(d.choice([i, i + 2, d.randrange(1 << 32), (1 << 32) - 1]), d.choice([d.randbytes(d.randrange(400)), quiet, b"", bytes([d.randrange(256)]) * d.randrange(1, 1300)]), d.choice([3, 3, 3, 1, 2, 4, 0, 255])), 2)
            if i % 50 == 0:
                while w.read(0):
                    pass
        for op, data in ((2, b""), (2, b"\x03"), (2, b"\x03\0\0\0"), (1, b"\xff"), (1, b"[" * 15000)):
            try:
                w.frame(data, op), w.read(.1)
            except (Closed, OSError):
                w = desk({"voice": True, "name": "mic"})
        w.close(True), back("garbage")
        for first in (b"", b"{", b"[" * 15000, b"null", b"\xff\xfe", b"x" * 20000, b'{"voice":true,"name":"' + "å".encode() * 5000 + b'"}', b'{"voice":true,"name":"a\\u0000\\n\\u202eb"}', b'{"voice":true,"name":7}'):
            w = desk(first)
            try:
                says(w, {"talk": True}), w.read(.1)
            except (Closed, OSError):
                pass
            w.close(True), back(f"a first message {first[:20]}")

        # a press and a release as fast as a finger may, and one hundred desks
        w = desk({"voice": True, "name": "mic"})
        for i in range(200):
            says(w, {"talk": bool(i % 2)})
        says(w, {"talk": False}), back("two hundred presses"), w.close()
        many = [desk({"voice": bool(i % 2), "name": f"m{i}"}) for i in range(100)]
        for m in many:
            m.frame(b'{"talk":true}')
        quick(c, "a hundred microphones")
        [m.close(True) for m in many]
        back("a hundred microphones")

        # listeners that never answer, or say that they have what was never sent
        c.ask("PLAY PFL break/b")
        ears = [desk({}) for _ in range(10)]
        for n in (0, 1 << 31, (1 << 32) - 1, 5):
            for x in ears[:5]:
                x.frame(packet(n, b"", 2), 2)
        quick(c, "listeners that never answer")
        [x.close(i % 2) for i, x in enumerate(ears)]

        # it is stopped, and starts again, while somebody talks
        w = desk({"voice": True, "name": "mic"})
        speak(w, "mic")
        e.stop(signal.SIGKILL), e.start()
        c = Client(e, "bench")
        c.on_event = lambda *_: None
        back("killed while somebody talked")
        if not e.alive() or "panicked" in e.log.read_text():
            bad.append(f"the engine: {e.tail()}")
        if bad:
            raise Broken("voice", f"{len(bad)}:\n" + "\n".join(dict.fromkeys(bad)))


@attack
def updater():
    """The kit's own updater (#490) against a real engine: it waits for the song, a power cut does not leave it stuck, and what is not signed does no harm."""
    kit, bad = pathlib.Path(__file__).resolve().parents[2] / "packaging/kit/image", []
    w = RUNS / "a-updater-kit"
    shutil.rmtree(w, ignore_errors=True)
    for x in ("keys", "bin", "oci/blobs"):
        (w / x).mkdir(parents=True)
    ssl = lambda *x: subprocess.run(["openssl", *map(str, x)], check=True, capture_output=True)
    ssl("genpkey", "-algorithm", "ed25519", "-out", w / "key"), ssl("pkey", "-in", w / "key", "-pubout", "-out", w / "keys/release.pem")
    (w / "oci/index.json").write_text("{}"), (w / "version").write_text("1.0\n"), (w / "sock").write_text("")
    for x in ("bootc", "systemctl"):  # they only write down that they were called
        (w / "bin" / x).write_text(f'#!/bin/sh\necho "{x} $*" >> "{w}/log"\n'), (w / "bin" / x).chmod(0o755)
    subprocess.run([sys.executable, kit / "make-update.py", "--channel", "release", "--key", w / "key", "--version", "1.1", "--arch", os.uname().machine, w / "oci", w / "u.ovdj-update"], check=True)
    os.environ |= {"OVDJ_KIT_SOCKET": str(w / "sock"), "OVDJ_UPDATE_STATE": str(w / "told")}
    done = lambda: (w / "log").read_text().split("\n")[:-1] if (w / "log").exists() else []
    try:
        with Engine("a-updater") as e:
            env = os.environ | {"OVDJ_UPDATE_DIR": str(w / "var"), "OVDJ_UPDATE_KEYS": str(w / "keys"), "OVDJ_KIT_VERSION": str(w / "version"), "OVDJ_KIT_PORT": str(e.tcp), "OVDJ_UPDATE_STEP": "0.2",
                                "PATH": f"{w}/bin:{os.environ['PATH']}"}
            cmd = lambda *x: [sys.executable, str(kit / "files/usr/libexec/ovdj/ovdj-update"), *map(str, x)]
            do = lambda *x, **k: subprocess.run(cmd(*x), env=env, capture_output=True, text=True, **k)
            c = ready(e)

            def until(what, most):
                end = time.time() + most
                while time.time() < end and not what():
                    c.ask("PING"), time.sleep(.3)
                return what()

            # the power goes while it waits for the song
            c.ask("LANE SET 1-20 LOOP ON"), c.ask("PLAY 1-20 break/a")
            if (r := do("take", w / "u.ovdj-update")).returncode:
                raise Broken("setup", f"a signed update is not taken: {r.stderr}")
            p = subprocess.Popen(cmd("install"), env=env, stderr=subprocess.DEVNULL)
            until(lambda: json.loads((w / "var/state.json").read_text())["state"] == "waiting", 10)
            p.kill(), p.wait(), do("state"), time.sleep(3)
            if not (r := c.ask("UPDATE INSTALL")).head.startswith(("2", "503")):  # 503: the kit's socket is a stand-in
                bad.append(f"after a power cut while it waits: UPDATE INSTALL gets {r.head}, and UPDATE says {c.ask('UPDATE').body}")

            # it waits for as long as the song plays, and goes on when that ends
            do("take", w / "u.ovdj-update")
            p = subprocess.Popen(cmd("install"), env=env, stderr=subprocess.DEVNULL)
            if until(done, 75):
                bad.append(f"while a song played, and UPDATE said {c.ask('UPDATE').body}, it did {done()}")
            else:
                c.ask("CLEAR 1-20")
                if not until(lambda: len(done()) > 1, 30):
                    bad.append(f"30 s after the song it has done {done()}")
            p.kill(), p.wait()

            # not signed: a pipe, and a head that says it is 3 GB
            os.mkfifo(w / "p.ovdj-update")
            head = tarfile.TarInfo("x")
            head.type, head.size = tarfile.XHDTYPE, 3 << 30
            with open(w / "big.ovdj-update", "wb") as f:
                f.write(head.tobuf(tarfile.USTAR_FORMAT)), f.truncate((3 << 30) + 512)
            for f in ("p", "big"):
                try:
                    r = do("take", w / f"{f}.ovdj-update", timeout=20, preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_AS, (1 << 30, 1 << 30)))
                    if "ovdj-update: no: " not in r.stderr:
                        bad.append(f"{f}.ovdj-update is not refused: {r.stderr[-200:]}")
                except subprocess.TimeoutExpired:
                    bad.append(f"{f}.ovdj-update: it hangs")
    finally:
        os.environ.pop("OVDJ_KIT_SOCKET"), os.environ.pop("OVDJ_UPDATE_STATE")
        shutil.rmtree(w, ignore_errors=True)
    if bad:
        raise Broken("updater", f"{len(bad)}:\n" + "\n".join(bad))


class KitHere:
    """A kit for a real engine, in a folder of its own: `ovdj-kit` and `ovdj-update` as they are, and stand-ins for what would change this computer."""

    def __init__(self, name, size):
        kit, w = pathlib.Path(__file__).resolve().parents[2] / "packaging/kit", RUNS / name
        self.kit, self.w = kit, w
        self.update = kit / "image/files/usr/libexec/ovdj/ovdj-update"
        shutil.rmtree(w, ignore_errors=True)
        for x in ("keys", "bin", "oci/blobs", "release", "root/run", "root/etc/NetworkManager/system-connections"):
            (w / x).mkdir(parents=True)
        systemctl = '''#!/bin/sh
echo "$*" >>"$KIT_AT/log"
case "$*" in
    *start*update-install*) "$OVDJ_UPDATE" install >/dev/null 2>&1 </dev/null & echo $! >"$KIT_AT/pid" ;;
    stop*) kill "$(cat "$KIT_AT/pid")" 2>/dev/null; sleep .3; "$OVDJ_UPDATE" state >/dev/null ;;
esac
'''
        for x, text in (("systemctl", systemctl), ("bootc", "#!/bin/sh\n"), ("nmcli", "#!/bin/sh\n")):
            (w / "bin" / x).write_text(text), (w / "bin" / x).chmod(0o755)
        (w / "root/etc/NetworkManager/system-connections/ovdj-own.nmconnection").write_text("[wifi]\nssid=OV DJ\n\n[wifi-security]\npsk=abcdefgh23\n")
        ssl = lambda *x: subprocess.run(["openssl", *map(str, x)], check=True, capture_output=True)
        ssl("genpkey", "-algorithm", "ed25519", "-out", w / "right"), ssl("genpkey", "-algorithm", "ed25519", "-out", w / "wrong")
        ssl("pkey", "-in", w / "right", "-pubout", "-out", w / "keys/release.pem")
        (w / "version").write_text("1.0\n"), (w / "oci/index.json").write_text("{}"), (w / "oci/blobs/a").write_bytes(random.randbytes(size))
        os.environ |= {"OVDJ_KIT_SOCKET": str(w / "sock"), "OVDJ_UPDATE_STATE": str(w / "told")}
        self.env = os.environ | {"KIT_AT": str(w), "OVDJ_KIT_ROOT": str(w / "root"), "OVDJ_UPDATE": str(self.update), "OVDJ_UPDATE_DIR": str(w / "var"), "OVDJ_UPDATE_KEYS": str(w / "keys"),
                                 "OVDJ_KIT_VERSION": str(w / "version"), "OVDJ_UPDATE_STEP": "0.3", "PATH": f"{w}/bin:{os.environ['PATH']}"}
        subprocess.run([self.update, "state"], env=self.env, check=True, capture_output=True)
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.bind(str(w / "sock")), self.sock.listen(8)
        threading.Thread(target=self.answer, daemon=True).start()

    def answer(self):  # as systemd does it: one script for each question
        while True:
            try:
                q, _ = self.sock.accept()
            except OSError:
                return
            subprocess.Popen([str(self.kit / "ovdj-kit"), "answer"], stdin=q, stdout=q, stderr=subprocess.DEVNULL, env=self.env)
            q.close()

    def make(self, version, key="right"):
        out = self.w / "release" / f"ovdj-kit-{version}-{os.uname().machine}.ovdj-update"
        subprocess.run([sys.executable, self.kit / "image/make-update.py", "--channel", "release", "--key", self.w / key, "--version", version, "--arch", os.uname().machine, self.w / "oci", out], check=True)
        return out

    def state(self):
        return json.loads((self.w / "told").read_text())["state"]

    def until(self, what, most=15):
        end = time.time() + most
        while time.time() < end and not what():
            time.sleep(.1)
        return what()

    def done(self):
        return (self.w / "log").read_text().split("\n") if (self.w / "log").exists() else []

    def __enter__(self):
        return self

    def __exit__(self, *_):
        subprocess.run([self.w / "bin/systemctl", "stop"], env=self.env, capture_output=True)
        self.sock.close()
        os.environ.pop("OVDJ_KIT_SOCKET"), os.environ.pop("OVDJ_UPDATE_STATE")
        shutil.rmtree(self.w, ignore_errors=True)


@attack
def update_sent():
    """An update sent over the network (#490) that stops, comes twice, or whose engine dies: nothing is left half done, and it waits for the song."""
    bad = []

    def send(e, f, most=None):
        """All of it, and the answer; or only so many bytes, and the connection."""
        s = socket.create_connection(("127.0.0.1", e.ws), 30)
        s.sendall(f"POST /update HTTP/1.1\r\nHost: 127.0.0.1:{e.ws}\r\nContent-Length: {f.stat().st_size}\r\n\r\n".encode())
        with open(f, "rb") as h:
            s.sendall(h.read(most))
        return s if most else s.recv(65536).split(b"\r\n\r\n")[-1].decode()

    with KitHere("a-sent-kit", 12_000_000) as k, Engine("a-sent") as e:
        k.env["OVDJ_KIT_PORT"] = str(e.tcp)
        first, second, wrong = k.make("1.1"), k.make("1.2"), k.make("1.3", "wrong")
        c = ready(e)
        c.ask("LANE SET 1-20 LOOP ON"), c.ask("PLAY 1-20 break/a")

        def expect(what, is_, want):
            if want not in str(is_):
                bad.append(f"{what}: {is_}, not {want}")

        s = send(e, first, 5_000_000)
        expect("half of it is there", k.until(lambda: k.state() == "checking") and k.state(), "checking")
        expect("a second one meanwhile", send(e, second), "busy")
        s.close()
        expect("the screen is gone", k.until(lambda: k.state() == "none") or k.state(), "True")
        expect("another key", send(e, wrong), "signature")
        s = send(e, second, 5_000_000)
        k.until(lambda: k.state() == "checking"), e.stop(signal.SIGKILL), s.close()
        expect("the engine is killed on the way", k.until(lambda: k.state() == "none") or k.state(), "True")
        e.start()
        c = Client(e, "desk")
        c.on_event = lambda *_: None
        c.ask("PLAY 1-20 break/a")
        expect("a whole one", send(e, first), "true")
        expect("a song plays", k.until(lambda: k.state() == "waiting") or k.state(), "True"), time.sleep(3)
        expect("Not now", c.ask("UPDATE LATER").head, "202"), time.sleep(3)
        expect("after Not now", k.state(), "ready")
        expect("Install", c.ask("UPDATE INSTALL").head, "202"), time.sleep(3)
        if "reboot" in k.done():
            bad.append("it restarted while a song played")
        c.ask("CLEAR 1-20")
        expect("the song is over", k.until(lambda: "reboot" in k.done(), 20), "True")
    if bad:
        raise Broken("update sent", f"{len(bad)}:\n" + "\n".join(bad))


@attack
def update_refused():
    """A large update that the kit refuses at its head, sent by the real desktop over a slow link: the desktop says why (#554)."""
    import monkey
    if not os.path.exists(monkey.EXE):
        print("    not run: there is no desktop (OVDJ_DESKTOP)", flush=True)
        return
    with KitHere("a-refused-kit", 100_000_000) as k, Engine("a-refused") as e:
        k.env["OVDJ_KIT_PORT"] = str(e.tcp)
        f = k.make("1.1", "wrong")

        class Page(http.server.SimpleHTTPRequestHandler):  # a GitHub with one release
            def __init__(self, *a):
                super().__init__(*a, directory=str(f.parent))

            def log_message(self, *_):
                pass

        web = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
        threading.Thread(target=web.serve_forever, daemon=True).start()
        at = f"http://127.0.0.1:{web.server_port}"
        (f.parent / "latest").write_text(json.dumps({"tag_name": "v1.1", "html_url": at, "assets": [{"name": f.name, "size": f.stat().st_size, "browser_download_url": f"{at}/{f.name}"}]}))

        # the link: the desktop is told of another web port, where 10 MB a second go through; a connection the engine ends is ended as TCP does it
        slow = socket.create_server(("127.0.0.1", 0))
        line = socket.create_server(("127.0.0.1", 0))
        here = slow.getsockname()[1]

        def up(a, b, rate):
            sent, since = 0, time.time()
            try:
                while part := a.recv(16384):
                    b.sendall(part)
                    sent += len(part)
                    if rate:
                        time.sleep(max(0, sent / rate - (time.time() - since)))
            except OSError:
                a.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, struct.pack("ii", 1, 0))
            a.close()

        def down(a, b, rate):
            with contextlib.suppress(OSError):
                while part := b.recv(65536):
                    a.sendall(part if rate else part.replace(f'"port":{e.ws}'.encode(), f'"port":{here}'.encode()))

        def link(door, to, rate):
            while True:
                try:
                    a, _ = door.accept()
                except OSError:
                    return
                b = socket.create_connection(("127.0.0.1", to))
                for way in (up, down):
                    threading.Thread(target=way, args=(a, b, rate), daemon=True).start()

        for x in ((slow, e.ws, 10e6), (line, e.tcp, None)):
            threading.Thread(target=link, args=x, daemon=True).start()
        os.environ["OVDJ_RELEASES"] = f"{at}/latest"
        desk = monkey.Desk(types.SimpleNamespace(dir=e.dir, tcp=line.getsockname()[1]))
        try:
            desk.start()
            for x in ("ovcp-nav-settings", "setup-tab-server"):
                desk.do(op="click", name=x), time.sleep(1)
            title = lambda: str(desk.text("engine-update-title"))
            if not k.until(lambda: "engine-update-install" in desk.names("engine-update-")):
                raise Broken("setup", f"no update is offered: {title()}")
            bad = []
            for wait in 0, .5, 1, 1.5:  # the engine reads the kit's word every 2 s: just before that even a desktop that does not wait for it is right
                k.until(lambda: "engine-update-install" in desk.names("engine-update-")), time.sleep(wait)
                desk.do(op="click", name="engine-update-install"), time.sleep(1)
                k.until(lambda: not re.match("Fetching|Sending", title()), 40), time.sleep(4)
                if title() != "That is not an update from OV DJ":
                    bad.append(f"the kit says {(k.w / 'told').read_text()}, and the desktop: {title()} {desk.text('engine-update-text')}")
                if "engine-update-ok" in desk.names("engine-update-"):
                    desk.do(op="click", name="engine-update-ok"), time.sleep(.5)
            if bad:
                raise Broken("update refused", f"{len(bad)} of 4 times " + bad[0])
        finally:
            desk.stop(), web.shutdown(), slow.close(), line.close()
            os.environ.pop("OVDJ_RELEASES")


@attack
def kit_network():
    """The kit's network script (#147) asked by a real engine: any name and password come out in NetworkManager as they were typed, and a join that fails or is cut short leaves the kit's own network."""
    try:
        import gi
        gi.require_version("NM", "1.0")
        from gi.repository import NM, GLib
    except (ImportError, ValueError):
        print("    not run: NetworkManager's library for Python is not here", flush=True)
        return
    w, d, bad = RUNS / "a-kit-root", random.Random(11), []
    shutil.rmtree(w, ignore_errors=True)
    (w / "bin").mkdir(parents=True), (w / "root/run").mkdir(parents=True)
    # nothing of this computer's network is asked or changed: these stand in for the commands
    (w / "bin/nmcli").write_text(f'''#!/bin/sh
echo "$*" >> "{w}/log"
case "$*" in
    *"up OV DJ venue") [ ! -e "{w}/hangs" ] || exec /usr/bin/sleep 30; [ ! -e "{w}/fails" ] ;;
    *"show --active") [ ! -e "{w}/on-venue" ] || echo "OV DJ venue" ;;
    *"delete OV DJ venue") rm -f "{w}/root/etc/NetworkManager/system-connections/ovdj-venue.nmconnection" ;;
    *"wifi list --rescan yes") cat "{w}/air" ;;
esac
''')
    (w / "bin/sleep").write_text("#!/bin/sh\n")
    # it refuses the first passwords that are guessed (#668), which packaging/kit/test.sh tries: here each has to be written
    (w / "bin/cracklib-check").write_text("#!/bin/sh\nread -r word\necho \"$word: OK\"\n")
    for x in ("nmcli", "sleep", "cracklib-check"):
        (w / "bin" / x).chmod(0o755)
    nm = w / "root/etc/NetworkManager/system-connections"
    nm.mkdir(parents=True)
    own, venue = nm / "ovdj-own.nmconnection", nm / "ovdj-venue.nmconnection"
    kit = pathlib.Path(__file__).resolve().parents[2] / "packaging/kit/ovdj-kit"
    env = os.environ | {"OVDJ_KIT_ROOT": str(w / "root"), "PATH": f"{w}/bin:{os.environ['PATH']}"}
    ours = []

    def read(f):
        """The name and the password, as NetworkManager reads the file."""
        k = GLib.KeyFile()
        k.load_from_file(str(f), GLib.KeyFileFlags.NONE)
        c = NM.keyfile_read(k, str(nm), NM.KeyfileHandlerFlags.NONE, None, None)
        x = c.get_setting_wireless_security()
        return bytes(c.get_setting_wireless().get_ssid().get_data()), x and x.get_psk()

    sock = socket.socket(socket.AF_UNIX)
    sock.bind(str(w / "sock")), sock.listen(50)

    def serve():  # as systemd does it: one script for each question
        while True:
            try:
                q, _ = sock.accept()
            except OSError:
                return
            ours.append(subprocess.Popen([str(kit), "answer"], stdin=q, stdout=q, stderr=subprocess.DEVNULL, env=env, start_new_session=True))
            q.close()
    threading.Thread(target=serve, daemon=True).start()
    own.write_text("[connection]\nid=OV DJ kit\ntype=wifi\n\n[wifi]\nssid=OV DJ\nmode=ap\n\n[wifi-security]\nkey-mgmt=wpa-psk\npsk=abcdefgh23\n")
    os.environ["OVDJ_KIT_SOCKET"] = str(w / "sock")
    try:
        with Engine("a-kit") as e:
            c = ready(e)
            net = lambda: json.loads(c.ask("NETWORK").body[0])

            def free(most=10):
                """The last change is over."""
                end = time.time() + most
                while any(p.poll() is None for p in ours) and time.time() < end:
                    time.sleep(.01)
                ours[:] = [p for p in ours if p.poll() is None]

            signs = [" ", "  ", "\\", "\\s", "\\n", "\\\\", "#", "=", "[wifi]", "%", "%s", "$(id)", "`id`", "'", '"', "*", "~", "a", "Å", "é", "冰", "🏒", ",", ":", "|", "&", "-e", "-n", "0", "1", "!", "\u00a0", "\u202e", "<", "(", "own", "ok", "no "]
            names = ["1", "-", "-n", "-e a", " a", "  a", "a ", " ", "   ", "\\", "\\s", "\\sa", " \\s", "\\\\", "a\\", "#a", "=", "[a]", "0x41", "65", "true", '"a"', "'", "OV DJ venue", "no", "ok", "done", "å" * 16, "🏒" * 8, "a" * 32]
            words = ["        ", " aaaaaaaa", "aaaaaaaa ", "\\" * 8, "\\saaaaaaa", "#aaaaaaa", "=aaaaaaa", "$(reboot)", "`reboot`", '"' * 8, "'" * 8, "a" * 63, "-n -n -n", "%s%s%s%s", "0x12345678", ";;;;;;;;", "a;b;c;d;", "f" * 63]
            while len(names) < 160:
                n = "".join(d.choices(signs, k=d.randint(1, 8)))
                if 1 <= len(n.encode()) <= 32:
                    names.append(n)
            while len(words) < 160:
                words.append("".join(chr(d.randrange(32, 127)) for _ in range(d.randint(8, 63))))
            for i, (n, p) in enumerate(zip(names, words)):
                for what, f in (("JOIN", venue), ("OWN", own)):
                    r = c.ask(f"NETWORK {what} {quote(n)} {quote(p)}")
                    free()
                    if not r.ok:
                        bad.append(f"NETWORK {what} {n!r} {p!r}: {r.head}")
                        continue
                    try:
                        got = read(f)
                    except (GLib.Error, OSError, AttributeError) as x:
                        got = f"not to be read: {x}"
                    if got != (n.encode(), p):
                        bad.append(f"NETWORK {what} {n!r} {p!r}: NetworkManager has {got}")
                    says = net()["venue" if what == "JOIN" else "own"]
                    if says != n:
                        bad.append(f"NETWORK {what} {n!r}: the screens are told {says!r}")
            print(f"    {len(names)} names and passwords", flush=True)

            # a wrong password: its own network is back, and the reason is told
            name = net()["own"]
            (w / "fails").touch(), (w / "log").write_text("")
            c.ask('NETWORK JOIN "Arena" "wrongwrong"'), free(), time.sleep(.3)
            last = (w / "log").read_text()
            n = json.loads(c.ask("INFO").body[0])["network"]
            if venue.exists() or "up OV DJ kit" not in last or not n["error"] or n["own"] != name:
                bad.append(f"after a wrong password: {n}, and the file of the venue is {'there' if venue.exists() else 'gone'}")
            (w / "fails").unlink()

            # another change while one is on its way
            (w / "hangs").touch()
            c.ask('NETWORK JOIN "Slow" "slowslow1"')
            if (r := c.ask('NETWORK OWN "Other" "otherother"')).ok:
                bad.append(f"two changes at once: {r.head}")
            quick(c, "a change of network that takes long")
            for p in ours:
                p.poll() is None and os.killpg(p.pid, signal.SIGKILL)  # the power goes
            (w / "hangs").unlink(), free()
            if not c.ask("NETWORK OWN").ok:
                bad.append("after a change that was cut short the kit takes no other")
            free()
            if venue.exists():
                bad.append("NETWORK OWN leaves the venue's network there")

            # what is in the air: names that others chose
            odd = [NM.utils_ssid_to_utf8(x).encode() for x in (b"\xff\xfe\x00z", b"caf\xe9", b"a\n90:WPA2:Fake", b"a\rb", b"\x1b[31mred", b"\x00\x00")]  # as nmcli prints them
            air = [b"80:WPA2:A:B:C", *(b"70:WPA2:" + x for x in odd), b"99999999999:WPA2:Loud", b"-5:WPA2:Low", b"60:WPA2:ok", b"50:WPA2:no thanks", "40:WPA2:Å\u202e🏒".encode(), b"", b"::::", b"30:WPA2:" + b"x" * 5000, b"20:WPA2:<b>x</b>"]
            (w / "air").write_bytes(b"\n".join(air + [b"10:WPA2:n%d" % i for i in range(3000)] + [b"9:WPA2:Last"]) + b"\n")
            r = c.ask("NETWORK SCAN")
            got = [x["name"] for x in json.loads(r.body[0])] if r.ok else r.head
            for x in ("A:B:C", "ok", "no thanks", "Last"):
                if x not in got:
                    bad.append(f"a scan with odd names does not have {x!r}: {str(got)[:200]}")
            quick(c, "all of it")
            if "panicked" in e.log.read_text(errors="replace"):
                bad.append(e.tail())
    finally:
        os.environ.pop("OVDJ_KIT_SOCKET"), sock.close()
        shutil.rmtree(w, ignore_errors=True)
    if bad:
        raise Broken("kit network", f"{len(bad)}:\n" + "\n".join(bad))


@attack
def kit_first_start():
    """The kit's first start with a text file from any computer: it always gets a network that NetworkManager takes, says what it did not understand, and wipes the admin's password."""
    if not shutil.which("nmcli"):
        print("    not run: no nmcli here to read the kit's files", flush=True)
        return
    kit, bad = pathlib.Path(__file__).resolve().parents[2] / "packaging/kit", []
    src = (kit / "ovdj-kit").read_text()
    # its setup without the user, the songs and the server: as far as the network
    i, j = src.index("    id -u $WHO >/dev/null 2>&1 ||"), src.index("    # last: whoever does this over Wi-Fi")
    text = "country = SE\r\nname = Båset\r\npassword = hejhej123\r\nadmin = lösenord99\r\n"
    plain = "country = SE\nname = Arena\npassword = hejhej123\nadmin = hemligt99\n"
    files = {"UTF-8": (text.encode(), "Båset"), "UTF-8 with a mark": (text.encode("utf-8-sig"), "Båset"), "ANSI": (text.encode("cp1252"), "Båset"), "UTF-16": (text.encode("utf-16"), "Båset"),
             "ANSI, only the password": (text.replace("å", "a").encode("cp1252"), "Baset"), "capitals": (plain.title().replace("Hejhej", "hejhej").encode(), "Arena"), "no last end of line": (plain.strip().encode(), "Arena"),
             "a country's name": (plain.replace("SE", "Sverige").encode(), "Arena"), "a short password": (plain.replace("hejhej123", "hej").encode(), "Arena"), "a long name": (plain.replace("Arena", "å" * 17).encode(), None),
             "garbage": (random.Random(3).randbytes(4000), None), "empty": (b"", None)}
    for enc in ("utf-16-le", "utf-16-be"):  # without a mark
        files[enc] = (text.encode(enc), "Båset")
    files["old Mac line ends"] = (text.replace("\r\n", "\r").encode(), None)
    for line in ("admin: hemligt99", "ADMIN\t=\themligt99", "- admin = hemligt99", '"admin" = hemligt99', "adminpassword = hemligt99", "admin password = hemligt99", "\u00a0admin = hemligt99", "\u200badmin = hemligt99", "admin -> hemligt99",
                 "admin = hemligt99\nadmin = hemligt99", "admin = !#%&/()=?!", "admin = ________", "admin = ;;;;;;;;"):
        files[line] = (plain.replace("admin = hemligt99", line).encode(), "Arena")
    files["a network called admin"] = (plain.replace("Arena", "Admin Arena").encode(), "Admin Arena")
    for what, (data, name) in files.items():
        w = RUNS / "a-first"
        shutil.rmtree(w, ignore_errors=True)
        for x in ("bin", "card", "root/run"):
            (w / x).mkdir(parents=True)
        own = w / "root/etc/NetworkManager/system-connections/ovdj-own.nmconnection"
        (w / "kit").write_text(src[:i] + src[j:])
        real = f'{shutil.which("nmcli")} --offline connection modify connection.autoconnect yes < "{own}"'  # reads a file, and asks and changes nothing
        (w / "bin/nmcli").write_text(f'#!/bin/sh\ncase "$*" in\n*"TYPE device") echo wifi ;;\n"connection load "* | *"up OV DJ kit") {real} >/dev/null 2>&1 ;;\nesac\n')
        for x in ("useradd", "chpasswd", "systemctl", "sync", "iw", "id"):
            (w / "bin" / x).write_text('#!/bin/sh\n[ "$1" != -u ] || echo 0\n')
        for x in [w / "kit", *(w / "bin").iterdir()]:
            x.chmod(0o755)
        (w / "card/ovdj-kit.txt").write_bytes(data)
        env = os.environ | {"OVDJ_CARD": str(w / "card"), "OVDJ_READY": str(w / "ready"), "OVDJ_KIT": str(w / "kit"), "OVDJ_KIT_ROOT": str(w / "root"), "PATH": f"{w}/bin:{os.environ['PATH']}", "LC_ALL": "C.UTF-8"}
        r = subprocess.run([kit / "image/files/usr/libexec/ovdj/ovdj-kit-first-start"], env=env, capture_output=True, timeout=120)
        label, problem = w / "card/ovdj-label.txt", w / "card/ovdj-kit-problem.txt"
        if r.returncode or not (w / "ready").exists() or not label.exists():
            bad.append(f"{what}: the kit is not set up (code {r.returncode}), and the card says {problem.read_bytes() if problem.exists() else 'nothing'}")
        elif name and name.encode() not in label.read_bytes() and not problem.exists():
            bad.append(f"{what}: the network is not {name}, and nothing says why: {label.read_bytes()[:40]}")
        left = (w / "card/ovdj-kit.txt").read_bytes().replace(b"\0", b"")
        if any(x in left for x in (b"senord99", b"emligt99", b"!#%&", b"____", b";;;;")):
            bad.append(f"{what}: the admin's password is still on the card: {left[-24:]}")
        shutil.rmtree(w, ignore_errors=True)
    if bad:
        raise Broken("first start", f"{len(bad)}:\n" + "\n".join(bad))


class Box:
    """The front of the kit's box (`ovdj-panel`, as it is) at a real engine, with files for its display, lamp and button."""

    def __init__(self, e, name):
        self.kit, self.w = pathlib.Path(__file__).resolve().parents[2] / "packaging/kit", RUNS / name
        shutil.rmtree(self.w, ignore_errors=True)
        (self.w / "leds/ACT").mkdir(parents=True)
        sys.path.insert(0, str(self.kit))
        try:
            import test_panel
        finally:
            sys.path.remove(str(self.kit))
        self.panel, self.glass = test_panel, None
        if hasattr(test_panel, "Glass"):  # the display with pictures (#597): what is said there is found by its look
            self.glass = test_panel.Glass()
        else:
            self.letters = test_panel.font(self.w / "font")
        for f, text in ("spi", ""), ("button", "0"), ("cards", " 1 [S3 ]: USB-Audio - x\n"):
            (self.w / f).write_text(text)
        env = os.environ | {f"OVDJ_PANEL_{k}": str(self.w / f) for k, f in {"BUTTON": "button", "SPI": "spi", "GPIO": "none", "LAMPS": "leds", "FONT": "font", "CARDS": "cards"}.items()} | {
            "OVDJ_PANEL_POWEROFF": f"touch {self.w / 'down'}", "OVDJ_UPDATE_STATE": str(self.w / "update"), "OVDJ_KIT_COUNTRY": str(self.w / "country"), "OVDJ_KIT_PORT": str(e.tcp)}
        self.proc = subprocess.Popen([sys.executable, self.kit / "hardware/ovdj-panel"], env=env, stdout=subprocess.DEVNULL)

    SAID = "Ready", "Starting …", "Not running", "No sound", "Music plays", "A game is on", "Shut down?", "Press to shut down", "Yes: press within", "Shutting down …", "Updating …"

    def rows(self):
        if self.glass:
            self.glass.feed(self.w / "spi")
            dots = self.glass.dots()
            return " / ".join(x for x in self.SAID if self.panel.has(dots, x))
        for _ in range(40):
            try:
                *small, large = self.panel.on_display((self.w / "spi").read_bytes(), self.letters)[0]
                return " / ".join(r.strip() for r in (small if "?" in large else [large, *small[2:]]) if r.strip())
            except (AssertionError, IndexError, struct.error):  # in the middle of a picture
                time.sleep(.05)
        return ""

    def asks(self, wait=10):
        """Until the display asks whether to shut down."""
        end = time.monotonic() + wait
        while not any(x in self.rows() for x in ("Press to shut down", "Yes: press within")):
            if time.monotonic() > end:
                raise Broken("panel", f"the display never asks whether to shut down: {self.rows()}")
            time.sleep(.1)

    def fine(self, wait=10):
        """Until the display shows that all is well: Ready, or the song."""
        end, trouble = time.monotonic() + wait, ("Starting", "Not running", "No sound", "Updating")
        while self.glass and not self.glass.pictures or not self.glass and "ovdj.local" not in self.rows() or any(x in self.rows() for x in trouble):
            if time.monotonic() > end:
                raise Broken("panel", f"the display never shows that all is well: {self.rows()}")
            self.glass and self.glass.feed(self.w / "spi")
            time.sleep(.1)

    def press(self, long=.15):
        for held, wait in ("1", long), ("0", .15):
            (self.w / "new").write_text(held)
            (self.w / "new").rename(self.w / "button")
            time.sleep(wait)

    def down(self, wait=5):
        """Whether the box is shut down, now or soon."""
        end = time.monotonic() + wait
        while not (self.w / "down").exists() and time.monotonic() < end:
            time.sleep(.05)
        return (self.w / "down").exists()

    def stop(self):
        self.proc.kill()
        self.proc.wait()
        shutil.rmtree(self.w, ignore_errors=True)


@attack
def front_button():
    """Short presses of the button on the kit's box, however many, never shut it down, and neither does a hold that nobody says yes to (#764);
    a hold and then a press does, however the engine is just then (#582), but not in an update."""
    game, stopped, music, bad = ["MATCH SET PERIOD 2 CLOCK 25:00 RUN ON"], ["MATCH SET PERIOD 2 CLOCK 25:00 RUN OFF"], ["LANE SET 1-10 LOOP ON", 'PLAY 1-10 "beat/a"'], []

    def again(sig, wait):
        def f(e, box):
            e.stop(sig)
            e.start()
            time.sleep(wait)
        return f

    def gone(e, box):
        e.stop(signal.SIGKILL)
        time.sleep(4)

    def frozen(e, box):
        os.kill(e.proc.pid, signal.SIGSTOP)

    def twice(e, box):
        again(signal.SIGKILL, 1)(e, box)
        again(signal.SIGKILL, 3)(e, box)

    def updating(e, box):
        (box.w / "update").write_text('{"state":"restarting"}')

    nothing = lambda e, box: None
    ways = [  # what is on, what happens to the engine, and whether a hold and a press shut the box down
        ("nothing is on", [], nothing, True),
        ("nothing is on, after a crash", [], again(signal.SIGKILL, 3), True),
        ("music", music, nothing, True),
        ("a game", game, nothing, True),
        ("a game whose clock is stopped", stopped, nothing, True),
        ("a game and music, pressed at once after a restart", game + music, again(signal.SIGTERM, 0), True),
        ("a game and music, pressed at once after a crash", game + music, again(signal.SIGKILL, 0), True),
        ("a game and music, 3 s after a crash", game + music, again(signal.SIGKILL, 3), True),
        ("a game whose clock is stopped, 5 s after a restart", stopped, again(signal.SIGTERM, 5), True),
        ("a game whose clock is stopped, after two crashes", stopped, twice, True),
        ("a game, and the engine is gone", game, gone, True),
        ("a game, and the engine hangs", game, frozen, True),
        ("an update is laid down", [], updating, False),
    ]
    for what, lines, then, ends in ways:
        with Engine("a-button") as e:
            c = ready(e)
            for l in lines:
                if not (r := c.ask(l)).ok:
                    raise Broken("setup", f"{l}: {r.head}")
            box = Box(e, "a-button-box")
            try:
                box.fine()
                time.sleep(2.2)  # the panel asks the engine every 2 s
                then(e, box)
                for _ in range(3):
                    box.press()
                if box.down(1.5):
                    bad.append(f"{what}: short presses shut it down")
                    continue
                box.press(3.5)
                if box.down(6):  # and the question has gone
                    bad.append(f"{what}: a hold that nobody says yes to shuts it down")
                    continue
                box.press(3.5)
                if ends:
                    box.asks()
                time.sleep(.6)
                box.press()
                if box.down() != ends:
                    bad.append(f"{what}: a hold and a press {'do nothing' if ends else 'shut it down'}: {box.rows()}")
            finally:
                with contextlib.suppress(OSError):
                    os.kill(e.proc.pid, signal.SIGCONT)
                box.stop()
    if bad:
        raise Broken("front button", f"{len(bad)} of {len(ways)}:\n  " + "\n  ".join(bad))


@attack
def scoreboard():
    """The arena's scoreboard on an input (#533), here a file: a period is over at the arena's last stop also when our count is a second behind; restarts, a lost signal and a contact that chatters."""
    f, bad = RUNS / "a-scoreboard.clock", []

    def arena(runs, wait):
        new = f.with_suffix(".new")
        new.write_text("01"[runs])
        new.rename(f)
        time.sleep(wait)
    RUNS.mkdir(exist_ok=True)
    arena(False, 0)
    e = Engine("a-scoreboard", f'[gametime.gpio]\nfile = "{f}"\n')
    ask = lambda l: Client(e, "desk").ask(l)  # a new one each time, as nobody reads here for a minute
    game = lambda: ask("INFO").json()["match"]
    plays = lambda a: bool(lanes(ask("INFO").json())[a].get("foreground"))

    def stands(what, runs):
        if (is_ := game())["running"] != runs or is_["scoreboard"] != {"running": runs}:
            bad.append(f"{what}: the arena's clock {'runs' if runs else 'stands'}, and the game has {json.dumps({k: is_[k] for k in ('period', 'clock', 'running', 'scoreboard')})}")
    try:
        try:
            e.start()
        except Broken:
            if "gpio" not in e.tail():
                raise
            print("    not run: this engine knows no scoreboard", flush=True)
            return
        for l in ('LANE ADD 1-10 "Intermission"', 'LOADBG 1-10 "break/c"', 'AUTOMATION ADD period-end PARAMS {"to":"1-10","wait":0,"length":0}'):
            if not (r := ask(l)).ok:
                raise Broken("setup", f"{l}: {r.head}")
        time.sleep(.3)
        arena(True, 1), stands("the first start", True)
        for sig, runs, what in (signal.SIGKILL, True, "killed while it runs"), (signal.SIGKILL, False, "killed, and the arena stopped meanwhile"), (signal.SIGTERM, True, "restarted, and the arena started meanwhile"):
            e.stop(sig)
            arena(runs, .5)
            e.start()
            time.sleep(1), stands(what, runs)
        f.unlink()
        time.sleep(2)
        if not (is_ := game())["running"] or is_["gametime"]["state"] != "stale":
            bad.append(f"no signal: {is_['running']}, {is_['gametime']}")
        arena(False, 1.5), stands("no signal, and it stands when that is back", False)
        for n in range(400):
            arena(n % 2 == 0, .007)
        arena(True, 1), stands("after a contact that chatters", True)
        ask("MATCH SET CLOCK 19:57")  # the arena has 19:57.8, as nobody sets tenths
        time.sleep(2.2)
        arena(False, 2)
        if not plays("1-10"):
            bad.append(f"the arena stopped at the period's end, the game has {game()['clock']}: period_end has not happened, and the intermission is silent")
        ask("STOP 1-10 MIX 0"), ask("LOADBG 1-10 break/c")
        time.sleep(62)
        arena(True, 1.5)
        if (is_ := game())["period"] != 2:
            bad.append(f"the next period's start: {is_['period']}, {is_['clock']}")
        if plays("1-10"):
            bad.append("the next period has begun, and only now the intermission's music starts")
        ask("STOP 1-10 MIX 0"), ask("LOADBG 1-10 break/c"), ask("MATCH SET CLOCK 39:55"), time.sleep(1)
        arena(False, 2), e.stop(signal.SIGKILL), e.start(), time.sleep(63)  # in the minute at the period's end (#579)
        if not plays("1-10"):
            bad.append(f"killed in the minute at the period's end, the game has {game()['clock']}, and the intermission is silent")
    finally:
        e.stop()
        f.unlink(missing_ok=True)
    if bad:
        raise Broken("scoreboard", "\n  ".join(bad))


@attack
def goal_while_waiting():
    """A goal song that comes while a song waits for its beat (#558): when it is stopped that song is heard at once, and is where the screens say."""
    if not shutil.which("pactl"):
        print("    not run: no pactl", flush=True)
        return
    bad = []
    with Silence() as out:
        for waits, goal in (False, .5), (True, .5), (True, 4):
            what = f"a goal of {goal} s while the song {'waits' if waits else 'plays'}"
            with Engine("a-waits", output=out) as e:
                c, ear, heard, told = Client(e, "desk"), Client(e, "ear"), [], []
                ear.on_event = lambda n, b, at: heard.append(at) if n == "SPECTRUM" and b["channel"] == 1 and (b.get("peak") or -99) > -60 else told.append(b) if n == "PLAY" else None

                def go(line, wait=0.0):
                    if not (r := c.ask(line)).ok:
                        raise Broken("setup", f"{line}: {r.head}")
                    end = time.monotonic() + wait
                    while time.monotonic() < end:
                        ear.read(.02)
                for l in ('LANE ADD 1-10 "Int" RESUME ON', 'LANE ADD 1-20 "Break" RESUME ON', 'LANE ADD 1-60 "Goal"', 'MEDIA BEATS "beat/b"', 'LOADBG 1-10 "beat/b"', 'LOADBG 1-60 "goals/b"'):
                    go(l)
                ear.ask("SUBSCRIBE"), ear.ask("SUBSCRIBE SPECTRUM")
                go("PING", 1), go('PLAY 1-20 "beat/b"', .35)
                if waits:
                    go("PLAY 1-20 THEN 1-10 BEAT 4", .52), go('PLAY 1-20 "beat/b" TRANSITION BEAT', .35)
                    if not any(b["layer"] == "1-20" and b.get("in", 0) > 2500 for b in told):
                        raise Broken("setup", f"no song waits for its beat: {told}")
                go("PLAY 1-60", goal), go("STOP 1-60", 1.2)
                t, was = time.monotonic(), None  # the goal song's end is no longer heard
                while time.monotonic() < t + 1.5:
                    end = time.monotonic() + .3
                    while time.monotonic() < end:
                        ear.read(.02)
                    at = lanes(c.ask("INFO").json())["1-20"]["foreground"]["position"]
                    if was is not None and at < was:
                        bad.append(f"{what}: it goes back from {was} to {at} ms")
                        break
                    was = at
                go("PING", .5)
                if not any(t < h < t + 1.5 for h in heard):
                    bad.append(f"{what}: nothing is heard from 1.2 to 2.7 s after STOP, and the screens say that it plays")
    if bad:
        raise Broken("silent after a goal", "\n  ".join(bad))


@attack
def goals_while_waiting():
    """Two goal songs, in every order they may come and go, while a song waits for its beat: what plays beneath is heard again at once."""
    if not shutil.which("pactl"):
        print("    not run: no pactl", flush=True)
        return
    home, away, bad = 'PLAY 1-60 "goals/b"', 'PLAY 1-61 "goals/a"', []
    ways = {
        "one": [home, .5, "STOP 1-60"],
        "two on one lane": [home, .4, 'PLAY 1-60 "goals/a"', .4, "STOP 1-60"],
        "home, then away, the upper stopped first": [home, .4, away, .4, "STOP 1-61", .1, "STOP 1-60"],
        "home, then away, the lower stopped first": [home, .4, away, .4, "STOP 1-60", .1, "STOP 1-61"],
        "a new one while the first fades": [home, .4, "STOP 1-60 MIX 400", .15, 'PLAY 1-60 "goals/a"', .4, "STOP 1-60"],
        "two at once on one lane": [home, 'PLAY 1-60 "goals/a"', .5, "STOP 1-60"],
    }
    with Silence() as out:
        for what, steps in ways.items():
            with Engine("a-goals", output=out) as e:
                c, ear, loud, told = Client(e, "desk"), Client(e, "ear"), [], []
                ear.on_event = lambda n, b, at: loud.append(at) if n == "SPECTRUM" and b["channel"] == 1 and (b.get("peak") or -99) > -60 else told.append(b) if n == "PLAY" else None

                def go(step):
                    if isinstance(step, str):
                        if not (r := c.ask(step)).ok:
                            raise Broken("setup", f"{step}: {r.head}")
                        return
                    end = time.monotonic() + step
                    while time.monotonic() < end:
                        ear.read(.02)
                for l in ('LANE ADD 1-10 "Int" RESUME ON', 'LANE ADD 1-20 "Break" RESUME ON', 'LANE ADD 1-60 "Goal"', 'LANE ADD 1-61 "Away goal"', 'MEDIA BEATS "beat/b"', 'LOADBG 1-10 "beat/b"',
                          'LOADBG 1-60 "goals/b"', 'LOADBG 1-61 "goals/a"'):
                    go(l)
                ear.ask("SUBSCRIBE"), ear.ask("SUBSCRIBE SPECTRUM")
                for step in (1, 'PLAY 1-20 "beat/b"', .35, "PLAY 1-20 THEN 1-10 BEAT 4", .52, 'PLAY 1-20 "beat/b" TRANSITION BEAT', .35):
                    go(step)
                if not any(b["layer"] == "1-20" and b.get("in", 0) > 2500 for b in told):
                    raise Broken("setup", f"no song waits for its beat: {told}")
                for step in *steps, 5.0:
                    go(step)
                # nothing is told of a bus that is silent, so silence is a gap between the reports
                if not loud:
                    raise Broken("setup", "nothing was heard at all")
                at = loud + [time.monotonic()]
                if (gap := max(y - x for x, y in zip(at, at[1:]))) > .8:
                    bad.append(f"{what}: silent for {gap:.1f} s")
    if bad:
        raise Broken("silent after two goals", "\n  ".join(bad))


@attack
def mcp():
    """MCP: what is no request, tools with anything in them, and nothing that plays."""
    from engine import free_port
    port = free_port()
    with Engine("a-mcp", f"[mcp]\nenabled = true\nport = {port}\n") as e:
        c, d = ready(e), random.Random(1)

        def post(body, **head):
            h = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
            h.request("POST", "/mcp", body, {"Content-Type": "application/json", "Accept": "application/json, text/event-stream", **head})
            r = h.getresponse()
            got = r.read(1 << 20)
            h.close()
            return r.status, got.decode(errors="replace"), dict(r.getheaders())
        try:
            hello = post(json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "x", "version": "1"}}}))
        except OSError as x:
            raise Broken("setup", f"no MCP in this build ({x}): cargo build --release -p ovdj-engine --features server,spotify,mcp")
        sid = {k: v for k, v in hello[2].items() if k.lower() == "mcp-session-id"}
        post(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}), **sid)
        got = post(json.dumps({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}), **sid)[1]
        tools = json.loads(got[got.index("{"):].split("\n")[0])["result"]["tools"]
        print("    tools:", ", ".join(t["name"] for t in tools))
        values = [None, "", "1-20", "x" * 100000, -1, 1 << 64, 1e308, [], {}, ["1-20"], "\r\nPLAY 1-20", '" \r\nPLAY 1-20', "../../x", "/etc/passwd", "🏒", True, [["a"]], [{"lane": "1-20", "name": "x"}]]
        for i in range(1500):
            t = d.choice(tools)
            args = {k: d.choice(values) for k in t["inputSchema"].get("properties", {}) if d.random() < .8}
            s, b, _ = post(json.dumps({"jsonrpc": "2.0", "id": i + 3, "method": "tools/call", "params": {"name": t["name"], "arguments": args}}), **sid)
            if s >= 500:
                raise Broken("mcp", f"{t['name']} {json.dumps(args)[:300]}: HTTP {s} {b[:300]}")
            if i % 100 == 0 and any(l["foreground"] for l in lanes(c.ask("INFO").json()).values()):
                raise Broken("mcp", f"something plays after {t['name']} {json.dumps(args)[:300]}")
        for body in ("", "{", "[]", "null", "[" * 100000, "\xff", json.dumps([{"jsonrpc": "2.0", "id": 1, "method": "tools/list"}] * 1000)):
            post(body.encode("latin-1"), **sid)
        for head in ({"Origin": "http://evil.example"}, {"Host": "evil.example"}):
            s = post("{}", **{**sid, **head})[0]
            if s < 400:
                raise Broken("mcp", f"{head} is let in: {s}")
        out = [str(f) for f in (e.dir / "home").rglob("*") if f.is_file()]
        print("    files made:", len(out), out[:6])
        quick(c, "MCP")


@attack
def notices():
    """An address for notices that hangs, sends elsewhere, never ends its answer or refuses: the engine does not wait for it, and its name is in no log."""
    came, how = [], [""]

    class Address(http.server.BaseHTTPRequestHandler):
        def do_POST(self):
            came.append((self.path, self.rfile.read(int(self.headers.get("content-length", 0))).decode()))
            if how[0] == "hangs":
                time.sleep(20)
            self.send_response({"refuses": 500, "elsewhere": 302}.get(how[0], 200))
            self.send_header("location", "/elsewhere")
            self.end_headers()
            with contextlib.suppress(OSError):
                for _ in range(300 if how[0] == "endless" else 0):
                    self.wfile.write(b"x" * 1_000_000)

        def do_GET(self):
            self.send_response(200), self.end_headers()

        def log_message(self, *_):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Address)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    for how[0] in ("answers", "hangs", "elsewhere", "endless", "refuses"):
        came.clear()
        e = Engine("a-notices", f'[notice]\nurl = "http://127.0.0.1:{server.server_port}/a-long-secret"\narena = "Hall \\"A\\" åäö"\n')
        (e.dir / "scripts/bad.lua").write_text("return {name='bad', params={}, run=function(p) ovdj.on('pressed', function() error('A PLAYER') end) end}")
        with e:
            ready(e)
            time.sleep(.5)  # what was done is saved within that
            e.stop(signal.SIGKILL), e.start()
            c, before = Client(e, "desk"), e.rss()
            c.ask("AUTOMATION ADD bad ON")
            if not c.ask("PLAY 1-20").ok:
                raise Broken("setup", "PLAY 1-20 after the restart")
            for _ in range(20):
                quick(c, f"with an address that {how[0]}", .5)
                time.sleep(.1)
            if len(came) < 2 or any("PLAYER" in b for _, b in came):
                raise Broken("notices", f"{how[0]}: a crash and a script that failed gave {came}")
            if e.rss() > before + 60:
                raise Broken("memory", f"{how[0]}: {e.rss() - before:.0f} MB more")
            t = time.time()
            e.stop()
            if time.time() - t > 3:
                raise Broken("stop", f"{how[0]}: it took {time.time() - t:.0f} s to stop")
        if "a-long-secret" in e.log.read_text():
            raise Broken("notices", "the address is in the log")


@attack
def evening():
    """Eight minutes of a busy evening on one engine: the memory and the time for an answer settle, and connections that go leave nothing."""
    with Engine("a-evening") as e:
        d, desks, sizes, t, n = random.Random(1), [ready(e, "desk 0"), Client(e, "desk 1", web=True), Client(e, "desk 2")], [], time.time(), 0
        for c in desks:
            c.on_event = lambda *_: None
            c.ask("SUBSCRIBE STATE TIME MATCH")
        files = lambda: len(os.listdir(f"/proc/{e.proc.pid}/fd"))
        few = files()
        while time.time() < t + 480:
            l = d.choice([plays, plays, changes])(d)
            if not any(k.search(l) for k in KNOWN):
                d.choice(desks).ask(l)
            n += 1
            if n % 10 == 0:
                x = Client(e, f"phone {n}", web=n % 20 == 0)
                x.ask("SUBSCRIBE")
                x.close(rudely=n % 30 == 0)
            if n % 400 == 0:  # the lanes do not grow without end: that is asked for, not a leak
                for a in lanes(desks[0].ask("INFO").json()):
                    for _ in range(3):
                        desks[0].ask(f"CLEAR {a}")
                    desks[0].ask(f"LOADBG {a} goals/b")
            if time.time() > t + 60 * (len(sizes) + 1):
                worst = max(c.ask("PING").took for c in desks)
                songs_ = sum(len(l["waiting"]) + len(l["played"]) for l in lanes(desks[0].ask("INFO").json()).values())
                sizes.append(e.rss())
                print(f"    {len(sizes)} min: {n} commands, {e.rss():.0f} MB, {files()} files, PING {worst * 1000:.0f} ms, {songs_} songs on the lanes", flush=True)
            time.sleep(.02)
        if sizes[-1] > sizes[2] * 1.3 + 20:
            raise Broken("memory", f"MB by the minute: {[round(s) for s in sizes]}")
        if files() > few + 20:
            raise Broken("files", f"{few} files open at the start, {files()} at the end")


SET_CLOCK = r"""
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/time.h>
#include <time.h>
static long off(void) { const char *p = getenv("CLK_FILE"); long v = 0; FILE *f = p ? fopen(p, "r") : 0; if (f) { if (fscanf(f, "%ld", &v) != 1) v = 0; fclose(f); } return v; }
int clock_gettime(clockid_t c, struct timespec *t) {
    static int (*real)(clockid_t, struct timespec *);
    if (!real) real = dlsym(RTLD_NEXT, "clock_gettime");
    int x = real(c, t);
    if (!x && (c == CLOCK_REALTIME || c == CLOCK_REALTIME_COARSE)) t->tv_sec += off();
    return x;
}
int gettimeofday(struct timeval *t, void *z) { struct timespec s; clock_gettime(CLOCK_REALTIME, &s); t->tv_sec = s.tv_sec; t->tv_usec = s.tv_nsec / 1000; return 0; }
time_t time(time_t *t) { struct timespec s; clock_gettime(CLOCK_REALTIME, &s); if (t) *t = s.tv_sec; return s.tv_sec; }
"""


def with_a_clock(name):
    """An engine whose computer's clock can be set, for that engine alone, and what sets it: seconds from the right time. Needs a C compiler."""
    e = Engine(name)
    lib = e.dir / "set-clock.so"
    subprocess.run(["cc", "-shared", "-fPIC", "-x", "c", "-", "-o", str(lib), "-ldl"], input=SET_CLOCK, text=True, check=True)
    at = e.dir / "clock"

    def put(seconds):
        at.with_suffix(".new").write_text(str(seconds)), at.with_suffix(".new").rename(at)
    put(0)
    e.env = {"LD_PRELOAD": str(lib), "CLK_FILE": str(at)}
    return e, put


@attack
def clock_set_in_a_game():
    """The computer's clock is set in a game: it is still a game, and its clock goes on or stands as before; also when the engine is killed after it (#585)."""
    bad = []

    def look(c):
        m = c.ask("INFO").json()["match"]
        minutes, seconds = m["clock"].split(":")
        return c.ask("STATUS").json()["game"], int(minutes) * 60 + int(seconds), time.monotonic()

    for goes in (False, True):
        for by in (3 * 86400, -3 * 86400, 3600, -3600, 20):
            e, put = with_a_clock("a-clock")
            with e:
                c = ready(e)
                if not c.ask("MATCH SET PERIOD 1 CLOCK 5:00 RUN ON").ok:
                    raise Broken("setup", "the match clock does not start")
                time.sleep(1.5)
                if not goes:
                    c.ask("MATCH SET RUN OFF")
                _, was, at = look(c)
                put(by)
                time.sleep(2)
                seen = [("then", look(c))]
                e.stop(signal.SIGKILL)
                e.start()
                time.sleep(1)
                seen.append(("after a crash", look(Client(e, "again"))))
                for when, (game, clock, now) in seen:
                    right = was + (now - at if goes else 0)
                    if not game or abs(clock - right) > 3:
                        bad.append(f"the match clock {'goes' if goes else 'stands'}, the computer's is set {by} s: {when} {'a game is on' if game else 'no game is on'}, the match clock is {clock} s and should be {right:.0f}")
    if bad:
        raise Broken("clock set", "\n  ".join(["", *bad]))


@attack
def clock_set_in_the_warm_up():
    """The computer's clock is set in the warm-up: the entrance comes at its time on the clock as it is then (#587)."""
    start = (int(time.time()) // 60 + 4) * 60
    due, got, told = start - 60, {}, "%H:%M:%S"

    def one(by):
        try:
            e, put = with_a_clock(f"a-clock-{by}")
            with e:
                c = ready(e)
                for l in ("LANE SET 1-10 AUTO ON LOOP ON", "LOADBG 1-10 break/c", "LOADBG 1-20 goals/b",
                          "AUTOMATION ADD countdown PARAMS " + json.dumps({"start": time.strftime("%H:%M", time.localtime(start)), "warmup": "1-10", "home": "1-20", "before": 60, "ahead": 30, "fade": 0, "quiet": False}), "PLAY 1-10"):
                    if not (r := c.ask(l)).ok:
                        raise Broken("setup", f"{l}: {r.head}")
                for _ in range(15):   # a screen that asks nothing for 15 s is closed
                    time.sleep(1)
                    c.ask("PING")
                put(by)
                while (now := time.time() + by) < start + 5:
                    if (c.ask("INFO 1-20").json()["foreground"] or {}).get("clip"):
                        got[by] = "" if abs(now - due) <= 3 else f"comes at {time.strftime(told, time.localtime(now))}"
                        return
                    time.sleep(.25)
                got[by] = "does not come"
        except Exception as x:
            got[by] = f"{type(x).__name__}: {x}"
    at_once = [threading.Thread(target=one, args=(by,)) for by in (0, 60, -60)]
    [t.start() for t in at_once], [t.join() for t in at_once]
    if bad := [f"the clock is set {by} s: the entrance {what}, and is due at {time.strftime(told, time.localtime(due))}" for by, what in got.items() if what]:
        raise Broken("clock set", "\n  ".join(["", *bad]))


def main(attacks=ATTACKS, known={}):
    """`known`: for those that are known to fail, their issues and what each line of the fault then looks like. That does not fail the run; any other line does."""
    words, bad = sys.argv[1:], 0
    for f in attacks:
        if words and not any(w in f.__name__ for w in words):
            continue
        wait_for_builds()
        t = time.time()
        try:
            f()
            print(f"ok      {f.__name__} ({time.time() - t:.0f} s)" + (f": mended? It is known to fail: {known[f.__name__][0]}" if f.__name__ in known else ""), flush=True)
        except (Broken, OSError) as x:
            issue, lines = known.get(f.__name__), str(x).split("\n  ")[1:]
            is_known = bool(issue and lines) and all(re.search(issue[1], l) for l in lines)
            bad += not is_known
            print(f"{'KNOWN  ' if is_known else 'BROKEN '} {f.__name__} ({time.time() - t:.0f} s){', ' + issue[0] if is_known else ''}: {str(x)[:3500]}", flush=True)
        except Exception:
            bad += 1
            print(f"HARNESS {f.__name__}")
            traceback.print_exc()
    sys.exit(bool(bad))


if __name__ == "__main__":
    os.nice(19 - os.nice(0))
    main()
