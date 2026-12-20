# RinkDJ engine protocol, version 1

Every controller (the Qt app, the web client, a phone) talks to the engine the same way:
a WebSocket at `ws://ENGINE:7878/ws` with one JSON object per message. The engine owns the game. A controller
sends commands and draws the state the engine pushes. It keeps only its own view settings (skin, cover art, the open view).

## Engine → controller

| type | when | fields |
|---|---|---|
| `hello` | first, on connect | `protocol` (1), `engine` (version) |
| `state` | on connect and after every change | the whole game, see below |
| `tick` | five times a second between changes | `pos` (playhead, s, or null), `fade` (s of fade left), `clock` (s left in the period) |
| `sessions` | on connect and after a session is saved or deleted | `list`: `name`, `saved` (seconds since 1970), `home`, `away`, `tracks`, newest first |
| `deck` | on connect, and when a key of the Stream Deck changes, a deck is plugged in or out, or its skin or brightness is set | `connected` (a deck is plugged in), `skin`, `brightness` (0–100), `keys`: 32 key faces, see below |
| `toast` | a short message for people, after a command or an event (to the sender, or to everyone for events) | `text` |
| `error` | a command could not be done (to the sender) | `text`; `code` `exists` with `name` when Save as would replace another session |

The game in `state`:
- `teams {home, away}`, each `{name, short}`; `session` (the name of the session it was loaded from or saved as, or null) and `dirty` (changed since then).
- `score {home, away}`, `period`, `clock`, `clockRun` and `auto` (the queue auto-advances).
- `slots[]`: `id`, `name`, `c` (the skin colour token), `mode` (`sequence|random|shuffle|playlist`), `keys`, `ic` (icon), `team` (`home|away`, goal slots only), `interrupt`, `continuous`, `next` (the index of the next track, or null when all have played), and `tracks[]`.
- `queue[]`: tracks.
- A track has `t` (title), `a` (artist), `src` (`local|spotify|stream`), `path`, `dur`, `start` and `len` (in seconds; a `len` of 0 plays to the end), and `st` (`w` waiting or `x` played).
- `now`: what plays, or null. It has `kind` (`slot|queue`), `id` (the slot), `i` (the track), `pos`, `paused`, `fade` and `preview`.
- `resume`: what a goal song interrupted, which plays again when the goal song ends, or null.

