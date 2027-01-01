#!/usr/bin/env python3
"""Games of made-up commands against a real engine, over the network, to break it (#352).

    bench/hardening/fuzz.py --minutes 60 --jobs 3       games from new seeds until the time is over
    bench/hardening/fuzz.py --seed 4711 [--games 10]    these games again
    bench/hardening/fuzz.py --replay FILE.json          the steps of a fault again; --shrink makes them fewer

A game is a list of steps made from its seed before it begins, so it is the same every time but for the clock. After some steps the
engine is asked for its state, which must be what a screen shows that goes by the events (screen.py) and what the commands said.
A fault is played again; when it comes again its steps are made fewer and written to RUNS/faults/.
"""
import argparse, base64, concurrent.futures, json, os, random, re, signal, subprocess, sys, threading, time, traceback
from collections import Counter

import screen
from engine import MUSIC, ROOT, RUNS, SONGS, Broken, Client, Closed, Engine, Silence, quote
from screen import Screen, differ, kept, lanes, songs, seconds

LANES = ["1-10", "1-20", "1-30", "1-40", "1-50", "1-60", "2-10", "2-20"]
START = ['LANE ADD 1-10 "Intermission" RESUME ON AUTO ON LOOP ON', 'LANE ADD 1-20 "Break music" RESUME ON AUTO ON LOOP ON', 'LANE ADD 1-30 "Power play"',
         'LANE ADD 1-40 "Penalty"', 'LANE ADD 1-50 "Away goal"', 'LANE ADD 1-60 "Home goal"', 'LANE ADD 2-10 "Crowd SFX"'] + [
         f"LOADBG {l} {quote(s)}" for l, s in (("1-20", "break/a"), ("1-20", "goals/a"), ("1-60", "goals/a"), ("1-60", "goals/b"), ("2-10", "sfx/horn"), ("1-10", "break/b"))]
SHIPPED = [json.dumps(json.loads(f.read_text())) for f in sorted((ROOT / "clients/ovcp-web/gametypes").glob("*.json")) if f.name != "index.json"]  # the game types that come with it
NUMBERS = ["0", "1", "2", "3", "-1", "-0", "+5", "1.5", "1e9", "NaN", "inf", "0x10", "٣", "", "255", "256", "65536", "2147483648", "4294967295", "4294967296",
           "9223372036854775807", "9223372036854775808", "18446744073709551615", "18446744073709551616", "9" * 400]
TEXTS = ["", " ", "a", "å" * 60, "x" * 61, "🏒👨‍👩‍👧‍👦", "\u202eabc", "a\u0000b", "a\tb", "\u2028", "e\u0301", "\\", '"', "%s%n", "../../../etc/passwd", "/etc/passwd", "CON", ".", "..",
         "<script>alert(1)</script>", "'; DROP TABLE", "x" * 20000, "null", "ON", "PFL", "NONE", "\n", "{}", "\ufeff", "\u200b"]
JSONS = ["{", "[]", "null", "{}", '{"format":"rinkdj-game-type","version":1,"name":"x","lanes":[]}', '{"format":"rinkdj-game-type","version":99,"name":"x","lanes":[]}',
         '{"format":"rinkdj-game-type","version":1,"name":"x","lanes":[{"lane":"1-20","name":"B"},{"lane":"1-20","name":"B"}]}',
         '{"format":"rinkdj-game-type","version":1,"name":"x","lanes":[{"lane":"1-20","name":"B","clips":["goals/a",{"clip":"nothing","seek":18446744073709551615}]}]}',
         '{"format":"rinkdj-game-type","version":1,"name":"x","lanes":[{"lane":"9-20","name":"B"}]}', "[" * 5000, '{"a":' * 500 + "1" + "}" * 500,
         '{"format":"ovdj-songs","version":1,"venue":"V","made":1,"songs":[{"clip":"goals/a","title":"A","length":2000,"mark":"m1"}]}',
         '{"format":"ovdj-songs","version":1,"venue":"V","made":-1,"songs":[{"clip":"","title":"","length":18446744073709551615,"mark":""}]}']
# what may take songs from a lane, or add them: the count of its songs is read again after it
COUNTS = re.compile(r"^(LOADBG|CLEAR|MOVE|PLAY \S+ (?!THEN|MIX|PREVIEW)|LANE (ADD|REMOVE|MOVE)|SESSION (LOAD|NEW)|GAMETYPE LOAD|VENUE|AUTOMATION)", re.I)


def number(d, top):
    return d.choice(NUMBERS) if d.random() < 0.12 else str(d.randrange(top))


def song(d):
    r = d.random()
    return quote(d.choice(TEXTS) if r < 0.03 else d.choice(["broken/noise", "broken/half", "nothing/here"]) if r < 0.08 else d.choice(list(SONGS)))


def lane(d):
    return d.choice(["1", "0-0", "1-0", "3-10", "1-99", "1-4294967295", "4294967296-1", "-", "1-", "PFL", "", "1-20-30"]) if d.random() < 0.05 else d.choice(LANES)


def text(d):
    return quote(d.choice(TEXTS) if d.random() < 0.4 else d.choice(["Break music", "Mål", "x y", "Final 3"]))


def parts(d):
    s = ""
    for word, p, top in ("SEEK", .4, 5000), ("LENGTH", .3, 6000), ("FADE", .15, 3000), ("AT", .1, 5), ("PLAN", .1, 6):
        if d.random() < p:
            s += f" {word} {number(d, top)}"
    if d.random() < .3:
        s += d.choice([" AUTO", " AUTO MIX " + number(d, 2000), f" SEEK {d.randrange(500, 900)} AUTO MIX {number(d, 2000) if d.random() < .2 else 1000} PAST {number(d, 500)} {number(d, 500)}", " AUTO DELAY " + number(d, 2000), " MIX 500", " REPLACE"])
    return s


def mix(d):
    return "" if d.random() < .5 else f" MIX {number(d, 3000)}" + d.choice(["", "", " CUT", " LINEAR", " SMOOTH", " ROUND"])


