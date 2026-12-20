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
  (`>` send, `<` expect, `@ +ms` time, `[name]` another screen, `rename`/`missing` for the media scanner,
  `ovr page|lineup FILE` and `ovr fail` for the OVR fetcher). The OVR pages in `tests/ovr/` have the site's
  structure with invented teams and people.
- `src/sound.rs`: the sound edge. It carries out the core's audio instructions: a voice per lane, fades as gain
  ramps, pause and resume with fades, duck × lane volume × master volume. Clip names go to files through `Locate`
  (the media scanner's index, or `Folder` in the tests). The device is behind a trait: rodio with feature `sound`,
  a fake in the tests.
- `src/server.rs` (feature `server`): TCP (5270) and WebSocket (5271, `/rcp`) on one hub.
- `src/media.rs` (feature `media`, on with `server`): the media folder scanner, its cache and the watcher.
- `src/config.rs` (feature `server`): `rinkdj.toml`.
- `src/spotify_edge.rs` (feature `spotify`): the SPOTIFY commands and Spotify lengths, done with the
  `rinkdj-spotify` crate (shared with the engine), and Spotify's player page served at `/spotify/player` on the
  WebSocket's port. The hub hands such work out as jobs; session files simulate Spotify.

Try it by hand (fake audio, demo clips):

    cargo run -p rinkdj-rcp --features server     # then: nc 127.0.0.1 5270, or a WebSocket to ws://127.0.0.1:5271/rcp

With sound, the clips being the files in the media folder (`goals/a` is `DIR/goals/a.mp3`; see below):

    cargo run -p rinkdj-rcp --features server,sound -- --sound --media DIR

Following a game on OVR (feature `ovr`; find the game's id on `/GamesByDate/YYYY-MM-DD/ByTime/15`):

    cargo run -p rinkdj-rcp --features ovr -- --ovr --game 1198283

Options: `--config FILE`, `--media DIR`, `--data DIR`, `--listen ADDR:PORT`, `--ws ADDR:PORT`, `--web DIR`, `--sound`,
`--ovr`, `--game ID`, `--spotify-sim`, `--spotify-client-id ID`, `--spotify-window`. They override the config file. Without a media folder, a few demo clips.

A browser screen can be served from the WebSocket port: `--web DIR` serves DIR's files, so `http://host:5271/` is
`DIR/index.html` while `ws://host:5271/rcp` stays RCP:

    cargo run -p rinkdj-rcp --features ovr -- --ovr --web DIR --ws 0.0.0.0:5271


With Spotify (feature `spotify`; the login is kept in DATA/spotify as the engine keeps it, DATA being
`~/.local/share/rinkdj`, `--data` or the config's data path, so an engine's login works here too):

    cargo run -p rinkdj-rcp --features spotify -- --sound --media DIR --spotify-client-id ID   # once; then without the ID
    cargo run -p rinkdj-rcp --features spotify -- --spotify-sim                                 # simulated, no sound

Don't run the engine and rinkdj-rcp with Spotify at the same time: they share the login folder, the player's
browser profile, the `rinkdj_spotify` sink and 127.0.0.1:8898, and each stops the other's browser at start.

Not built yet: LANE/SESSION/LOCK/BEGIN (answered 501).

## The media folder

As in CasparCG, songs are files in one folder on the server, and the server indexes it by itself:

- Every file under the folder ending in `.mp3`, `.flac`, `.ogg`, `.oga`, `.wav`, `.m4a`, `.aac` or `.opus` is a
  clip, named by its path without the extension: `goals/rock-the-rink.mp3` is `goals/rock-the-rink`. Hidden
  files and folders (a leading `.`) are skipped. When two files give the same name, the first in order is used.
- Title, artist and length come from the tags; a file without a title is named after the file. A file that
  can't be read is left out and tried again at the next scan (it may still be being copied).
- The index is cached in the data folder (`media-index.json`), keyed by path, size and modification time, so a
  restart reads only new and changed files.
- The folder is watched: a new, changed or removed file shows within 2 s (scanned once the folder has been
  quiet for 0.3 s, at most 1.5 s after the first change).
- A removed file's clip leaves `CLS`, and lanes that hold it report it `"missing": true`; `PLAY` of it answers
  404 and it stays cued. A file with the same content under another name (now or later) is the same clip,
  renamed: lanes and queues follow it to the new name. Content means SHA-256 over the size and the first and
  last 64 KiB, so it is cheap on big files and network shares.
- The sound edge finds a clip's file through the index (`MediaIndex::path`, its `Locate`).

### Proposed spec addition: the `MEDIA` event

Topic `STATE`. Sent when the media folder changed:

    101 MEDIA
    {"seq":7,"rev":12,"added":["goals/2027/rock-the-rink"],"removed":["pause/old"],"renamed":[{"from":"goals/rock-the-rink","to":"goals/2027/rock-the-rink"}]}

- `added`: clips new in `CLS` (new files, files back again, the new names of renamed files) and clips whose
  file changed (ask `CINF` again).
- `removed`: clips whose file is gone; they are missing now.
- `renamed`: the old name has left `CLS`; everything that held it now holds the new name.

After it, each lane holding a renamed, missing or returned clip sends `LOADBG` (its cue) and `QUEUE` again.
A cue or queue entry whose file is gone carries `"missing": true` in `LOADBG`, `QUEUE` and `INFO`; the key is
left out otherwise.

## rinkdj.toml

The server's settings, in the spirit of `casparcg.config`. Every key may be left out; command-line options
override the file. `rinkdj.example.toml` shows them all. Unknown keys are an error, so typos don't pass.

| Key | Default | |
|---|---|---|
| `paths.media` | none | The media folder. None: a few demo clips. `--media` |
| `paths.data` | `$XDG_DATA_HOME/rinkdj` or `~/.local/share/rinkdj` | The server's own files (the media index cache). `--data` |
| `rcp.address` | `127.0.0.1` | The address TCP and WebSocket listen on; `0.0.0.0` for other computers. `--listen`, `--ws` |
| `rcp.tcp_port` | `5270` | RCP over TCP. `--listen` |
| `rcp.ws_port` | `5271` | RCP over WebSocket. `--ws` |
| `[[channel]]` `id`, `output` | none | The sound output of each channel (not used yet). |
| `spotify.client_id` | none | The Spotify app the server plays through (not used yet). |
| `ovr.follow` | `false` | Follow a game on stats.swehockey.se (feature `ovr`). `--ovr` |
| `ovr.game` | none | The game to follow, its id on the site; else a screen sends `MATCH GAME ID`. `--game` |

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

**Spotify.** `spotify:track:<id>` clips play in lanes like files (fades, duck, volume, curve and pause act on
them the same way), through Spotify's web player in a browser the server starts, its sound tapped into the lane.

| Command | Reply |
|---|---|
| `SPOTIFY` | `201` and the status, `{"state","user","text","url","redirect","sim"}` |
| `SPOTIFY LOGIN` | `201` and the sign-in page's address; the status goes to `login` with it in `url`. `503` when no Spotify app is set up (`--spotify-client-id`) |
| `SPOTIFY CODE <redirect-url>` | `202` once Spotify is asked (the status then goes `connecting`, `ready` or `error`); `403` for an address that is not the login's (another login's, cancelled, or no code) |
| `SPOTIFY LOGOUT` | `202`; the login is forgotten |
| `SPOTIFY LINK <url\|uri>` | `201` and `[{"clip","title","artist","length"}]` for a track, an album or a playlist (200 tracks at most); `403` not a Spotify link, `404` nothing found, `503` not logged in or Spotify not reached |

`state` is `off` (no Spotify in this server), `out` (not logged in), `login` (waiting for the sign in), `connecting`,
`ready` or `error`; `text` says why, in words for the operator. The status comes as `101 SPOTIFY` on `STATE`
when it changes, and is `spotify` in the state of `SUBSCRIBE` and `INFO` (without an address). Every SPOTIFY command
but the status is `503 SPOTIFY FAILED` when the state is `off`. The server listens on 127.0.0.1:8898 for the
browser coming back from the sign in, when that browser runs on the server's machine; else a screen catches it
and passes it on with `SPOTIFY CODE`.

A Spotify track's length comes from Spotify the first time it is cued, queued or played (`LOADBG`, `PLAY`,
`QUEUE ADD`), so that reply waits for Spotify; then it is kept, as are the tracks `SPOTIFY LINK` gives (`CINF`
knows them, `CLS` does not list them). A track Spotify does not know is `404`; `503` when Spotify cannot be asked.