The keys in `deck` are the Stream Deck XL's, row by row (8 × 4), as the engine lays them out (requirements/04-sd-stream-deck.md):
the first 8 slots; Fade out, Pause/Play, Next, Auto, then what plays over four keys (slot, title, artist, time left);
Home +1, Home −1, the score, Away +1, Away −1, the clock, the period and New game; then slots 9–16, if any.
Each key has `label`, `sub` (a second line, such as a slot's next track), `big` (large text: a score, the clock; may be left out),
`icon` (an icon name; may be left out), `color` (a skin token such as `home`, without the `--`; empty for a blank key),
`lit` (the slot that plays, a switch that is on), `gray` (played out, or nothing to act on), `hold` (acts only when held for 2 s)
and `press` (pressing it does something). Clients draw the keys in their own skin; the deck in the engine's deck skin.

**Message `{"type":"audio","output":"ok|missing|lost|off","error":…}`:** sent on connect and whenever the sound output changes (#1). `missing`: no output device was found; `lost`: it went away while running. In both cases the engine tries again every 2 s, restarts what should be playing when the device is back, and every controller shows a banner. `off`: simulated on purpose (`--no-audio`). `error` is the last device problem, in words for the operator.

**Errors:** a local file that cannot be opened or decoded gives `{"type":"error","code":"unplayable","text":"<title> could not be played: the file is missing"}` (or `…cannot be decoded`), and the engine goes on as for Spotify below. A damaged `game.json` gives `{"type":"error","code":"warning","text":…}` to every controller that connects while the engine runs: the engine started from `game.json.bak` (or empty) and kept the damaged file as `game.json.broken-<time>` (#2).

`GET /health` answers 503 when the game state is poisoned or the ticker has stopped (#3), and `ok, but the sound output is …` when there is no sound.

## Controller → engine

`{"cmd": NAME, ...}`:

| cmd | fields | does |
|---|---|---|
| `play_slot` | `slot` | plays the slot's next track. A goal slot adds 1 to its team's score and interrupts what plays; pressing a playing slot again restarts it |
| `next` | | the slot's next track for a playlist slot, otherwise the next waiting queue entry |
| `pause` | | pauses or resumes |
| `fade` | | fades out over 3 s, then stops |
| `panic` | | stops at once |
| `set_next` | `slot`, `i` | makes a waiting track next, or marks a played one as waiting |
| `queue_row` | `i` | plays a waiting queue entry now, or marks a played one as waiting |
| `reshuffle` | | shuffles the waiting tracks of the random and shuffle slots |
| `new_game` | | clears the played marks; score 0–0, period 1, clock 20:00 |
| `score` | `team`, `delta` | changes a score |
| `clock_toggle`, `period_next` | | runs or stops the clock; moves to the next period |
| `auto` | `on` | the queue auto-advances, or not |
| `nudge_start`, `set_start` | `slot`, `i`, `delta` or `start` | moves a track's start point |
| `preview` | `slot`, `i` | plays a track from its start, without marking it as played |
| `teams` | `home`, `away`, each `{name, short}` | sets the teams; the short form is upper case, at most 4 characters, taken from the name when empty |
| `session_save` | `name` (optional), `overwrite` | saves under `name`, or under the current session's name. Another session of that name is replaced only with `overwrite` |
| `session_load` | `name`, `fresh` | loads a session and stops the music; `fresh` starts a new game with its setup |
| `session_delete` | `name` | deletes a saved session |
| `deck_press` | `key` (0–31), `down` (default true) | a Stream Deck key goes down, or up with `down: false`. Keys act when they go down; New game (`hold`) acts once it has been down for 2 s, and letting go sooner only gets a toast |
| `deck_brightness` | `value` (0–100) | the deck's brightness |
| `deck_skin` | `skin` (`lcars`, `solarized-dark`, `solarized-light`) | the skin the deck draws its keys in |

The engine saves the game after every change, in `~/.local/share/rinkdj/game.json`, and goes on from there after a restart.
Saved sessions are files of their own in `~/.local/share/rinkdj/sessions/` (requirements/01-se-sessions.md).
The deck's skin and brightness are kept in `~/.local/share/rinkdj/deck.json`.

## The Stream Deck

The engine looks for a Stream Deck XL on USB when it starts, and every 2 s while there is none, so a deck can be
plugged in or out at any time (`--no-deck` turns this off). It draws each key that changes and sends the presses through
`deck_press`, like any other controller. Without the udev rule (packaging/60-rinkdj-streamdeck.rules, installed by
the package) only root can open the deck; the engine then logs that it found a deck it cannot open.

## Spotify

See requirements/03-sp-spotify.md. The engine plays Spotify tracks through its own mix: Spotify’s web player runs in a browser the engine starts, and its sound is taken into the engine (librespot is a fallback). Fades, volume and pausing therefore work as for local files. While the browser starts, `state` is `connecting`; it is `ready` once the player is registered with Spotify. The player page and its WebSocket (`/spotify/player`, `/spotify/player/ws?key=…`) are internal to the engine, not for controllers.

**Message `{"type":"spotify", …}`:** sent on connect and whenever the status changes.
| Field | Meaning |
|---|---|
| `state` | `off`: built without Spotify · `out`: not logged in · `login`: waiting for the sign in · `connecting` · `ready` · `error` |
| `user` | who is logged in, when `ready` |
| `text` | why it is `off` or `error` |
| `url` | Spotify's sign-in page, while `login` |
| `redirect` | `http://127.0.0.1:8898/login`, where the browser ends up after the sign in |
| `sim` | true with `--spotify-sim` |

**Commands:**
| Command | What it does |
|---|---|
| `{"cmd":"spotify_login"}` | Starts a login. The engine listens on 127.0.0.1:8898 for the browser, as long as nothing else holds that port. A controller that opens `url` may also listen there; the desktop client does, and passes the address on with `spotify_code`. |
| `{"cmd":"spotify_code","url":"http://127.0.0.1:8898/login?code=…&state=…"}` | Finishes the login with the address the browser ended up at, for example pasted by the user. |
| `{"cmd":"spotify_logout"}` | Logs out and forgets the login. |
| `{"cmd":"add_link","slot":"pause","link":"https://open.spotify.com/track/…"}` | Adds a track, or every track of an album or playlist, to a slot. Without `slot`, it adds to the queue. |

**Errors:** a track that cannot play gives `{"type":"error","code":"unplayable","text":"<title> could not be played: Spotify refused to stream it"}`. The engine then goes on as if the track had ended, without marking it as played.

**Login storage:** the login is kept in `DATA/spotify/credentials.json`, readable by the engine's user only.

**Engine options:**
- `--spotify-sim` replaces Spotify with a simulation for tests. Any login works, links give made-up tracks, and a track whose ID starts with `0000` is not available.
- The demo's Spotify tracks (`spotify:track:demo-…`) play silently.