def over(d):
    """A transition, as it is armed or given to one play (#419)."""
    return d.choice(["CUT", "CROSSFADE", f"CROSSFADE {number(d, 3000)}", "BEAT", f"BEAT {d.choice(['1', '4', '8', number(d, 66)])}", f"BEAT {number(d, 9)} MIX {number(d, 3000)}"])


def own(d):
    """How a lane goes over into its own next song: a crossfade or on the beat (#529)."""
    return d.choice([f"MIX {number(d, 3000)}", "MIX BEAT", f"MIX BEAT {d.choice(['1', '4', '8', number(d, 66)])}", f"MIX BEAT {number(d, 9)} MIX {number(d, 3000)}" + d.choice(["", " CUT", " SMOOTH"])])


def plays(d):
    l, m = lane(d), lane(d)
    on = d.choice(["ON", "ON", "OFF"])
    return d.choices([
        lambda: f"PLAY {l}{mix(d)}",
        lambda: f"PLAY {l} {song(d)}{mix(d)}",
        lambda: f"PLAY {l} {song(d)} PREVIEW",
        lambda: f"PLAY {l} {song(d)} ONCE" + (f" SEEK {number(d, 5000)}" if d.random() < .3 else "") + mix(d),
        lambda: f"PLAY {l} PREVIEW PLAN {number(d, 5)}" + (f" SEEK {number(d, 4000)}" if d.random() < .3 else ""),
        lambda: f"PLAY {l} THEN" + (f" {m} MIX {number(d, 3000)}" if d.random() < .5 else f" {m} BEAT {number(d, 9)}" if d.random() < .4 else ""),
        lambda: f"STOP {l}{mix(d)}", lambda: f"PAUSE {l}{mix(d)}", lambda: f"RESUME {l}{mix(d)}",
        lambda: f"CALL {l} SEEK {number(d, 6000)}",
        lambda: f"LOADBG {l} {song(d)}{parts(d)}",
        lambda: f"CLEAR {l}" + d.choice(["", f" {number(d, 4)}", f" PLAN {number(d, 5)}", f" PLAN {number(d, 5)} COUNT {number(d, 3)}"]),
        lambda: f"MOVE {l} {d.choice(['', 'PLAN '])}{number(d, 5)} {number(d, 5)}" + d.choice(["", f" COUNT {number(d, 4)}", f" TO {m}", f" COUNT {number(d, 4)} TO {m}"]),
        lambda: f"CUE {l} {number(d, 6)}", lambda: f"SHUFFLE {l}",
        lambda: f"LANE SET {l} {d.choice(['AUTO', 'LOOP', 'SHUFFLE', 'HOLD', 'RESUME'])} {on}" + (f" MIX {number(d, 3000)}" if d.random() < .2 else ""),
        lambda: f"LANE SET {l} THEN {m} " + d.choice([f"MIX {number(d, 3000)}", f"BEAT {number(d, 70)}", "OFF"]),
        lambda: f"LANE SET {l} {d.choice(['', 'AUTO ON ', 'AUTO ON ', 'AUTO ON LOOP ON ', 'AUTO ON SHUFFLE ON '])}{own(d)}",
        lambda: f"LANE SET {l} THEN OFF", lambda: f"LANE SET {l} WITH {d.choice([m, m + ' ' + lane(d), 'OFF'])}",
        lambda: f"START {l} {song(d)} {number(d, 6000)}",
        lambda: f"ENDPOINT {l} {song(d)} {d.choice(['NONE', number(d, 6000)])}",
        lambda: f"TRANSITION ARM {over(d)}", lambda: "TRANSITION",
        lambda: f"PLAY {l}{d.choice(['', ' ' + song(d), ' ' + song(d) + ' ONCE'])} TRANSITION {d.choice([over(d), 'ARMED'])}",
    ], [14, 10, 2, 6, 3, 4, 9, 5, 6, 5, 16, 4, 6, 4, 2, 6, 4, 6, 1, 2, 3, 3, 5, 1, 6])[0]()


def changes(d):
    l = lane(d)
    return d.choice([
        lambda: f"LANE ADD {l} {text(d)}" + d.choice(["", " AUTO ON LOOP ON", " COLOR #12345", " COLOR #aabbcc ICON bolt", f" MIX {number(d, 3000)}", " ICON " + text(d)]),
        lambda: f"LANE REMOVE {l}", lambda: f"LANE MOVE {l} {lane(d)}",
        lambda: f"LANE SET {l} NAME {text(d)}", lambda: f"LANE SET {l} COLOR {d.choice(['#aabbcc', 'NONE', 'red', '#ÅÄÖ'])}", lambda: f"LANE LIST {number(d, 3)}",
        lambda: f"MIXER {l} VOLUME {number(d, 2)} {number(d, 900)}", lambda: f"MIXER {l} VOLUME 0.{d.randrange(10)}",
        lambda: f"MIXER {d.choice(['1', '2', 'MASTER', '3'])} {d.choice(['DUCK', 'MASTERVOLUME', 'VOLUME', 'CURVE', 'MUTE', 'LOUDNESS', 'OUTPUT', 'TEST'])} " +
                d.choice(["", "ON", "OFF", "0.5", "0.2 300", "LOG", "SQUARE", "LINEAR", "-18", "1 MUTE ON", "1 MUTE OFF", "1 TEST", number(d, 9), "1e-320", "-0.0"]),
        lambda: f"GAIN {song(d)} {d.choice(['', 'NONE', '-3.55', '10', '-20', '10.04', number(d, 9)])}",
        lambda: f"POINTS {song(d)} {d.choice(['', 'CHECKED', 'IN ' + number(d, 3000), 'OUT ' + number(d, 3000), 'IN NONE OUT NONE', f'IN {number(d, 1500)} OUT {number(d, 3000)}'])}",
        lambda: f"LEVELS {song(d)} {d.choice(['', 'NONE', '0 0 1000 -9.5', '0 0 0 1', '5', ' '.join(f'{i} 1' for i in range(33)), number(d, 900) + ' ' + number(d, 9)])}",
        lambda: f"MATCH SET {d.choice(['HOME', 'AWAY', 'PERIOD', 'CLOCK', 'SCORE'])} {d.choice([number(d, 9), '12:34', '999:59', '3 2', '-1:00'])}",
        lambda: "MATCH SET " + " ".join(d.sample([f"PERIOD {d.randrange(5)}", f"CLOCK {d.choice(['19:58', '20:00', '39:59', '0:00', '59:57', '999:59', '61:00'])}", "RUN ON", "RUN ON", "RUN OFF"], d.randrange(1, 4))),
        lambda: f"MATCH GAME {d.choice(['1000001', '1', number(d, 9)])}",
        lambda: f"SPONSOR {song(d)}{d.choice(['', ' NONE', ' *', ' ' + text(d), ' ' + quote('The Ice Bakery'), ' ' + quote('=1+1;x')])}",
        lambda: f"MATCH SET {d.choice(['HOMENAME', 'AWAYNAME', 'HOMECODE', 'AWAYCODE'])} {text(d)}",
        lambda: f"MATCH FORMAT {d.choice(['', 'USE ' + text(d), 'USE ' + quote(d.choice(['Seniors', 'Handball', 'Basketball'])), 'SAVE ' + text(d) + ' PERIODS ' + number(d, 4) + ' LENGTH ' + d.choice(['15:00', '0:00', '999:59', '1']), 'REMOVE ' + text(d)])}",
        lambda: f"MATCH {d.choice(['INFO', 'LOG', 'LOG ' + number(d, 9), 'ROSTER', 'READ ' + text(d), 'GAME OFF', 'GAMETIME OFF', 'MATCHDATA OFF', 'OVR OFF', 'GAMETIME OVR', 'MATCHDATA OVR', 'GAMES'])}",
    ])()


