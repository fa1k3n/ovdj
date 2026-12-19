# RinkDJ engine protocol, version 1

Every controller (the Qt app, the web client, a phone, later the Stream Deck) talks to the engine the same way:
a WebSocket at `ws://ENGINE:7878/ws` with one JSON object per message. The engine owns the game. A controller
sends commands and draws the state the engine pushes. It keeps only its own view settings (skin, cover art, the open view).

## Engine → controller

| type | when | fields |
|---|---|---|
| `hello` | first, on connect | `protocol` (1), `engine` (version) |
| `state` | on connect and after every change | the whole game, see below |
| `tick` | five times a second between changes | `pos` (playhead, s, or null), `fade` (s of fade left), `clock` (s left in the period) |
| `sessions` | on connect and after a session is saved or deleted | `list`: `name`, `saved` (seconds since 1970), `home`, `away`, `tracks`, newest first |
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

The engine saves the game after every change, in `~/.local/share/rinkdj/game.json`, and goes on from there after a restart.
Saved sessions are files of their own in `~/.local/share/rinkdj/sessions/` (requirements/01-se-sessions.md).
