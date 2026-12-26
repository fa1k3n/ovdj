#!/usr/bin/env python3
"""Attacks on the engine that are no game of commands (#352): connections, files, scripts, MCP. Each has an engine of its own.

    bench/hardening/attacks.py                every one of them
    bench/hardening/attacks.py deaf broken    those whose name has one of the words
"""
import contextlib, http.client, http.server, json, os, random, resource, signal, socket, subprocess, sys, threading, time, traceback

from engine import RUNS, Broken, Client, Closed, Engine, quote
from fuzz import KNOWN, START, changes, plays, wait_for_builds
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
    """A desk that asks a lot with REQ: replies are kept 60 s, so the memory has a limit."""
    with Engine("a-req") as e:
        c, n, t = ready(e), 0, time.time()
        for i in range(60):
            c.ask(f"LOADBG 1-30 break/b")
        before = e.rss()
        while time.time() < t + 20:
            c.ask("INFO")
            n += 1
        after = e.rss()
        print(f"    {n} INFO in 20 s: {before:.0f} MB, then {after:.0f} MB")
        if after > before + 300:
            raise Broken("memory", f"{n} INFO with REQ from one screen in 20 s: from {before:.0f} MB to {after:.0f} MB, as every reply is kept for 60 s")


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


def main():
    words, bad = sys.argv[1:], 0
    for f in ATTACKS:
        if words and not any(w in f.__name__ for w in words):
            continue
        wait_for_builds()
        t = time.time()
        try:
            f()
            print(f"ok      {f.__name__} ({time.time() - t:.0f} s)", flush=True)
        except (Broken, OSError) as x:
            bad += 1
            print(f"BROKEN  {f.__name__} ({time.time() - t:.0f} s): {str(x)[:3500]}", flush=True)
        except Exception:
            bad += 1
            print(f"HARNESS {f.__name__}")
            traceback.print_exc()
    sys.exit(bool(bad))


if __name__ == "__main__":
    os.nice(19 - os.nice(0))
    main()
