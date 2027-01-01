# ovdj-engine

The OV DJ Control Protocol (OVCP) core, draft 0.1: a CasparCG/AMCP-style text protocol. This file describes
it as it is built. The first draft was a document outside the repository, "OV DJ Control Protocol (OVCP) specification".

It was the Rink Control Protocol (RCP) before (#307). The words and the ports are the same. The WebSocket path is `/ovcp`, and `/rcp`
still works, with a line in the log. The server gives its files their new names at the first start (`rcp-state.json` is
`ovcp-state.json`), and reads `[rcp]` in `default.toml` as `[ovcp]`. An older server does not find the files after that.

- `src/line.rs`: lines to commands (quotes, escapes, `REQ`).
- `src/core.rs`: lanes as layers (a higher layer covers a lower one; resume lanes are suspended and come back),
  what each lane holds (the cue, the songs waiting behind it, Played), AUTO, mixer levels. No network, disk or sound: it takes the time and gives events and audio instructions.
- `src/hub.rs`: replies and framing, `REQ` replies remembered for 60 s, subscriptions, `seq` and `rev`, `HELLO` takeover.
- `src/gametype.rs`: game types (#49), the lanes of a game and their playlists as a JSON file: read, checked,
  loaded all or nothing, and made from the lanes as they are.
- `src/game.rs`: the match (score, period, clock, the OVR game followed) and the MATCH commands and events.
- `src/feed.rs`: the game feed (#467): a game's events, line-up and state as plain data, whichever site has it, and two readings
  compared. `src/ovr.rs` (stats.swehockey.se), `src/profixio.rs` and `src/genius.rs` parse a site's pages into it, with
  `src/html.rs`. No I/O. `src/feed_fetch.rs` (feature `ovr`) fetches them.
- `src/script.rs` and `tests/sessions/*.ovcp`: session files played with a fake clock and fake audio
  (`>` send, `<` expect, `<= name` keep a line as `$name`, `@ +ms` time, `[name]` another device, `rename`/`missing` for the media scanner,
  `ovr page|lineup FILE` and `ovr fail` for the OVR fetcher, `restart` for a restart from the saved state,
  `[name] remote` for another device, `pin` and `<$ key` for pairing). Nothing is built in, so a
  file starts with its setup: `channel N` (a channel of the venue), `lane ch-layer "Name" [RESUME|AUTO|MIX|LOOP …]`
  (a lane there at the start, as `LANE ADD` takes it), or `setup standard` (channels 1 and 2 and the lanes of a
  normal match, the ones built in before #47); none is a server with no channels. The OVR pages in `tests/ovr/`
  have the site's structure with invented teams and people.
- `src/watch.rs`: one more device and an ear in every session file (#160). The device goes by the events alone; after every
  line it, what the audio instructions make sound and the server's state must agree, and `restart` must keep the lanes.
  `tests/long_games.rs` plays whole games of made-up commands from two desks that way, the same ones every time; others with
  `GAMES=1500 SEED=1000 cargo test --release -p ovdj-engine --test long_games`. A failure is shown as the fewest lines that still fail.
- `src/sound.rs`: the sound edge. It carries out the core's audio instructions: a voice per lane, fades as gain
  ramps, pause and resume with fades, duck × lane volume × master volume. Clip names go to files through `Locate`
  (the media scanner's index, or `Folder` in the tests). The device is behind a trait: rodio with feature `sound`,
  a fake in the tests.
- `src/state.rs`: what is kept on disk, the state (DATA/ovcp-state.json) and the sessions (DATA/sessions), through the
  save rules of the `ovdj-store` crate (`store/`). The hub reaches the disk through a
  `Store`: `DiskStore` in the server (`src/disk.rs`, with the play log's file and the venue's scripts), `MemStore` in the tests.
- `src/playlog.rs`: the play log (#232), its hash chain, the export and the check. The hub gives it every change of the lanes.
  In every made-up game it is compared with the lanes after each step.
- `src/mcp.rs` (feature `mcp`): [MCP](#mcp-planning-with-a-language-model-318), for a language model that helps with planning.
- `src/handle.rs` (feature `server`): the way to the hub for every edge: its lock, the clock, and who gets which line.
- `src/server.rs` (feature `server`): TCP (5270) and WebSocket (5271, `/ovcp`) on one hub; the WebSocket's Origin check.
- `src/awake.rs`: keeps the computer from going to sleep while a song plays or a game is on (#767).
- `src/health.rs`: how the computer, the sound, the network and the game are, now and for a while back (see `HEALTH` below); pure. `src/vitals.rs`
  (feature `server`) asks the computer itself, once in 10 s.
- `src/pair.rs`: pairing devices from other computers: the PIN, the tokens (see "Pairing" below).
- `src/media.rs` (feature `media`, on with `server`): the media folder scanner, its cache and the watcher.
- `src/config.rs` (feature `server`): `default.toml`, the venue (see below).
- `src/notice.rs` (feature `notice`, on with `ovr`): tells an address when something goes wrong (see "Notices" below).
- `src/spotify_edge.rs` (feature `spotify`): the STREAMING commands for Spotify and Spotify lengths, done with the
  `ovdj-spotify` crate (`spotify/`), and Spotify's player page served at `/spotify/player` on the
  WebSocket's port. The hub hands such work out as jobs; session files simulate Spotify.

Try it by hand (fake audio, demo clips; the venue from `default.example.toml`, channels 1 and 2 with no lanes):

    cargo run -p ovdj-engine --features server -- --config ovcp/default.example.toml
    # then: nc 127.0.0.1 5270, or a WebSocket to ws://127.0.0.1:5271/ovcp, and add lanes:
    # LANE ADD 1-20 "Break music" RESUME ON AUTO ON LOOP ON

With sound, the clips being the files in the media folder (`goals/a` is `DIR/goals/a.mp3`; see below):

    cargo run -p ovdj-engine --features server,sound -- --sound --media DIR

Following a game on OVR (feature `ovr`; find the game's id on `/GamesByDate/YYYY-MM-DD/ByTime/15`):

    cargo run -p ovdj-engine --features ovr -- --ovr --game 1198283

`--ovr` takes the game time and the match data from OVR, as `[gametime.ovr]` and `[matchdata.ovr]` in `default.toml` do, at
the first start only (no saved state yet); after that the server keeps what was last set with `MATCH GAMETIME` and
`MATCH MATCHDATA` (see "Match and OVR").

Options: `--config FILE`, `--media DIR`, `--data DIR`, `--listen ADDR:PORT`, `--ws ADDR:PORT`, `--web DIR`, `--sound`,
`--ovr`, `--game ID`, `--spotify-sim`, `--spotify-client-id ID`, `--spotify-window`. They override `default.toml`. Without a media folder, a few demo clips.

A browser screen can be served from the WebSocket port: `--web DIR` serves DIR's files, so `http://host:5271/` is
`DIR/index.html` while `ws://host:5271/ovcp` stays OVCP:

    cargo run -p ovdj-engine --features ovr -- --ovr --web DIR --ws 0.0.0.0:5271

Another device must then be paired once: the server prints a PIN in its log (see "Pairing").

The state and the sessions are kept in the data folder (`--data DIR`, default `$XDG_DATA_HOME/ovdj`).

With Spotify (feature `spotify`; the login is kept in DATA/spotify, DATA being
`~/.local/share/ovdj`, `--data` or the config's data path):

    cargo run -p ovdj-engine --features spotify -- --sound --media DIR --spotify-client-id ID   # once; or write it in Setup › Spotify
    cargo run -p ovdj-engine --features spotify -- --spotify-sim                                 # simulated, no sound

Don't run two ovdj-engine with Spotify on one computer: they would share the login folder, the player's browser
profile, the `ovdj_spotify` sink and 127.0.0.1:8898, and each stops the other's browser at start.

Not built yet: LOCK/BEGIN/COMMIT/DISCARD/KILL (answered 501).

## Connections: heartbeat, acknowledgements, slow lookups

- **Silence closes.** A connection that sends nothing for 15 s (not a line, not a WebSocket frame) is closed, so a
  half-open socket (a phone gone off the Wi-Fi) does not linger as a device that is "there". A device sends
  `PING` every few seconds (the web screen every 2 s); by hand with `nc`, send a line now and then. Accepted
  sockets (TCP and WebSocket) also have TCP keepalive on (5 s idle, then every 2 s).
  The rule is the same for every connection: the server's own machine, a paired device, and one that has not
  paired yet (`PING` is allowed before pairing, so a device showing its pairing view stays connected).
  On the web ports and MCP's the same 15 s hold for what is no WebSocket (#864, #865): a request has to be whole up to its body, the next one
  has to begin, and something of the answer has to be taken (within a minute where the system does not say how much is left: every one but Linux). MCP's connections are counted with the others: 64 from one other computer, 256 from
  all of them.
- **Acknowledgements.** Every command a device sends should carry `REQ id`; its reply is `RES id …`. The reply to
  each id is remembered for 60 s per device (its `HELLO` name, else its connection), so a command resent with
  the same id after a reconnect runs once and gets the first reply again (or gets it when it comes, while the
  first one still waits for Spotify). A device keeps its `HELLO` name over
  reconnects and reloads.
- **Slow lookups.** A command that has to read another site (`MATCH GAMES`, when the day's list is older than
  60 s) is run beside the connection's later commands, with an 8 s limit: they are answered at once, and its
  reply comes when it is done, possibly after theirs (match by `REQ`). Spotify's lookups (`STREAMING LINK`, and a
  `spotify:` clip's length) are jobs of the Spotify edge, beside the commands too, with the same 8 s limit (then
  `503`). The OVR poller has its own task and never runs on a connection.

## Refusals say why

A refusal is a code, the command's name and `ERROR` (`FAILED` from 500 on), and then the reason in words (#372):

```
> LANE REMOVE 1-20
< 403 LANE ERROR Break music is playing, paused or covered: stop it first
```

- The code is what a program goes by; the words are for people and may change. After `MESSAGES IDS` they are a message with an
  ID, which a device shows in its own language. A few refusals that no person meets have the code alone.
- A command that is refused has changed nothing.
- The reply is one line also when the command had a line break in it, and it has its `RES` number also when the line had an open quote.
- `MIX` is 0 to 60 000 ms everywhere, as in a game type. In a name, a control character is a blank, and a character
  that cannot be seen is left out.
- A `.ovcp` session file may leave the reason out: `< 403 LANE ERROR` is that refusal whatever it says.

## Operator safety

- A covered song plays on while it fades out, and goes on from where it fell silent: that is the `position` in `SUSPEND`, and
  in `PAUSE` for a song that `STOP … MIX` holds. `RESUME` has `"paused":true` when the song comes back paused, and
  `"alongside":true` when a press started it with others of its group (`WITH`).
- `PAUSE` and `RESUME` say what they want: `PAUSE` of a paused lane and `RESUME` of a playing one answer `202`
  and change nothing (no event). Two devices pressing Pause at once cannot cancel out, as a toggle would.
- **Fade out and Stop now** are one `STOP` per lane (a STOP takes one lane, see "The lane model"): `STOP
  ch-layer MIX 800` on every sounding or covered lane for Fade out, `MIX 0` for Stop now, the lowest layer
  first. Devices offer both, the instant one set apart.
- **STOP never starts anything.** It ends the lane's song and leaves the next one cued for the next press, also
  on an AUTO lane, so Fade out leaves silence. A song that ends with nothing after it leaves the lane empty.
- **The score by hand:** `MATCH SET HOME n` / `AWAY n` (absolute, so two devices correcting at once agree), refused
  with `403` while OVR is connected (its data rules then).
- **New game:** `SESSION RESTART`; `403` while a song plays (stop first).

## The media folder

As in CasparCG, songs are files in one folder on the server, and the server indexes it by itself:

- Every file under the folder ending in `.mp3`, `.flac`, `.ogg`, `.oga`, `.wav`, `.m4a`, `.aac` or `.opus` is a
  clip, named by its path without the extension: `goals/rock-the-rink.mp3` is `goals/rock-the-rink`. Hidden
  files and folders (a leading `.`) are skipped. When two files give the same name, the first in order is used.
- Title, artist and length come from the tags; a file without a title is named after the file. A file that
  can't be read is left out and tried again at the next scan (it may still be being copied).
- The index is cached in the data folder (`media-index.json`), keyed by path, size and modification time, so a
  restart reads only new and changed files.
- The server waits at most 1 s for the folder to be read, then listens and reads on (a first start with a big folder, or
  one on a slow disk). Until then it has the songs of its last run; `PLAY` of one not seen yet is `404`, and lanes do not call
  it missing. The state has `"reading": {"read": 120, "of": 2000}` (new and changed files; `of` 0: not known yet), and STATE gets
  `READING` with the same twice a second. At the end comes `READING {"read": null}`, then `MEDIA` if anything changed,
  and `LOADBG` and `WAITING` of the lanes with songs that came or are not there.
- Files are read without holding up what plays: a song starts at once also while many new ones are copied in.
- The folder is watched: a new, changed or removed file shows within 2 s (scanned once the folder has been
  quiet for 0.3 s, at most 1.5 s after the first change).
- A removed file's clip leaves `CLS`, and lanes that hold it report it `"missing": true`; `PLAY` of it answers
  404 and it stays cued. A file with the same content under another name (now or later) is the same clip,
  renamed: lanes follow it to the new name, and so does a session or a game type saved before, when it is loaded (#383). Their
  files are not written again: the server keeps the old names (`"renamed"` in its state) until another file has one. Content means SHA-256 over the size and the first and
  last 64 KiB, so it is cheap on big files and network shares.
- The sound edge finds a clip's file through the index (`MediaIndex::path`, its `Locate`).

### Proposed spec addition: the `MEDIA` event

Topic `STATE`. Sent when the media folder changed:

    101 MEDIA
    {"seq":7,"rev":12,"added":["goals/2027/rock-the-rink"],"removed":["pause/old"],"renamed":[{"from":"goals/rock-the-rink","to":"goals/2027/rock-the-rink"}]}

- `added`: clips new in `CLS` (new files, files back again, the new names of renamed files) and clips whose
  file changed (ask `CINF` again); also streaming tracks whose cover (`"art"`) was found later (#82).
- `removed`: clips whose file is gone; they are missing now.
- `renamed`: everything that held the old name now holds the new one. They are all at once: songs numbered anew can give `1` → `2` and `2` → `3`,
  and a name that another song has now is in `added` too, not in `removed` (#860). A song that was edited while a copy of it as it was is put
  beside it keeps its name.

After it, each lane holding a renamed, missing or returned clip sends `LOADBG` (its cue) and `WAITING` again.

**Style, tempo and when it was added (#134).** `CINF` also has `"isrc"` (the recording's code, from the tag, #176), `"composer"` and `"label"` (#232), `"style"` (the genre tag: ID3 `TCON`, Vorbis `GENRE`, MP4
`©gen`; the first of several), `"tempo"` (whole beats a minute) and `"added"` (Unix seconds), each left out when it is
not known. The tempo is the file's BPM tag, else measured in the background in the same reading as the loudness; a song
goes as well at half or twice its tempo, so a slow or very fast one may be given the other. A streaming service's songs
are never measured and have neither style nor tempo. `added` is when the server first saw the file, or the file's own
time when it was there at the first scan; for a streaming track, when it was looked up.

    MEDIA LIST                     → 200 MEDIA OK, then every file as CINF gives it, one a line, by name

    MEDIA BEATS <clip>             → 201 MEDIA OK, then {"clip","beats"}: each beat, ms from the file's beginning (#406); empty when
                                     none are known: not measured yet, a song without a beat, or a Spotify song. 404 for no such clip

    MEDIA EXPORT <venue>           → 201 MEDIA OK, then the songs the server holds as one JSON object (#177)

The export is for a DJ who plans somewhere else, such as at home; the device that asks saves it to a file.
`{"format":"ovdj-songs","version":1,"venue","made","songs":[{"clip","title","artist","length","isrc","mark"}]}`: `made` is
Unix seconds, `mark` the file's own mark (from its content, the same under another name), and `artist`, `isrc` and `mark`
are left out when there is none. It has only what the files say: no Spotify track, and not the ones confirmed for files here.
`503` while the music folder is read for the first time.

**The songs of a venue, planned with at home (#178).** A list that `MEDIA EXPORT` made is read on the DJ's own server:

    VENUE IMPORT {json}            → 201 VENUE OK, {"venue","made","songs"}: in place of that venue's older list; it is planned
                                     for from now. 403 when it is not such a list
    VENUE LIST                     → 200 VENUE OK, one {"venue","made","songs"} a line, "using": true for the one planned for
    VENUE USE <name>|NONE          → 202; 404 no such venue
    VENUE REMOVE <name>            → 202; 404 no such venue

A portable kit's update (#490); `501 UPDATE FAILED` on every other server:

    UPDATE                         → 201 UPDATE OK, {"state","version","from","why","by":"screen"|"stick","at","running","arch","port","quiet"}
    UPDATE INSTALL                 → 202; 403 unless one is `ready`. It is installed when nothing plays and no game is on
    UPDATE LATER                   → 202; 403 unless one is `waiting`. It stays, `ready`

The states are `none`, `checking`, `ready`, `waiting`, `installing`, `restarting`, `updated`, `back` and `refused` (with `why`); each change is
`101 UPDATE` with the same but `quiet`. The file is sent to the web port (`port`): `POST /update`, with `Authorization: Bearer TOKEN` from a
device that is paired. `200 {"ok":true}` when the kit has all of it, and installs it as after `UPDATE INSTALL`; else `{"error":"…"}`.

A portable kit's network (#147); `501 NETWORK FAILED` on every other server. For a device with full access:

    NETWORK                        → 201 NETWORK OK, {"wifi":"own"|"venue","own","venue","password","address","country","new"}
    NETWORK SCAN                   → 201 NETWORK OK, [{"name","signal","needs":"nothing"|"password"|"login"}], the strongest first
    NETWORK OWN ["name" "password"] [COUNTRY SE] → 202; 503 while it is being changed already. The kit makes its own network;
                                     403 and why for a password that is among the first to be guessed (#668)
    NETWORK JOIN "name" ["password"] [COUNTRY SE] → 202, as above. It joins that network; if it cannot, its own comes back

How loud a box's sound card is (#736); `501 OUTPUTLEVEL FAILED` on every other server. For a device with full access:

    OUTPUTLEVEL                    → 201 OUTPUTLEVEL OK, {"level"}
    OUTPUTLEVEL HEADPHONES|MIC|LINE-10|LINE+4 → 202 when the sound card has it, after a fade of a second; 500 when it did not take it

`level` is the word in small letters. A change is `101 OUTPUTLEVEL {"level"}` on `STATE`, also when it was made on the box itself
(`ovdj-kit level`), and `outputlevel` in the state is `{"level"}`, null on a server that is no box. How many volts each gives is the box's
own to know (`packaging/kit/levels`).

About `NETWORK`: the `202` comes about a second before the network changes. What came of it is `101 NETWORK {"wifi","own","venue","address","country","new","error"}` on
`STATE`, and `network` in the state (null on a server that is no kit); neither has the password. `NETWORK` alone answers with the password, and with `qr` (#764), a QR code (as `PAIR LINK` has it) by which a phone
joins the kit's own Wi-Fi: null on a venue's network. `country` is
the two letters that say which Wi-Fi channels may be used; without `COUNTRY` it stays. `new` is true while the kit has the network it made
at its first start: nobody has chosen one, and a device may offer to (#641). `ovdj-kit answer` does the
work as root, on `/run/ovdj-kit.sock` (`ovcp/src/kit.rs`).

A change comes as `101 VENUE {"venues":[…]}` on `STATE` (ask `MEDIA LIST` and `STREAMING TRACKS` again); the lists are under
`venues` in the state while there are any. They are kept in `DATA/ovcp-venues.json`, with nothing of Spotify's in them.

A venue's song is the clip `venue:<mark>`, after its file's mark at the venue; `MEDIA LIST` and `CINF` have it (`CLS`, the music
folder, does not), unless the same file is here. It goes into lanes as any song. It is heard here through the Spotify track the
DJ confirms for it (`STREAMING FIND`, `STREAMING MATCH`), and is a Spotify song as far as playing goes: one at a time, dipped, never
measured. Its length stays the venue's file's. Until a track is confirmed its cue has `"unmatched": true`, `PLAY` is `404` and an
AUTO lane goes past it.

`"away": true` in `CINF`, `MEDIA LIST` and `STREAMING TRACKS`: the venue planned for does not have this song. It is something to
show, never a refusal.

and on `STATE`, when a file's tempo has been measured:

    101 TEMPO
    {"seq":8,"rev":12,"clip":"goals/rock-the-rink","tempo":142}
A cue or waiting entry whose file is gone carries `"missing": true` in `LOADBG`, `WAITING` and `INFO`; the key is
left out otherwise.

## default.toml: the venue

As in CasparCG, the server's setup describes the **venue**, and nothing is built in. The **game type** (the lanes
and what is prepared in them) is not a server setting: a device loads it (`GAMETYPE LOAD`, see "Game types"), and
the server keeps it in its saved state.

| | What | Where | How it changes |
|---|---|---|---|
| Venue | Channels and their outputs, ports, the media folder, OVR, the Spotify app | `default.toml` on the server | Edit the file and restart Engine |
| Game type | Lanes, what they hold, AUTO/MIX/LOOP/RESUME | Loaded from a device | OVCP commands while the server runs |

- The server reads `$XDG_CONFIG_HOME/ovdj/default.toml` (`~/.config/ovdj/default.toml`) at startup;
  `--config FILE` reads another file instead (which must be there). There is no OVCP command to load a setup:
  changing channels or outputs needs a restart.
- A mistake in the file stops the server at start, with exit code 78 and what is wrong last in the log. The user service then does not
  start it again (#451); after every other fault it does, 2 s later, for as long as it takes: a crash in a game, a taken port, an
  output or a media folder that is not there yet.
- **Nothing built in.** Without the file, or with a file that has no `[[channel]]`, the server starts with no
  channels and no lanes, opens no sound device, and says so in its log and in the state (`setup`, below).
- `[[channel]]` tables make the channels: `id` (1 and up, each once), its sound outputs (`output = "name"`, or
  `outputs = [{ name = "…", muted = true }, …]`; see "Sound outputs" below) and `mono`. Any number of channels:
  channel 3 and up work.
- **The operator's headphones** (#215): `[pfl]`, with `outputs` as a channel's and `blend`; see "The headphones (PFL)" below.
  They need outputs of their own: one that a channel has too stops the server at start.
- **The desks are an output** as a sound card is: `{ network = "desks" }`, on `[pfl]` or on a channel (then a desk hears what the
  arena does). It is one output, so only one of them has it. See "Sound over the network".
- **No lanes in the file.** They come from the game type, or from the saved state: a saved state's lanes win over
  a fresh start, so after a restart the lanes are back; only a new state starts with none. Lanes saved on a
  channel the venue no longer has are left out, with a `WARNING`.
- **Channels have no priority between them.** Priority is between the layers within a channel. Channels on the
  same output are mixed, each with its own master volume and duck. The one exception: Spotify plays one track at
  a time, so a Spotify track on one channel ends one on another (see "Spotify").
- An invalid file stops the server at start with an error that names the line and the key. Unknown keys are an
  error, so typos don't pass. Every key may be left out; command-line options override the file.
  `default.example.toml` shows them all (channels 1 and 2 on the default output), and can be used as it is.

The state in `SUBSCRIBE` and `INFO` has `"setup": {"file": "/home/op/.config/ovdj/default.toml", "message": null}`:
the file the venue came from (null: none), and, when it set up no channels, a message for the devices to show
instead of an empty page (`"No channels set up: add [[channel]] to … and restart Engine"`). `LANE ADD` on a
channel the venue lacks is `401 LANE ERROR channel 3 is not in Engine's setup (default.toml)`.

| Key | Default | |
|---|---|---|
| `paths.media` | none | The media folder. None: a few demo clips. `--media` |
| `paths.data` | `$XDG_DATA_HOME/ovdj` or `~/.local/share/ovdj` | The server's own files (the media index cache). `--data` |
| `ovcp.address` | `127.0.0.1` | The address TCP and WebSocket listen on; `0.0.0.0` for other computers. `--listen`, `--ws` |
| `ovcp.tcp_port` | `5270` | OVCP over TCP. `--listen` |
| `ovcp.ws_port` | `5271` | OVCP over WebSocket. `--ws` |
| `ovcp.origins` | `[]` | Web pages (`"http://host:port"`) that may open the WebSocket besides the server's own pages and pages on its machine |
| `[[channel]]` `id`, `name`, `output` or `outputs`, `mono` | none | The venue's channels, what the devices call them (`Channel 1`), their sound outputs (each with `name`, or `network = "desks"`, and `muted`) and mono (`false`). No channels: no lanes |
| `[pfl]` `outputs`, `blend` | no table | The operator's headphones: their outputs, and how much of the arena is mixed in at the first start (`0.0`). No table: none |
| `spotify.client_id` | none | The Spotify app the server plays through (not used yet). |
| `[gametime.ovr]` | no table | OVR feeds the game time (score, period, clock, penalties) at the first start, before there is a saved state (feature `ovr`); later starts keep what `MATCH GAMETIME` set. `--ovr`: both |
| `[gametime.gpio]` | no table | The arena's scoreboard on a GPIO of this computer (#533): `pin` (`27`, the GPIO's number), `running` (`"low"`: the level while the clock runs, or `"high"`), `debounce` (`20` ms), or `file`, a file with `1` while the clock runs, else `0`, in place of a pin. Read at every start, as it says what is wired; alone it also feeds the game time at the first start. The engine's user has to be in the group that may read the GPIOs (`gpio`) |
| `[matchdata.ovr]` | no table | OVR feeds the match data (events, line-ups); `MATCH MATCHDATA` |
| `ovr.district` | `15` | The district whose games `MATCH GAMES` lists, its number on the site; 15 is Stockholm |
| `ovr.game` | none | The game to follow at the first start, before there is a saved state, its id on the site; later starts keep what `MATCH GAME` chose. `--game`: at every start |
| `[gametime.profixio]`, `[gametime.genius]`, `[matchdata.…]` | no table | As with `ovr`, from another site (#467); all tables name the same one |
| `profixio.organisation` | `"SHF"` | The federation whose games are listed: `SHF` (handball) or `SBBF` (basketball) |
| `profixio.club`, `profixio.venue` | none | Only this club's games, or this hall's: their numbers on the site |
| `genius.competitions` | `[48974, 49288]` | The leagues whose games are listed; new numbers each season |
| `profixio.game`, `genius.game` | none | As `ovr.game` |

### Notices (#404)

`[notice]` names an address that is told when something goes wrong while nobody looks at a screen. Without it nothing is sent.

```toml
[notice]
url = "https://ntfy.sh/a-long-name-nobody-guesses"
arena = "The Ice Hall"
```

With [ntfy](https://ntfy.sh) it comes to a phone: install its app and subscribe to the same name. Whoever knows the name can read what is
sent there and send to it, so choose a long one; the server never writes it to its log. `format = "json"` is for a webhook: an object
with `text`, `arena`, `what` (the message's ID) and `time`. `language` is `"en"` or `"sv"`.
A portable kit opens no connection to other devices on its networks (#918), so there the address has to be on the internet.

| What happened | `what` |
|---|---|
| The server started again without having been stopped: a crash, or a power cut | `notice.crash` |
| An output that worked is lost | `notice.output` |
| OVR stopped answering while the game it follows is played | `notice.ovr` |
| A script failed and was switched off | `notice.script` |

A notice has the arena's name, the time and what happened, and never a song or a person. The same is not told again within 10 minutes. One
that does not get through, as when the network is gone too, is tried 5 times over about a quarter of an hour. The crash is known by the
file `running` in the data folder, which a proper stop takes away. A server that nobody starts again tells of nothing.

## Sound outputs (#58)

Each channel plays on one or more outputs, as CasparCG's consumers: its mix goes to every one of them.

```toml
[[channel]]
id = 1
mono = true            # both sides of a song to one: for a PA that takes one cable
outputs = [
  { name = "alsa_output.usb-Focusrite_Scarlett_2i2_USB-00.analog-stereo" },
  { name = "default", muted = true },     # a standby: open and in step, but silent
]

[[channel]]
id = 2
output = "default"     # one output: the same as outputs = [{ name = "default" }]
```

- **Names.** `default` is the system's default output. Any other is a device as `ovdj-engine --list-outputs`
  prints it: its id (first, stable over reboots and re-plugging: use this one) or its description in brackets
  (`Scarlett 2i2 USB`; the server keeps the id it stands for). The list comes from the sound server (PipeWire or
  PulseAudio, through cpal's PulseAudio host), so a connected Bluetooth speaker is there (`bluez_output.…`); on a
  machine without a sound server it is ALSA's devices. A name that is no output stops the server at start with
  the list of outputs found, unless it looks like an id (`alsa_output.…`, `bluez_output.…`): a device that is
  not plugged in yet starts `missing`.
- **Every output is opened at start**, so a missing standby shows before the game. Channels that name the same
  device are mixed into one stream there, each with its own master volume and duck.
- **A muted output gets silence, not nothing**: its stream stays open (a Bluetooth speaker stays connected) and
  the song moves on there too, so unmuting it makes the music heard from where it is, with no restart.
- **Health per output**: `ok`, `missing`, `lost`; a missing or lost output is tried again every 2 s, and as soon as its
  device is there again (looked for every 0.5 s), and comes back on
  the same device. A device that goes from the sound server's list is `lost` within half a second, even when the
  sound server moved its stream elsewhere without a word. The channel is heard while one unmuted output is `ok`.
- **How quick** (#279): `[sound] buffer = 256` hands an output that many samples at a time (64 to 8192; left out about 2048, as
  before). Fewer is quicker from a press to the sound: on the NUC about 190 ms with 2048, 50 ms with 512, 30 ms with 256 (#274);
  too few for the computer, and it crackles. The arena's songs in the headphones (`MIXER … PFL ON`, `PFL BLEND`) are then closer to
  the arena too: about 20 ms behind instead of 50 to 80. A device that does not take the number plays with the usual one, and the log
  says so.
- **Gaps** (#279). When the computer is late with the next samples the sound has a gap. The server notices it, for each of the
  computer's own outputs: a line in its log, and `"dropouts": n` for the output in `OUTPUT` and the state, how many since the start
  (left out while there is none). At most one is counted a second. If they come, make `[sound] buffer` larger.
- **No automatic fallback.** The server never unmutes, mutes or moves an output by itself: a device does (#60).
- **Drift.** Each device has its own clock, so two outputs of a channel drift apart a little over a game (a few
  ms): fine for a standby, not meant for two speaker systems in step. A Bluetooth output is about 0.2 s behind a
  wired one.
- **Spotify** plays on its channel's outputs as a file does: its tapped sound is one more voice of the channel.
- **The server's own sound only.** Other programs and system notifications are not OV DJ's business: keep them
  off the PA's output (another default output, or notifications off).
- Changing outputs means editing `default.toml` and restarting; a mute set over OVCP lasts until the next start.

Over OVCP (`MIXER` keeps its channel form):

    MIXER 1 OUTPUT                → 200 MIXER OK, a line per output, then an empty line:
                                    1 "Scarlett 2i2 USB" ok MUTE OFF
                                    2 "System default (Built-in Audio)" ok MUTE ON
    MIXER 1 OUTPUT 2 MUTE         → 201 MIXER OK, then ON or OFF
    MIXER 1 OUTPUT 2 MUTE ON|OFF  → 202 MIXER OK, and OUTPUT to every device when it changed
    MIXER 1 TEST                  → 202 MIXER OK: a test tone (440 Hz, 1.5 s) on the channel's unmuted outputs
    MIXER 1 OUTPUT 2 TEST         → 202 MIXER OK: the tone on output 2 alone, muted or not

Outputs count from 1 in the file's order; one that is not there is `403`. The test tone is `403` while a lane of
the channel plays (a paused song is fine), so it cannot sound over a song. Read-only devices may list the outputs
and ask for a mute.

**Bluetooth.** Ask the venue for an AUX or microphone input first: a cable is safer.
- The delay is about 100–250 ms with SBC: fine for music, barely noticeable on a horn.
- Pair and trust the speaker once (`bluetoothctl`: `pair`, `trust`, `connect`); the server then finds it by name
  whenever it is connected. Another phone that connects to a venue's speaker takes it over: say so to the venue.
- On a server without a screen, WirePlumber's seat monitoring must be off, or Bluetooth audio does not work
  without a desktop login: `~/.config/wireplumber/wireplumber.conf.d/51-bluez-no-seat.conf` with
  `wireplumber.profiles = { main = { monitor.bluez.seat-monitoring = disabled } }`, and user lingering
  (`loginctl enable-linger`, #13).

## Pairing

Anyone on the arena's Wi-Fi could otherwise play anything, delete sessions or start a new game (#5). So:

- **The server listens on 127.0.0.1 only** unless told otherwise (`--listen 0.0.0.0:5270`, `--ws 0.0.0.0:5271`, or
  `ovcp.address`). A connection from the server's own machine (loopback) is trusted and never asked anything.
- **A box takes only encrypted connections on a network that is not its own** (#664, [decision 0016](../docs/decisions/0016-how-a-device-gets-in.md)).
  `OVDJ_SECURE=tcp=0.0.0.0:5273,web=0.0.0.0:443,plain=10.42.0.1/24` in the environment turns it on: OVCP over TLS on the first port, all that the
  web port has over TLS on the second, and plain text only from this computer and from devices on the network `plain`, which come to that address.
  The certificate is the engine's own, in `ovcp-secure.json`; a client remembers the key in it (SHA-256 of the public key). A token
  is good only for the kind of way, encrypted or not, that it was given on. Without `OVDJ_SECURE` nothing of this is there, nor the 6 hours and the password (#763, #770). The tests make the hours short with
  `OVDJ_LEASE=SECONDS,AWAY`.
- **Another device pairs once.** The server makes a 6-digit PIN, new every 5 minutes and after each
  pairing, and prints it in its log while it listens beyond loopback (not with `OVDJ_PIN_IN_LOG=no` in its environment, as on a kit); an Admin's device shows one too, for the role that it chooses
  (the web screen's corner menu ⋯, "Pair another device"; OV DJ Desktop's Setup › OV DJ Engine). The new device shows "Pair this device", the operator
  types the PIN and a name, and the device gets a token that it keeps (the web screen in `localStorage`) and
  sends with every HELLO after. Five wrong PINs from one address close pairing for that address for 5 minutes, the
  next five for 10, and so on up to an hour, and 20 from all of them together close it for everybody (#924), of which one
  address counts for five at most: a PIN cannot be guessed, and one device cannot shut the others out. The paired devices get a `WARNING` each time it closes for everybody. The wrong ones are
  counted over PINs that come and go, until a device pairs or a day has passed without one (#668).
  The log has the first few of them, and then one line a minute with how many more there were (#802).
- **A phone pairs with a QR code** (#764), on a box: an Admin's device shows it, and it holds a link, `http://ovdj.local/p/<code>`, that lets one
  device in, once, within 5 minutes (`PAIR LINK`). The code is 16 random characters (80 bits), so it cannot be guessed, wrong ones do not close
  pairing, and it is in no log. On a venue's Wi-Fi it has the box's address in place of the name, which phones are
  slow to find (#835). The link leads to the web screen with the code after `#`, which a browser sends to nobody, and the page then
  pairs with it. A link opened in plain text on a network that is not the box's own may have been heard there: its code is good no more, and
  the page says so. Who made the code decides the new device's role, and the new device is told whose device let it in.
- **A box lets a Volunteer or a Viewer in for 6 hours** (#770), and forgets it then, with nobody to remember it. Never while it is
  in use: when the 6 hours are over it is forgotten 15 minutes after it was last connected. While the box is off time counts only when the clock is
  known to be right, from the internet; else the hours stand still. An Admin lets one in for good with `KEEP`, and takes
  that back. A DJ and an Admin stay until they are forgotten (#924). On an ordinary computer a device is let in for good, as ever.
- **OV DJ Desktop may pair with a password** (#763), on a box and only on its own encrypted port, 5273, never from a web page: that computer is an Admin, and stays until
  it is forgotten. The password is 8 to 128 characters and not one of the first that are guessed (`cracklib`). Only a salted hash of it is on the box (PBKDF2,
  600,000 rounds), and it is in no log. Wrong ones close it for a while, as with the PIN but counted for themselves: the PIN works on. Changing or
  removing it forgets nobody.
- **The tokens** are not kept, only the SHA-256 of each (#667), in `DATA/ovcp-screens.json` (mode 0600), with each device's name, its role,
  and when it was paired and last seen; `PAIRED` lists them (never the tokens) and `UNPAIR` forgets one.
- **The WebSocket checks the Origin** of a browser page: the server's own pages (`--web`, reached by an IP address
  or the machine's own name, `NAME` or `NAME.local`), pages on the server's machine (`localhost`, 127.x, ::1), and
  the pages listed in `ovcp.origins`; any other page is refused at the upgrade with 403. A page of another name
  that is the same as the Host could be a web site whose name was pointed at the server (DNS rebinding), so it
  needs `ovcp.origins` too. A client with no Origin (not a browser) is let through: pairing covers it. TCP has no
  Origin.

A proxy on the server's machine (as `clients/ovcp-web/dev/fake.mjs --proxy`) makes every device behind it local:
don't put one in front of a server that others can reach.

### What it sounds like (`SPECTRUM`)

`SUBSCRIBE SPECTRUM` (only by name: a plain `SUBSCRIBE` leaves it out) sends `101 SPECTRUM` and
`{"seq":12,"channel":1,"bands":[…]}` 25 times a second while the channel sounds: the level, 0 to 99, of 56 bands from
45 Hz to 9 kHz, evenly spaced as the ear hears them. It is measured on the samples that go out, after volumes and fades, so
crossfades and ANNOUNCE show in it. When the channel goes silent it comes once with zeros. Spotify's sound is never measured (its rules): a
Spotify song is left out of the bands, the loudness and the peak, so while only Spotify sounds nothing comes.

With the bands come how loud the channel is (#109): `"lufs"`, its short-term loudness (the last 3 s, BS.1770's
K-weighting, ungated) to a tenth of a LUFS, and `"peak"`, the largest sample of the last 40 ms in dBFS. Both are null
while nothing that is measured sounds: silence (below −70 LUFS), or only Spotify.
The sides are measured as their mean, as for a song whose two sides are the same.

### How Engine is (`HEALTH`, #737)

`SUBSCRIBE HEALTH` (only by name, and only with full access, else `503`: it names the devices) sends `101 HEALTH` with all there is, and
then one every 10 s with what is new. `UNSUBSCRIBE HEALTH` ends it and leaves the other topics; `UNSUBSCRIBE` alone ends them all. Everything is
in memory only: it is gone when Engine stops, nothing goes to the disk or a log, and nothing is sent to anybody else.

The first one, shortened:

    {"seq":3,"at":3600000,"limits":{"temp":[70,80],"site":[60]},
     "now":{"is":"warn","says":[{"text":"Hot: 72 °C","text_id":"health.hot","text_values":{"temp":72},"do":"Give Engine more air. …","do_id":"health.hot.do","do_values":{"limit":80}}],
            "memory_mb":3792,"disk_mb":[21000,29000],"power":"ok","outputs":[{"channel":1,"name":"Play! 3","state":"ok"}],
            "wifi":{"is":"own","name":"OV DJ 4F2A"},"site":"profixio","devices":[{"name":"Tablet","by":"wifi","signal":-58,"delay":6.2}]},
     "hour":{"every":10000,"temp":[55.1,…],"cpu":[…]},"game":{"every":60000,"temp":[…]},
     "marks":[{"at":3105000,"for":41000,"what":"output","name":"Play! 3"}]}

- **Times** (`at`) are ms since Engine started. `at` is that of the last point; the points before it are `every` ms apart. A mark's `for` is null while it goes on.
- **`hour`** is the last hour, a point each 10 s. **`game`** is this game by the minute, the last 4 hours of it at the most; it begins when a new game does (`SESSION NEW`,
  `RESTART`, `LOAD`, another game type or `MATCH GAME`). A minute has the highest temperature, delay and age, all its dropouts, and the mean of the rest.
- **What comes every 10 s** has `at`, `now` and `limits` as above, `point` (the new point, only what is known: `{"temp":55.1,"cpu":12.3,"dropouts":0}`) and `marks`, those that are
  new or have ended since the last. The game's list is made by the device from the points, or asked for with `SUBSCRIBE HEALTH` again, which sends it all.
- A key that this computer cannot measure is not there; a value that was not known at that time is null.

| Key | What it is |
|---|---|
| `temp` | The processor, °C, the highest in the step |
| `fan` | Turns a minute; not on a kit, whose fan has no such wire |
| `cpu`, `cpu_engine`, `cpu_spotify`, `cpu_sound` | Percent of the whole computer: all of it, Engine, Spotify's player, the system's sound |
| `memory` | Percent in use |
| `dropouts` | How many in the step, all outputs together |
| `press` | ms from a device's command to the first sound of its song, the longest in the step. Files only: Spotify's sound comes when Spotify sends it |
| `signal` | dBm, Engine's own to the venue's Wi-Fi |
| `site` | s since the site of the live data last answered, while a game is followed |

`now.is` is `ok`, `warn` or `bad`, and `says` everything that is wrong, the worst first, each with what to `do`. A warning: the processor at the first of its limits, power that was too weak
or dropouts in the last minute, an output that does not answer (once, though more than one channel plays on it), a disk with Engine's own files that has not answered for 30 s, a computer that has said
nothing for 10 s (then only what Engine knows by itself is told), under 10 % left of the memory or the disk, live data older than 60 s. Bad: the second limit, a channel
of the arena with no output that answers, under 2 % left. The limits are a Raspberry Pi's; another computer's come from its own sensor, and without them
the temperature is only drawn. `what` of a mark is `output`, `network` (the venue's is gone, on a kit), `power` or `slow` (too hot).

A device's `by` is `wifi` (the computer's own) or `cable`, and null through a network of somebody else's; `signal` is how well Engine hears it, dBm, and `delay` the way
there and back, ms, as the system measures it. On Windows there is no temperature, power, signal or delay.

### The headphones (PFL, #215)

As on a mixing desk: PFL ("pre-fade listen") is a bus of its own, beside the channels, that the arena never hears.

- `MIXER ch-layer PFL ON|OFF` (without the word: which it is): what the lane plays is in the headphones as well, **before its
  fader**. The song's own level (`GAIN`, `LOUDNESS`) and its points count; the lane's volume, the fades of a `MIX`, a `STOP` or a
  cover, the duck and the master volume do not. Several lanes may be on at once. A crossfade between two songs of one lane that
  starts by itself is heard as it is: it is one sound. Without an output of the arena's, a lane has no sound to listen to.
  `101 MIXER {"channel":1,"layer":"1-60","property":"PFL","on":true}`.
- `MIXER ch PFL ON|OFF` (#322): the whole channel, as a strip of a mixer has it: every lane it has or gets is in the headphones,
  before the lanes' faders, the channel's fader and its `MUTE`: a muted channel is heard there. The lanes' own PFL stays as it is.
  `101 MIXER {"channel":1,"property":"PFL","on":true}`.
- `PLAY PFL clip [SEEK ms] [LENGTH ms] [LANE ch-layer]`: a song on the bus's own player, apart from the lanes. `LANE` lends that
  lane's start and end points for the song, its volume and its channel's `LOUDNESS`; without it the song's own points
  (`POINTS`) count. Nothing goes to Played. A new one takes the place of the last. In events the player is `"layer":"PFL"`.
- The player takes a short list too, for a transition: `LOADBG PFL clip SEEK ms LENGTH ms`, `LOADBG PFL clip AUTO MIX ms`, then
  `PLAY PFL`. `STOP`, `PAUSE`, `RESUME` and `CALL` take `PFL` as a lane.
- `CLEAR PFL`: silence. The player is empty, and PFL goes off on every lane and channel.
- `MIXER PFL BLEND 0.5` mixes in what the arena hears (0: nothing of it, 1: only it), and `MIXER PFL MASTERVOLUME` is the
  headphones' level. Both are kept over a restart; which lanes and channels have PFL on is not. Lanes and blend come about 60 ms after the arena.
- `MIXER PFL OUTPUT …` and `MIXER PFL TEST`: as a channel's.
- **Refused with the reason** when there is no `[pfl]`, or nobody can hear it (every output muted or away, no desk listening):
  `403 PLAY ERROR nobody hears the headphones: …`. Nothing goes to the arena instead. When that happens while something is
  listened to, it ends, with a `WARNING`; the arena is not touched.
- A Spotify song plays there only while the arena has none, and ends when the arena starts one. It is never sent to a desk.
- The state in `SUBSCRIBE` and `INFO` has `"pfl":{"mastervolume":1.0,"blend":0.0,"lanes":["1-20"],"channels":[1],"player":{…},"output":{…},"outputs":[…]}`,
  the player as a lane's JSON; `INFO PFL` gives it alone. No `[pfl]`: no key. No session or game type holds any of it, and
  `SPECTRUM` (the loudness meter) is the arena's.

### Sound over the network (#90, #158, #215)

With `--sound` the web port also has `/sound`, a WebSocket of its own: a command never waits behind sound. It carries what
`{ network = "desks" }` plays (the headphones, or a channel of the arena) to desks, and a desk's microphone to the arena, each on a connection of its own. `HELLO`'s reply says on which
port (`"sound":5271`; over an encrypted connection to a box, its encrypted port). A desk sends one text message, `{"token":"…"}`, its token from pairing, with full rights (on the server's
own machine none is needed), and gets `{"ok":true}`, or `{"error":"not paired"}` and the end. Sound
is in binary messages: a kind (1 byte), a number (4 bytes, the low one first), and what it carries.

| Kind | From | |
|---|---|---|
| 1 | server | what the desks hear: packet *number*, its Opus (48 kHz, both sides, 20 ms) |
| 2 | desk | packet *number* has come |
| 3 | desk | the speaker's voice: packet *number*, its Opus (48 kHz, one side, 10 ms) |
| 4 | server | voice packet *number* has come, and is heard in so many µs (4 bytes; all ones: on no output) |

A desk answers every packet. With 15 unanswered (300 ms) the server leaves packets out until it hears from the desk again, so what
is heard is never far behind. A desk silent for 5 s is gone. The desks' output is `off`
while none listens (its JSON has `"network":true`); when the last one leaves and the headphones have no other, what was listened to ends. **Spotify is never sent**:
its rules do not let its sound be passed on. The connection is not encrypted (#148).

**The microphone** (#158). A connection for talking says so in its first message: `{"token":"…","voice":true}` (and `"name"` on
the server's own machine, where no token is needed). Then:

- `{"talk":true,"duck":0.2}`, and `"channel":n` for another than the arena's first. Reply `{"talk":true}`: the music of every
  channel goes down to `duck` in 300 ms, and what the desk sends is heard. Or `{"talk":false,"by":"tablet"}`: someone else talks.
- `{"talk":false}`: over, and the music comes back in 800 ms to what it was. A desk that is gone, forgotten, or sends nothing for
  300 ms has the same end (the last is told `{"talk":false}`), so it sends silence too while nobody speaks.
- The state in `SUBSCRIBE` and `INFO` has `"talking":{"screen":"laptop","channel":1}` meanwhile, and `101 TALK` with the same says
  when it begins and ends (`"screen":null`).

The voice is as loud as the channel's master volume says and is not ducked. It has a short stream of its own on each output
(PipeWire or PulseAudio), about 40 ms from microphone to loudspeaker on a cable. When the first desk with a microphone comes that stream is opened,
and the music may skip a few ms, once. A sound card used without a sound server may take only one stream: then the voice goes
among the music, about 40 ms later.

### Proposed additions to the spec: pairing

| Command | Reply |
|---|---|
| `HELLO 0.1 name [TOKEN token]` | `201` and `{"server","protocol","access"}`, `access` being `none` (must pair), `full` or, for a Viewer, `readonly`, `"role"` (#924), `admin`, `dj`, `volunteer` or `viewer`, and `"admin":true` for an Admin. From a box also `"secure":{"ovcp":5273,"web":443}`, its encrypted ports (#664), on port 5273 to a device that is not paired `"password"`, whether there is one to pair with (#763), and to a paired one `"left"`, the seconds it is let in for (null: kept, #770). A token not known, or another device's: `503 HELLO FAILED` (pair again). On the server's machine a token is not needed and a wrong one is ignored. A device that is not paired does not take the name (it cannot take a paired device's place, nor its remembered replies), and one that is has the name it paired with and no other: else `503` (#855) |
| `PAIR` | `201` and `{"pin":"123456","seconds":240,"role"}`: Engine's own PIN, as in its log and on a box's display. It makes the device an Admin while none is paired, and else a Volunteer (`role` says which); `pin` is null while pairing is closed after wrong PINs (`seconds` until the next). For an Admin |
| `PAIR ROLE DJ\|VOLUNTEER\|VIEWER` | (#924) The same, with a PIN of its own for that role. No PIN makes an Admin while there is one. An engine from before the roles takes this for a wrong PIN: send it only where `HELLO` had `role` |
| `PAIR pin "name" [READONLY]` | `201` and `{"name","token","role","readonly","by"}`: the device is paired from now on (this connection too), with the PIN's role; `READONLY` makes it a Viewer. `name` is the one asked for, or that and a number when another device has it. `403 PAIR ERROR` for a wrong PIN or a name that is not 1–60 characters; `503 PAIR FAILED` while pairing is closed. |
| `PAIR PASSWORD "password" "name"` | (#763) On port 5273 of a box: as a PIN, and the device is an Admin. A device paired so again under its name takes its own old place, whose connection closes. `403 PAIR ERROR` for a wrong one; `503 PAIR FAILED` while it is closed after wrong ones, or when there is none; `501` on every other way in |
| `PAIR LINK [ROLE DJ\|VOLUNTEER\|VIEWER]` | (#764) `201` and `{"code","url","seconds":300,"role","readonly","qr"}`: a code that lets one device in, once, within `seconds`, with that role (#924); without one it is as `PAIR`'s own PIN. `READONLY` is the word from before for `ROLE VIEWER`. `url` is the link to open on it, and `qr` the same as a QR code, a string of `0` and `1` for each row, `1` being dark (it needs a light edge of 4 around it). `501` where Engine is not on a box: nothing there answers to `ovdj.local`. For an Admin |
| `PAIR code ["name"]` | (#764) With the 16 characters of a link in place of a PIN: `201` and `{"name","token","role","readonly","by"}`. `name` is the one asked for, or that and a number when another device has it (`iPhone 2`), so it never takes another's place; `by` is the device that made the link, null for the computer itself. `403 PAIR ERROR` when the code has been used, is too old, was heard by others or never was. One phone that comes by a link on the box's own Wi-Fi and by another on a venue's network is two devices, with two names: its browser keeps the two pages apart |
| `STATUS` | (#532) `201` and `{"screens":2,"asking":false,"playing":{"clip","title","artist","position","length"},"sound":true,"game":false}`, for a panel on the computer itself: how many devices follow the engine (`SUBSCRIBE`), `asking`, true while a device that has not paired is connected and has said HELLO (#589: the box's display then shows the PIN), what plays (`clip` is what `THUMBNAIL` takes for its cover; null: nothing; of several, the lane that comes first), where it is and how long it is in ms (null: not known), `sound`, false when a channel has no output that works, and `game`, true while a game is under way, its intermissions too |
| `CHECK` | (#401) `201` and `{"is","checks"}`: whether what a game needs is in order. Each check is `{"check","is","says"}`. `check` is `sound`, `songs`, `spotify`, `ovr`, `scoreboard` (only where it feeds the game time), `automations` or `engine`. `is` is `ok`, `warn` (the game works without it), `bad` (something will be silent), `off` (not used here, not counted) or `wait` (not known yet: ask again); the outer `is` is the worst of them. `says` is one or more sentences, each `{"text","text_id","text_values"}`. `sound` also has `outputs`, the arena's and then the headphones': `{"channel","output","bus","name","state","muted"}` (`network` as in `OUTPUT`; `bus` null for one without a name), each to be tried with `MIXER channel OUTPUT output TEST`. `songs` also has `songs`, `lanes` and `missing`: `{"lane","name","clip","of","silent","why"}` a song, `of` being how many the lane has, `silent` that none of them is left, and `why` `file` or `unmatched` (a venue's song with nothing to hear it by). It changes nothing and asks no device or service: the answer is what the engine knows now. What belongs to a desk is the desk's to check. Also for a device that may only read |
| `PAIRED` | `200`, a JSON line per device: `{"name","role","readonly","paired","last_seen","connected"}` (Unix seconds), with `"admin":true` for an Admin, and `"by"`, whose link let it in (#764), when there was one. On a box also `"left"`, seconds (0: it goes when it disconnects; null: kept), `"way"`, `pin`, `code` or `password`, and, when it is not connected but has been since the start, `"away"`, for how many seconds (#770). For an Admin |
| `101 PAIRED` | (#764) An event on `STATE` when a device has paired: `{"name","role","readonly","by"}`, and on a box `left`; `by` is the device that made the link or the PIN, null for Engine's own PIN and for what the computer itself made |
| `KEEP "name" ON\|OFF` | (#770) On a box: `202`, and the device is kept, or let in for 6 hours from now; every device gets `KEEP {"name","left"}` on topic STATE. `403` for a DJ or an Admin, who stay anyway; `404` for no such device; `501` where Engine is not a box. From an Admin |
| `PASSWORD` | (#763) On a box: `201` and `{"set":true}`. It never tells the password itself |
| `PASSWORD "password"\|NONE` | (#763) `202`: it is the one from now on, or there is none; every device gets `PASSWORD {"set"}` on topic STATE. From an Admin, and only over an encrypted connection or on the box itself: else `403`, as for one that is too short or among the first that are guessed |
| `101 UNPAIRED` | (#768) An event on `STATE` when a device is forgotten: `{"name","why"}`, `why` being `forgotten` (by somebody) or `time` (its 6 hours) |
| `UNPAIR "name"` | `202`: the token is forgotten and the device's connections close; `404` for no such device. A paired device may always forget itself, but the only Admin can be forgotten only on Engine's own computer (`403`). What a forgotten device still sends on its old connection is not done. Another name is another device: a phone that came by two links (#764) is forgotten by both its names |
| `ROLE "name" ADMIN\|DJ\|VOLUNTEER\|VIEWER` | (#924) `202`: the paired device has that role at once, on the connection that it has; every device gets `ROLE {"name","role"}` on topic STATE, and `KEEP` when its time changed. `404` for no such device, `403` for the only Admin, except on Engine's own computer. From an Admin |
| `ADMIN "name" ON\|OFF` | (#232) The word from before: `ON` is `ROLE ADMIN`, and `OFF` makes an Admin a DJ. Every device gets `ADMIN {"name","admin"}` too when somebody becomes one or is one no longer |

**Nobody is let in by the network alone** (#589), a kit's own Wi-Fi included: every way in is listed in
[decision 0014](../docs/decisions/0014-every-screen-pairs.md), with who may use it.

**What a device may send.** Not paired: `HELLO`, `PAIR` with a PIN, a link's code or the password, `PING`, `VERSION` and `BYE`; anything else is
`503 <COMMAND> FAILED`. Paired, it has one of four roles (#924), and each command needs the least of them that it says in one table in
`src/line.rs` (`Command::needs`); a command without a role does not build. What the role may not is
`403 <COMMAND> ERROR` with the ID `refused.role.admin`, `.dj` or `.volunteer`.

| Role | May |
|---|---|
| Viewer | What changes nothing: `SUBSCRIBE`, `UNSUBSCRIBE`, `INFO`, `CLS`, `CINF`, the `LIST`s and what is asked without a value, `SESSION INFO`, `GAMETYPE CHECK\|GET`, `MATCH INFO\|LOG\|ROSTER\|GAMES`, `STREAMING` and its status |
| Volunteer | Also `PLAY lane` and `PLAY lane clip ONCE`, `STOP` of a lane that a Volunteer started (not of a song of the DJ's that is held or on its way, nor of the headphones), `MATCH SET` of the score, period and clock, `MATCH READ\|UNREAD`, `AUTOMATION RUN`, `MIXER channel DUCK`, and the microphone |
| DJ | Also everything else in a game and what prepares it: pause, fades, lanes, songs, sessions, game types, automations, Spotify, `OUTPUTLEVEL`, `SUBSCRIBE HEALTH`, and the sound over the network |
| Admin | Also who is let in (`PAIR`, `PAIRED`, `ROLE`, `KEEP`, `UNPAIR`, `PASSWORD`), `NETWORK`, updates, a venue's songs, `PLAYLOG` and `SESSION PRIVATE` |

A `PLAY` of a Volunteer may take the place of the DJ's song in a lane, which the Volunteer may then stop: that is accepted.

**There is always an Admin.** The first device that pairs is one, as is one that comes by the Engine password, and a device on Engine's own
computer, whatever name it has. The only Admin cannot be forgotten or given another role, except on that computer (`sudo ovdj-kit admin NAME` on a kit).
Devices from before the roles: an admin, and one that paired by the password, is an Admin; a read-only one is a Viewer; any other is a DJ and
stays. If that leaves no Admin, it is the one of them that paired first. The file still says `readonly` for a Volunteer and a Viewer, so that an older
engine, after an update that is undone, lets them only look.

**LOCK and the open question of a password.** The spec's `LOCK` (answered 501 here for now) is about devices that
are already let in: one device takes a channel so the others get `503` until it lets go, so two operators do not
fight. Pairing is the step before that: whether a computer is let in at all. Both refuse with the same `503 …
FAILED`, so a device treats them alike ("not allowed now"). The spec's open question of "a password beyond LOCK"
is answered by pairing: a PIN that is shown only on the server and changes, a token per
device that can be taken back one at a time (`UNPAIR`), and nothing for the operator to remember or type during a
game. The password of a box (#763) is one more way to pair, for a computer with OV DJ Desktop, and not something that a paired device is asked for. When LOCK is built, a lock needs a DJ.

## Proposed additions to the spec

**The gain curve.** How a channel's levels map to gain is the channel's setting:

    MIXER 1 CURVE                  → 201 MIXER OK, then LINEAR, SQUARE or LOG
    MIXER 1 CURVE LINEAR|SQUARE|LOG → 202 MIXER OK, and on STATE when it changed:
    101 MIXER
    {"seq":3,"rev":5,"channel":1,"property":"CURVE","curve":"LOG"}

The default is `SQUARE`. The MIXER levels stay as given (0 to 2). The curve maps each level (lane volume, duck
and master volume) to a gain, and the gains multiply. A song's own fade (`MIX`) does not go through the curve: it
has equal power (a quarter of a sine), so two songs crossfading are as loud together halfway as before and after.

**A shape after `MIX ms`** (#91), as CasparCG has a tween: `SMOOTH` (equal power, the default), `LINEAR` (the gain in a straight
line: a crossfade is 3 dB quieter halfway) or `CUT` (the next song at full level at once, while the last one fades out, smoothly).
`LANE SET 1-20 MIX 2000 CUT` sets it for all fades of the lane: a press, a stop, and what follows by itself; `PLAY 1-60 MIX 1000
LINEAR` and `STOP 1-60 MIX 800 LINEAR` for that one. It is `"shape":"cut"` in the lane's JSON, in game types and in sessions, and
left out when smooth. `MIX ms` alone leaves the lane's shape. Within a mix (`LOADBG … AUTO MIX ms`) and on the beat it is smooth.

- `LINEAR`: the gain is the level.
- `SQUARE`: the gain is the level squared. 0.5 is −12 dB; 2.0 is +12 dB.
- `LOG`: even in dB. 1.0 is 0 dB, and each 0.1 below it is 6 dB less (gain = 10^(3·(level − 1))), down to
  −60 dB just above 0.0. 0.0 is silence. Above 1.0 it is as `SQUARE`, so 2.0 is +12 dB and no curve goes higher.

**The master and the mutes** (#322). As on a mixing desk: each channel is a bus, and the master comes after them all, before the
outputs.

    MIXER MASTER VOLUME            → 201 MIXER OK, then the level
    MIXER MASTER VOLUME 0.5 [ms]   → 202 MIXER OK, and on STATE:
    101 MIXER
    {"seq":3,"rev":5,"channel":"MASTER","property":"VOLUME","level":0.5,"duration":0}
    MIXER 1 MUTE                   → 201 MIXER OK, then ON or OFF
    MIXER 1 MUTE ON|OFF            → 202 MIXER OK, and on STATE when it changed:
    101 MIXER
    {"seq":4,"rev":6,"channel":1,"property":"MUTE","on":true}

- The master goes from 0 to 1 (else `403`): it only fades. Each channel maps it by its own curve, and the gains multiply. The
  channels' own `MASTERVOLUME` stays as given, and `MIXER 1 MASTERVOLUME` answers that one.
- A muted channel is silent on every output, and its songs play on. Its level, its duck and the mute of each output stay as they
  are, so that a standby output is as silent after it as before. A lane and the headphones have no mute (`403`).
- The voice of `TALK` is under both, as it is under the channel's master volume. The headphones have neither: a lane listened to is
  heard before its fader, and what the arena hears (`BLEND`) is after it.
- Both are kept over a restart, as the levels are, and are in no session or game type. The state in `SUBSCRIBE` and `INFO` has
  `"master": {"volume": 0.5}`, and each channel `"muted": false`.

The channel's state in `SUBSCRIBE` and `INFO` has `"curve": "SQUARE"`. A curve is a channel's, not a lane's:
`MIXER 1-60 CURVE …` is `403`.

**Equally loud songs.** How loud the channel's songs are made to be (#109):

    MIXER 1 LOUDNESS               → 201 MIXER OK, then OFF or the target in LUFS (-18.0)
    MIXER 1 LOUDNESS OFF|-18       → 202 MIXER OK, and on STATE when it changed:
    101 MIXER
    {"seq":3,"rev":5,"channel":1,"property":"LOUDNESS","target":-18.0}

Off (`null`) by default; from −30 to −8. The server measures every file in the media folder once, in the background (EBU
R 128: integrated loudness and true peak), and keeps it with the media index. A song that is louder than the target is
lowered to it; a quieter one is raised, but never so far that its peaks pass −1 dBTP: it then stays quieter than the
others. It holds from the next song that starts, multiplies with every level, and does not go through the curve. A song
not measured yet, and a streaming service's, play as they are. The channel's state in `SUBSCRIBE` and `INFO` has
`"loudness"`, and beside `"channels"` is how far the measuring is, `"loudness": {"measured": 12, "of": 20}`, which
`101 LOUDNESS` says again for each file.

**The sound output.** The server says how each output of each channel is (#58, "Sound outputs" above), so every
device can warn the operator:

    101 OUTPUT
    {"seq":7,"rev":12,"channel":1,"output":"lost","error":"Scarlett 2i2 USB: The sound output stopped: …",
     "outputs":[{"output":1,"name":"Scarlett 2i2 USB","state":"lost","muted":false,"error":"The sound output stopped: …"},
                {"output":2,"name":"System default (Built-in Audio)","state":"ok","muted":true,"error":null}]}

on topic `STATE`, when an output's state, name or mute changes. In `outputs`, each output's `state` is `ok`,
`missing` (no device found yet; tried again every 2 s), `lost` (the device went away while running; tried again
every 2 s; or the card that was the system's default did, and the sound goes to another output meanwhile) or `off` (no sound on purpose, as without `--sound`); `name` is the device's description once found
(else the name in `default.toml`); `error` is what went wrong last, in words for the operator, or null. `output`
and `error` are the channel as a whole, as before #58: `ok` while an unmuted output is `ok` (the channel is
heard), else the state of its unmuted outputs (`lost` before `missing` before `off`) with that output's error
(named when the channel has more than one), or `muted` when every output is muted. The channel's state in
`SUBSCRIBE` and `INFO` (all, or a channel) has the same as `"output": {"state": "ok", "error": null}` and
`"outputs": […]`. While one output of a channel is `ok` (muted or not) its songs play on; when the last one goes
and one comes back, the lanes that were playing start again where the clock says they are; paused lanes come
back paused, covered lanes stay covered. With no channels no sound device is opened.

**A song that cannot play** (no file, one that cannot be decoded, a track Spotify refuses) ends `END … FAILED` at
once. On an AUTO OFF lane the next song is cued but not started. **An AUTO lane skips it** (#52), so one broken
file does not silence Break music during a game: the next song starts with the lane's MIX (fading in; nothing
fades out). A cue whose file is missing is skipped the same way: it goes to Played (`WAITING`) without playing.
A lane without LOOP skips to its end and then stops, as it would anyway. On a LOOP lane, after one full round of
failures in a row (every entry failed or was skipped since the last song that played) the lane stops, song 1 is
cued (what failed this round goes back in front, in order), and every device is told in plain words through the
usual warning:

    101 WARNING
    {"seq":31,"rev":40,"message":"Break music stopped: none of its songs can be played"}

A song that plays (it finishes, or is stopped or replaced) starts the count again, and so does a press of PLAY,
which tries a whole round again.

**WebSocket framing.** A text message holds one or more complete lines (`\r\n` or `\n`). The server sends what
one command or tick gives a device as one message, so a `101` and its JSON always arrive together.

**Spotify.** `spotify:track:<id>` clips play in lanes like files (fades, duck, volume, curve and pause act on
them the same way), through Spotify's web player in a browser the server starts, its sound tapped into the lane.

Streaming services are reached with one command, `STREAMING`, the service named in it (#39; it was `SPOTIFY`
before, which is now `400`). Only Spotify is built; Apple Music and others can come later under their own name.

| Command | Reply |
|---|---|
| `STREAMING` | `201` and every service's status by its name: `{"spotify":{"service","state","user","text","url","redirect","sim","app","device","keep"}}` |
| `STREAMING SPOTIFY` | `201` and Spotify's status, `{"service":"spotify","state","user","text","url","redirect","sim","app","device","keep"}` (#733): `app` is the Client ID of the Spotify app or null, `device` the paired device that logged in, or is logging in, on a portable box, and `keep` whether that login is kept: null when this is no box |
| `STREAMING SPOTIFY LOGIN` | `201` and the sign-in page's address; the status goes to `login` with it in `url`. `503` when no Spotify app is set up (`APP`). On a box `403` for a connection that is no paired device; there it logs out whoever was logged in |
| `STREAMING SPOTIFY CODE <redirect-url>` | `202` once Spotify is asked (the status then goes `connecting`, `ready` or `error`); `403` for an address that is not the login's (another login's, cancelled, or no code), and on a box from another device than the one that began it |
| `STREAMING SPOTIFY FETCH` | (#511) `202`: Widevine, which the browser here lacks, is fetched from Google; the status goes to `fetching`, then `out`, or back to `module` with what went wrong. `501` where nothing has to be fetched |
| `STREAMING SPOTIFY LOGOUT` | `202`; the login is forgotten, also a kept one that waits for its device. A Spotify song that plays ends `FAILED` |
| `STREAMING SPOTIFY APP <client-id>` | (#733) `202`: the Client ID of the owner's Spotify app, kept in DATA/spotify. Another one than before logs out. `403` when it is not 32 letters and digits |
| `STREAMING SPOTIFY KEEP ON\|OFF` | (#733) `202`: the login is kept on this portable box, or not. `403` from any other than the login's device, for `OFF` too, `500` when it cannot be written (a full card; the login lasts until a restart), `501` when this is no box (the login is kept anyway) |
| `STREAMING LINK <url\|uri>` | The service comes from the link (only Spotify's for now). `201` and `[{"clip","title","artist","length","art"}]` for a track, an album or a playlist (`art`: the album cover's address, left out when there is none, #82) (200 tracks at most); `403` a link of no service here, `404` nothing found, `503` not logged in or Spotify not reached |
| `STREAMING TRACKS` | `200` and every streaming track the server knows, one `{"clip","title","artist","length","art"}` a line, by title (#42; `art` as for `LINK`); also with Spotify off or logged out. Files are not listed (`CLS` has them) |
| `STREAMING FIND clip` | (#176) Which Spotify track is this file? `201` and at most 10 suggestions, the likeliest first, `[{"clip","title","artist","length","art","by","longer"}]`: `by` is `isrc` (the recording's code in the file's tag) or `name` (artist and title), `longer` how many ms the track is longer than the file (below 0: shorter). `[]` when Spotify has nothing like it. `404` no such file, `503` not logged in or Spotify not reached. Nothing is kept: it only suggests |
| `STREAMING MATCH clip <url\|uri>\|NONE` | (#176) The DJ says which track the file is, or that it has none. `202`, and `MEDIA` names the file when that is news. `403` when it is not a track's link, `404` no such file. Works with Spotify off too |
| `STREAMING <other> …` | `404`: no such service here (any name but `SPOTIFY`, `LINK`, `TRACKS`, `FIND` or `MATCH`, e.g. `APPLEMUSIC`) |

`state` is `off` (no Spotify in this server), `module` (Widevine has to be fetched first, `text` says so or what went wrong), `fetching`, `out` (not logged in), `login` (waiting for the sign in), `connecting`,
`ready` or `error`; `text` says why, in words for the operator. The status comes as `101 STREAMING` with
`"service":"spotify"` on `STATE` when it changes, and is under `streaming` (by service) in the state of `SUBSCRIBE`
and `INFO` (without an address), the same object as the event's. Every Spotify command but the status is
`503 STREAMING FAILED` when the state is `off` (`STREAMING TRACKS` answers still). The server listens on 127.0.0.1:8898 for the browser coming back
from the sign in, when that browser runs on the server's machine; else a device catches it and passes it on with
`STREAMING SPOTIFY CODE`. Clips stay named by their service: `spotify:track:<id>`.

**On a portable box** (#733), which is lent out, a login belongs to the paired device that made it. It is only in memory, so a restart forgets it, and it ends
after 6 hours without a Spotify song, when its device has been away for 4 hours (not while a Spotify song plays), and when that device is forgotten (`UNPAIR`);
`text` then says why. With `KEEP ON` those hours do not count, and it is written to `DATA/spotify/kept-login.json`, encrypted with a key made of the device's token.
The box has only the token's SHA-256, so it can open it only when the device connects again: until then the status is `out`, with `device` and `keep` set.
A device may have more than one token. The login goes with the one it was made with: a device that comes with another leaves a kept login waiting, and `text` says so. The box does not
listen on 127.0.0.1:8898, and does not write the account's name in its log. The tests make the hours short with `OVDJ_SPOTIFY_LOAN=IDLE,AWAY`, in seconds.

A file's confirmed Spotify track is `"spotify"` in `CINF` and `MEDIA LIST`; a file without one simply has none. It is kept in
`DATA/ovcp-spotify-matches.json` by the file's own mark (its content), so it holds when the file is renamed, and it is only
the track's address. It stays on this computer: no session, game type or export has it. A song is looked up only
when a device asks; the library is never gone through.

A Spotify track's length comes from Spotify the first time it is added to a lane or played (`LOADBG`,
`PLAY`), so that reply waits for Spotify; then it is kept, as are the tracks `STREAMING LINK` gives (`CINF`
knows them, `STREAMING TRACKS` lists them, `CLS` does not). A track Spotify does not know is `404`; `503` when
Spotify cannot be asked. What is learned (title, artist, length, cover) is kept in `DATA/ovcp-streaming-tracks.json`, so it
is known after a restart too; a damaged file is only a line in the log (the tracks are looked up again).
The cover (`art` in `CINF`, `STREAMING LINK` and `STREAMING TRACKS`, #82) is Spotify's album image, the smallest of
160 px or more. Tracks kept without one are looked up again once each when Spotify is ready (two at a time), and a
`MEDIA` event names each track whose cover came in that way.

Only one Spotify track can sound at a time (one stream per account):

- **The dip.** A Spotify track that starts while another plays (in any lane, also its own) cannot mix with it: the
  other fades out over half the MIX (a covered resume lane too, without the usual 800 ms at least), then the new one
  fades in over the other half. Its `PLAY` event has `"mix":"dip"`. A Spotify track playing on another channel ends
  `REPLACED`. A RESUME of a Spotify lane while another plays dips the same way (`"mix":"dip"` in `RESUME`).
- **The hot cue.** One Spotify cue is hot (`"hot":true` in `LOADBG` and the lane's `background`): the server holds
  it loaded and paused at its point whenever no Spotify track sounds, so its `PLAY` starts in a few ms rather than
  150–550 ms. A Spotify cue made by `LOADBG` (as entry 1) becomes the hot one, and the lane that
  was hot gets a `LOADBG` with `"hot":false`; a cue that moves up the lane (its cue started or was taken off)
  becomes hot only when no other lane holds a hot Spotify cue. Local clips are always hot.
- A Spotify track that cannot play ends `FAILED` as a file does, also when Spotify stops it later.

## Saved state

The server saves its state after every change to `DATA/ovcp-state.json`: the lanes (names, RESUME, volume), what
each holds (the cue, the songs waiting behind it, Played), AUTO and its MIX, LOOP, the start and end points, the mixer (master volume, duck, curve per channel), the match's
own values (the OVR game followed; score, period, clock and teams as last set by hand; never names or events from OVR),
what feeds the game time and the match data (`"adapters"`, not part of a session), and the session it came from. The file is written through a temporary file, flushed, renamed over the old one,
and the folder flushed; the last save but one is kept as `ovcp-state.json.bak`. One writer thread is fed the
latest snapshot, so an older one never lands over a newer one.

After a restart the lanes and what they hold are back, but nothing plays until someone presses a button (an AUTO
lane too): a song that was playing (or paused, or covered) is back in its lane as cued at its start point, and
what was cued then goes first among the waiting ones.

Files from before the lane model still load: a lane's `queue` becomes its waiting songs (the first of them the
cue when nothing was cued), and a lane without `auto` gets what the lanes built in then had (Intermission 1-10 and
Break music 1-20 ON with MIX 2000, others OFF). A lane without `loop` (a file from before #46) gets LOOP the same way.

**A damaged file** is kept aside as `ovcp-state.json.broken-TIME` and the backup used; with no usable backup the
server starts with no lanes. Either way every device is told:

    101 WARNING
    {"seq":4,"rev":9,"message":"ovcp-state.json was damaged (…), kept as ovcp-state.json.broken-1766230000; started from the backup of the last save but one"}

on topic `STATE`, and the state in `SUBSCRIBE` and `INFO` has `"warning": "…"` (the last warning, or null) until
the server restarts. A failed save (a full disk) and a damaged session file are warned about the same way.

## The lane model (#36)

QUEUE is gone (ADD, REMOVE, MOVE, NEXT, PREV, LIST, HISTORY: `400`); a lane's own `MOVE` takes the place of
QUEUE MOVE, NEXT and PREV. A lane holds a list of songs: entry 1 is
the cue, entries 2, 3, … wait behind it in order. Playback commands take one lane, as in CasparCG: `LOADBG`,
`PLAY`, `PAUSE`, `RESUME`, `STOP` and `CLEAR` take `ch-layer`, and a bare channel is `401` (`STOP 1` too).
`MIXER` keeps its channel form (`MIXER 1 DUCK`, `MASTERVOLUME`, `CURVE`).

| Command | Reply |
|---|---|
| `LOADBG ch-layer clip [SEEK ms] [LENGTH ms] [AUTO] [MIX ms [PAST a b]\|DELAY ms] [FADE ms] [AT n] [REPLACE]` | `202`. **Adds** the song to the lane: the first is the cue, later ones wait behind it in order. `AT n` puts it at entry n (1 is the cue, up to one past the last). `REPLACE` takes the place of the cue (with `AT n`, of entry n), as LOADBG does in CasparCG. `403` for an `AT` out of range, `404` for no such clip |
| `CLEAR ch-layer` | `202`: the lane's song ends (`END … CLEARED`, not to Played) and the cue goes; what waits stays, its first now the cue |
| `CLEAR ch-layer n` | `202`: entry n goes (1 is the cue; the next moves up); a playing song is left alone. `403` for no entry n |
| `CUE ch-layer n` | `202`. (#98) The n-th song of the lane's plan is the next one played, whether it waits or has played (see [The plan](#the-plan-98)). The plan keeps its order. `403` for no such song, and for the one playing or a song of the mix that plays |
| `MOVE ch-layer from to [COUNT n] [TO ch-layer]` | `202`: `COUNT n` moves that many entries from `from` on as one, `TO` moves them to another lane (see [Mixes](#mixes-98)). Without them: the entry at position `from` moves to `to` in one step (1 is the cue: moving to 1 makes it the next one played, as NEXT/PREV did; moving the cue away moves the next one up). `LOADBG` when the cue changed and `WAITING` when what waits did, so every device updates. `403` for a position out of range, `402` for one missing, `401` for a bare channel or no such lane. One command, so it cannot race with another device or a song ending, as CLEAR and LOADBG AT could |
| `STOP ch-layer [MIX ms [shape]]` | On a lane set to `HOLD` the song is paused (below); else `202`: the song ends (`END … STOPPED`, with `"fade":ms` while it is heard yet, as every `END` of a song that fades out) and goes to Played. The cue stays, so the next press plays the next song, never the same one again. STOP never starts the next song, even on an AUTO lane. A covered lane that is stopped stays gone; a lane below comes back only when nothing else sounds. (#280) When nothing plays in the arena after it, everything that still fades out, on any lane, is silent within the same `MIX` (0 without it: at once), unless its own fade ends sooner; the `STOP` of a lane that is not on the first channel (a sound effect) does that only without a fade. When that is sooner than an `END` said, `101 HUSH {"fade":ms}` on `STATE`: everything that ended is silent in so long |
| `PLAY ch-layer` | Plays the cue; the next waiting song becomes the cue (`LOADBG`, `WAITING`). With nothing after it the cue is simply gone, as a background is in CasparCG once it plays |
| `PLAY ch-layer clip` | Plays that song now and leaves the cue alone |
| `PLAY ch-layer clip ONCE [SEEK ms] [MIX ms]` | (#402) Plays the song as any other, from its own in point to its own out point (`POINTS`), or from `SEEK`, and leaves the lane as it was: it does not go to Played, LOOP does not take it up, and the lane's `START` and `ENDPOINT` for it neither count nor change. `"once": true` in `PLAY` and the lane's foreground |
| `PLAY ch-layer clip [SEEK ms] [MIX ms] PREVIEW` | (#77) With `SEEK` it plays from there this once: the start point stays (#94). Plays the song now as `PLAY ch-layer clip` does (its start and end point on the lane, the lane's volume, covering as usual), but it leaves the lane as it was: it does not go to Played when it ends (any end), the cue and what waits stay, LOOP does not count it and an AUTO lane does not go on after it. A restart, a session and `GAMETYPE GET` leave it out. `PLAY` and the lane's `foreground` show `"preview": true`. For trying a song or its start and end point before the game (the desktop app's Tracks). `PLAY ch-layer PREVIEW` without `PLAN n` is `403` |
| `PLAY ch-layer PREVIEW PLAN n [SEEK ms] [MIX ms]` | (#98) The n-th song of the lane's plan and the `AUTO` ones after it, as a press would play them: their parts, cuts, crossfades, pauses and fade-outs. On an AUTO lane all of the plan follows over the lane's MIX, and with LOOP it comes round (#227); where a hand-over is set (THEN) it ends after the mix, as the other lane is not tried (#220). The lane is left as it was, as after the preview above. `SEEK` is a place in entry n's song, to hear a cut from a few seconds before it. It plays the list as it was at the command; `STOP` ends all of it. `403` for no such entry, and for a `SEEK` outside its part |
| `PLAY ch-layer THEN ch-layer MIX ms\|BEAT [n]` | `202`. (#335) The lane hands over now, to that lane and in that way, whatever is set. Refused as the next, and `401` without the lane |
| `PLAY ch-layer THEN` | `202`. (#220) The lane hands over now. `403` when its song does not play, is a preview, or no hand-over is set; `404` when the other lane has no song to play: then nothing changes |
| `SHUFFLE ch-layer` | (#77) `202`: the songs waiting behind the cue get a new random order in one step (`WAITING` when it changed); the cue stays, as the operator sees it as the next one. A mix moves whole. Nothing for fewer than two waiting songs. One command, so it cannot race with another device or a song ending, as a `MOVE` per song could |
| `CALL ch-layer SEEK ms` | (#94, as in CasparCG) `202`: the song playing or paused on the lane goes on from there, and every device gets `SEEK` (`{"layer","clip","position","length"}`). The lane's start point stays. From past the end point it plays to the end of the song, this once. `403` when nothing plays there (or it is covered), or at or past the song's end |
| `WAVEFORM clip [SEEK ms] [LENGTH ms]` | (#94) `201` and `{"clip","peaks":[…]}`: how loud the file is along its length, 600 even parts, 0 to 100 (the loudest is 100), to draw it. With `LENGTH`, 600 parts of that part of it, to place a cut by (#98): the same scale, and `"seek"` and `"length"` in the answer; 0 past the end. Worked out when first asked for, then kept until the file changes. `404` for no such clip and for Spotify, which gives no sound ahead of time |
| `THUMBNAIL RETRIEVE clip` | (as in CasparCG) `201` and the song's cover in base64, a JPEG or a PNG as it is: the picture in the file, else a `.jpg` or `.png` beside it with the same name. `404` when there is none, and for Spotify, whose covers have an address (`art` in `CINF`) |
| `LANE SET ch-layer AUTO ON\|OFF [MIX ms [shape]]` | `202`. OFF (the default): one press, one song. ON: back to back; when a song finishes, the cue starts by itself. `MIX 0` is gapless (it starts as the song ends), `MIX n` a crossfade (it starts n ms before the end, at most half the song, both fading over n). Only a song that finishes moves on: one that is stopped, cleared or replaced does not. One that fails is skipped (see "A song that cannot play") |
| `LANE SET ch-layer MIX BEAT [n] [MIX ms [shape]]` | `202`. (#529) With `AUTO ON` each song goes over into the next **on the beat**, over n beats (8 without a number, at most 64), see [A lane on the beat](#a-lane-on-the-beat-529). `MIX ms` after it is the crossfade where two songs do not fit; without it the lane's MIX stays that, or 2000 when it was 0. `403` for no beats or more than 64. `MIX ms` alone turns it off |
| `LANE SET ch-layer LOOP ON\|OFF` | `202`. OFF (the default): the lane ends after its last song. ON: once the last song has ended (nothing cued or waiting), the lane starts over: Played goes back to waiting in the order it played (first played, first again) and the first becomes the cue (`LOADBG`, `WAITING`). With AUTO ON the lane plays on into song 1 with its MIX, an endless playlist; with AUTO OFF the next press plays song 1. STOP on the last song wraps the cue to song 1 and starts nothing, as STOP never does. Any end but CLEAR wraps (finished, stopped, replaced, failed); a song played with `PLAY lane clip` is in Played and so comes round too. Turning LOOP ON on a lane that has played everything and plays nothing wraps it at once |
| `LANE SET ch-layer SHUFFLE ON\|OFF` | `202`. (#98) ON: the lane plays its songs in a random order, mixes whole, each once a round; the plan keeps its order and only the next one is chosen (see [The plan](#the-plan-98)). The cue stays. With LOOP ON each round has a new order, which does not begin with the song that ended the last one; with LOOP OFF the lane ends when all have played. OFF: the lane goes on from the next song in the order of the plan. `"shuffle": true` in the lane's JSON when on, and in game types |
| `LANE SET ch-layer HOLD ON\|OFF` | `202`. (#113) ON: `STOP` pauses the lane's song where it is (`PAUSE`, over its `MIX`), and the next `PLAY ch-layer` goes on from there; what the song covered comes back meanwhile, as after any STOP (`PAUSE` keeps it silent). A covered song is held too, and stays silent. A second `STOP` ends it, as does `CUE` of another song. A held song does not keep a session, a game type or a new game from loading, or its lane from being removed: it ends. Previews and sound-effect lanes are not held. OFF (the default): `STOP` ends the song. `"hold": true` in the lane's JSON when on, and in game types |
| `LANE SET ch-layer THEN ch-layer MIX ms\|BEAT [n]\|OFF` | `202`. (#220) The lane **hands over** to another when its song is at its out point, see [Hand-over](#hand-over-220). `403` for itself, for the headphones, for no kind or more than 64 beats; `401` for a lane that is not there. `"then": {"lane": "1-20", "mix": 4000}` or `"beat": 8` in the lane's JSON, in game types and sessions |
| `LANE SET ch-layer WITH ch-layer …\|OFF` | `202`. (#220) `PLAY ch-layer` starts those lanes too, all at once, see [Hand-over](#hand-over-220). `"with": ["1-40","2-10"]` in the lane's JSON, in game types and sessions |

This differs from CasparCG on purpose: there `LOADBG` replaces the background; here it adds to the lane, and
`REPLACE` gives CasparCG's behaviour. A move (Planning's drag) is `MOVE ch-layer from to`.

What waits and Played come as an event on topic STATE when they change (the cue keeps its `LOADBG` event):

    101 WAITING
    {"seq":9,"rev":21,"layer":"1-20","waiting":[{"clip":"break/c","seek":0}],"played":[{"clip":"break/a"}]}

`played` is newest first. A lane's state in `SUBSCRIBE` and `INFO` has `"background"` (the cue), `"waiting"`,
`"played"`, `"auto"`, `"mix"` and `"loop"`, so no list command is needed.

**LOOP is the lane's list, not one clip.** CasparCG's `LOOP` repeats one clip; ours starts the lane's list over.
With one song in the lane that is the same thing: the song repeats (gapless with `MIX 0`, else crossfaded into
itself). In a normal match (`setup standard` in the session files) Intermission (1-10) and Break music (1-20) are LOOP ON.

**Fade out, bottom-up.** A device that stops "everything" sends one `STOP` per sounding or covered lane, the
lowest layer first on each channel (`MIX 800` for Fade out, `MIX 0` for Stop now). Stopping the top lane first
would leave nothing sounding on the channel, so a covered lane (the break music under a goal song) would resume
for a moment before its own STOP arrived; bottom-up, it is gone first and nothing resumes.

### The plan (#98)

A lane's plan is all its songs, played or not, in the order they were put there. Playing, choosing and shuffling never
change it; only edits do. A song's place in it is counted from 1, the ones that have played too.

| Command | What it does |
|---|---|
| `CUE ch-layer n` | the n-th is the next one played |
| `LOADBG ch-layer clip … PLAN n` | puts a song in as the n-th, with its own in and out points as when it is added last; with `REPLACE`, in the place of the n-th |
| `MOVE ch-layer PLAN from to [COUNT n] [TO ch-layer]` | moves songs; `to` is counted without them |
| `CLEAR ch-layer PLAN n [COUNT n]` | takes songs out |

An edit does not choose what plays next, unless nothing was next. The song that plays, and the rest of its mix, cannot be
moved or taken out (`403`). A lane without SHUFFLE plays on from the next song in the order of the plan; a song put before
the next one is therefore one that is over.

When a lane plays in another order than its plan's (SHUFFLE, or another song chosen while one plays), each of its songs has
`"place"` in the lane's JSON, a number that grows along the plan (not always by one). Without it, the plan is `played` from
the oldest, `foreground` (or `suspended`), `background`, `waiting`.

### Mixes (#98)

Songs can follow each other by themselves on one press. There is no word for the whole in OVCP; each entry says how it
starts, as in CasparCG, and a mix is a song followed by `AUTO` ones:

```
LOADBG 1-60 goals/next-episode LENGTH 10090
LOADBG 1-60 goals/song-2 SEEK 15150 LENGTH 16850 AUTO
LOADBG 1-60 goals/next-episode SEEK 41000 LENGTH 11500 AUTO MIX 1000
LOADBG 1-60 goals/champions SEEK 38000 LENGTH 20000
```

- **`LENGTH ms`**: this entry plays that much of the song from its `SEEK`. The song's start and end points on the lane
  (`START`, `ENDPOINT`) neither count for it nor change, so a song can be there several times, each with its own part.
- **`AUTO`**: it starts by itself when the one before ends: as a cut, over `MIX ms`, or after `DELAY ms` of silence
  (`403` with both, or for a `DELAY` without `AUTO`). On an entry that is started by a press it changes nothing.
- **`PAST a b`**, with `AUTO MIX ms` (#341): the crossfade lies over a cut. The song before was given `a` ms more than up to the
  cut, and this one begins `b` ms sooner: `a` + `b` is `MIX` when the lane keeps its length, and never more (`403`). It is in the
  `LENGTH` and `SEEK` already and changes nothing that is heard; the server keeps it, so that a device that takes the crossfade
  away can put the cut back.
- **`FADE ms`**: how long it fades out before its end, where the music stops or a pause follows. It stays in `foreground`
  until it is silent, and `STOP`, `PAUSE` and `RESUME` act on it. Without it: 1 s at the end of a `LENGTH` or at an end
  point. When the next song takes over, that one's `MIX` says how.
- An entry without `AUTO` waits for the next press, except on an AUTO lane, which goes on over the lane's `MIX`.
- What follows a song that is **stopped or replaced** by itself goes to Played with it: the next press starts the next mix.
  A song that fails is skipped, and the mix goes on.
- **In a pause** (`DELAY`) the lane holds the channel as a playing one does. `DELAY {"layer","delay"}` says it began, for how
  long, and `"delay":null` that it was called off; the lane's `INFO` has `"delay"`. `STOP` ends the mix there, `CLEAR`
  takes the next song off and starts nothing, and `PLAY` does not wait. As while a song plays, the lane is not removed, and no
  session, game type or new game loads.
- `LOADBG`, `WAITING` (and its `played`) and `INFO` carry `"end"` (ms in the song), `"auto"`, `"mix"`, `"delay"`, `"fade"` and `"past"` (`[a, b]`) for
  such an entry, and so does the lane's `foreground`; saved states, sessions and game types keep them.

**How exact.** Between two files the server tells the sound edge the next song 3 s ahead, and the playing voice goes on with
it at the exact sample, not when the server's clock comes round. Measured from the samples played, on both sides of a cut:
0 samples off for WAV, FLAC and MP3 (M4A starts 23 ms early in its file, wherever it is started: its encoder's padding).
A cut in the middle of a song is ramped (3 ms out, 1 ms in) so that it does not click; a file that plays to its end goes
straight on. A song on Spotify starts by the clock, and two of them cannot sound at once.

## Lanes

| Command | Reply |
|---|---|
| `LANE LIST [ch]` | `200`, a line per lane: `1-20 "Break music" RESUME ON AUTO ON MIX 2000 LOOP ON` (the name quoted when it needs it), then ` COLOR #a99cf0`, ` ICON pause`, ` SHUFFLE ON` and ` HOLD ON` when set |
| `LANE ADD ch-layer "Name" [RESUME ON\|OFF] [AUTO ON\|OFF] [MIX ms [shape]\|BEAT …] [LOOP ON\|OFF] [SHUFFLE ON\|OFF] [HOLD ON\|OFF] [COLOR #rrggbb] [ICON i] [THEN …] [WITH …]` | `202`; `403` when the layer is taken (or 0), the name empty, or a colour or icon not allowed; `401` for no such channel (its text names the channel: not in the server's setup). RESUME, AUTO, LOOP, SHUFFLE, HOLD and PAD are OFF by default; MIX is 2000 with AUTO ON, else 0 |
| `LANE REMOVE ch-layer` | `202`; `403` while the lane has a song playing, paused or covered, or is in the pause between two songs. A song that STOP holds (`HOLD`) ends. The cue, waiting songs and Played go with the lane, and what it covered comes back |
| `LANE MOVE ch-layer ch-layer` | (#264) `202`: the lane to another place, on its channel or another, with its songs, points, level and PFL; the hand-overs and lists that name it follow. Every device gets the whole state again (`101 STATE`). `403` as for `REMOVE`, and when the place is taken; `401` for no such channel |
| `LANE SET ch-layer [NAME "x"] [RESUME ON\|OFF] [AUTO ON\|OFF] [MIX ms [shape]\|BEAT …] [LOOP ON\|OFF] [SHUFFLE ON\|OFF] [HOLD ON\|OFF] [COLOR #rrggbb\|NONE] [ICON i\|NONE] [THEN …\|OFF] [WITH …\|OFF]` | `202`, any of them |

**The lane's look** (#49), the same on every device and the Stream Deck: `COLOR` is `#rrggbb`; `ICON` is a built-in
name (`music`, `crowd`, `mic`, `puck`, `net`, `pause`, `whistle`, `bolt`, `burst`, `horn`, `drum`, `bell`, `loop`,
`trophy`, `swap`, `flag`, `star`, `clock`) or SVG path data for a 24×24 box, quoted (`ICON "M4 4h16v16H4z"`: path
command letters, digits, `.,+-` and spaces only, so never markup or script); `NONE` takes either off and the device
picks its own. In the
lane's JSON `color` and `icon` are there when set (left out otherwise, as `missing` is).

**Buses** (#264, #314): a channel is a group of lanes, with a name (`"name"` in its JSON); the devices call it a bus. Lanes in the same bus take
turns: a higher one covers a lower one, as above. Buses play together: a goal song on 1-60 and a horn on 2-20 both sound. A sound effect is a
lane as any other, in a bus beside the music: one sound, with `LOOP ON`, so that the next press has it again. Game types,
sessions and states from before have `"pad": true` on their sound effects: they come in as such lanes, on the same channel.

Names are 1 to 60 characters. Events, on topic STATE, when something changed:

    101 LANE
    {"seq":5,"rev":12,"layer":"1-35","name":"Big save","resume":true,"auto":false,"mix":0,"loop":false,"volume":1.0}
    101 LANE
    {"seq":6,"rev":13,"layer":"1-35","removed":true}

Nothing is built in (#47): a new state has no lanes, and the channels are the venue's (`default.toml`). A `LANE
ADD` on a channel the venue lacks is `401`, its error text naming the channel. The lanes of a normal match, the
ones built in before, are the session files' `setup standard`: 1-10 Intermission and 1-20 Break music (RESUME ON,
AUTO ON with MIX 2000, LOOP ON), 1-30 Power play, 1-40 Penalty, 1-50 Away goal, 1-60 Home goal, 2-10 Crowd SFX.

## Hand-over (#220)

All lanes are equal: any lane can hand over to any other (`LANE SET 1-60 THEN 1-20 MIX 4000`).

- **When:** as its song comes to its out point, less the crossfade (at most half the song), or at `PLAY ch-layer THEN`. A mix's
  `AUTO` songs play first; then `THEN` comes before the lane's own `AUTO` and `LOOP`. A song that fails hands over at once.
- **What comes in:** as a press of that lane: the song it holds goes on where it was (a `RESUME` lane that was covered), else its
  next song starts, over the hand-over's crossfade. One that plays already plays on. Two Spotify songs dip.
- `101 HANDOVER {"layer":"1-60","to":"1-20","mix":4000}`, then the `END`, and the `PLAY` or `RESUME` of the other lane.
- **At the press** the other lane is made ready: a Spotify song is held ready. Nothing of it is heard. A `WARNING` says so
  when it has nothing to play; then the song ends as without a hand-over.
- A preview hands nothing over. When a lane is removed, the hand-overs to it go too.
- **It is a script's decision (#335):** `LANE SET … THEN` makes, changes or removes an instance of the script `hand-over` (see
  [Automation](#automation-335)). The lane's `then` is what its instance does. Files say it with `then`, as before.

**On the beat:** `LANE SET 1-60 THEN 1-20 BEAT 8` goes over in 8 beats of the song that goes (8 without a number, at most 64).

- The other song comes in on a beat, at the tempo of the one that goes and with its pitch as it is, and then eases back to its own
  tempo over as many beats again. At its out point it begins on a bar, where that is known; after `PLAY ch-layer THEN` on the next
  beat, in the same place of the bar. A song at half or twice the tempo comes in on every other beat.
- It is a crossfade of n half seconds instead when the tempos are more than 8 % apart, when the beats of one are not known where they are
  needed, and with a Spotify song.
- `"match"` in the lane's JSON, and `101 BEATS {"layer":"1-60","match":"ON"}` when it changes, say which it will be: `ON`, or why not:
  `TEMPO`, `NO BEATS`, `SPOTIFY`. Null while one of the songs is not known.
- `HANDOVER` has `"beat": true` and the real length of the crossfade in `mix`. It is told up to 0.4 s ahead (after `PLAY … THEN` up to a
  beat more): the `PLAY` or `RESUME` after it has `"in": 400`, how many ms later the song is at `position`. So does its `foreground` in the state until then. When an output that was
  away comes back in that moment, the song begins at once, and `SEEK` says so.

#### A lane on the beat (#529)

`LANE SET 1-20 AUTO ON MIX BEAT 8` mixes a lane's own songs as a hand-over on the beat does: the next song comes in where a bar begins
with 8 beats to go, at the tempo of the one that ends, and eases back to its own.

- The lane's JSON has `"mix": {"beat": 8, "length": 2000}` where it has a number otherwise: in `INFO`, `LANE`, sessions' shows and game
  types. `length` is the crossfade where two songs do not fit; a game type may leave it out (2000). A lane without `BEAT` has its number as
  before.
- `"match"` says how what plays (or is cued) will go over into the next, and `"joins"` how each song in the list will come in, the cue first
  and then `waiting`: `["ON","TEMPO",null]`, with the words of `match` above; `null` where a song says itself how it follows (`AUTO` on the
  entry), before the first, or while its file is not known. `101 BEATS {"layer":"1-20","match":"ON","joins":[…]}` when either changes.
- With `SHUFFLE` the next song is chosen first, and then mixed on the beat if the two fit. With `LOOP` the last goes over into the first too.
- A `THEN` goes first, as before AUTO. A song that is previewed on the lane goes over as it will.
- In the headphones' own list (`PFL`) songs crossfade over `length`: that lane has no settings.
- The lane's `time` is about right, not exact (`"about": true`): two songs meet a little before their crossfade would begin.
- A script sets it as it sets any other MIX: `ovdj.send("LANE SET 1-20 AUTO ON MIX BEAT 8")`.

**One press, several lanes:** `LANE SET 1-60 WITH 1-40 2-10` makes `PLAY 1-60` start all three at the same moment.

- Those that share a channel play alongside one another. One that plays already plays on. The one of `THEN` is only made ready.
- A lane without a song is told in a `WARNING` and the others start; `404` only when none can. The lane pressed needs no song itself.
- Two Spotify songs cannot play at once: the second does not start, with a `WARNING`.
- A press while the lane plays starts nothing. Each lane is stopped by itself. A lane's own `WITH` counts only when it is pressed
  itself, and not for `PLAY ch-layer clip`.

## Transitions (#419)

How a press goes over from what plays, as on a video mixer: a transition is armed, and every press uses it until another is
armed. One for the whole server. `CUT` at every start; it is not in sessions or game types.

| Command | Reply |
|---|---|
| `TRANSITION` | `201 {"kind":"cut"}`, `{"kind":"crossfade","length":4000}` or `{"kind":"beat","beats":8,"length":4000,"lanes":["1-60"]}`: `lanes` are those whose next song would meet what plays now on the beat |
| `TRANSITION ARM CUT\|CROSSFADE [ms]\|BEAT [n] [MIX ms]` | `202`. 4000 ms and 8 beats without a number; at most 60000 ms and 64 beats (`403`). A read-only device reads and does not arm |
| `PLAY ch-layer [clip] … TRANSITION CUT\|CROSSFADE [ms]\|BEAT [n] [MIX ms]\|ARMED` | that play only, and last on the line. `403` with `MIX` or `PREVIEW` |

`101 TRANSITION` has the same body, when it is another; `"transition"` is in the state (`INFO`, `SUBSCRIBE STATE`).

- **Who uses what is armed:** `PLAY ch-layer` from a device or a deck, the press. A `PLAY` with a song's name, a script's play, and
  a `PLAY` with a `MIX` of its own do not: a goal song by OVR is not made soft by a crossfade that somebody armed.
- **Only over a song that is heard on the same bus.** With nothing playing the new song starts at once.
- `CUT` is a `PLAY` as it always was: the new song at once, what it covers out in 0.8 s.
- `CROSSFADE` is as `MIX ms`. Two Spotify songs dip.
- `BEAT` meets as a hand-over does (see Hand-over): the new song may come in a moment later and in the same place of the bar
  (`"in"` in `PLAY`). When the beats are not known, the tempos are too far apart, one is on Spotify or the lane starts others too
  (`WITH`), it is the crossfade.
- **The way back:** what came in with a crossfade or on the beat gives way to the song it covered in a crossfade as long, before its
  end (at most half of it). That goes by how it came in, not by what is armed then. When it is stopped, or a hand-over (`THEN`) or an
  own `FADE` is set, that counts.

## Automation (#335)

Lua scripts in the engine: they hear what happens and send commands, also with no device connected. A **script** is a file; an
**instance** is a script with its parameters filled in, on or off. The same script can be there many times. The instances belong
to the show: a session, a game type (`"automation"`) and a restart keep them.

| Command | Reply |
|---|---|
| `AUTOMATION` | `201` and `{"folder","scripts":8,"instances":2}`: the folder of the venue's own scripts, and how many there are |
| `AUTOMATION SCRIPTS` | `200` and a line for each: `{"id","shipped","name","line","params":[…]}`, or `"error"` when it cannot be used |
| `AUTOMATION SCRIPT "id"` | `201` and `{"id","shipped","text"}` |
| `AUTOMATION LIST` | `200` and a line for each instance: `{"id":1,"script","name","on","params":{…},"fired","error"}`. `fired` is when it last did something; `error` is why it is off by itself. |
| `AUTOMATION ADD "script" [NAME "x"] [ON\|OFF] [PARAMS {json}]` | `201` and the instance. `404` without the script, `403` for a parameter it does not take, `401` for a lane that is not there |
| `AUTOMATION SET id [NAME "x"] [ON\|OFF] [PARAMS {json}]` | `202`. Only the parameters named change; `null` empties one. `ON` also starts one again that failed |
| `AUTOMATION REMOVE id` | `202` |
| `AUTOMATION RUN id` | `202`: a shortcut runs it now (#351), and it alone hears `run`. `403` when it is off, or its script has nothing for that: those that have say `"runs":true` in `AUTOMATION LIST` |
| `AUTOMATION LOG [n]` | `200` and the last n (100) things they did, oldest first: `kind` is `sent`, `refused`, `said`, `error` or `alert` (an alert it told: `text` in English, and `words` when it has it by language) |

`PARAMS` comes last. A read-only device may only look. With `SUBSCRIBE STATE`: `101 AUTOMATION {"instances":[…]}` when one changes,
`101 AUTOMATIONLOG` for each line of the log, `101 AUTOMATIONSCRIPTS` when the scripts are others. The state has `automation` when
there are instances.

**Alerts** (#414): what a script tells the person at the desk, or the announcer. The state has `"alerts"` when there are any, and
`101 ALERT` comes when one is new or changed, with the same body, and when it is over:

    {"id":"3-81500-1","by":3,"text":{"en":"Entrance","sv":"Intåg"},"deck":true,"chime":false,"left":120000}
    {"id":"3-81500-1","over":true}

`by` is the instance, `text` one text or one by language, `left` in ms as of the message and not there when nothing is counted down
to. An alert with the same `id` takes the place of the one before. `deck`: a deck's alert key flashes with it. `chime`: the engine
plays a soft chime in the headphones when it is new, never in the arena; without headphones there is none. A device that closes one
closes it for itself: there is no command, and the others keep it.

**A script** gives a table:

```lua
return {
  name = "Goal song",                       -- or {en = "Goal song", sv = "Mållåt"}, as every label
  line = "{side}: {lane}",                  -- what an instance is called in one line
  params = {
    side = { type = "choice", of = { "home", "away" }, default = "home", order = 1 },
    lane = { type = "lane", label = "Lane", order = 2 },
    wait = { type = "seconds", default = 0, max = 10, order = 3 },
  },
  run = function(p)                         -- called when the instance starts; sends nothing itself
    ovdj.on("goal", function(e)
      if e.side == p.side then
        ovdj.after(p.wait * 1000, function() ovdj.play(p.lane) end)
      end
    end)
  end,
}
```

A parameter's `type` is `lane`, `choice`, `seconds`, `number`, `text`, `toggle`, `time` (`"18:45"`; with `seconds = true` also `"23:59:50"`) or `players`; beside it `label`, `default`,
`of` and `labels` (choice), `min`, `max`, `optional`, `order`, and `when = {how = "beat"}`: shown only when another has that value.
`players` (#402) are players of a team, each with a song: `[{"number":17,"clip":"goals/x"}]`, each number (0 to 99) once, with
`side = "home"` or `"away"`. Nothing else of a player is taken: names are never saved, a device shows them from `MATCH ROSTER`. The
songs follow files that are renamed.

| `ovdj` | |
|---|---|
| `on(event, fn)` | calls `fn(e)` when it happens |
| `after(ms, fn)` | calls `fn` once, later |
| `send("PLAY 1-20")` | any command below; gives `true` and what it answered, or `false` and the refusal |
| `play(lane, {clip=, from=, mix=, once=})`, `stop(lane)`, `fade(lane, s)`, `pause(lane)`, `resume(lane)` | the same as the commands; seconds |
| `transition()`, `arm({kind = "crossfade", length = 4})` | how the next press goes over, and to arm it (see Transitions): also `{kind = "cut"}` and `{kind = "beat", beats = 8, length = 4}`, or only the word. `play(lane, {transition = "beat"})` uses one for that play and leaves what is armed; `"armed"` uses the armed one. Without it a script's play is a cut, whatever is armed |
| `handover(from, to, "crossfade", s)`, `handover(from, to, "beat", n)` | `PLAY from THEN to …` |
| `announce(true)` | lowers every bus of the arena, as for an announcement; `false` brings them back |
| `state()` | `lanes["1-20"]` (`bus`, `state`, `clip`, `title`, `position`, `length`, `left`, `next`), `score`, `period`, `overtime`, `clock`, `left`, `running`, `final`, `home`, `away`, `periods`, `intermission` (as the game's format has it), `penalties` (those running: `side`, `number`, `minutes`, `left`, `ends`); seconds. `wall` is the time of day in seconds, and `start` when the game followed begins, `"18:45"`, when OVR has it and it is today |
| `alert({text=, ends=, id=, deck=, chime=})` | tells the operator and the announcer (see Alerts): `text` is words, or `{en = …, sv = …}`; `ends` a time, `"18:45"`, or a number of seconds, and the devices count down to it (without it 20 s, not counted). `deck = true`, `chime = true`. With an `id` of its own the same alert can be said again with other words or another time, and `alert({id = "x"})` takes it away. At most 5 at a time; they go when the script is off. (`until` is a word of Lua's own, so it is `ends`) |
| `log(…)` | a line in the log |

| Event | `e` |
|---|---|
| `run` | a shortcut runs this instance (`AUTOMATION RUN`). Of the shipped ones: `alert` tells it now, `period-end` takes over now, and `countdown` starts the warm-up and counts from there |
| `song_start` | `lane`, `clip`, `title` |
| `song_ending` | `lane`, `clip`, `title`, `left` (s), `failed`. Told once for each song, 10 s before the lane's hand-over begins or 70 s before the end, whichever is earlier; and at the moment it fails. `ovdj.handover` from this lane is then **done when the song ends**, at the right moment, less the crossfade. The first instance to say so counts. When none does, the lane goes on as without a hand-over |
| `song_end` | `lane`, `clip`, `title` and `why`: `finished`, `stopped`, `covered` (by another lane), `replaced` (by another song in its lane), or a failure |
| `lane_start`, `lane_stop` | `lane`: it is heard from now on, or no longer |
| `pressed` | `lane`: a device or a deck pressed it (`PLAY lane`) |
| `transition_armed` | `kind`, `length` (s), `beats`: another transition than before is armed |
| `goal` | `side` (`home`, `away`), `score`, `points` (1; in basketball 1 to 3), and `number`, who scored, when the site says it with the goal. Only from the site the game is followed on (OVR, Profixio, Genius Sports), once each; not those from before the game was followed |
| `penalty` | `side`, `team`, `number`, `minutes`; as `goal`. A suspension in handball |
| `timeout` | `side`, and `taken`, how many that team has had; as `goal` |
| `foul` | `side`, `number`: basketball; as `goal` |
| `period_start`, `period_end` | `period`, `overtime`; at the end also `last` (the last of the format, or overtime), `final` (the game is over) and `score`. By OVR or by hand |
| `clock` | the game clock, when it is another or starts or stops: `clock`, `left` (s), `period`, `overtime`, `running` (by hand and by the scoreboard; nothing from OVR alone). By hand every second while it goes. OVR's comes in steps of 10 s or more and is late: a script that waits for a moment waits from the last step |
| `time` | `time`, `"18:45"`: every minute of the clock on the wall. `set` is true when somebody set the computer's clock, 2 s or more: a script that waits for a time of the day with `after` plans again then |

**Shipped with the program** (`ovcp/scripts/`):

| Script | |
|---|---|
| `hand-over` | when a song of `from` ends, `to` takes over: `how` `crossfade` (`length`, s) or `beat` (`beats`) |
| `goal-song` | a goal from OVR plays the lane `home` or `away`; in that lane the song of the player who scored, when `home_players` or `away_players` has one that can be played. Not when that lane was played in the last `again` seconds (180): OVR is often later than the DJ. `choose` (1 to 15 s, 5) is for the devices: how long they ask who scored at a press of the lane before they play the team's song |
| `countdown` | alerts that count down to the entrance (from `ahead` s before it, 120) and to `start` (empty: OVR's). With the lane `warmup`, and only while it plays, `home` takes over from it `before` s ahead (120), in a crossfade of `fade` s; with `away` that one comes first and `home` `gap` s later. `quiet`: all fades out so that it is silent at the start. A press of another shortcut, or a stop, takes over |
| `one-minute` | an alert `before` s (60) before the end of each period |
| `penalty-ends` | an alert `before` s (10) before a penalty is over, with the player's number and side. Only from OVR |
| `intermission-ends` | an alert `before` s (120) before the intermission is over: from the period's end, as long as the game's format says or `length` |
| `alert` | an alert with a text of your own, `before` s ahead of a time of the day or of a moment of a period. One to copy |
| `lane-at` | plays `lane` at `time` (`"18:45"` or `"23:59:50"`), every day while it is on: its next song, or its first when it has played them all or is paused. Not when the lane plays already |
| `period-end` | when a period ends, `to` takes over from what plays on its bus, or starts: `wait`, `length` (s), and `last`: after the last period too |

A script that is a lane's hand-over says which parameters it has for it: `handover = {from = "from", to = "to", how = "how",
length = "length", beats = "beats"}`. The lane then has it as its `then`: the other lane is made ready at the press, and the devices
show it. Such an instance has `"handover":"1-60"`, the lane it counts for, in `AUTOMATION LIST`.

- **What a script may send:** what plays, the levels, a lane's settings, the score and clock, and what reads those. Not sessions,
  game types, lanes to add or remove, pairing, logins or the automation: `503`. The headphones neither.
- **What it cannot reach:** files, programs, the network, other scripts. There is no `io`, `os`, `require`, `load`, `pcall`,
  `setmetatable` or text patterns.
- **Limits:** 200 000 steps, 1 s and 4 MB for each call, 200 commands in 10 s. What it hands over in one call
  (`ovdj.alert`, and what the file says of itself) is at most 10 000 values and 256 kB of text together. A text has at
  most 20 languages. A script that goes over one, or fails, is off with
  the reason in `error` and the log. The music goes on. Nor may scripts answer each other for ever (#448): when 20 commands of a script
  within a minute led to its next one, through what the engine told of them, it and those between are off, and each `error` names the
  others. What a person does, the clock, OVR and a song that ends by itself begin anew, and `ovdj.after` alone is no answer: a script
  that counts down goes on. It is tried again at `ON`, when its file changes, and at the next start.
- An instance whose lane is gone is off until the lane is there again. `LANE MOVE` is followed.
- **Files:** `*.lua` in `~/.config/ovdj/scripts` (`[paths] scripts`, or `--scripts DIR`). A changed file is read within 2 s and its
  instances start again. At most 200 files of 64 KB. They are changed only there, on the computer that runs the engine: no command
  and no MCP tool makes, changes or removes one (#339). To change a shipped one, save its text (`AUTOMATION SCRIPT`) there under
  another name.

## Game types (#49)

A **game type** is the lanes of a game and what is prepared in them: a plain JSON file a club can keep, copy and
share. A device loads it (the web screen's Setup › Game type); the server's `default.toml` only describes the venue.

    {"format": "rinkdj-game-type", "version": 1, "name": "Standard", "description": "…",
     "lanes": [{"lane": "1-20", "name": "Break music", "color": "#a99cf0", "icon": "pause",
                "resume": true, "auto": true, "mix": 2000, "loop": true,
                "clips": ["pause/organ-loop", {"clip": "pause/breathe", "seek": 12000}]}]}

`lane` and `name` are needed; `resume`, `auto`, `loop` and `pad` are false and `mix` as `LANE ADD` makes it when left
out. `clips` is the prepared playlist in order (the first is the cue): media-folder names or `spotify:track:` links,
with a start point (`seek`, ms) when not 0. `then` and `with` (#220) may only name lanes of the file. An unknown field is an error, so a typo does not pass.

| Command | Reply |
|---|---|
| `GAMETYPE CHECK {json}` | `201` and what loading would do, changing nothing: `{"name","description","added":[{"lane","name"}],"replaced":[{"lane","name","was"}],"removed":[{"lane","name"}],"missing":[{"lane","clip"}],"playing":["1-20"]}`. Refused as LOAD is for a bad file or a lacking channel |
| `GAMETYPE LOAD {json}` | `201` and `{"name","lanes":7,"missing":[{"lane","clip"}]}`: every lane is replaced by the file's, all or nothing, and every device gets the whole state (`101 STATE`), as after `SESSION LOAD`. It is a new game (#682), as `SESSION RESTART` has it: 0–0, period 0, no clock and no game followed; the teams set by hand stay. Only when there was no lane at all does the match stay as it is |
| `GAMETYPE GET ["name"]` | `201` and the lanes as they are as a game type file (named after the session without a name), to save |
| `GAMETYPE SPORT word\|NONE` | (#441) `201` and `{"sport":"handball"}`: the sport of the game as it is, for the picture behind a device's game page. The devices get `101 GAMETYPE` with the same, and `show` |
| `GAMETYPE SHOW SCORE\|CLOCK ON\|OFF` | (#920) `201` and `{"show":{"score":false,"clock":true}}`: what a device's game page shows of the match. The devices get `101 GAMETYPE` with `sport` and `show` when it changed |

`"sport"` in the file (`"hockey"`) is the same: loading the file sets it, or takes it away when the file has none, and it is in the state
(`"sport"`) and in a saved session. It is a word of small letters. The devices have pictures for `hockey`, `bandy`, `skating`,
`handball`, `basketball`, `wrestling` and `hall` (any other in a hall), and a plain background for the rest. A server from before
#441 refuses a file with it.

`"show"` in the file (#920) is what the game page shows: `{"score":false,"clock":false}`. `score` is the teams, the score and the events (the Game sheet), `clock` the
period and the game clock. What is left out is shown, and so is all of it in a file without `show`. It is in the state (`"show"`, left out when all is shown) and in
a saved session. `CHECK` leaves out what nobody sees: without `score` the line of the game's site, unless the clock is shown and is the site's, and with neither the scoreboard's. A server from before #920
refuses a file with it.

`"game"` in the file (#454) is how the game is played, as in `MATCH FORMAT`: `{"name":"Handball","periods":2,"length":"30:00",
"intermission":"10:00","overtime":"none","shootout":false}`. Loading the file sets it. A file without it leaves the format as it is, but
when its sport is another than that of the game type before it: then the format is the server's first (3×20).

**A plan made at home (#179).** While a venue is planned for (`VENUE`), `GAMETYPE GET` also writes `"venue"`, its name, and
`"songs"`, what each song of the lanes is and what the DJ set for it:

    {"clip":"venue:9f3a…","title":"Horn","length":8000,"mark":"9f3a…","in":500,"out":7000,"db":-3.5,"check":true}

`in`, `out`, `db` and `levels` are the song's `POINTS`, `GAIN` and `LEVELS`; `check` says it was heard at home in a version more than 0.5 s longer or
shorter than the file, or of unknown length. A Spotify song confirmed as one of the venue's songs is written as that one. Another
Spotify song has its address and the DJ's own settings, nothing else. A server from before #179 refuses such a file
(`unknown field "venue"`).

Where it is loaded, each song becomes the file there with that mark, under whatever name, else the file of its name. What was set
at home (`seek`, `end`, `length`, points and level) counts when the two are within 0.5 s of each other. If not, the song plays
whole, at the level it has there, and has `"check": true` in `CINF` and `MEDIA LIST` until its points are set or
`POINTS clip CHECKED` says they are right. The replies of `LOAD` and `CHECK` then also have `"venue"`, `"check":[clip]` and
`"uncovered":[clip]`: the plan's Spotify songs, which have `"away": true` until another game type is loaded. A missing song has its
`title`. While the music folder is first read such a file is refused (`403`, with the reason). On a computer where a venue is
planned for, opening the plan again changes no song's own points or level.

Using the venue's files first means less of Spotify is used, and shows where it is. It does not make the rest allowed at a game.

The JSON is the rest of the line as it is (one line; not quoted). Refusals name what is wrong, and nothing changes:

- `403 GAMETYPE ERROR stop the music first: 1-20 is playing, paused or covered`: nothing loads while a song plays,
  is paused or is covered.
- `401 GAMETYPE ERROR channel 3 is not in Engine's setup (default.toml)`: a lane on a channel the venue lacks.
- `403 GAMETYPE ERROR lane 1-20 ("Break music"): "color" must be a colour like #4a7bd0, not "red"`: a bad file is
  refused whole, naming the lane and the field (a lane without a good address by its place: `lane 3 in the file`).
  An icon that is not a built-in name or path data is a bad file too.

A song the media folder lacks still goes in its lane, shown `"missing": true` (as a file that went away is) until
it turns up, and the reply lists it. A Spotify track the server has not looked up yet goes in as it is, and the
server asks Spotify for its length in the background; without Spotify in the server it is missing.

`GAMETYPE GET` gives each lane's whole playlist in the order it plays from the start (Played oldest first, the song
playing, the cue, what waits; each song once), with its start point, so a prepared game can be saved after it was
played and loaded again next week. Loading what GET gave gives the same lanes and playlists again.

The package ships game types in `/usr/share/ovdj/gametypes/` (the web screen's `gametypes/` too, listed in
`index.json`): `standard.json`, the lanes of a normal match (the ones built in before #47 and the session files'
`setup standard`, with colours and icons, and LOOP ON for every lane, so that none runs out of songs in a game, #428), and the examples `normal-match.json` and
`f10-poolspel.json`, `wrestling.json`, a show of professional wrestling (#453), `handball.json` (#454) and
`basketball.json` (#455), and `party.json`, an evening without a game (#921): no score and no clock, and a countdown at 23:59:50 that is off until it is turned on. `index.json` can hold a game type's Swedish names (`"sv"`):
a device puts them in before it loads the file. A server with no lanes is set up by loading one; the web screen offers the standard one.

Each lane's state in `SUBSCRIBE` and `INFO` also says how long it is and how much is left (#135), in ms:

    "time": {"total": 340000, "left": 135000}

`total` is every song of the lane's plan with the part it plays, crossfades counted once and pauses added; SHUFFLE does not
change it. `left` is from where the lane is now, or from its next press when it does not play (what is only previewed does not
count), and `null` on a lane that loops. Like `position` it is as of the reply: a device counts it down itself while the lane
plays, and reads it again after the lane's next event. `"about": true` is there when the length of one of its songs is not
known yet; it counts as three minutes. A song whose file is gone is not counted. When the length of a streaming track on a
lane becomes known, `101 MEDIA` names the track in `added`.

## Start and end points

A start point is per song per lane. `LOADBG` and `PLAY lane clip` without `SEEK` use the song's last
start point on that lane (0 the first time); with `SEEK` they set it. The command's own event says it (`seek` in
LOADBG and WAITING, `position` in PLAY).

    START ch-layer clip       → 201 START OK, then the start point in ms
    START ch-layer clip ms    → 202 START OK; 403 past the song's end, 404 for no such clip

Setting one moves it wherever the song waits on that lane (cued, waiting), with `LOADBG` and `WAITING` events, and
sends, when it changed:

    101 START
    {"seq":7,"rev":14,"layer":"1-60","clip":"goals/glory","seek":30000}

Each lane's state in `SUBSCRIBE` and `INFO` has `"starts": {"goals/glory": 30000}` (songs at 0 are left out).

An **end point** (#77) is where a song stops on a lane, also per song per lane, for a song whose good part ends
before the file does:

    ENDPOINT ch-layer clip         → 201 ENDPOINT OK, then the end point in ms, or NONE
    ENDPOINT ch-layer clip ms      → 202 ENDPOINT OK; 403 at or before the song's start point on the lane, or at or past its end; 404 for no such clip
    ENDPOINT ch-layer clip NONE    → 202 ENDPOINT OK: it plays to its end again

and, when it changed, `101 ENDPOINT {"layer":"1-60","clip":"goals/glory","end":54000}` (`end` null for NONE).
Each lane's state has `"ends": {"goals/glory": 54000}`. The song then ends there as if the file ended there:

- `PLAY`'s `length` (and the foreground's) is the end point, so a device counts down to it.
- It fades out over the last second before it (`END … FINISHED` as the fade starts), so it never stops with a click.
  An AUTO lane going on to its next song crossfades over its `MIX` instead, and with `MIX 0` cuts there.
- On an AUTO lane the next song starts before it, crossfading over the lane's MIX (at least that second); LOOP
  goes round as usual. A preview stops there too.
- A start point at or past it is refused (`START`, `SEEK`: `403`). Set while the song plays on the lane, it counts
  at once (past it already, the song fades out now).
- With real sound the file's real length does not move it.

End points are kept as start points are: saved state, sessions (`SESSION NEW` clears them with the rest) and game
types (`{"clip": "goals/glory", "seek": 24000, "end": 54000}`; an end point past the song's length on this server is
left out when loaded).

A song's own **in and out points** (#122) belong to the song, not to a lane: the devices set them in Media, and a
song added to any lane takes them.

    POINTS clip                          → 201 POINTS OK, then {"in":5000,"out":40000} (null for none)
    POINTS clip CHECKED                  → 202 POINTS OK: a song marked "check" (a plan made at home, #179) is right as it is
    POINTS clip [IN ms|NONE] [OUT ms|NONE] → 202 POINTS OK; 403 when the in point is not before the out point, or
                                            either is past the song's end; 404 for no such clip

and, when they changed, `101 POINTS {"clip":"goals/glory","in":5000,"out":40000}` to every device. The state in
`SUBSCRIBE` and `INFO` has them all as `"points": {"goals/glory": {"in": 5000, "out": 40000}}`. An in point at 0 or an
out point at the song's end is none.

- `LOADBG` without `SEEK` or `LENGTH`, and without `REPLACE`, gives the new entry the song's points as a part of its
  own: `SEEK in LENGTH out−in`, or with an in point alone `SEEK in` (it plays to its end point on the lane, or the
  file's). The entry is then changed for its place alone, as any other.
- Points set later do not change the songs already in the lanes.
- They are kept in the saved state over a restart, not in sessions, and go with a file that is renamed or moved.

## A song's sponsor (#403)

    SPONSOR clip          → 201 SPONSOR OK, then {"sponsor":"The Ice Bakery"} (null for none)
    SPONSOR clip "name"   → 202 SPONSOR OK; a name is one line of at most 60 characters; 404 for no such clip
    SPONSOR clip NONE     → 202 SPONSOR OK

and, when it changed, `101 SPONSOR {"clip":"sfx/bakery","sponsor":"The Ice Bakery"}`. The state in `SUBSCRIBE` and `INFO` has them all
as `"sponsors": {"sfx/bakery": "The Ice Bakery"}`. Kept as the points are: in the saved state, not in sessions, game types or plans, so it is
set on the computer that plays in the arena. What was played is in `PLAYLOG EXPORT … SPONSOR`.

## A song's own level (#92)

A song can have a level of its own, in dB, wherever it plays: a quiet song on a pad with loud ones is put right
without editing its file. It is the song's, not a lane's, and a Spotify track has one as a file does.

    GAIN clip          → 201 GAIN OK, then the level in dB to a tenth (0.0 for none)
    GAIN clip dB       → 202 GAIN OK; −20 to +10, to a tenth; 403 outside that, 404 for no such clip
    GAIN clip NONE     → 202 GAIN OK: back to 0 dB (as `GAIN clip 0`)

and, when it changed, `101 GAIN {"clip":"goals/glory","db":-3.5}` (`db` 0 for none). The state in `SUBSCRIBE` and
`INFO` has `"gains": {"goals/glory": -3.5}`.

- It multiplies with everything else: the lane's volume, duck, master volume, fades, and the channel's `LOUDNESS`
  (which comes first: the level goes on top of the matched song).
- It counts at once, also for a song that plays now (over 300 ms), and for every lane it is on.
- **What stops a raised song from clipping**: a song whose peaks are known (a file the scanner measured) is raised
  only as far as its peaks have room after the matching, to 1 dB under full, as `LOUDNESS` does. One whose peaks are
  not known (a file not measured yet, or Spotify, whose sound is never measured) is raised 6 dB at most. A lowered
  song is lowered as far as it says.
- Kept in the saved state, as the songs are; not in sessions or game types.

## A level that moves within a song (#133)

A song can have points between which its level moves, as an envelope in music software: down under a spoken part, up again
for the refrain. They too are the song's, wherever it plays, and Spotify's as well.

    LEVELS clip                    → 201 LEVELS OK, then the points on one line, `ms dB ms dB …` (empty for none)
    LEVELS clip ms dB [ms dB …]    → 202 LEVELS OK: these are its points now, all of them
    LEVELS clip NONE               → 202 LEVELS OK: none

and, when they changed, `101 LEVELS {"clip":"goals/glory","levels":[[12000,0.0],[15000,-8.0]]}` (`levels` empty for none). The
state in `SUBSCRIBE` and `INFO` has `"levels": {"goals/glory": [[12000,0.0],[15000,-8.0]]}`.

- `ms` is the place in the song, `dB` goes **on top of its `GAIN`**, −30 to +30 to a tenth; the two together stay within `GAIN`'s
  −20 to +10. Between two points it is a straight line in dB; before the first and after the last it is as that one.
- 1 to 32 points, in any order, no two at one place. `403` for others, or one past the song's end; `404` for no such clip.
- It follows the place the song has reached, so it holds after a `SEEK`, a pause, a start in the middle and in the headphones.
  A change counts at once for a song that plays (over 300 ms). What stops a raised song from clipping is as for `GAIN`.
- Kept in the saved state, not in sessions; a plan made at home takes them along (`levels` of its song), as it does `GAIN`.

## Sessions

A session is a saved show: the lanes (with AUTO and its MIX, and LOOP), what is cued, what waits, Played, the start points and the match's own
values (as in the saved state, without the mixer). Sessions are files in `DATA/sessions/` (`NAME.ovcp.json`,
the name in lower case with dashes), written by the same rules, each
with its `.bak`.

| Command | Reply |
|---|---|
| `SESSION INFO` | `201` and `{"name","modified"}` |
| `SESSION LIST` | `200`, newest first, a JSON line each: `{"name":"Final 3","saved":1766230000,"game":"1198283","score":{"home":2,"away":1},"home":{"name","code"},"away":{…},"songs":24,"lanes":7}`. `home` and `away` are the teams shown when it was saved (OVR's, or set by hand; null when none), `songs` the songs in its lanes (cued, waiting and Played) (#77) |
| `SESSION SAVE "name" [OVERWRITE]` | `202`; `403` when a session of that name exists (without OVERWRITE) or the name is not 1–60 characters with a letter or digit; `500 SESSION FAILED` when it cannot be written |
| `SESSION SAVE` | `202`: saves the current session again; `402` when it has no name yet |
| `SESSION LOAD "name" [FRESH]` | `202`; `404` for no such session; `403` while any lane has a song playing, paused or covered. FRESH starts a new game with it: Played cleared, the match 0–0, period 0, no clock and no OVR game |
| `SESSION NEW` | `202`: the lanes stay, everything in them goes (cue, waiting songs, Played, start points), the match from 0–0; `403` while a song plays |
| `SESSION RESTART` | (#98) `202`: a new game with the lanes as they are: each from the first song of its plan with nothing played, the match from 0–0, the teams kept, and the session stays the one loaded. `403` while a song plays |
| `SESSION DELETE "name"` | `202`; `404` for no such session |
| `SESSION PRIVATE ON\|OFF` | (#232) `202`: the session is private, and what is played is not logged (see "The play log"). `403` while a song plays; only from an admin. While it is private, `session` in the state and the `SESSION` event have `"private":true`. A new or loaded session, a new game and a server that starts are live |

Names match without regard to case, spaces or punctuation (`final 3` loads `Final 3`).

After LOAD and NEW every device gets the whole state again (as in SUBSCRIBE, without `seq`, `rev`, `session`
and `warning`), and `MATCHINFO` on topic MATCH:

    101 STATE
    {"seq":8,"rev":20,"channels":{…},"match":{…}}

The state has `"session": {"name": "Final 3", "modified": false}`: the session loaded or saved last (null for a
new one), and whether the show differs from it. Starting a cued song is no change; its end is (it goes to Played).
When either changes:

    101 SESSION
    {"seq":9,"rev":21,"name":"Final 3","modified":true}

## The play log

(#232) Every song the arena hears in a live session is logged, background music too, for the club's reports to STIM, SAMI and
IFPI. Nothing chooses which plays are told: every play is in the log, and every play is in the export. No device shows anything of
it but an admin's. Not logged: what is only in the headphones, the microphone, and private sessions (`SESSION PRIVATE ON`).

`DATA/ovcp-play-log.txt` is only added to, one entry a line: the SHA-256 of the entry's JSON, a space, the JSON.

    5f0c… {"n":42,"prev":"91ab…","kind":"play","at":1798052401000,"time":"2026-12-23T20:00:01.000+01:00","run":37,"home":"Norrvik","away":"Hamnstad","lane":"1-60","name":"Home goal","clip":"goals/engine","source":"file","title":"Engine","composer":"A. Writer","isrc":"SEABC1234567","from":0}
    c27e… {"n":43,"prev":"5f0c…","kind":"end","at":1798052431000,"time":"2026-12-23T20:00:31.000+01:00","run":37,"play":42,"heard":30400,"reason":"STOPPED"}

- `kind` is `play`, `end` (of entry `play`: `heard` in ms to the end of its fade, without the time it was paused or covered, and
  why it ended), `game` (a new game begins), `private` or `live` (the log was switched off or on: the gap can be seen). `run` is
  the number of the entry that began the game. `trial` marks a `PREVIEW`. After a power cut a play may have no end.
- `prev` is the hash of the entry before, so an entry that is changed, moved or taken out shows, and where. Entries taken from the
  end show by `DATA/ovcp-play-log.head`, the last entry's number and hash.
- Whoever can write the file can also make it again whole, with a chain that holds. Its last hash is another one then. Every
  export has the last hash; `PLAYLOG VERIFY hash` says whether that entry is still in the log. So keep the reports that were sent.
- The composer (`TCOM`), the record label (`TPUB`) and the ISRC come from the file's tag; they are also in `CINF`. An ISWC is not read.
- OV DJ never deletes from the log, and it is not in a venue's export.

| Command (admin) | Reply |
|---|---|
| `PLAYLOG` | `201` and `{"private","entries","hash"}`: the last entry's number and hash |
| `PLAYLOG GAMES` | `201` and the games with a play in them, newest first: `[{"game":37,"time","plays":58,"home","away","session","ovr"}]` |
| `PLAYLOG EXPORT [GAME n] [FROM yyyy-mm-dd] [TO yyyy-mm-dd] [AS CSV\|JSON\|TEXT]` | `201` and `{"name","text","plays","no_composer","no_isrc","no_end","entries","hash","ok"}`: the file's name and text, how many plays it has and how many lack a composer, an ISRC or an end, the log's last entry and hash, and whether the chain holds. `CSV` (the default) is in Swedish for STIM and SAMI, with `;` for a spreadsheet; `TEXT` is a set list. `404` for no such game |
| `PLAYLOG SPONSORS [GAME n] [FROM yyyy-mm-dd] [TO yyyy-mm-dd]` | (#403) `201` and the sponsors that something was played for: `[{"sponsor":"The Ice Bakery","plays":12,"heard":96000,"no_end":0}]`, `heard` in ms |
| `PLAYLOG EXPORT … SPONSOR name\|* [IN SV\|EN]` | (#403) The report to that sponsor, or of each: every play with date, time, game, title and how long it was heard, the count and the time in all, and the check sum. `CSV` or `TEXT`; in Swedish, or in English with `IN EN`. A play has the sponsor its song had when it was played (`"sponsor"` in the log's entry); a `PREVIEW` is not in it |
| `PLAYLOG VERIFY [hash]` | `201` and `{"ok","entries","hash","cut","faults":[{"entry","what"}]}`; with a hash also `"found"`, the entry that has it, or null. `cut` counts lines a power cut left unfinished: no fault |

## MCP: planning with a language model (#318)

The engine can be an [MCP](https://modelcontextprotocol.io) server, so that a language model such as Claude helps to set up and plan a
show: "make a game type for an F14 game", "put more rock in Break music". It is **off** until `default.toml` says otherwise:

```toml
[mcp]
enabled = true
```

Restart the engine; its log says where it listens. In Claude Code on the same computer:

```
claude mcp add --transport http ovdj http://127.0.0.1:5272/mcp
```

Another MCP client that takes an HTTP address is given the same one. The transport is Streamable HTTP, for MCP 2026-07-28 and the
versions before it (2025-11-25 and earlier).

| Tool | What it does |
|---|---|
| `show_info` | The buses (channels) and their lanes: name, switches, how many songs, whether it plays |
| `lane_songs` | The songs of a lane, in order |
| `check_before_game` | Whether the show is ready for the game (`CHECK`): outputs, songs that are not found, Spotify, OVR and the automations |
| `find_music` | Searches the music folder by words, style or folder; sorts by name, length, tempo or when it was added |
| `add_songs`, `remove_song` | Puts songs on a lane, takes one off |
| `add_lane`, `rename_lane` | Makes a lane, gives one another name |
| `list_game_types`, `read_game_type` | The game types saved on the engine's computer |
| `save_game_type` | Saves the lanes as they are as a game type |
| `make_game_type` | Makes a game type of lanes and songs, and saves it. The lanes in use stay as they are: load it in OV DJ |

**What it cannot do.** There is no tool that plays, stops, announces, mixes, removes a lane, or loads a game type or a session, and
the engine refuses those commands from MCP whatever is asked. A lane that plays, is paused or is covered is not changed.
Otherwise the tools send the commands a device sends, with the same refusals, and every device shows the change at once. A change has no undo.

**What a model gets to know.** Song names, titles and artists from the music folder, the lanes and the game types. They go to whoever runs
the model. Of Spotify it gets nothing: a Spotify song on a lane is `(a Spotify song)`, and none can be found or added.

**From another computer.** Set `address = "0.0.0.0"` in `[mcp]` (or one address of the engine's) and open the port in the firewall. The program must then show the token of a
[paired device](#pairing) with every request. Make one for it on the engine's computer:

```
(echo PAIR; sleep 1) | nc 127.0.0.1 5270                       # shows the PIN
(echo 'PAIR 123456 "Planner"'; sleep 1) | nc 127.0.0.1 5270    # with that PIN: shows the token. READONLY after the name: it changes nothing; the first is an Admin, others are Volunteers until `ROLE`
claude mcp add --transport http ovdj http://ADDRESS:5272/mcp --header "Authorization: Bearer TOKEN"
```

`UNPAIR "Planner"` takes it back at once. The connection is not encrypted, as OVCP's is not: only on a network you trust. A web page is refused,
as for the WebSocket (`ovcp.origins`), and so is a name that is not the computer's own: use its address.

**The game types' files** are in `OV DJ` in the user's documents, where OV DJ Desktop on the same computer has them, or in `gametypes` in the
engine's data folder when there is no such folder; `gametypes` in `[mcp]` names another. A Desktop on another computer does not see
them: open the file there. A file that is replaced leaves a `.bak`, and keeps Desktop's own part (the look of In-game, the
Stream Deck's keys).

## Match and OVR

OVR is the Swedish federation's game reporting. OV DJ never connects to OVR itself; it reads the public pages of
stats.swehockey.se: `/Game/Events/{id}` (goals with assists, penalties, timeouts, goalie changes, the score and,
when final, shots, saves, PIM and PP) and `/Game/LineUps/{id}` (numbers, names, lines, goalies, coaches, referees).

Commands (all on topic MATCH):

| Command | Reply |
|---|---|
| `MATCH INFO` | `201` and the match state (below) |
| `MATCH SET [SCORE h a] [HOME h] [AWAY a] [PERIOD p] [CLOCK mm:ss] [RUN ON\|OFF] [HOMENAME "x"] [HOMECODE x] [AWAYNAME "x"] [AWAYCODE x]` | `202`, whatever feeds the match. While an adapter feeds the game time a change holds until its next report. The team names by hand: see "Teams by hand". `RUN ON` starts the clock by hand (#414): it goes on by itself to the period's end, and stands then. A stop keeps the part of a second that has gone, `RUN ON` while it goes changes nothing, and a clock past the period's end is brought back to it. After a restart of the server it goes on with the time that passed added, or stands at the period's end when that has passed, and a `WARNING` says which (#459). `MATCHINFO` has `running` when it starts, stops and ends, and a device counts on from `clock` in between. After that `PERIOD p` puts it at the start of that period, standing |
| `MATCH FORMAT` | (#289) `201` and `{"format":{…},"formats":[…]}`: how this game is played, and every format there is. The server's own are named by their shape (#620), with the breaks of the Swedish rules: `3×20`, `3×15`, `2×20`, `2×15`, and for pool play `3×8`, `2×12`, `2×8`, `1×16`, `1×15`. Two more keys, only in a format that has them: `"first_intermission"` when the first break is another than those after it (3×15: `04:00`, then `15:00`), and `"running_clock":true` when nothing stops the clock (pool play); it is there to be shown, and starts or stops nothing |
| `MATCH FORMAT USE "name"` | `202`: this game is played so. `404` for no such format. An `x` or `×`, with or without spaces, is the same: `3x20`. The names of before #620 (`Seniors`, `F14`, `Youth`) are still taken |
| `MATCH FORMAT SAVE "name" PERIODS n LENGTH mm:ss [INTERMISSION mm:ss] [OVERTIME NONE\|OPEN\|mm:ss] [SHOOTOUT ON\|OFF]` | `202`: the venue's own, made or changed, and used for this game. 1 to 4 periods. `403` for one of the server's own names or a time out of range |
| `MATCH FORMAT REMOVE "name"` | `202`; a game that is played so goes on so. `403` for one of the server's own. An own one from before that has a name the server now has is instead of the server's, until it is removed |
| `MATCH GAME id` / `MATCH GAME OFF` | `202`: choose this game, by its number on the site followed, or none (its data goes too); another game starts from nothing (see `MATCHGAME`) |
| `MATCH GAMETIME OVR` / `PROFIXIO` / `GENIUS` / `GPIO` / `OFF` | `202`: that site feeds the game time (see "Other sites"), the scoreboard does, or nothing (it goes on by hand from what it was); `501` for OVR on a server built without `ovr`, and for `GPIO` without a `[gametime.gpio]` |
| `MATCH MATCHDATA OVR` / `PROFIXIO` / `GENIUS` / `OFF` | The same for the match data: the events, the stats and the line-up |
| `MATCH OVR ON` / `MATCH OVR OFF` | The older words for `MATCH MATCHDATA OVR` / `OFF`; they leave the game time as it is |
| `MATCH LOG [n]` | `200` and the latest n events (all without n), oldest first, one JSON per line |
| `MATCH ROSTER` | `201` and `{"home","away","referees","linesmen"}`, each team `{"name","players":[{"number","first","last","position":"G\|D\|F\|P","line"}],"coaches":[{"role","name"}]}`; `404` before the line-up is read |

Events:

- `MATCH`: an event added or corrected on OVR, `{"id","type","period","clock","team","details"}`. `type` is
  `goal` (details `score`, `situation` like `EQ`/`PP1`/`SH1`, `scorer`, `assists`), `penalty` (`penalty` as
  written, `minutes`, `player` or null for a team penalty, `reason`, `from`, `to`), `timeout`, `foul` (basketball:
  `player`, `reason`), `gk_in`, `gk_out` (`player`) or `other`. A player is `{"number","first","last"}`. A correction (an assist added, a penalty cut short
  by a power-play goal) comes again with the same `id`; an event taken back comes with `"removed":true` and no
  details. The `id` is the clock, the type and the team (and a count when they repeat), so it does not change
  when players are added.
- `MATCHINFO`: see below, when one of its fields changes, by hand or from OVR.
- `MATCHGAME`: another game is followed (`MATCH GAME id`, `MATCH GAME OFF`, a session loaded with another game).
  The body is the whole match state (as `MATCH INFO`, below) for the new game: a device drops everything it had
  of the old game (its events, teams, score, clock, penalties, read marks) and takes this. Nothing of the old game
  stays on the server either: its events, line-up, teams, score, period, clock and penalties go, and so do the
  values set by hand with `MATCH SET` (the new game starts 0–0, period 0, no clock, until OVR reports or they are
  set again; only while OVR feeds the game time: else the score, period and clock stay); the saved state keeps only the new game's id and those values. `OVR` and `MATCHINFO` follow, as
  they changed. The new game's events come as `MATCH` events from its first page read.
- `OVR`: see below, when one of its fields changes. `connected` is true at the first page read, false after 3
  failed fetches in a row.

`SUBSCRIBE` and `INFO` (without an address) include the `MATCH INFO` object as `match`. The read-out text, in
Swedish or English, is built by the device from these fields, not by the server.

**Poll rate.** The events page every 10 s, the line-up at the start and every 3 minutes until the game starts.
The site sends `cache-control: public,max-age=15`, and in a test on 2026-12-20 a change showed up about 10 s
(1–21 s) after its "Last update", with the goal and its assists in the same update. Asking faster gains nothing;
the cache is not bypassed. A finished game is read once a minute. The User-Agent is a plain `OVDJ/0.1`.

**Privacy.** The players are often children. Their names are kept in memory only, for the game being followed,
and are never written to disk or to a log; the fetcher logs counts, times, event types and team codes. Test pages
use invented names only. Ask the federation (Svenska Ishockeyförbundet; the site is made with Impleo IT Solutions)
before spreading an app that reads the site automatically.

### Other sites: handball and basketball (#467)

The game feed is the same for every sport. What OVR is for hockey, **Profixio** is for Swedish handball (and basketball's lower leagues)
and **Genius Sports** for Basketligan. `MATCH GAMETIME` and `MATCH MATCHDATA` name the site, `MATCH GAMES` lists its games, and
everything else (`MATCH`, `MATCHINFO`, `MATCHGAME`, `OVR`, `MATCH ROSTER`, the scripts) is as with OVR. `source` in `OVR` and in the match
state is `ovr`, `profixio` or `genius`.

- **One game, on one site.** A section switched to another site takes the other section along, if a site feeds that too, and the game
  chosen on the old one goes. With both off the site last used stays, for `MATCH GAMES`.
- **Profixio**: the match page (`/app/lx/match/<id>`) once, for the teams, the start and the signed address of the match's JSON; the
  JSON every 10 s, and at once when the site's push connection (`wss`, the Pusher protocol) says that something happened. The push
  carries nothing that is used here: without it a goal is seen within 10 s. The clock between two events is counted from when the
  period began, as the site's own page does. The list is the first 25 of a day, so say whose: `club` or `venue` in `[profixio]`.
- **Genius Sports**: the game's JSON every 10 s, asked for only when it has changed. The site keeps it for 30 s (`max-age=30`; seen in
  a live game 2026-12-29), so what is shown can be 40 s old, and a script that plays at a goal is as late (#680). There is none before the game's table has begun:
  until then the teams and the start are the league's list's. In a break the period is the one before it, until the next has begun.
  A league whose list cannot be read is left out of `MATCH GAMES`, and the log says which; `500` only when none can (#614).
- **A game that has begun is not taken back by one bad answer** (#613): a page without events and period then counts as a failed fetch, as
  does Genius Sports' `403` or `404`. A page that says so 6 times in a row, about a minute, is believed: the table started the game over.
  That a game has begun is in the saved state, so this holds from the first reading after a restart too (#629).
- **After a restart** the teams, the score, the period and the clock are as the site said last, and the state is `stale` until it answers
  (#658). They are in the saved state; the events, the penalties and the players are not.
- **Events**: a goal has `points` when it is worth more than 1, and `situation` `7M` (a penalty throw), `2P`, `3P` or `FT` (a free
  throw). A suspension is a `penalty`. A basketball foul is a `foul`: nobody sits it out. Warnings, awarded throws and the like are
  `other`. The `id` is the site's own. Scripts hear one `goal` a team for each reading: of two baskets within 10 s, the last.
- **Line-ups**: `position` is `G` or `P`, without lines; handball's leaders have the roles `A` to `E`.
- **The format is the game's own** (`MATCH FORMAT`, the game type's `game`): with another length or number of periods the time left is
  wrong or missing.
- **Terms.** Both are read without a login, as anybody's browser reads them, and nothing is stored or passed on. Genius Sports' data is
  normally licensed: ask Svensk Basket (or Genius Sports) before a club depends on it. Names stay in memory only, as OVR's.

### Teams by hand (#77)

For a game OVR does not report (an F10 poolspel), the teams can be set by hand: `MATCH SET HOMENAME "Testby HC"
HOMECODE TBY AWAYNAME "Provstads IF"`, any of them. A name is trimmed to 40 characters; `""` takes the team off. The
short form (the scoreboard's) is up to 4 letters or digits in capitals, made from the name's first three when not
given; `HOMECODE` alone changes the team set before (`403` when no team is shown). They are `home`/`away` in `MATCHINFO`
and the match state, shown **until OVR names the teams**: OVR's page then rules, and a name set while
it does holds until its next page (#191). They are kept as the score is (saved state, sessions); a new game (`SESSION LOAD … FRESH`,
`SESSION NEW`) keeps them, and following another OVR game (`MATCH GAME`) drops them with the
other values set by hand.

### Proposed additions to the spec: the first OVCP screen

Not in the spec doc yet; built so a browser screen can follow a game with OVCP alone.

**Read marks**, shared by every device, in memory only like the names:

    MATCH READ <event id>     → 202 MATCH OK; 404 MATCH ERROR for an id not in the game
    MATCH UNREAD <event id>   → 202 MATCH OK

Every MATCH event object (the `MATCH` event, `MATCH LOG`, the state's `events`) has `"read"` (false when new)
and `"changed"`. READ and UNREAD send the event again as `101 MATCH` with the new `read` (same id, the rest as
before) to every device subscribed to MATCH. A correction of a read event keeps `"read":true` and has
`"changed":true` (the device shows "ASSIST ADDED"/"CHANGED"); the next READ clears `changed`, as does UNREAD.
A correction of an unread event stays unread. A removed event has `read` as it was and `changed` false. The marks
are kept per game id: when another game is followed they are put aside, and following that game again brings back
its own marks (and `changed`) on its events still there, never another game's (event ids repeat between games). A
game never followed before has none. They are in memory only, so none after a restart.

**The day's games:**

    MATCH GAMES [YYYY-MM-DD]  → 201 MATCH OK, then one JSON line:
    [{"id":"1195846","time":"10:30","home":"…","away":"…","league":"U14F Grupp B","arena":"…","status":"final|live|later"}]

Today (local time) without a date. Read from `/GamesByDate/{date}/ByTime/{district}` (`[ovr] district`, 15 is Stockholm) when asked and
the list is older than 60 s; by start time. `league` is the group heading without the district. Only games with
an events page are listed (the others cannot be followed). The list shows a result only for a finished game, so
`status` is `final` with a result (or for an earlier day, or 3 hours after the start), `live` once the start
time has passed, `later` before. `501 MATCH FAILED` without the `ovr` feature; `500 MATCH FAILED` when the site
could not be read; `403` for a date that is not one.

**The OVR connection (#40)** is the server's, not a device's: every device follows it. It is on while OVR feeds the game time
or the match data, and a device shows its Game sheet while OVR feeds the match data. `MATCH GAME <id>` chooses the game and
`MATCH GAME OFF` chooses none (and drops the game's data). With OVR feeding neither, polling stops (a page still on its way
is dropped), OVR is no longer connected, and the game chosen and what was read of it stay; on again, polling goes on from there.
`OVR` and the state carry

    {"on":true|false,"game":"1195846"|null,"polling":true|false,"connected":true|false,"last_update":"2026-12-20 10:10:18"|null}

`polling` is true when the connection is on, a game is chosen and the fetcher runs (feature `ovr`);
`last_update` is the site's "Last update" of the last page read. `OVR` is sent when one of them changes (so at
every new "Last update").

**Game time and match data (#191)** are two sections, each fed by one adapter or none; nothing is merged between them.
As with a consumer in CasparCG's file, an adapter is a table named by its type under its section in `default.toml`:

    [matchdata.ovr]       # OVR feeds the match data
    # [gametime.ovr]      # and can feed the game time too

    [ovr]                 # OVR's own settings, once, whichever sections it feeds
    district = 15

No table: no adapter. One adapter per section. An adapter the server does not have (a score table, `rs232`, is not built yet), or a second one but for the scoreboard,
stops the server at start, naming the line. The file is for the first start only; `MATCH GAMETIME` and `MATCH MATCHDATA` switch while the server
runs, and what they set is kept in the saved state. A file from before the sections (`[ovr] follow = true`) still means both.

- **Game time** is what a venue's scoreboard shows: `score`, `period`, `clock` and `left`, `running`, `overtime`,
  `final`, `timeouts` (taken) and `penalties`. It is shaped by what score tables send; an adapter leaves what it does not
  know null. OVR does not know `running`; neither knows the length of the `overtime`. By hand gives the score, period and clock, and `running` once `MATCH SET RUN` was used.
- **The scoreboard (#533)**, `gpio`, is a contact of the arena's that says whether the game clock runs, and nothing else: the engine
  counts. Its first start is the 1st period. A start when the period has been over for a minute is the next one, or the overtime
  when the format has one; a period counts as over with 5 s left, as the two clocks may differ a little. `MATCH SET` puts the clock
  or the period right, and it goes on from there while the arena's runs. The score is by hand. With `OVR` the time is OVR's, and the
  input only says whether the clock runs, to the devices and to the scripts. `OFF`: the input is not heard, as when the wire is broken.
  `scoreboard` in `MATCHINFO` is null without an input, else `{"running":true|false|null}` (null: it cannot be read).
  When it stops with 1 s left by the engine's count the period is over, and with up to 5 s left when it has stood for a minute: the two
  counts can differ a little (#552).
  A scoreboard that also counts down a warm-up or an intermission on the same contact is not told from a period.
- **Match data** is the game's record: the events, the stats and the line-up.
- **By hand is no adapter:** `MATCH SET` always works. An adapter's next report replaces what it set (OVR's comes within 10 s
  while it answers); `MATCH GAMETIME OFF` keeps the score by hand, from what it was. A failed adapter's last state stays,
  and is corrected by hand in the same way.
- `gametime` and `matchdata` say each section's `adapter` (`ovr`, or `gpio` for the game time; null: none) and its `state` (null without an adapter): `ok`, `waiting`
  (nothing read of this game yet) or `stale` (3 failed reads in a row: what was read last stays).
- `matchdata.score` is the score of the record, and `mismatch` is true when the game time has another one. A device
  shows both then. A goal is on the score table some 20 s before OVR has it, and a mistake on either side stays.
- Following another game leaves a score that is not OVR's: the wrong game followed, and changed for the right one, does
  not touch the scoreboard.
- **OVR is 10 to 25 s late.** As game time it is to show. Music started by a goal, a penalty or a period's end needs live
  game time: by hand, or later a score table.

**MATCHINFO** is

    {"score":{"home":2,"away":1},"period":2,"clock":"33:10","left":"06:50","running":null,"overtime":null,"span":null,"final":false,
     "timeouts":{"home":1,"away":0},
     "gametime":{"adapter":"ovr","state":"ok"},"matchdata":{"adapter":"ovr","state":"ok","score":{"home":2,"away":1}},"mismatch":false,"scoreboard":null,
     "home":{"name":"Testby HC","code":"TBY"},"away":{…},
     "penalties":[{"team":"TBY","side":"home|away","number":"44","minutes":2,"start":"31:52","end":"33:52"}]}

`clock` is the total game time (`27:00` is 7 minutes into the 2nd period), as the event clocks are: the site
shows the time within the period over the score, and the periods before are added; it is never before the last
event. It moves only when the site reports (or by hand), and is null after the game. `left` is the time left in the period (null when it is not known, as in an overtime of
unknown length). `span` is where the period begins on the total clock and how long it is, `{"from":"25:00","length":"25:00"}`, when the
site says so (Profixio and Genius Sports do), also when the clock goes on by hand from there: then `clock` and `left` go by it and not by the format, which may have longer periods
(#870). That holds while the game time is the site's, also when it does not answer; once the time is set by hand or `MATCH GAMETIME` is another,
a format that is chosen takes over, and the same one again changes nothing (#959). Else it is null. `period` is 1 to the format's last, then `"OT"`; 0 before the game. `format` is how the game is played (#289):
`{"name","periods","length","intermission","overtime","shootout"}`, `overtime` being `"none"`, `"open"` (there is one, its length is not known) or its
length. `overtime` beside it is the length alone, as reported, else the format's. The match state has every format in `formats`, with
`built_in`; `101 MATCHFORMATS` brings the list again when it changed. The format is kept with the game, as the teams by hand are; an event's own
`period` is OVR's: 4 for overtime and 5 for the shots, whatever the format. `home`/`away` are null until a page is read. `penalties` are the penalties that have
started and whose `end` (the event's span, as OVR shortens it after a power-play goal) is after `clock`; none
after the game. `number` is null for a team penalty, `side` null when the team code is neither team. The device
counts down from `end`. `MATCH SET CLOCK` sets the total game time.

**The match state** (`MATCH INFO`, `match` in `SUBSCRIBE`/`INFO`) is MATCHINFO's fields and OVR's, and
`"ovr"` (= `connected`; the connection on or off is `"on"`), `"updated"` (= `last_update`), `"stats"` (on a final page) and `"events"` (every event,
oldest first, with `read` and `changed`).

## Bitfocus Companion (SD-16)

Companion can send OVCP lines itself, with the **Generic: TCP/UDP** connection: host `127.0.0.1` (Companion on the
OVCP server's machine; the server trusts it there), port `5270`, TCP. Each button's action sends one line, ended
with `\r\n`:

| Button | Line |
|---|---|
| Home goal | `PLAY 1-60` |
| Stop the goal song (fade) | `STOP 1-60 MIX 800` |
| Announce | `MIXER 1 DUCK 0.2 300` (and `MIXER 2 DUCK 0.2 300` for the sound effects) |
| Music back | `MIXER 1 DUCK 1.0 800` (and channel 2) |
| Crowd SFX over the music | `PLAY 2-10` |
| A sound effect | `PLAY 2-20` (its lane has one sound and LOOP ON, so the next press has it again) |
| Penalty | `PLAY 1-40` |

The server closes a connection that sends nothing for 15 s. Add a Companion trigger on a time interval (every
5 s) that sends `PING`, or let the connection reconnect before it sends. A Companion module for OVCP (#21) will do
this, and show the lanes' state on the buttons; until then Companion sends and does not show.


**Web files.** `ovdj-engine --web DIR` serves DIR as static files on the WebSocket port (`/` is DIR/index.html);
`/ovcp` stays the WebSocket.