def files(d):
    return d.choice([
        lambda: f"SESSION SAVE {text(d)} OVERWRITE", lambda: f"SESSION SAVE {text(d)}", lambda: "SESSION SAVE", lambda: f"SESSION LOAD {text(d)}{d.choice(['', ' FRESH'])}",
        lambda: "SESSION NEW", lambda: "SESSION RESTART", lambda: "SESSION LIST", lambda: "SESSION INFO", lambda: f"SESSION DELETE {text(d)}",
        lambda: f"SESSION PRIVATE {d.choice(['ON', 'OFF'])}", lambda: f"GAMETYPE GET {text(d)}", lambda: f"GAMETYPE CHECK {d.choice(JSONS)}", lambda: f"GAMETYPE LOAD {d.choice(JSONS)}",
        lambda: f"GAMETYPE LOAD {d.choice(SHIPPED)}",
        lambda: f"VENUE IMPORT {d.choice(JSONS)}", lambda: f"VENUE USE {d.choice(['V', 'NONE', text(d)])}", lambda: "VENUE LIST", lambda: "VENUE REMOVE V",
        lambda: f"PLAYLOG SPONSORS{d.choice(['', ' GAME ' + number(d, 9), ' FROM 2026-01-01', ' AS CSV'])}",
        lambda: f"PLAYLOG EXPORT AS {d.choice(['CSV', 'TEXT', 'JSON'])} SPONSOR {d.choice(['*', text(d), quote('The Ice Bakery')])}{d.choice(['', ' IN EN', ' IN SV', ' IN XX'])}",
        lambda: f"MEDIA BEATS {song(d)}", lambda: f"AUTOMATION RUN {number(d, 6)}",
        lambda: "AUTOMATION ADD " + script(d), lambda: "AUTOMATION ADD " + script(d), lambda: f"AUTOMATION SET {number(d, 4)} PARAMS " + script(d).split(" PARAMS ")[1],
        lambda: f"PLAYLOG EXPORT {d.choice(['', 'AS CSV', 'AS JSON', 'AS TEXT', 'GAME ' + number(d, 9), 'FROM 2026-02-31', 'FROM 0000-01-01 TO 9999-12-31'])}",
        lambda: "PLAYLOG VERIFY " + d.choice(["", "x", "0" * 64]), lambda: "PLAYLOG GAMES", lambda: "MEDIA LIST", lambda: f"MEDIA EXPORT {text(d)}", lambda: "CLS", lambda: f"CINF {song(d)}",
        lambda: f"WAVEFORM {song(d)}" + d.choice(["", f" SEEK {number(d, 3000)} LENGTH {number(d, 3000)}"]), lambda: f"THUMBNAIL RETRIEVE {song(d)}",
        lambda: "AUTOMATION LIST", lambda: f"AUTOMATION LOG {number(d, 50)}", lambda: "AUTOMATION SCRIPTS", lambda: f"AUTOMATION SCRIPT {text(d)}",
        lambda: "AUTOMATION ADD hand-over ON PARAMS " + json.dumps({"from": d.choice(LANES), "to": d.choice(LANES), "how": "crossfade", "length": d.choice([0, 1, 4, -1, 1e300])}),
        lambda: "AUTOMATION ADD period-end PARAMS " + json.dumps({"to": d.choice(LANES), "wait": d.choice([0, 1, "x", None])}),
        lambda: f"AUTOMATION SET {number(d, 4)} {d.choice(['ON', 'OFF', 'NAME ' + text(d), 'PARAMS {}', 'PARAMS ['])}", lambda: f"AUTOMATION REMOVE {number(d, 4)}",
        lambda: f"PAIR {d.choice(['', '123456 x', number(d, 9) + ' ' + text(d)])}", lambda: "PAIRED", lambda: f"UNPAIR {text(d)}", lambda: f"ADMIN {text(d)} ON",
        lambda: f"STREAMING {d.choice(['', 'SPOTIFY', 'LINK x', 'LINK https://open.spotify.com/track/1uLU6hMCjMI75M1A2tKUQC', 'TRACKS', 'FIND goals/a', 'SPOTIFY LOGIN', 'APPLEMUSIC'])}",
        lambda: f"HELLO {d.choice(['0.1', '9.9', ''])} {text(d)}", lambda: f"MESSAGES {d.choice(['IDS', 'TEXT', 'X'])}", lambda: "VERSION", lambda: "INFO " + lane(d),
        lambda: d.choice(["LOCK", "BEGIN", "KILL", "QUEUE", "NETWORK", "NETWORK SCAN", 'NETWORK JOIN "x"', "SUBSCRIBE SPECTRUM", "UNSUBSCRIBE", "SUBSCRIBE X"]),
    ])()


