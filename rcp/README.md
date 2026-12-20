# rinkdj-rcp

The RinkDJ Control Protocol (RCP) core, draft 0.1: a CasparCG/AMCP-style text protocol. The spec is the
"RinkDJ Control Protocol (RCP) specification" doc.

- `src/line.rs`: lines to commands (quotes, escapes, `REQ`).
- `src/core.rs`: lanes as layers (a higher layer covers a lower one; resume lanes are suspended and come back),
  queues, Played, mixer levels. No network, disk or sound: it takes the time and gives events and audio instructions.
- `src/hub.rs`: replies and framing, `REQ` replies remembered for 60 s, subscriptions, `seq` and `rev`, `HELLO` takeover.
- `src/game.rs`: the match (score, period, clock, the OVR game followed) and the MATCH commands and events.
- `src/ovr.rs`: OVR's public pages (stats.swehockey.se) parsed into events and a line-up, and two parses compared.
  No I/O. `src/ovr_fetch.rs` (feature `ovr`) fetches them.
- `src/script.rs` and `tests/sessions/*.rcp`: session files played with a fake clock and fake audio
  (`>` send, `<` expect, `@ +ms` time, `[name]` another screen, `ovr page|lineup FILE` and `ovr fail` for the
  OVR fetcher, `restart` for a restart from the saved state). The OVR pages in `tests/ovr/` have the site's structure with invented teams and people.