Only one Spotify track can sound at a time (one stream per account):

- **The dip.** A Spotify track that starts while another plays (in any lane, also its own) cannot mix with it: the
  other fades out over half the MIX (a covered resume lane too, without the usual 800 ms at least), then the new one
  fades in over the other half. Its `PLAY` event has `"mix":"dip"`. A Spotify track playing on another channel ends
  `REPLACED`. A RESUME of a Spotify lane while another plays dips the same way (`"mix":"dip"` in `RESUME`).
- **The hot cue.** One Spotify cue is hot (`"hot":true` in `LOADBG` and the lane's `background`): the server holds
  it loaded and paused at its point whenever no Spotify track sounds, so its `PLAY` starts in a few ms rather than
  150–550 ms. A Spotify cue made by `LOADBG`, `QUEUE ADD`, `NEXT` or `PREV` becomes the hot one, and the lane that
  was hot gets a `LOADBG` with `"hot":false`; a cue from the queue after a song ends becomes hot only when no other
  lane holds a hot Spotify cue. Local clips are always hot.
- A Spotify track that cannot play ends `FAILED` as a file does, also when Spotify stops it later.

## Match and OVR

OVR is the Swedish federation's game reporting. RinkDJ never connects to OVR itself; it reads the public pages of
stats.swehockey.se: `/Game/Events/{id}` (goals with assists, penalties, timeouts, goalie changes, the score and,
when final, shots, saves, PIM and PP) and `/Game/LineUps/{id}` (numbers, names, lines, goalies, coaches, referees).

Commands (all on topic MATCH):

| Command | Reply |
|---|---|
| `MATCH INFO` | `201` and the match state (below) |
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
- `MATCHINFO`: see below, when one of its fields changes, by hand or from OVR.
- `OVR`: see below, when one of its fields changes. `connected` is true at the first page read, false after 3
  failed fetches in a row.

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

### Proposed additions to the spec: the first RCP screen

Not in the spec doc yet; built so a browser screen can follow a game with RCP alone.

**Read marks**, shared by every screen, in memory only like the names:

    MATCH READ <event id>     → 202 MATCH OK; 404 MATCH ERROR for an id not in the game
    MATCH UNREAD <event id>   → 202 MATCH OK

Every MATCH event object (the `MATCH` event, `MATCH LOG`, the state's `events`) has `"read"` (false when new)
and `"changed"`. READ and UNREAD send the event again as `101 MATCH` with the new `read` (same id, the rest as
before) to every screen subscribed to MATCH. A correction of a read event keeps `"read":true` and has
`"changed":true` (the screen shows "ASSIST ADDED"/"CHANGED"); the next READ clears `changed`, as does UNREAD.
A correction of an unread event stays unread. A removed event has `read` as it was and `changed` false. The marks
go when another game is followed.

**The day's games:**

    MATCH GAMES [YYYY-MM-DD]  → 201 MATCH OK, then one JSON line:
    [{"id":"1195846","time":"10:30","home":"…","away":"…","league":"U14F Grupp B","arena":"…","status":"final|live|later"}]

Today (local time) without a date. Read from `/GamesByDate/{date}/ByTime/15` (15 is Stockholm) when asked and
the list is older than 60 s; by start time. `league` is the group heading without the district. Only games with
an events page are listed (the others cannot be followed). The list shows a result only for a finished game, so
`status` is `final` with a result (or for an earlier day, or 3 hours after the start), `live` once the start
time has passed, `later` before. `501 MATCH FAILED` without the `ovr` feature; `500 MATCH FAILED` when the site
could not be read; `403` for a date that is not one.

**The poller.** `MATCH GAME <id>` starts following a game, `MATCH GAME OFF` stops. `OVR` and the state carry

    {"game":"1195846"|null,"polling":true|false,"connected":true|false,"last_update":"2026-12-20 10:10:18"|null}

`polling` is true when a game is set and the fetcher runs (`--ovr`); `last_update` is the site's "Last update"
of the last page read. `OVR` is sent when one of them changes (so at every new "Last update").

**MATCHINFO** is

    {"score":{"home":2,"away":1},"period":2,"clock":"33:10","final":false,
     "home":{"name":"Testby HC","code":"TBY"},"away":{…},
     "penalties":[{"team":"TBY","side":"home|away","number":"44","minutes":2,"start":"31:52","end":"33:52"}]}

`clock` is the total game time (`27:00` is 7 minutes into the 2nd period), as the event clocks are: the site
shows the time within the period over the score, and the periods before are added; it is never before the last
event. It moves only when the site reports (or by hand), and is null after the game. `period` is 1–3, `"OT"` from
the 4th on, 0 before the game. `home`/`away` are null until a page is read. `penalties` are the penalties that have
started and whose `end` (the event's span, as OVR shortens it after a power-play goal) is after `clock`; none
after the game. `number` is null for a team penalty, `side` null when the team code is neither team. The screen
counts down from `end`. `MATCH SET CLOCK` sets the total game time.

**The match state** (`MATCH INFO`, `match` in `SUBSCRIBE`/`INFO`) is MATCHINFO's fields and OVR's, and
`"ovr"` (= `connected`), `"updated"` (= `last_update`), `"stats"` (on a final page) and `"events"` (every event,
oldest first, with `read` and `changed`).

**Web files.** `rinkdj-rcp --web DIR` serves DIR as static files on the WebSocket port (`/` is DIR/index.html);
`/rcp` stays the WebSocket.