def script(d):
    """A shipped script and what it is set to, now and then with something it does not take."""
    l = lambda: d.choice(LANES)
    soon = lambda: f"now{d.randrange(-1, 5):+}"  # minutes from when it is played: see at_once
    of = ["goals/a", "goals/b", "sfx/horn", "nothing/here"]
    players = lambda: [{"number": n, "clip": d.choice(of)} for n in d.sample(range(100), d.randrange(4))]
    name, p = d.choice([
        ("goal-song", {"home": l(), "away": l(), "home_players": players(), "away_players": players(), "again": d.choice([0, 1, 180])}),
        ("countdown", {"start": soon(), "warmup": l(), "home": l(), "away": l(), "before": d.choice([10, 60]), "ahead": 10, "gap": 5, "fade": d.choice([0, 5])}),
        ("countdown", {"start": soon(), "before": 10, "ahead": 60, "chime": True}),
        ("one-minute", {"before": d.choice([10, 60, 600]), "chime": d.random() < .5}), ("penalty-ends", {"before": 10}),
        ("intermission-ends", {"before": d.choice([10, 60]), "length": 60}), ("alert", {"text": d.choice(["Raffle", "", "x" * 121, "å\n\u202e"]), "time": soon(), "before": 60}),
        ("alert", {"text": "Raffle", "at": "period", "period": d.randrange(1, 4), "left": d.choice([0, 1, 600]), "before": 5}),
        ("period-end", {"to": l(), "wait": d.choice([0, 1]), "last": True}),
    ])
    if d.random() < .1:
        p[d.choice(list(p) + ["more"])] = d.choice([None, -1, 1e300, "", [], {}, [{"number": 1}], "1-20", "25:00", True, "x" * 600])
    return f"{name} {d.choice(['ON ', 'ON ', 'OFF ', ''])}PARAMS {json.dumps(p)}"


def evening(d):
    """What goes on by itself: scripts, the clock by hand that ends a period, songs played once and those with a sponsor."""
    n, l = d.randrange(1, 5), d.choice(LANES)
    return d.choices([
        lambda: "AUTOMATION ADD " + script(d), lambda: f"AUTOMATION RUN {n}", lambda: f"AUTOMATION REMOVE {n}", lambda: f"AUTOMATION SET {n} {d.choice(['ON', 'OFF'])}",
        lambda: f"MATCH SET PERIOD {d.randrange(1, 4)} CLOCK {d.choice(['19:58', '39:59', '58:59', '18:59', '19:49'])} RUN ON", lambda: f"MATCH SET RUN {d.choice(['ON', 'OFF'])}",
        lambda: f"PLAY {l} {quote(d.choice(list(SONGS)))} ONCE{mix(d)}", lambda: f"PLAY {l}", lambda: f"STOP {l}{mix(d)}", lambda: f"PLAY {l} THEN {d.choice(LANES)} BEAT",
        lambda: f"SPONSOR {quote(d.choice(list(SONGS)))} {d.choice(['NONE', 'Bakery', quote('Åkes & Söner')])}",
    ], [6, 5, 1, 2, 4, 2, 5, 5, 4, 2, 1])[0]()


def at_once(line):
    """The line with its times of the day: `now+2` is in two minutes."""
    return re.sub(r'"now([+-]\d+)"', lambda m: time.strftime('"%H:%M"', time.localtime(time.time() + 60 * int(m.group(1)))), line)


def on_the_beat(d):
    """What disturbs a lane whose songs meet on the beat (#529): near the end of one, and while two are heard."""
    l, beat = d.choice(["1-20", "1-20", "1-10"]), lambda: quote(d.choice(["beat/a", "beat/b"]))
    late = lambda: d.randrange(5000, 13500)
    return d.choices([
        lambda: f"LOADBG {l} {beat()}" + d.choice(["", "", " SEEK 3000", f" LENGTH {d.randrange(4000, 12000)}", " AUTO", " FADE 500", " REPLACE"]),
        lambda: f"PLAY {l}", lambda: f"PLAY {l} {beat()}", lambda: f"CALL {l} SEEK {late()}",
        lambda: f"LANE SET {l} AUTO {d.choice(['ON', 'ON', 'ON', 'OFF'])} {own(d)}", lambda: f"LANE SET {l} AUTO ON LOOP {d.choice(['ON', 'OFF'])} SHUFFLE {d.choice(['ON', 'OFF'])} MIX BEAT {d.choice([1, 4, 8, 16])}",
        lambda: f"PAUSE {l}", lambda: f"RESUME {l}", lambda: f"STOP {l}{mix(d)}", lambda: f"PLAY {d.choice(['1-60', '1-50', '2-10'])} \"goals/a\"", lambda: "STOP 1-60",
        lambda: f"CLEAR {l}{d.choice(['', ' 0', ' 1'])}", lambda: f"MOVE {l} 0 1", lambda: f"CUE {l} {d.randrange(3)}", lambda: f"SHUFFLE {l}",
        lambda: f"START {l} {beat()} {d.randrange(4000)}", lambda: f"ENDPOINT {l} {beat()} {d.choice(['NONE', str(late())])}", lambda: f"POINTS {beat()} IN {d.randrange(3000)} OUT {late()}",
        lambda: f"LANE SET {l} THEN {d.choice(['1-10', '1-20'])} BEAT {d.choice([4, 8])}", lambda: f"LANE SET {l} THEN OFF", lambda: f"LANE MOVE {l} 1-{d.choice([20, 25])}", lambda: f"PLAY {l} {beat()} PREVIEW",
        lambda: f"PLAY {l} TRANSITION BEAT", lambda: f"PLAY 1-20 THEN 1-10 BEAT 4",
    ], [6, 4, 3, 12, 3, 4, 2, 4, 2, 2, 2, 1, 2, 2, 1, 1, 2, 1, 1, 1, 1, 1, 2, 1])[0]()


