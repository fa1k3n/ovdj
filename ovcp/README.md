# ovdj-engine

OV DJ Engine: it holds the lanes, plays the sound, follows the game, and talks OVCP to every device.

| | |
|---|---|
| **[OVCP](OVCP.md)** | The protocol: every command and event, as it is on main |
| [Setting up a venue](docs/setup.md) | `default.toml`, the sound outputs, notices |
| [Pairing](docs/pairing.md) | How a device is let in, and the encrypted ports of a box |
| [The music folder, and what the engine keeps](docs/files.md) | The media folder, the saved state, the play log |
| [Automation](docs/automation.md) | How a script is written, and the shipped ones |
| [The sites a game is followed on](docs/match-sites.md) | OVR, Profixio, Genius Sports |
| [Sound over the network](docs/network-sound.md) | The headphones and the microphone of a desk |
| [MCP](docs/mcp.md) | A language model that helps to plan |
| [Bitfocus Companion](#bitfocus-companion) | OVCP lines from a button |

OVCP was called the Rink Control Protocol (RCP) before (#307), and the WebSocket path `/rcp` still works, with a line in the log. At its first start the engine gives files from
then their new names (`rcp-state.json` is `ovcp-state.json`), and it reads `[rcp]` in `default.toml` as `[ovcp]`.

## The files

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
  `[name] remote` for another device, `pin` and `<$ key` for pairing). A refusal's reason may be left out: `< 403 LANE ERROR` is that refusal whatever it says. Nothing is built in, so a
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
- `src/mcp.rs` (feature `mcp`): [MCP](docs/mcp.md), for a language model that helps with planning.
- `src/handle.rs` (feature `server`): the way to the hub for every edge: its lock, the clock, and who gets which line.
- `src/server.rs` (feature `server`): TCP (5270) and WebSocket (5271, `/ovcp`) on one hub; the WebSocket's Origin check.
- `src/awake.rs`: keeps the computer from going to sleep while a song plays or a game is on (#767).
- `src/health.rs`: how the computer, the sound, the network and the game are, now and for a while back (see [`HEALTH`](OVCP.md#how-engine-is-health)); pure. `src/vitals.rs`
  (feature `server`) asks the computer itself, once in 10 s.
- `src/pair.rs`: pairing devices from other computers: the PIN, the tokens (see [Pairing](docs/pairing.md)).
- `src/media.rs` (feature `media`, on with `server`): the media folder scanner, its cache and the watcher.
- `src/config.rs` (feature `server`): `default.toml`, [the venue](docs/setup.md).
- `src/notice.rs` (feature `notice`, on with `ovr`): tells an address when something goes wrong (see [Notices](docs/setup.md#notices)).
- `src/spotify_edge.rs` (feature `spotify`): the STREAMING commands for Spotify and Spotify lengths, done with the
  `ovdj-spotify` crate (`spotify/`), and Spotify's player page served at `/spotify/player` on the
  WebSocket's port. The hub hands such work out as jobs; session files simulate Spotify.

## Running it

Try it by hand (fake audio, demo clips; the venue from `default.example.toml`, channels 1 and 2 with no lanes):

    cargo run -p ovdj-engine --features server -- --config ovcp/default.example.toml
    # then: nc 127.0.0.1 5270, or a WebSocket to ws://127.0.0.1:5271/ovcp, and add lanes:
    # LANE ADD 1-20 "Break music" RESUME ON AUTO ON LOOP ON

With sound, the clips being the files in [the media folder](docs/files.md#the-media-folder) (`goals/a` is `DIR/goals/a.mp3`):

    cargo run -p ovdj-engine --features server,sound -- --sound --media DIR

Following a game on OVR (feature `ovr`; find the game's id on `/GamesByDate/YYYY-MM-DD/ByTime/15`):

    cargo run -p ovdj-engine --features ovr -- --ovr --game 1198283

`--ovr` takes the game time and the match data from OVR, as `[gametime.ovr]` and `[matchdata.ovr]` in `default.toml` do, at
the first start only (no saved state yet); after that the server keeps what was last set with `MATCH GAMETIME` and
`MATCH MATCHDATA` (see [The match](OVCP.md#the-match)).

Options: `--config FILE`, `--media DIR`, `--data DIR`, `--listen ADDR:PORT`, `--ws ADDR:PORT`, `--web DIR`, `--sound`,
`--ovr`, `--game ID`, `--spotify-sim`, `--spotify-client-id ID`, `--spotify-window`. They override `default.toml`. Without a media folder, a few demo clips.

A browser screen can be served from the WebSocket port: `--web DIR` serves DIR's files, so `http://host:5271/` is
`DIR/index.html` while `ws://host:5271/ovcp` stays OVCP:

    cargo run -p ovdj-engine --features ovr -- --ovr --web DIR --ws 0.0.0.0:5271

Another device must then be paired once: the server prints a PIN in its log (see [Pairing](docs/pairing.md)).

The state and the sessions are kept in the data folder (`--data DIR`, default `$XDG_DATA_HOME/ovdj`).

With Spotify (feature `spotify`; the login is kept in DATA/spotify, DATA being
`~/.local/share/ovdj`, `--data` or the config's data path):

    cargo run -p ovdj-engine --features spotify -- --sound --media DIR --spotify-client-id ID   # once; or write it in Setup › Spotify
    cargo run -p ovdj-engine --features spotify -- --spotify-sim                                 # simulated, no sound

Don't run two ovdj-engine with Spotify on one computer: they would share the login folder, the player's browser
profile, the `ovdj_spotify` sink and 127.0.0.1:8898, and each stops the other's browser at start.

## Bitfocus Companion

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
