# rinkdj-deck

The Stream Deck XL over RCP (requirements/04-sd-stream-deck.md, SD-11 to SD-19). `rinkdj-deck` is a small helper
that drives the deck as an ordinary RCP client of `rinkdj-rcp`: TCP to the server, `HELLO 0.1 deck-<hostname>`,
`SUBSCRIBE`, a keepalive `PING` every 5 s, every command tagged with `REQ`, and a reconnect with backoff. The
desktop app starts it when its Stream Deck setting is on and stops it when it quits; it also runs on its own, so a
deck works without the desktop app and next to Bitfocus Companion.

The crate is also the engine's: the key faces, their pictures (`render`) and the device on USB (`device`) are
shared, and the engine keeps its own deck (its layout of slots) until #23 retires the engine.

## Run it

    cargo run --release -p rinkdj-deck -- --rcp 127.0.0.1:5270

| Option | |
|---|---|
| `--rcp HOST:PORT` | The RCP server (default `127.0.0.1:5270`; a host alone gets port 5270) |
| `--name NAME` | The name it says HELLO with (default `deck-<hostname>`) |
| `--config FILE` | Its settings (default `~/.config/rinkdj/deck.json`) |
| `--exit-with-stdin` | Stop when stdin closes. The desktop app starts it so, so it never outlives the app, even after a crash |

It prints `rcp connected|disconnected` and `deck connected|disconnected` on stdout when they change; the
desktop app shows them in Settings. Logs go to stderr (`RUST_LOG=debug` shows every line it sends). On stop
(SIGTERM, Ctrl+C, stdin closing) it blanks the keys.

Run it on the server's own machine: the server trusts connections from there. It does not pair (no PIN, no
token), so the server refuses it from another computer.

Only one program can use a deck: start the engine with `--no-deck` while `rinkdj-deck` runs (until #23).
The udev rule `packaging/60-rinkdj-streamdeck.rules` lets the logged-in user open the deck without root.

## Settings

`~/.config/rinkdj/deck.json` (`$XDG_CONFIG_HOME/rinkdj/deck.json`), read again when it changes; the desktop app's
Settings write it:

    {"skin": "lcars", "brightness": 70, "announce": 20}

`skin` is `lcars`, `solarized-dark` or `solarized-light`; `brightness` 0–100; `announce` how low Announce takes
the music, in per cent (the web screen's default).

## The keys

    0  1  2  3  4  5  6  7    lane pads (every lane but the presets): by channel, the highest layer first
    8  9 10 11 12 13 14 15    Stop music, Pause/Resume, Announce | now playing: lane, title, time left | – | Stop now
    16 17 18 19 20 21 22 23   Home +1, Home −1, score, Away +1, Away −1, clock, period, New game
    24 … 31                   more lane pads, then the sound-effect pads (lanes set PAD ON)

With the standard game type the top row is Home goal, Away goal, Penalty, Power play, Break music and
Intermission, and Crowd SFX (a sound-effect pad) starts the bottom row. A lane key shows the lane's own colour
(`COLOR`) and icon (`ICON`: a built-in name, drawn with the deck's pictures, or SVG path data, drawn as one path
clipped to the icon's box) when the server has them; without them the key picks both by the lane's name, as
before. The keys are worked out from the server's state only (SUBSCRIBE, INFO and the events), never from the
deck's own presses, by the same rules as the web screen (`clients/rcp-web/app.js`):

| Key | Sends |
|---|---|
| A lane pad | `PLAY ch-layer`; when it plays, `STOP ch-layer MIX 800`. Shows the lane's name, and Cued (with the song), the time left (lit), Covered, Paused or Nothing cued (gray) |
| A sound-effect pad (`PAD ON`) | `PLAY ch-layer "clip" ALONGSIDE` (its one sound, by name, so the cue stays); when it plays, `STOP ch-layer MIX 800` |
| Stop music | `STOP ch-layer MIX 800` for every sounding or covered lane, the lowest layer first on each channel |
| Stop now | The same with `MIX 0`; set apart at the end of the row |
| Pause / Resume | `PAUSE` or `RESUME` of the top lane that plays (never a toggle) |
| Announce | `MIXER c DUCK 0.20 300` on every channel; lit while ducked, and then `MIXER c DUCK 1.0 800` |
| Home/Away +1, −1 | `MATCH SET HOME n` / `AWAY n` (absolute), held 2 s. Gray while OVR is connected (its score rules) |
| Period | `MATCH SET PERIOD n+1`, up to overtime. Gray while OVR is connected |
| New game | `SESSION LOAD "name" FRESH` (the session loaded), else `SESSION NEW`, held 2 s. The server refuses it while a song plays |

A key that is held shows lit ("Keep holding") until it acts; let go sooner and nothing happens. Without the
server every key is gray and does nothing, and the now-playing key says "Not connected".

## Bitfocus Companion

Companion can send RCP lines itself, with the **Generic: TCP/UDP** connection: host `127.0.0.1` (Companion on the
RCP server's machine; the server trusts it there), port `5270`, TCP. Each button's action sends one line, ended
with `\r\n`:

| Button | Line |
|---|---|
| Home goal | `PLAY 1-60` |
| Stop the goal song (fade) | `STOP 1-60 MIX 800` |
| Announce | `MIXER 1 DUCK 0.2 300` (and `MIXER 2 DUCK 0.2 300` for the sound effects) |
| Music back | `MIXER 1 DUCK 1.0 800` (and channel 2) |
| Crowd SFX over the music | `PLAY 2-10 ALONGSIDE` |
| A preset's sound | `PLAY 2-20 "sfx/air-horn" ALONGSIDE` |
| Penalty | `PLAY 1-40` |

The server closes a connection that sends nothing for 15 s. Add a Companion trigger on a time interval (every
5 s) that sends `PING`, or let the connection reconnect before it sends. A Companion module for RCP (#21) will do
this, and show the lanes' state on the buttons; until then Companion sends and does not show.

## Tests

    cargo test -p rinkdj-deck

The key layout and what each key sends, from a fake RCP state (keys.rs); the settings file; the framing of RCP
lines; the key pictures in every skin; and `tests/rcp.rs` against a real RCP hub on a free port: a key press
sends the right command and the key follows the event. `RINKDJ_DECK_PNG=DIR cargo test -p rinkdj-deck
write_pngs` writes every key in every skin to DIR, to look at. No test needs a deck.