def raw(d):
    """Bytes that are no command."""
    return d.choice([
        lambda: b"\xff\xfe\x00\r\n", lambda: "PLAY 1-20 \"open\r\n".encode(), lambda: d.randbytes(d.randrange(1, 400)).replace(b"\n", b"") + b"\r\n", lambda: b"\r\n\r\n \r\n",
        lambda: b"REQ\r\nREQ x\r\nREQ " + b"y" * 500 + b" PING\r\n", lambda: b"A" * d.choice([70_000, 1_000_000]) + b"\r\n", lambda: "PLAY 1-60 mål".encode("latin-1") + b"\r\n",
        lambda: b"PING a\nPING b\r\nPING c\n", lambda: b"GET / HTTP/1.1\r\nHost: x\r\n\r\n", lambda: b" ".join([b"x"] * 20000) + b"\r\n",
    ])()


def game(seed, length=120):
    d = random.Random(seed)
    # what this game is mostly about, so that some go deep
    weights = d.choice([(8, 2, 1, 1, 1), (8, 2, 1, 1, 1), (4, 4, 4, 1, 1), (2, 1, 6, 1, 1), (4, 6, 1, 1, 1), (9, 1, 0, 0, 1), (3, 1, 1, 0, 9), (0, 0, 0, 0, 9)])
    pace = d.choice([0, 30, 150, 400])
    steps, beats = [], d.random() < .25
    if beats:
        steps = [{"line": x, "who": 0, "wait": 0} for x in ("CLEAR 1-20", 'LOADBG 1-20 "beat/a"', 'LOADBG 1-20 "beat/b"', 'LOADBG 1-10 "beat/b"', "LANE SET 1-20 AUTO ON LOOP ON MIX BEAT 8", 'MEDIA BEATS "beat/a"', 'MEDIA BEATS "beat/b"', "PLAY 1-20")]
        pace = d.choice([150, 400, 800])
    for _ in range(length):
        r, who = d.random(), d.randrange(3)
        if beats and r > .10 and d.random() < .85:
            steps.append({"line": on_the_beat(d), "who": who, "wait": int(d.random() * pace)})
            continue
        wait = int(d.random() * pace) if d.random() < .7 else 0
        if r < .04:
            steps.append({"op": d.choice(["restart", "kill", "drop", "half", "add file", "remove file", "rename file", "game type", "session"]), "who": who, "n": d.randrange(100), "wait": wait})
            continue
        if r < .10:  # a lane with songs that plays, as others may have taken them all away
            l = d.choice(LANES)
            steps += [{"line": x, "who": who, "wait": 0} for x in (f'LANE ADD {l} "Lane {l}"{d.choice(["", " AUTO ON", " AUTO ON LOOP ON", " RESUME ON", " HOLD ON"])}',
                                                                   *(f"LOADBG {l} {quote(d.choice(list(SONGS)))}" for _ in range(d.randrange(1, 4))), f"PLAY {l}")]
            continue
        kind = d.choices([plays, changes, files, raw, evening], weights)[0]
        got = kind(d)
        if isinstance(got, bytes):
            steps.append({"op": "raw", "who": who, "raw": base64.b64encode(got).decode(), "wait": wait})
        else:
            steps.append({"line": got, "who": who, "wait": wait})
        if d.random() < .06:  # the same again at once, as an impatient finger
            steps += [{**steps[-1], "who": d.randrange(3), "wait": 0} for _ in range(d.randrange(1, 6))]
    return with_arena(steps, d) if d.random() < .25 else steps


def with_arena(steps, d):
    """The arena's scoreboard on the engine's input (#533): its clock starts and stops among the rest, most of all near a period's end."""
    new = [{"op": "arena", "who": 0, "n": 0, "wait": 60}]
    for s in steps:
        new.append(s)
        if d.random() < .2:
            new.append({"op": "arena", "who": 0, "n": d.choice([0, 0, 0, 0, 1, 1, 1, 1, 2, 3, 4]), "wait": d.choice([0, 10, 60, 400])})
        if d.random() < .06:
            new.append({"line": d.choice(["MATCH GAMETIME GPIO", "MATCH GAMETIME GPIO", "MATCH GAMETIME OFF", "MATCH SET CLOCK 19:58", "MATCH SET CLOCK 19:59", "MATCH SET CLOCK 20:00", "MATCH SET PERIOD 0",
                                         "MATCH SET PERIOD 3", "MATCH SET RUN ON", "MATCH SET RUN OFF", "MATCH NEW"]), "who": d.randrange(3), "wait": 0})
    return new


# Filed, and not mended yet: left out of the games, so that they hide nothing else. attacks.py has them.
KNOWN = []
# Filed, and not mended yet, but found too seldom to leave anything out: the kind of the fault, and its issue. They do not fail the run.
OPEN = {"restart: arena clock": "#845", "kill: arena clock": "#845"}


OUTPUT = None  # with --sound: the output that nobody hears