- `src/sound.rs`: the sound edge. It carries out the core's audio instructions: a voice per lane, fades as gain
  ramps, pause and resume with fades, duck × lane volume × master volume. Clip names go to files through `Locate`
  (`Folder` for now; the media scanner's index later). The device is behind a trait: rodio with feature `sound`,
  a fake in the tests.
- `src/state.rs`: what is kept on disk, the state (DATA/rcp-state.json) and the sessions (DATA/sessions), through the
  save rules of the `rinkdj-store` crate (`store/`, shared with the engine). The hub reaches the disk through a
  `Store`: `DiskStore` in the server, `MemStore` in the tests.
- `src/server.rs` (feature `server`): TCP (5270) and WebSocket (5271, `/rcp`) on one hub.

Try it by hand (fake audio, demo clips):

    cargo run -p rinkdj-rcp --features server     # then: nc 127.0.0.1 5270, or a WebSocket to ws://127.0.0.1:5271/rcp

With sound, the clips being the files in a folder (`goals/a` is `DIR/goals/a.mp3`, or `.flac .ogg .wav .m4a .opus`):

    cargo run -p rinkdj-rcp --features server,sound -- --sound --media DIR

Following a game on OVR (feature `ovr`; find the game's id on `/GamesByDate/YYYY-MM-DD/ByTime/15`):

    cargo run -p rinkdj-rcp --features ovr -- --ovr --game 1198283

The state and the sessions are kept in `--data DIR` (default `$XDG_DATA_HOME/rinkdj`, as the engine).

Not built yet: the media scanner (#6), Spotify in the sound edge (a `spotify:` clip ends `FAILED` with `--sound`),
LOCK/BEGIN/COMMIT/DISCARD/KILL (answered 501).

## Proposed additions to the spec

**The gain curve.** How a channel's levels map to gain is the channel's setting:

    MIXER 1 CURVE                  → 201 MIXER OK, then LINEAR, SQUARE or LOG
    MIXER 1 CURVE LINEAR|SQUARE|LOG → 202 MIXER OK, and on STATE when it changed:
    101 MIXER
    {"seq":3,"rev":5,"channel":1,"property":"CURVE","curve":"LOG"}

The default is `SQUARE`. The MIXER levels stay as given (0 to 2). The curve maps each level (lane volume, duck,
master volume, and a fade's level from 0 to 1) to a gain, and the gains multiply. A fade moves its level evenly
and maps every step, so a fade sounds even.

- `LINEAR`: the gain is the level.
- `SQUARE`: the gain is the level squared, as the engine does it. 0.5 is −12 dB; 2.0 is +12 dB.
- `LOG`: even in dB. 1.0 is 0 dB, and each 0.1 below it is 6 dB less (gain = 10^(3·(level − 1))), down to
  −60 dB just above 0.0. 0.0 is silence. Above 1.0 it is as `SQUARE`, so 2.0 is +12 dB and no curve goes higher.

The channel's state in `SUBSCRIBE` and `INFO` has `"curve": "SQUARE"`. A curve is a channel's, not a lane's:
`MIXER 1-60 CURVE …` is `403`.

**The sound output.** The server says how each channel's sound output is, so every screen can warn the operator:

    101 OUTPUT
    {"seq":7,"rev":12,"channel":1,"output":"lost","error":"The sound output stopped: …"}

on topic `STATE`, when it changes. `output` is `ok`, `missing` (no device found yet; tried again every 2 s),
`lost` (the device went away while running; tried again every 2 s) or `off` (no sound on purpose, as without
`--sound`). `error` is what went wrong last, in words for the operator, or null. The channel's state in
`SUBSCRIBE` and `INFO` (all, or a channel) has the same as `"output": {"state": "ok", "error": null}`. When the
output comes back, the lanes that were playing start again where the clock says they are; paused lanes come back
paused, covered lanes stay covered.

For now every channel plays on the default output, so channel 2 reports the same as channel 1.

**A song that cannot play** (no file, or one that cannot be decoded) ends `END … FAILED` at once, and the next
song is cued but not started, as the core already does.

**WebSocket framing.** A text message holds one or more complete lines (`\r\n` or `\n`). The server sends what
one command or tick gives a screen as one message, so a `101` and its JSON always arrive together.

## Saved state

The server saves its state after every change to `DATA/rcp-state.json`: the lanes (names, RESUME, volume), what
each has cued, Up next, Played, the start points, the mixer (master volume, duck, curve per channel), the match's
own values (the OVR game followed; score, period and clock as last set by hand; never names or events from OVR),
and the session it came from. The file is written through a temporary file, flushed, renamed over the old one,
and the folder flushed; the last save but one is kept as `rcp-state.json.bak`. One writer thread is fed the
latest snapshot, so an older one never lands over a newer one.

After a restart the lanes and queues are back, but nothing plays until someone presses a button: a song that
was playing (or paused, or covered) is back in its lane as cued at its start point, and what was cued then goes
first in Up next.

**A damaged file** is kept aside as `rcp-state.json.broken-TIME` and the backup used; with no usable backup the
server starts with the default lanes. Either way every screen is told:

    101 WARNING
    {"seq":4,"rev":9,"message":"rcp-state.json was damaged (…), kept as rcp-state.json.broken-1766230000; started from the backup of the last save but one"}

on topic `STATE`, and the state in `SUBSCRIBE` and `INFO` has `"warning": "…"` (the last warning, or null) until
the server restarts. A failed save (a full disk) and a damaged session file are warned about the same way.

## Lanes

| Command | Reply |
|---|---|
| `LANE LIST [ch]` | `200`, a line per lane: `1-20 "Pause music" RESUME ON` (the name quoted when it needs it) |
| `LANE ADD ch-layer "Name" [RESUME ON\|OFF]` | `202`; `403` when the layer is taken (or 0) or the name empty; `401` for no such channel. RESUME is OFF by default |
| `LANE REMOVE ch-layer` | `202`; `403` while the lane has a song playing, paused or covered (its cue, Up next and Played go with it) |
| `LANE SET ch-layer [NAME "x"] [RESUME ON\|OFF]` | `202`, one or both |

Names are 1 to 60 characters. Events, on topic STATE, when something changed:

    101 LANE
    {"seq":5,"rev":12,"layer":"1-35","name":"Big save","resume":true,"volume":1.0}
    101 LANE
    {"seq":6,"rev":13,"layer":"1-35","removed":true}

The default lanes (1-10 … 1-60, 2-10) are the lanes of a new state; the channels are fixed (1 and 2).

## Start points

A start point is per song per lane. `LOADBG`, `QUEUE ADD` and `PLAY lane clip` without `SEEK` use the song's last
start point on that lane (0 the first time); with `SEEK` they set it. The command's own event says it (`seek` in
LOADBG and QUEUE, `position` in PLAY).

    START ch-layer clip       → 201 START OK, then the start point in ms
    START ch-layer clip ms    → 202 START OK; 403 past the song's end, 404 for no such clip

Setting one moves it wherever the song waits on that lane (cued, Up next), with `LOADBG` and `QUEUE` events, and
sends, when it changed:

    101 START
    {"seq":7,"rev":14,"layer":"1-60","clip":"goals/glory","seek":30000}

Each lane's state in `SUBSCRIBE` and `INFO` has `"starts": {"goals/glory": 30000}` (songs at 0 are left out).

## Sessions

A session is a saved show: the lanes, what is cued, Up next, Played, the start points and the match's own
values (as in the saved state, without the mixer). Sessions are files in `DATA/sessions/` (`NAME.rcp.json`,
the name in lower case with dashes, so they do not collide with the engine's), written by the same rules, each
with its `.bak`.

| Command | Reply |
|---|---|
| `SESSION INFO` | `201` and `{"name","modified"}` |
| `SESSION LIST` | `200`, newest first, a JSON line each: `{"name":"Final 3","saved":1766230000,"game":"1198283","score":[2,1]}` |
| `SESSION SAVE "name" [OVERWRITE]` | `202`; `403` when a session of that name exists (without OVERWRITE) or the name is not 1–60 characters with a letter or digit; `500 SESSION FAILED` when it cannot be written |
| `SESSION SAVE` | `202`: saves the current session again; `402` when it has no name yet |
| `SESSION LOAD "name" [FRESH]` | `202`; `404` for no such session; `403` while any lane has a song playing, paused or covered. FRESH starts a new game with it: Played cleared, the match 0–0, period 0, no clock and no OVR game |
| `SESSION NEW` | `202`: the lanes stay, everything in them goes (cue, Up next, Played, start points), the match from 0–0; `403` while a song plays |
| `SESSION DELETE "name"` | `202`; `404` for no such session |

Names match without regard to case, spaces or punctuation (`final 3` loads `Final 3`).

After LOAD and NEW every screen gets the whole state again (as in SUBSCRIBE, without `seq`, `rev`, `session`
and `warning`), and `MATCHINFO` on topic MATCH:

    101 STATE
    {"seq":8,"rev":20,"channels":{…},"match":{…}}

The state has `"session": {"name": "Final 3", "modified": false}`: the session loaded or saved last (null for a
new one), and whether the show differs from it. Starting a cued song is no change; its end is (it goes to Played).
When either changes:

    101 SESSION
    {"seq":9,"rev":21,"name":"Final 3","modified":true}

## Match and OVR

OVR is the Swedish federation's game reporting. RinkDJ never connects to OVR itself; it reads the public pages of
stats.swehockey.se: `/Game/Events/{id}` (goals with assists, penalties, timeouts, goalie changes, the score and,
when final, shots, saves, PIM and PP) and `/Game/LineUps/{id}` (numbers, names, lines, goalies, coaches, referees).

Commands (all on topic MATCH):

| Command | Reply |
|---|---|
| `MATCH INFO` | `201` and `{"game","ovr","home","away","score":[h,a],"period","clock","final","updated","stats"}` |
| `MATCH SET [SCORE h a] [HOME h] [AWAY a] [PERIOD p] [CLOCK mm:ss]` | `202`; `403` while OVR is connected (its data rules) |
| `MATCH GAME id` / `MATCH GAME OFF` | `202`: follow this game on OVR, or none |
| `MATCH LOG [n]` | `200` and the latest n events (all without n), oldest first, one JSON per line |
| `MATCH ROSTER` | `201` and `{"home","away","referees","linesmen"}`, each team `{"name","players":[{"number","first","last","position":"G\|D\|F","line"}],"coaches":[{"role","name"}]}`; `404` before the line-up is read |

Events:

- `MATCH`: an event added or corrected on OVR, `{"id","type","period","clock","team","details"}`. `type` is
  `goal` (details `score`, `situation` like `EQ`/`PP1`/`SH1`, `scorer`, `assists`), `penalty` (`penalty` as
  written, `minutes`, `player` or null for a team penalty, `reason`, `from`, `to`), `timeout`, `gk_in`, `gk_out`
  (`player`) or `other`. A player is `{"number","first","last"}`. A correction (an assist added, a penalty cut short
  by a power-play goal) comes again with the same `id`; an event taken back comes with `"removed":true` and no
  details. The `id` is the clock, the type and the team (and a count when they repeat), so it does not change
  when players are added.
- `MATCHINFO`: `{"score","period","clock","final"}` when one of them changes, by hand or from OVR.
  From OVR the clock is what the site shows over the score: the time within the period at the last report, not a
  running clock (the event clocks run over the whole game). The site sometimes leaves it out; the last one is kept.
- `OVR`: `{"connected":true|false}`: true at the first page read, false after 3 failed fetches in a row.

`SUBSCRIBE` and `INFO` (without an address) include the `MATCH INFO` object as `match`. The read-out text, in
Swedish or English, is built by the screen from these fields, not by the server.

**Poll rate.** The events page every 10 s, the line-up at the start and every 3 minutes until the game starts.
The site sends `cache-control: public,max-age=15`, and in a test on 2026-12-20 a change showed up about 10 s
(1–21 s) after its "Last update", with the goal and its assists in the same update. Asking faster gains nothing;
the cache is not bypassed. A finished game is read once a minute. The User-Agent is a plain `RinkDJ/0.1`.

**Privacy.** The players are often children. Their names are kept in memory only, for the game being followed,
and are never written to disk or to a log; the fetcher logs counts, times, event types and team codes. Test pages
use invented names only. Ask the federation (Svenska Ishockeyförbundet; the site is made with Impleo IT Solutions)
before spreading an app that reads the site automatically.