class Player:
    """Plays steps on an engine of its own."""

    def __init__(self, name, arena=False):
        self.arena = RUNS / f"{name}.clock"
        self.arena.unlink(missing_ok=True)
        self.engine, self.clients, self.counts, self.touched, self.slowest = Engine(name, f'[gametime.gpio]\nfile = "{self.arena}"\n' if arena else "", output=OUTPUT), {}, {}, True, (0, "")
        self.files = 0

    def client(self, who):
        c = self.clients.get(who)
        if c is None:
            c = self.clients[who] = Client(self.engine, f"desk {who}", web=who == 1)
            c.on_event = lambda *_: None
        return c

    def connect(self):
        self.clients, self.touched = {}, True  # what was renamed while it was away
        self.screen = Screen(Client(self.engine, "screen"))
        if OUTPUT:
            self.heard = {}  # channel → when it last sounded
            self.ear = Client(self.engine, "ear")
            self.ear.on_event = lambda n, b, at: self.heard.update({b["channel"]: at}) if n == "SPECTRUM" and (b.get("peak") or -99) > -70 else None
            self.ear.ask("SUBSCRIBE SPECTRUM")

    def play(self, steps, every=6):
        with self.engine:
            self.connect()
            for l in START:
                if not self.screen.c.ask(l).ok:
                    raise Broken("setup", l)
            first = self.engine.rss()
            for i, s in enumerate(steps):
                self.last = i
                try:
                    self.step(s)
                    if i % every == every - 1 or i == len(steps) - 1 or s.get("op") not in (None, "raw", "half", "drop"):
                        self.check()
                except (Broken, OSError) as e:
                    time.sleep(.2)  # a crash is told as one, whatever was seen of it first
                    self.dead(s)
                    raise Broken("closed", f"at {json.dumps(s)[:300]}: {e}") if isinstance(e, (Closed, OSError)) else e
                self.screen.watch(s["wait"] / 1000)
            self.dead(steps[-1] if steps else {})
            if self.engine.rss() > first + 150:
                raise Broken("memory", f"from {first:.0f} MB to {self.engine.rss():.0f} MB")
        self.logs()

    def dead(self, s):
        if not self.engine.alive():
            tail = self.engine.tail(4000)
            at = re.search(r"panicked at ([^\n]*)", tail)
            raise Broken(f"crash {at.group(1) if at else self.engine.proc.returncode}", f"at {json.dumps(s)[:400]}\n{tail[-1500:]}")

    def step(self, s):
        op, who = s.get("op"), s["who"]
        if op is None and any(k.search(s["line"]) for k in KNOWN):
            return
        if op is None:
            if COUNTS.match(s["line"]) and not re.search(r" ONCE\b", s["line"]):  # played ONCE it is no song of the lane (#402)
                self.touched = True
            hello = s["line"].startswith("HELLO")  # another desk's name closes that desk's connection: on one of its own
            r = (Client(self.engine) if hello else self.client(who)).ask(at_once(s["line"]))
            self.reply(s["line"], r)
        elif op == "raw":
            c = self.client(who)
            # text that is not UTF-8 is an attack of its own (attacks.py, broken_utf8)
            data = base64.b64decode(s["raw"]).decode("utf-8", "replace").encode()
            c.raw(data)
            r = c.ask("PING after")
            if not r.ok:
                raise Broken("raw", f"PING after {data[:80]!r}: {r.head}")
        elif op in ("restart", "kill"):
            self.screen.watch(max(0, self.files + 3 - time.monotonic()))  # the folder is watched: a file's new name is known within 2 s
            before = {**kept(self.screen.check()), "automations": self.automations()}
            for _ in range(8):  # half a second to write it down, in which nothing changes: a lane on AUTO begins its next song by itself
                self.screen.watch(.5)
                was, before = before, {**kept(self.screen.check()), "automations": self.automations()}
                if was == before:
                    break
            self.engine.stop(signal.SIGTERM if op == "restart" else signal.SIGKILL)
            self.engine.start()
            self.connect()
            after = {**kept(self.screen.state), "automations": self.automations()}
            if (is_ := self.screen.state.get("transition")) != {"kind": "cut"}:
                raise Broken(f"{op}: transition", f"{is_} is armed, and it is CUT at every start")
            if "clock" not in before["match"]:  # it went, and went on until the engine was gone
                after["match"].pop("clock", None)
            elif self.arena.exists() and self.screen.state["match"].get("running"):  # the arena's clock started just as the engine went, or while it was away
                is_, was = seconds(self.screen.state["match"]["clock"]), seconds(before["match"].pop("clock"))
                if not was <= is_ <= was + 5:
                    raise Broken(f"{op}: arena clock", f"it stood at {was} s, and runs from {is_} s after")
            before["session"], after["session"] = before["session"]["name"], after["session"]["name"]
            if d := differ(before, after):
                raise Broken(f"{op}: {re.sub(r'[0-9]+-[0-9]+', 'LANE', d.split(':')[0])}", f"before {d} after")
        elif op in ("drop", "half"):
            c = self.client(who)
            if op == "half":
                c.raw(b'REQ q PLAY 1-20 "goals')
            c.close(rudely=s["n"] % 2 == 0)
            self.clients.pop(who)
        elif op.endswith("file"):
            self.touched, self.files = True, time.monotonic()
            f = self.engine.dir / "media" / (list(SONGS)[s["n"] % len(SONGS)] + ".wav")
            g = f.with_name("moved " + f.name)
            (MUSIC / f.relative_to(self.engine.dir / "media")).exists() and op == "add file" and f.write_bytes((MUSIC / f.relative_to(self.engine.dir / "media")).read_bytes())
            if op == "remove file":
                f.unlink(missing_ok=True)
            if op == "rename file" and f.exists():
                f.rename(g)
        elif op in ("game type", "session"):
            self.around(op)
        elif op == "arena":  # its clock stands, runs, chatters; no signal, or one that is neither
            for x in {0: "0", 1: "1", 3: "01" * 20 + "1", 4: "x"}.get(s["n"], ""):
                new = self.arena.with_suffix(".new")
                new.write_text(x), new.rename(self.arena)
                time.sleep(.007 if s["n"] == 3 else 0)
            if s["n"] == 2:
                self.arena.unlink(missing_ok=True)

    def automations(self):
        """What there is of scripts, by the number that a shortcut knows it by (#351)."""
        return {i["id"]: {k: i[k] for k in ("script", "name", "params")} for i in map(json.loads, self.screen.c.ask("AUTOMATION LIST").body)
                if i["script"] != "hand-over"}  # it goes with its lane and gets a new number; no shortcut can run it

    def quiet(self):
        c = self.screen.c
        for _ in range(8):
            for a, l in sorted(lanes(c.ask("INFO").json()).items()):
                if l.get("foreground") or l.get("suspended") or "delay" in l:
                    c.ask(f"CLEAR {a}" if "delay" in l else f"STOP {a} MIX 0")
            if not any(l.get("foreground") or l.get("suspended") or "delay" in l for l in lanes(c.ask("INFO").json()).values()):
                return
            time.sleep(.05)
        raise Broken("quiet", "STOP on every lane leaves something playing")

    def around(self, op):
        """Out to a file and back in again: the same lanes and songs."""
        self.screen.watch(max(0, self.files + 3 - time.monotonic()))  # a new name is known within 2 s, and a session keeps the old one (#383)
        self.quiet()
        self.touched = True
        c = self.screen.c
        if op == "game type":
            one = c.ask("GAMETYPE GET x")
            if not one.ok:
                raise Broken("game type", f"GET: {one.head}")
            r = c.ask("GAMETYPE LOAD " + one.body[0])
            if not r.ok:
                raise Broken("game type", f"what GET gave is refused by LOAD: {r.head}\n{one.body[0][:1500]}")
            two = c.ask("GAMETYPE GET x")
            if d := differ({l["lane"]: l for l in one.json()["lanes"]}, {l["lane"]: l for l in two.json()["lanes"]}):
                raise Broken("game type", f"other lanes after LOAD of what GET gave: {d}")
        else:
            before = kept(c.ask("INFO").json())
            for l in ('SESSION SAVE "round trip" OVERWRITE', "SESSION NEW", 'SESSION LOAD "round trip"'):
                r = c.ask(l)
                for _ in range(3):  # the game clock goes on, and a script may start a song at the end of the period meanwhile
                    if r.ok or "stop the music first" not in r.head:
                        break
                    self.quiet()
                    r = c.ask(l)
                if not r.ok:
                    raise Broken("session", f"{l}: {r.head}")
            after = kept(c.ask("INFO").json())
            before["match"].pop("clock", None), after["match"].pop("clock", None)  # it may go meanwhile
            for k in ("channels", "session", "points", "gains", "levels", "master", "sponsors"):
                before.pop(k), after.pop(k)
            if d := differ(before, after):
                raise Broken("session: other after SAVE and LOAD", d)

    def reply(self, line, r):
        name = line.split(" ")[0]
        if r.took > self.slowest[0]:
            self.slowest = (r.took, line[:200])
        if r.took > 2 and name not in ("STREAMING", "WAVEFORM"):
            raise Broken(f"slow {name}", f"{line[:300]} took {r.took:.1f} s")
        if r.code not in (200, 201, 202, 400, 401, 402, 403, 404, 501, 503) and line != "MATCH GAMES":  # OVR is out of reach here
            raise Broken(f"reply {name}", f"{line[:300]}: {r.head[:300]}")
        if r.code == 201 and name not in ("MATCH", "START", "ENDPOINT", "GAIN", "LEVELS", "MIXER", "PLAYLOG", "THUMBNAIL", "PING", "VERSION", "STREAMING"):
            try:
                r.json()
            except (ValueError, IndexError):
                raise Broken(f"reply {name}", f"{line[:300]}: not JSON: {str(r.body)[:300]}")

    def check(self):
        if OUTPUT:
            self.listen()
        real = self.screen.check()
        for c in self.clients.values():  # one that says nothing for 15 s is closed
            c.ask("PING")
        now = {a: songs(l) for a, l in lanes(real).items()}
        if not self.touched and not self.screen.had_moved:
            for a in now:
                if a in self.counts and now[a] != self.counts[a]:
                    raise Broken("songs", f"{a}: its songs were {dict(self.counts[a])}, and are {dict(now[a])}, with no command that adds or takes one")
        self.counts, self.touched = now, False

    def listen(self):
        """A lane that plays now and .4 s later is heard in between, unless something is turned down or nearly faded out."""
        one = self.screen.check()
        t = time.monotonic()
        self.screen.watch(.4)
        two = self.screen.check()
        while self.ear.read(0):
            pass
        self.ear.ask("PING")
        for c, ch in two["channels"].items():
            if ch["muted"] or min(ch["mastervolume"], ch["duck"], two["master"]["volume"]) < .3 or ch["output"]["state"] != "ok":
                continue
            for n, l in ch["layers"].items():
                f, g = l["foreground"], one["channels"].get(c, {}).get("layers", {}).get(n, {}).get("foreground")
                if not f or not g or f["clip"] != g["clip"] or f["paused"] or g["paused"] or l["volume"] < .3 or f["length"] - f["position"] < f.get("fade", 0) / 2 or two["levels"].get(f["clip"]) or two["gains"].get(f["clip"], 0) < -9:
                    continue
                if g["position"] > 300 and f["position"] > g["position"] and f["position"] + 1200 < f["length"] and self.heard.get(int(c), 0) < t and self.stays_silent(c, n, f, t):
                    raise Broken("sound: silent", f"{c}-{n} plays {f['clip']} at {g['position']} to {f['position']} ms, and channel {c} has not sounded for {time.monotonic() - self.heard.get(int(c), 0):.1f} s: {json.dumps(l, ensure_ascii=False)[:500]}")

    def stays_silent(self, c, n, f, t):
        """Nothing is heard for 3 s more of the song: between two drums, early in a long fade-in, a lane that is turned down is too quiet to be told of."""
        end, at = time.monotonic() + 3, f["position"]
        while time.monotonic() < end:
            self.screen.watch(.2)
            now = self.screen.check()["channels"].get(c, {}).get("layers", {}).get(n, {}).get("foreground")
            while self.ear.read(0):
                pass
            self.ear.ask("PING")
            if self.heard.get(int(c), 0) >= t or not now or now["clip"] != f["clip"] or now["paused"] or now["position"] < at or now["position"] + 1200 > now["length"]:
                return False
            at = now["position"]
        return True

    def logs(self):
        text = self.engine.log.read_text(errors="replace")
        if re.search(r"panicked|overflow", text):
            raise Broken("log", re.search(r".*(?:panicked|overflow).*", text).group(0)[:500])


def play(steps, name):
    """The fault these steps give, or None."""
    p = Player(name, any(s.get("op") == "arena" for s in steps))
    try:
        p.play(steps)
    except Broken as e:
        e.at = getattr(p, "last", 0)
        return e
    finally:
        try:
            p.engine.stop(signal.SIGKILL)
        except Broken:
            pass
        p.arena.unlink(missing_ok=True)
    return None


def shrink(steps, fails, budget=90):
    """The fewest steps found that still fail: parts are left out, large ones first."""
    size = max(1, len(steps) // 2)
    while size and budget > 0:
        i = 0
        while i < len(steps) and budget > 0:
            fewer = steps[:i] + steps[i + size:]
            budget -= 1
            if fewer and fails(fewer):
                steps = fewer
            else:
                i += size
        size //= 2
    for i in range(len(steps)):
        if steps[i].get("wait") and budget > 0:
            budget -= 1
            fewer = steps[:i] + [{**steps[i], "wait": 0}] + steps[i + 1:]
            if fails(fewer):
                steps = fewer
    return steps


def building():
    """Another session builds: it comes first."""
    return subprocess.run(["pgrep", "-x", "cmake|ninja|cargo|rustc"], capture_output=True).returncode == 0


PAUSED, WAITS = [0.0], threading.Lock()


def wait_for_builds():
    """Until nobody builds. The time does not count: see `played_until`."""
    if building():
        with WAITS:  # one waits and counts, and the others wait for it
            t = time.time()
            while building():
                time.sleep(5)
            PAUSED[0] += time.time() - t


def played_until(minutes):
    """Whether these minutes are over, without those spent waiting for builds."""
    start, before = time.time(), PAUSED[0]
    return lambda: time.time() - start - (PAUSED[0] - before) >= minutes * 60


FAULTS, LOCK = RUNS / "faults", threading.Lock()


def record(seed, steps, fault):
    """Play a fault again, make it small, and write it down; one file for each kind."""
    kind = re.sub(r"[^A-Za-z0-9]+", "-", fault.kind).strip("-")[:80]
    f = FAULTS / f"{kind}.json"
    with LOCK:
        FAULTS.mkdir(parents=True, exist_ok=True)
        known = json.loads(f.read_text()) if f.exists() else None
        if known:
            known["seeds"] = sorted({*known["seeds"], seed})
            f.write_text(json.dumps(known, indent=1, ensure_ascii=False))
            return
        f.write_text(json.dumps({"kind": fault.kind, "seeds": [seed], "what": fault.what, "again": "not tried yet", "steps": steps[:fault.at + 1]}, indent=1, ensure_ascii=False))
    print(f"seed {seed}: {fault}"[:600], flush=True)
    name, seen = f"shrink-{kind[:40]}-{seed}", [fault]

    def fails(s):
        wait_for_builds()
        e = play(s, name)
        if e is not None and e.kind == fault.kind:
            seen[0] = e
            return True
        return False

    steps = steps[:fault.at + 1]
    again = sum(fails(steps) for _ in range(3))
    small = shrink(steps, fails) if again else steps
    with LOCK:
        seeds = json.loads(f.read_text())["seeds"]
        f.write_text(json.dumps({"kind": fault.kind, "seeds": seeds, "what": seen[0].what, "again": f"{again} of 3", "steps": small}, indent=1, ensure_ascii=False))
    print(f"  {fault.kind}: again {again} of 3, {len(steps)} steps made {len(small)}: {f}", flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--seed", type=int), p.add_argument("--games", type=int, default=0), p.add_argument("--minutes", type=float, default=0)
    p.add_argument("--jobs", type=int, default=2), p.add_argument("--replay"), p.add_argument("--shrink", action="store_true")
    p.add_argument("--sound", action="store_true", help="play it for real, on an output that nobody hears (PipeWire)")
    a = p.parse_args()
    if a.sound:
        global OUTPUT
        with Silence() as OUTPUT:
            return run(a)
    return run(a)


def run(a):
    if a.replay:
        fault = json.loads(open(a.replay).read())
        e = play(fault["steps"], f"replay-{os.getpid()}")
        print(e or "nothing broke")
        bad = e is not None
        if e and a.shrink:
            fault["steps"] = shrink(fault["steps"], lambda s: (x := play(s, f"replay-{os.getpid()}")) is not None and x.kind == e.kind)
            open(a.replay, "w").write(json.dumps(fault, indent=1, ensure_ascii=False))
            print(json.dumps(fault["steps"], indent=1, ensure_ascii=False))
        return bad
    first = a.seed if a.seed is not None else int(time.time())
    over, count, lock = played_until(a.minutes), iter(range(first, first + (a.games or (1 if not a.minutes else 1 << 40)))), threading.Lock()
    played = Counter()

    def work(job):
        while a.minutes == 0 or not over():
            with lock:
                seed = next(count, None)
            if seed is None:
                return
            wait_for_builds()
            if a.minutes and over():
                return
            steps = game(seed)
            try:
                fault = play(steps, f"game-{first}-{job}")
            except Exception:  # a fault of the harness's own
                traceback.print_exc()
                played["harness"] += 1
                continue
            played["games"] += 1
            if fault:
                played[fault.kind] += 1
                record(seed, steps, fault)

    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        list(pool.map(work, range(a.jobs)))
    print(f"seeds from {first}: {dict(played)}")
    return verdict(played)


def verdict(played):
    """Whether the run failed (#851): a fault that has no issue yet, a fault of the harness's own, or not one game played."""
    for kind in sorted(set(played) & set(OPEN)):
        print(f"known: {kind} ({OPEN[kind]})")
    new = sorted(set(played) - {"games"} - set(OPEN))
    if new:
        print("NEW: " + ", ".join(new))
    return bool(new) or not played["games"]


if __name__ == "__main__":
    os.nice(19 - os.nice(0))
    sys.exit(main())
