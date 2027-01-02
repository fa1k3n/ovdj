# OVCP, the OV DJ Control Protocol

How a device talks to OV DJ Engine: text lines over TCP or a WebSocket, in the style of CasparCG's AMCP. This is the one reference of version
0.1 **as it is on main**: each command and each event once. What the engine is set up with and keeps is in pages of its own:
[setup](docs/setup.md), [pairing](docs/pairing.md), [files](docs/files.md), [automation](docs/automation.md), [the match sites](docs/match-sites.md), [MCP](docs/mcp.md) and [sound over the network](docs/network-sound.md).

**A change to OVCP changes this page in the same pull request. A proposal is an issue, and is never written here.**

| | |
|---|---|
| [Lines and replies](#lines-and-replies) | Lines, `REQ`, codes, refusals |
| [The connection](#the-connection) | `HELLO`, `PING`, `SUBSCRIBE`, `UNSUBSCRIBE`, `INFO`, `MESSAGES`, `VERSION`, `BYE` |
| [Who may send what](#who-may-send-what) | Not paired, and the four roles: Viewer, Volunteer, DJ, Admin |
| [Pairing](#pairing) | `PAIR`, `PAIRED`, `ROLE`, `KEEP`, `UNPAIR`, `ADMIN`, `PASSWORD`, `USER` |
| [Lanes](#lanes) | `LANE` |
| [Playing](#playing) | `LOADBG`, `PLAY`, `PAUSE`, `RESUME`, `STOP`, `CLEAR`, `CALL`, `CUE`, `MOVE`, `SHUFFLE`, `TRANSITION` |
| [Levels and outputs](#levels-and-outputs) | `MIXER` |
| [Songs](#songs) | `CLS`, `CINF`, `MEDIA`, `WAVEFORM`, `THUMBNAIL`, `START`, `ENDPOINT`, `POINTS`, `GAIN`, `LEVELS`, `SPONSOR` |
| [Streaming: Spotify](#streaming-spotify) | `STREAMING` |
| [Sessions](#sessions), [Game types](#game-types), [A venue planned for](#a-venue-planned-for) | `SESSION`, `GAMETYPE`, `VENUE` |
| [The match](#the-match) | `MATCH` |
| [Automation](#automation) | `AUTOMATION` |
| [The play log](#the-play-log) | `PLAYLOG` |
| [How things are](#how-things-are) | `CHECK`, `STATUS`, the topics `HEALTH` and `SPECTRUM` |
| [A box](#a-box) | `NETWORK`, `UPDATE`, `OUTPUTLEVEL` |
| [Events](#events) | Every event, by name |
| [The state](#the-state) | What `INFO` and `SUBSCRIBE` give |

`ch-layer` is a lane's address: `1-60` is layer 60 of channel 1. `PFL` in its place is the headphones' player. Times are ms. `[ ]` may be left
out, `|` is a choice, words in capitals may be written in small letters too.

## Lines and replies

A line ends with `\r\n` or `\n`. Spaces separate its words. Double quotes hold spaces, and in a word `\"` is a quote, `\\` a backslash and `\n` a
new line. The JSON after `GAMETYPE LOAD`, `GAMETYPE CHECK`, `VENUE IMPORT` and `PARAMS` is the rest of the line as it is, not quoted.

| Reply | |
|---|---|
| `200 NAME OK` | Then a line for each item, and an empty line |
| `201 NAME OK` | Then one line |
| `202 NAME OK` | Done |
| `400 ERROR` | Not understood. Then the line that was sent |
| `401 NAME ERROR` | No such channel or lane |
| `402 NAME ERROR` | A parameter is missing |
| `403 NAME ERROR` | A parameter is not allowed, or not now |
| `404 NAME ERROR` | No such song, session, device, … |
| `500 NAME FAILED` | The engine could not |
| `501 NAME FAILED` | Not built, or not on this kind of computer |
| `503 NAME FAILED` | This device may not, or a service does not answer |

Below, only what is special to a command is said: any command gets `400` to `403` for a line that is wrong. `LOCK`, `BEGIN`, `COMMIT`, `DISCARD` and `KILL`
are known words that are not built: `501`.

**`REQ id` before a command** makes its reply `RES id 202 …`. An `id` is 1 to 32 letters, digits, `-` and `_`.

- **Acknowledgements.** Every command a device sends should carry `REQ id`; its reply is `RES id …`. The reply to
  each id is remembered for 60 s per device (its `HELLO` name, else its connection), so a command resent with
  the same id after a reconnect runs once and gets the first reply again (or gets it when it comes, while the
  first one still waits for Spotify). A device keeps its `HELLO` name over
  reconnects and reloads.
- **Pairing** (#1024). A device that is not paired has no name yet, so after a reconnect it is known by the line alone: the same `REQ id PAIR …`, word
  for word and from the same address, gets the first answer again for 60 s, with the token. Without it the PIN would be spent and the device not in.
  Make that `id` long and random.
- **Slow lookups.** A command that has to read another site (`MATCH GAMES`, when the day's list is older than
  60 s) is run beside the connection's later commands, with an 8 s limit: they are answered at once, and its
  reply comes when it is done, possibly after theirs (match by `REQ`). Spotify's lookups (`STREAMING LINK`, and a
  `spotify:` clip's length) are jobs of the Spotify edge, beside the commands too, with the same 8 s limit (then
  `503`). The OVR poller has its own task and never runs on a connection.

**A reply of more than one line** comes in one piece. A WebSocket's text message holds one or more whole lines, and what one command gives a device is one
message, so a `101` and its JSON always come together.

### Refusals say why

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

`MESSAGES IDS` makes the reason JSON, `{"id":"refused.no_song","values":{"song":"goals/x"},"text":"…"}`. Every message in an event or in the state has
its ID beside it whatever was asked for: `"message"` with `"id"` and `"values"`, `"error"` with `"error_id"` and `"error_values"`, and so on.

## The connection

TCP on port 5270, and a WebSocket on 5271 with the path `/ovcp`. On a box both are there encrypted too: TCP on 5273, the WebSocket on 443
([pairing](docs/pairing.md)). What else the web port has: [sound over the network](docs/network-sound.md) (`/sound`), and a box's update (`/update`).

| Command | Reply |
|---|---|
| `HELLO 0.1 name [TOKEN token]` | `201` and `{"server","protocol","access"}`, `access` being `none` (must pair), `full` or, for a Viewer, `readonly`, `"role"` (#924), `admin`, `dj`, `volunteer` or `viewer`, and `"admin":true` for an Admin. `"sound"` is the port of [sound over the network](docs/network-sound.md), when the engine has one. From a box also `"secure":{"ovcp":5273,"web":443}`, its encrypted ports (#664), on port 5273 `"password"`, whether there is one to pair with (#763), and `"users"`, whether there are any (#925), and to a paired device `"left"`, the seconds it is let in for (null: kept, #770), and `"user"`, who is logged in there. A token not known, or another device's: `503 HELLO FAILED` (pair again). On the server's machine a token is not needed and a wrong one is ignored. A device that is not paired does not take the name (it cannot take a paired device's place, nor its remembered replies), and one that is has the name it paired with and no other: else `503` (#855) |
| `SUBSCRIBE [topic …]` | `201` and [the state](#the-state), with `seq` and `rev`; the events of the topics come from now on, beside those that were asked for before. Without a topic: `STATE`, `TIME` and `MATCH` |
| `UNSUBSCRIBE [topic …]` | `202`. Without a topic: all of them |
| `INFO` | `201` and the whole state |
| `INFO ch`, `INFO ch-layer`, `INFO PFL` | `201` and that channel's, lane's or the headphones' part of it. `401` when it is not there |
| `PING [word]` | `201`, then `PONG`, with the word when there was one |
| `MESSAGES IDS\|TEXT` | `202`: refusals on this connection have their reason as JSON with an ID, or in words (as at first) |
| `VERSION` | `201` and the engine's name and version |
| `BYE` | `202`, and the connection closes |

`HELLO` with another version than `0.1` is `403`. A second connection with the same name takes the first one's place, which is closed.

- **Silence closes.** A connection that sends nothing for 15 s (not a line, not a WebSocket frame) is closed, so a
  half-open socket (a phone gone off the Wi-Fi) does not linger as a device that is "there". A device sends
  `PING` every few seconds (the web screen every 2 s); by hand with `nc`, send a line now and then. Accepted
  sockets (TCP and WebSocket) also have TCP keepalive on (5 s idle, then every 2 s).
  The rule is the same for every connection: the server's own machine, a paired device, and one that has not
  paired yet (`PING` is allowed before pairing, so a device showing its pairing view stays connected).
  On the web ports and MCP's the same 15 s hold for what is no WebSocket (#864, #865): a request has to be whole up to its body, the next one
  has to begin, and something of the answer has to be taken (within a minute where the system does not say how much is left: every one but Linux). MCP's connections are counted with the others: 64 from one other computer, 256 from
  all of them.

**Topics.** `STATE` is what changes the show, `MATCH` the game, and `TIME` where each song is, once a second. [`SPECTRUM`](#what-it-sounds-like-spectrum) and
[`HEALTH`](#how-engine-is-health) come only when they are asked for by name.

## Who may send what

A paired device has one of four roles (#924), and each may do what those above it in this table may. Each command says the least role it needs in one place in the code,
`Command::needs` in `src/line.rs`; one without does not build.

| | May send |
|---|---|
| **Not paired** | `HELLO`, `PAIR` with a PIN, a link's code or the password, `PING`, `MESSAGES`, `VERSION`, `BYE` |
| **Viewer** (such as a scoreboard) | Also what changes nothing: `SUBSCRIBE` (not `HEALTH`), `UNSUBSCRIBE`, `INFO`, `CLS`, `CINF`, `MEDIA`, `WAVEFORM`, `THUMBNAIL`, `STATUS`, `CHECK`, `TRANSITION`, `UPDATE`; `MIXER`, `START`, `ENDPOINT`, `POINTS`, `GAIN`, `LEVELS` and `SPONSOR` without a value (not `MIXER … TEST`, which sounds); `LANE LIST`, `SESSION INFO\|LIST`, `VENUE LIST`, `GAMETYPE CHECK\|GET`, `MATCH INFO\|LOG\|ROSTER\|GAMES\|FORMAT`, `AUTOMATION` and its `SCRIPTS`, `SCRIPT`, `LIST` and `LOG`, `STREAMING`, `STREAMING TRACKS` and `STREAMING SPOTIFY`. And `UNPAIR` of itself |
| **Volunteer** | Also the shortcuts as they are: `PLAY ch-layer` with nothing after it, and `PLAY ch-layer clip ONCE` with nothing after it, for the song of a player in a goal-song automation that is on. `STOP` of what a Volunteer started: not a song of the DJ's that plays, is held or is on its way, and not the headphones (`403`). `MATCH SET` of anything but the teams' names and codes, `MATCH READ\|UNREAD`, `AUTOMATION RUN`, `MIXER ch DUCK` with a level, and [the microphone](docs/network-sound.md#the-microphone) |
| **DJ** | Also everything else of a game and what prepares it: every other `PLAY`, pause, songs, lanes, levels, `MIXER … TEST`, sessions, game types, automations, the match, Spotify, `OUTPUTLEVEL`, `SUBSCRIBE HEALTH`, and the sound over the network |
| **Admin** | Also who is let in (`PAIR` for a PIN or a link, `PAIRED`, `ROLE`, `ADMIN`, `KEEP`, `UNPAIR`, `PASSWORD`, `USER`; a user changes their own password whatever they are), `NETWORK`, `UPDATE INSTALL\|LATER`, `VENUE` but for its `LIST`, `PLAYLOG` and `SESSION PRIVATE`. The engine's own computer is one |

What a device that is not paired may not send is `503 NAME FAILED`. What a role may not is `403 NAME ERROR` with the reason, whose ID is `refused.role.admin`,
`refused.role.dj` or `refused.role.volunteer` after the least that it takes, or `refused.not_a_volunteers` for a `STOP`. A Volunteer's `PLAY` may take the place of
the DJ's song in a lane, and the Volunteer may then stop it: that is accepted.

**There is always an Admin**: see [Pairing](docs/pairing.md). What a script may send is under
[Automation](docs/automation.md#what-a-script-can-and-cannot-do), and what comes by MCP under [MCP](docs/mcp.md).

## Pairing

How devices are let in, and why, is in [Pairing](docs/pairing.md).

| Command | Reply |
|---|---|
| `PAIR` | `201` and `{"pin":"123456","seconds":240,"role"}`: Engine's own PIN, as in its log and on a box's display. It makes the device an Admin while none is paired and none can log in with a password (#925), and else a Volunteer (`role` says which); `pin` is null while pairing is closed after wrong PINs (`seconds` until the next). For an Admin |
| `PAIR ROLE DJ\|VOLUNTEER\|VIEWER` | (#924) The same, with a PIN of its own for that role. No PIN makes an Admin while there is one. An engine from before the roles takes this for a wrong PIN: send it only where `HELLO` had `role` |
| `PAIR pin "name" [READONLY]` | `201` and `{"name","token","role","readonly","by"}`, on a box also `"left"` as in `PAIRED`: the device is paired from now on (this connection too), with the PIN's role; `READONLY` makes it a Viewer. `name` is the one asked for, or that and a number when another device has it. `403 PAIR ERROR` for a wrong PIN or a name that is not 1–60 characters; `503 PAIR FAILED` while pairing is closed. |
| `PAIR PASSWORD "password" "name" [USER "user"]` | (#763, #925) On port 5273 of a box: as a PIN. Without `USER`, or as `Admin`, it is the engine's password, and the device is an Admin; else the user's own, and the device has the user's role, and stays. The reply has `user` too. A device paired so again under its name takes its own old place, whose connection closes; a user takes only a place of their own, or that of the device that this connection is, and gets a number after the name otherwise. `403 PAIR ERROR` for a wrong password and for a user that there is not, which are not told apart, and for the only Admin who would become less; `503 PAIR FAILED` while it is closed after wrong ones, or when there is no password at all; `501` on every other way in |
| `PAIR LINK [ROLE DJ\|VOLUNTEER\|VIEWER]` | (#764) `201` and `{"code","url","seconds":300,"role","readonly","qr"}`: a code that lets one device in, once, within `seconds`, with that role (#924); without one it is as `PAIR`'s own PIN. `READONLY` is the word from before for `ROLE VIEWER`. `url` is the link to open on it, and `qr` the same as a QR code, a string of `0` and `1` for each row, `1` being dark (it needs a light edge of 4 around it). `501` where Engine is not on a box: nothing there answers to `ovdj.local`. For an Admin |
| `PAIR code ["name"]` | (#764) With the 16 characters of a link in place of a PIN: `201` and `{"name","token","role","readonly","by"}`. `name` is the one asked for, or that and a number when another device has it (`iPhone 2`), so it never takes another's place; `by` is the device that made the link, null for the computer itself. `403 PAIR ERROR` when the code has been used, is too old, was heard by others or never was. One phone that comes by a link on the box's own Wi-Fi and by another on a venue's network is two devices, with two names: its browser keeps the two pages apart |
| `PAIRED` | `200`, a JSON line per device: `{"name","role","readonly","paired","last_seen","connected"}` (Unix seconds), with `"admin":true` for an Admin, and `"by"`, whose link let it in (#764), when there was one. On a box also `"left"`, seconds (0: it goes when it disconnects; null: kept), `"way"`, `pin`, `code` or `password`, `"user"`, who is logged in there (#925), and, when it is not connected but has been since the start, `"away"`, for how many seconds (#770). For an Admin |
| `KEEP "name" ON\|OFF` | (#770) On a box: `202`, and the device is kept, or let in for 6 hours from now; every device gets `KEEP {"name","left"}` on topic STATE. `403` for a DJ or an Admin, who stay anyway; `404` for no such device; `501` where Engine is not a box. From an Admin |
| `PASSWORD` | (#763) On a box: `201` and `{"set":true}`. It never tells the password itself |
| `PASSWORD "password"\|NONE` | (#763) `202`: it is the one from now on, or there is none; every device gets `PASSWORD {"set"}` on topic STATE, and those that came by the one before are forgotten, but not the one that sent this (#925). From an Admin, and only over an encrypted connection or on the box itself: else `403`, as for one that is too short or among the first that are guessed |
| `UNPAIR "name"` | `202`: the token is forgotten and the device's connections close; `404` for no such device. A paired device may always forget itself, but the only Admin can be forgotten only on Engine's own computer (`403`). What a forgotten device still sends on its old connection is not done. Another name is another device: a phone that came by two links (#764) is forgotten by both its names |
| `USER LIST` | (#925) On a box: `200` and for each user `{"name","role","devices":[names],"connected","last_seen"}`, the last null for one who has not logged in. `501` where Engine is not a box, as for all of `USER`. From an Admin |
| `USER ADD "name" ADMIN\|DJ\|VOLUNTEER\|VIEWER "password"` | `202`; `403` for a name that is taken, in small letters or capitals, is `Admin`, or begins or ends with a space, and for a password as `PASSWORD` refuses it. From an Admin |
| `USER ROLE "name" ADMIN\|DJ\|VOLUNTEER\|VIEWER` | `202`: at once, on each device where the user is logged in, with `101 ROLE` for each. `ROLE` and `KEEP … OFF` of such a device are refused with `403`. From an Admin |
| `USER PASSWORD "name" "new" ["old"]` | `202`: the user is logged out everywhere but on the device that sent it. An Admin may for anybody; a user for themself, with the old one, whose wrong tries count as those of `PAIR PASSWORD`. A right password does not forget the wrong ones before it, unless it is an Admin's |
| `USER LOGOUT "name"`, `USER REMOVE "name"` | `202`: the user's devices are forgotten, and with `REMOVE` the user too. From an Admin |
| | For all of these: `404` when there is no such user, and `403` when no Admin would be left that is logged in, except on Engine's own computer. An Admin user who is not logged in anywhere is none that is left, but while there is one, Engine's own PIN and code make nobody an Admin. Every device gets `101 USER {}` when the users change: who they are is for an Admin to ask |
| `ROLE "name" ADMIN\|DJ\|VOLUNTEER\|VIEWER` | (#924) `202`: the paired device has that role at once, on the connection that it has; every device gets `ROLE {"name","role"}` on topic STATE, and `KEEP` when its time changed. `404` for no such device, `403` for the only Admin, except on Engine's own computer. From an Admin |
| `ADMIN "name" ON\|OFF` | (#232) The word from before: `ON` is `ROLE ADMIN`, and `OFF` makes an Admin a DJ. Every device gets `ADMIN {"name","admin"}` too when somebody becomes one or is one no longer |

## Lanes

A channel has lanes, one on each layer. A lane holds a list of songs: entry 1 is the cue, the next one played, and entries 2, 3, … wait behind it. A higher
lane covers a lower one of its channel; channels play together.

| Command | Reply |
|---|---|
| `LANE LIST [ch]` | `200`, a line per lane: `1-20 "Break music" RESUME ON AUTO ON MIX 2000 LOOP ON` (the name quoted when it needs it), then ` COLOR #a99cf0`, ` ICON pause`, ` SHUFFLE ON`, ` HOLD ON`, ` THEN 1-10 MIX 4000` and ` WITH 1-40 2-10` when set. On the beat its `MIX` is `BEAT 8 MIX 2000` |
| `LANE ADD ch-layer "Name" [RESUME ON\|OFF] [AUTO ON\|OFF] [MIX ms [shape]\|BEAT …] [LOOP ON\|OFF] [SHUFFLE ON\|OFF] [HOLD ON\|OFF] [COLOR #rrggbb] [ICON i] [THEN …] [WITH …]` | `202`; `403` when the layer is taken (or 0), the name empty, or a colour or icon not allowed; `401` for no such channel (its text names the channel: not in the server's setup). RESUME, AUTO, LOOP, SHUFFLE and HOLD are OFF by default; MIX is 2000 with AUTO ON, else 0 |
| `LANE REMOVE ch-layer` | `202`; `403` while the lane has a song playing, paused or covered, or is in the pause between two songs. A song that STOP holds (`HOLD`) ends. The cue, waiting songs and Played go with the lane, and what it covered comes back |
| `LANE MOVE ch-layer ch-layer` | (#264) `202`: the lane to another place, on its channel or another, with its songs, points, level and PFL; the hand-overs and lists that name it follow. Every device gets [`101 STATE`](#the-show-again-state). `403` as for `REMOVE`, and when the place is taken; `401` for no such channel |
| `LANE SET ch-layer [NAME "x"] [RESUME ON\|OFF] [AUTO ON\|OFF] [MIX ms [shape]\|BEAT …] [LOOP ON\|OFF] [SHUFFLE ON\|OFF] [HOLD ON\|OFF] [COLOR #rrggbb\|NONE] [ICON i\|NONE] [THEN …\|OFF] [WITH …\|OFF]` | `202`, any of them. What each does is below |

### A lane's settings

| `LANE SET ch-layer …` | |
|---|---|
| `NAME "x"` | 1 to 60 characters |
| `RESUME ON\|OFF` | OFF (the default): the song ends when a higher lane starts. ON: it is suspended, and comes back when that one is over |
| `MIX ms [shape]` | How long the lane's songs fade into each other, and in which [shape](#mixer-curves-and-shapes) |
| `AUTO ON\|OFF [MIX ms [shape]]` | OFF (the default): one press, one song. ON: back to back; when a song finishes, the cue starts by itself. `MIX 0` is gapless (it starts as the song ends), `MIX n` a crossfade (it starts n ms before the end, at most half the song, both fading over n). Only a song that finishes moves on: one that is stopped, cleared or replaced does not. One that fails is skipped (see "A song that cannot play" below) |
| `MIX BEAT [n] [MIX ms [shape]]` | (#529) With `AUTO ON` each song goes over into the next **on the beat**, over n beats (8 without a number, at most 64), see [A lane on the beat](#a-lane-on-the-beat). `MIX ms` after it is the crossfade where two songs do not fit; without it the lane's MIX stays that, or 2000 when it was 0. `403` for no beats or more than 64. `MIX ms` alone turns it off |
| `LOOP ON\|OFF` | OFF (the default): the lane ends after its last song. ON: once the last song has ended (nothing cued or waiting), the lane starts over: Played goes back to waiting in the order it played (first played, first again) and the first becomes the cue (`LOADBG`, `WAITING`). With AUTO ON the lane plays on into song 1 with its MIX, an endless playlist; with AUTO OFF the next press plays song 1. STOP on the last song wraps the cue to song 1 and starts nothing, as STOP never does. Any end but CLEAR wraps (finished, stopped, replaced, failed); a song played with `PLAY lane clip` is in Played and so comes round too. Turning LOOP ON on a lane that has played everything and plays nothing wraps it at once |
| `SHUFFLE ON\|OFF` | (#98) ON: the lane plays its songs in a random order, mixes whole, each once a round; the plan keeps its order and only the next one is chosen (see [The plan](#the-plan)). The cue stays. With LOOP ON each round has a new order, which does not begin with the song that ended the last one; with LOOP OFF the lane ends when all have played. OFF: the lane goes on from the next song in the order of the plan. `"shuffle": true` in the lane's JSON when on, and in game types |
| `HOLD ON\|OFF` | (#113) ON: `STOP` pauses the lane's song where it is (`PAUSE`, over its `MIX`), and the next `PLAY ch-layer` goes on from there; what the song covered comes back meanwhile, as after any STOP (`PAUSE` keeps it silent). A covered song is held too, and stays silent. A second `STOP` ends it, as does `CUE` of another song. A held song does not keep a session, a game type or a new game from loading, or its lane from being removed: it ends. Previews and sound-effect lanes are not held. OFF (the default): `STOP` ends the song. `"hold": true` in the lane's JSON when on, and in game types |
| `THEN ch-layer MIX ms\|BEAT [n]\|OFF` | (#220) The lane **hands over** to another when its song is at its out point, see [Hand-over](#hand-over). `403` for itself, for the headphones, for no kind or more than 64 beats; `401` for a lane that is not there. `"then": {"lane": "1-20", "mix": 4000}` or `"beat": 8` in the lane's JSON, in game types and sessions |
| `WITH ch-layer …\|OFF` | (#220) `PLAY ch-layer` starts those lanes too, all at once, see [Hand-over](#hand-over). `"with": ["1-40","2-10"]` in the lane's JSON, in game types and sessions |
| `COLOR #rrggbb\|NONE`, `ICON i\|NONE` | The lane's look, below |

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

**LOOP is the lane's list, not one clip.** CasparCG's `LOOP` repeats one clip; ours starts the lane's list over. With one song in the lane that is the same
thing: the song repeats, gapless with `MIX 0`, else crossfaded into itself.

Nothing is built in: a new engine has no lanes, and the channels are the venue's (`default.toml`).

**How long a lane is** (#135): its state has `"time": {"total": 340000, "left": 135000}`, in ms.

`total` is every song of the lane's plan with the part it plays, crossfades counted once and pauses added; SHUFFLE does not
change it. `left` is from where the lane is now, or from its next press when it does not play (what is only previewed does not
count), and `null` on a lane that loops. Like `position` it is as of the reply: a device counts it down itself while the lane
plays, and reads it again after the lane's next event. `"about": true` is there when the length of one of its songs is not
known yet; it counts as three minutes. A song whose file is gone is not counted. When the length of a streaming track on a
lane becomes known, `101 MEDIA` names the track in `added`.

## Playing

| Command | Reply |
|---|---|
| `LOADBG ch-layer clip [SEEK ms] [LENGTH ms] [AUTO] [MIX ms [PAST a b]\|DELAY ms] [FADE ms] [AT n] [REPLACE]` | `202`. **Adds** the song to the lane: the first is the cue, later ones wait behind it in order. `AT n` puts it at entry n (1 is the cue, up to one past the last). `REPLACE` takes the place of the cue (with `AT n`, of entry n), as LOADBG does in CasparCG. `403` for an `AT` out of range, `404` for no such clip |
| `CLEAR ch-layer` | `202`: the lane's song ends (`END … CLEARED`, not to Played) and the cue goes; what waits stays, its first now the cue |
| `CLEAR ch-layer n` | `202`: entry n goes (1 is the cue; the next moves up); a playing song is left alone. `403` for no entry n |
| `CUE ch-layer n` | `202`. (#98) The n-th song of the lane's plan is the next one played, whether it waits or has played (see [The plan](#the-plan)). The plan keeps its order. `403` for no such song, and for the one playing or a song of the mix that plays |
| `MOVE ch-layer from to [COUNT n] [TO ch-layer]` | `202`: `COUNT n` moves that many entries from `from` on as one, `TO` moves them to another lane (see [Mixes](#mixes)). Without them: the entry at position `from` moves to `to` in one step (1 is the cue: moving to 1 makes it the next one played, as NEXT/PREV did; moving the cue away moves the next one up). `LOADBG` when the cue changed and `WAITING` when what waits did, so every device updates. `403` for a position out of range, `402` for one missing, `401` for a bare channel or no such lane. One command, so it cannot race with another device or a song ending, as CLEAR and LOADBG AT could |
| `PAUSE ch-layer` | `202`: the song stands still where it is. `403` when the lane has none. A lane that is paused already stays so, and nothing is told |
| `RESUME ch-layer` | `202`: it goes on from there; a lane that plays already plays on. `403` when the lane has no song |
| `STOP ch-layer [MIX ms [shape]]` | On a lane set to `HOLD` the song is paused (below); else `202`: the song ends (`END … STOPPED`, with `"fade":ms` while it is heard yet, as every `END` of a song that fades out) and goes to Played. The cue stays, so the next press plays the next song, never the same one again. STOP never starts the next song, even on an AUTO lane. A covered lane that is stopped stays gone; a lane below comes back only when nothing else sounds. (#280) When nothing plays in the arena after it, everything that still fades out, on any lane, is silent within the same `MIX` (0 without it: at once), unless its own fade ends sooner; the `STOP` of a lane that is not on the first channel (a sound effect) does that only without a fade. When that is sooner than an `END` said, `101 HUSH {"fade":ms}` on `STATE`: everything that ended is silent in so long |
| `PLAY ch-layer [MIX ms [shape]]` | `202`. The press: plays the cue, and the next waiting song becomes the cue (`LOADBG`, `WAITING`). With nothing after it the cue is simply gone, as a background is in CasparCG once it plays. A song of the lane that is paused or covered goes on instead (`RESUME`), and on a lane that plays already nothing happens. `MIX` is how long it takes to come in over what plays, and the [shape](#mixer-curves-and-shapes) `SMOOTH`, `LINEAR` or `CUT`, else the lane's; without `MIX` the [armed transition](#transitions) is used. `404` when there is no song to play, neither here nor on a lane it starts `WITH` it; `401` for no such lane; `403` for `SEEK` (the cue has its own start point) and a `MIX` over 60 000 |
| `PLAY ch-layer clip [SEEK ms] [MIX ms [shape]]` | `202`. Plays that song now and leaves the cue alone. From the lane's start point for it, or from `SEEK`, which also becomes that start point ([start and end points](#start-and-end-points)). `MIX` as above; without it the song starts at once, whatever transition is armed. `404` for no such song, or one that cannot be heard here; `401` for no such lane; `403` for a `SEEK` at or past the song's end, or its end point on the lane |
| `PLAY ch-layer clip ONCE [SEEK ms] [MIX ms]` | (#402) Plays the song as any other, from its own in point to its own out point (`POINTS`), or from `SEEK`, and leaves the lane as it was: it does not go to Played, LOOP does not take it up, and the lane's `START` and `ENDPOINT` for it neither count nor change. `"once": true` in `PLAY` and the lane's foreground |
| `PLAY ch-layer clip [SEEK ms] [MIX ms] PREVIEW` | (#77) With `SEEK` it plays from there this once: the start point stays (#94). Plays the song now as `PLAY ch-layer clip` does (its start and end point on the lane, the lane's volume, covering as usual), but it leaves the lane as it was: it does not go to Played when it ends (any end), the cue and what waits stay, LOOP does not count it and an AUTO lane does not go on after it. A restart, a session and `GAMETYPE GET` leave it out. `PLAY` and the lane's `foreground` show `"preview": true`. For trying a song or its start and end point before the game (the desktop app's Tracks). `PLAY ch-layer PREVIEW` without `PLAN n` is `403` |
| `PLAY ch-layer PREVIEW PLAN n [SEEK ms] [MIX ms]` | (#98) The n-th song of the lane's plan and the `AUTO` ones after it, as a press would play them: their parts, cuts, crossfades, pauses and fade-outs. On an AUTO lane all of the plan follows over the lane's MIX, and with LOOP it comes round (#227); where a hand-over is set (THEN) it ends after the mix, as the other lane is not tried (#220). The lane is left as it was, as after the preview above. `SEEK` is a place in entry n's song, to hear a cut from a few seconds before it. It plays the list as it was at the command; `STOP` ends all of it. `403` for no such entry, and for a `SEEK` outside its part |
| `PLAY ch-layer THEN ch-layer MIX ms\|BEAT [n]` | `202`. (#335) The lane hands over now, to that lane and in that way, whatever is set. Refused as the next, and `401` without the lane |
| `PLAY ch-layer THEN` | `202`. (#220) The lane hands over now. `403` when its song does not play, is a preview, or no hand-over is set; `404` when the other lane has no song to play: then nothing changes |
| `SHUFFLE ch-layer` | (#77) `202`: the songs waiting behind the cue get a new random order in one step (`WAITING` when it changed); the cue stays, as the operator sees it as the next one. A mix moves whole. Nothing for fewer than two waiting songs. One command, so it cannot race with another device or a song ending, as a `MOVE` per song could |
| `CALL ch-layer SEEK ms` | (#94, as in CasparCG) `202`: the song playing or paused on the lane goes on from there, and every device gets `SEEK` (`{"layer","clip","position","length"}`). The lane's start point stays. From past the end point it plays to the end of the song, this once. `403` when nothing plays there (or it is covered), or at or past the song's end |
| `TRANSITION` | `201 {"kind":"cut"}`, `{"kind":"crossfade","length":4000}` or `{"kind":"beat","beats":8,"length":4000,"lanes":["1-60"]}`: `lanes` are those whose next song would meet what plays now on the beat |
| `TRANSITION ARM CUT\|CROSSFADE [ms]\|BEAT [n] [MIX ms]` | `202`. 4000 ms and 8 beats without a number; at most 60000 ms and 64 beats (`403`). To arm takes a DJ |
| `PLAY ch-layer [clip] … TRANSITION CUT\|CROSSFADE [ms]\|BEAT [n] [MIX ms]\|ARMED` | that play only, and last on the line. `403` with `MIX` or `PREVIEW` |

This differs from CasparCG on purpose: there `LOADBG` replaces the background; here it adds to the lane, and `REPLACE` gives CasparCG's behaviour. Playback
takes one lane: a bare channel is `401` (`STOP 1` too).

- **A press is a `PLAY ch-layer`** from a device. One on a lane that plays already changes nothing.
- A covered song plays on while it fades out, and goes on from where it fell silent: that is the `position` in `SUSPEND`, and
  in `PAUSE` for a song that `STOP … MIX` holds. `RESUME` has `"paused":true` when the song comes back paused, and
  `"alongside":true` when a press started it with others of its group (`WITH`).
- `PAUSE` and `RESUME` say what they want: `PAUSE` of a paused lane and `RESUME` of a playing one answer `202`
  and change nothing (no event). Two devices pressing Pause at once cannot cancel out, as a toggle would.
- **Fade out and Stop now** are one `STOP` per lane (a STOP takes one lane): `STOP
  ch-layer MIX 800` on every sounding or covered lane for Fade out, `MIX 0` for Stop now, the lowest layer
  first. Devices offer both, the instant one set apart.
- **STOP never starts anything.** It ends the lane's song and leaves the next one cued for the next press, also
  on an AUTO lane, so Fade out leaves silence. A song that ends with nothing after it leaves the lane empty.
- **A Spotify song takes a moment to begin.** What plays is not cut off for it: the press is answered at once, `COMING` names the song that is on its way, and what
  plays goes on until it sounds. A later press on the same channel, or a stop, calls it off. If it does not come, a `WARNING` says so and the song goes to Played.

**Fade out, bottom-up.** A device that stops "everything" sends one `STOP` per sounding or covered lane, the
lowest layer first on each channel (`MIX 800` for Fade out, `MIX 0` for Stop now). Stopping the top lane first
would leave nothing sounding on the channel, so a covered lane (the break music under a goal song) would resume
for a moment before its own STOP arrived; bottom-up, it is gone first and nothing resumes.

**What waits and what was played** come as `WAITING` when they change (the cue has `LOADBG`):

    101 WAITING
    {"seq":9,"rev":21,"layer":"1-20","waiting":[{"clip":"break/c","seek":0}],"played":[{"clip":"break/a"}]}

`played` is newest first.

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

### The plan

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

### Mixes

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

### Hand-over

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
  [Automation](docs/automation.md)). The lane's `then` is what its instance does. Files say it with `then`, as before.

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

### A lane on the beat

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

### Transitions

How a press goes over from what plays, as on a video mixer: a transition is armed, and every press uses it until another is
armed. One for the whole server. `CUT` at every start; it is not in sessions or game types.

`101 TRANSITION` has the body that `TRANSITION` answers with, when it is another, and so has `transition` in the state.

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

## Levels and outputs

Without a value each of these gives `201` and what it is now. With one it is `202`, and `MIXER` tells every device.

| Command | |
|---|---|
| `MIXER ch-layer VOLUME [level [ms]]` | The lane's volume, 0 to 2, reached over `ms` |
| `MIXER ch DUCK [level [ms]]` | How far the channel is lowered while somebody speaks, 0 to 2 |
| `MIXER ch MASTERVOLUME [level]` | The channel's own volume, 0 to 2 |
| `MIXER ch MUTE [ON\|OFF]` | (#322) The channel is silent on every output, and its songs play on |
| `MIXER MASTER VOLUME [level [ms]]` | (#322) The master after all channels, 0 to 1 (else `403`): it only fades |
| `MIXER ch CURVE [LINEAR\|SQUARE\|LOG]` | How the channel's levels map to gain, below |
| `MIXER ch LOUDNESS [OFF\|lufs]` | (#109) How loud the channel's songs are made to be, −30 to −8 LUFS, below |
| `MIXER ch-layer PFL [ON\|OFF]`, `MIXER ch PFL [ON\|OFF]` | The lane, or the whole channel, is in the [headphones](#the-headphones-pfl) too |
| `MIXER PFL MASTERVOLUME [level]` | The headphones' level, 0 to 2 |
| `MIXER PFL BLEND [level]` | How much of the arena is mixed in there, 0 to 1 |
| `MIXER ch OUTPUT` | `200` and a line for each [output](docs/setup.md#sound-outputs): `1 "Scarlett 2i2 USB" ok MUTE OFF` |
| `MIXER ch OUTPUT n MUTE [ON\|OFF]` | One output, silent or not, counted from 1 in the file's order. `OUTPUT` tells every device. Kept until the next start |
| `MIXER ch TEST` | A test tone (440 Hz, 1.5 s) on the channel's outputs that are not muted. `403` while a lane of the channel plays |
| `MIXER ch OUTPUT n TEST` | The tone on that output alone, muted or not |

`PFL` in place of `ch` is the headphones, for `OUTPUT` and `TEST` too. An output that is not there is `403`.

### MIXER: curves and shapes

The default is `SQUARE`. The MIXER levels stay as given (0 to 2). The curve maps each level (lane volume, duck
and master volume) to a gain, and the gains multiply. A song's own fade (`MIX`) does not go through the curve: it
has equal power (a quarter of a sine), so two songs crossfading are as loud together halfway as before and after.

- `LINEAR`: the gain is the level.
- `SQUARE`: the gain is the level squared. 0.5 is −12 dB; 2.0 is +12 dB.
- `LOG`: even in dB. 1.0 is 0 dB, and each 0.1 below it is 6 dB less (gain = 10^(3·(level − 1))), down to
  −60 dB just above 0.0. 0.0 is silence. Above 1.0 it is as `SQUARE`, so 2.0 is +12 dB and no curve goes higher.

**A shape after `MIX ms`** (#91), as CasparCG has a tween: `SMOOTH` (equal power, the default), `LINEAR` (the gain in a straight
line: a crossfade is 3 dB quieter halfway) or `CUT` (the next song at full level at once, while the last one fades out, smoothly).
`LANE SET 1-20 MIX 2000 CUT` sets it for all fades of the lane: a press, a stop, and what follows by itself; `PLAY 1-60 MIX 1000
LINEAR` and `STOP 1-60 MIX 800 LINEAR` for that one. It is `"shape":"cut"` in the lane's JSON, in game types and in sessions, and
left out when smooth. `MIX ms` alone leaves the lane's shape. Within a mix (`LOADBG … AUTO MIX ms`) and on the beat it is smooth.

**The master and the mutes** (#322). As on a mixing desk: each channel is a bus, and the master comes after them all, before the outputs.

- Each channel maps the master by its own curve, and the gains multiply. The
  channels' own `MASTERVOLUME` stays as given, and `MIXER 1 MASTERVOLUME` answers that one.
- A muted channel is silent on every output, and its songs play on. Its level, its duck and the mute of each output stay as they
  are, so that a standby output is as silent after it as before. A lane and the headphones have no mute (`403`).
- The voice of `TALK` is under both, as it is under the channel's master volume. The headphones have neither: a lane listened to is
  heard before its fader, and what the arena hears (`BLEND`) is after it.
- Both are kept over a restart, as the levels are, and are in no session or game type. The state in `SUBSCRIBE` and `INFO` has
  `"master": {"volume": 0.5}`, and each channel `"muted": false`.

**Equally loud songs** (#109). Off (`null`) by default; from −30 to −8. The server measures every file in the media folder once, in the background (EBU
R 128: integrated loudness and true peak), and keeps it with the media index. A song that is louder than the target is
lowered to it; a quieter one is raised, but never so far that its peaks pass −1 dBTP: it then stays quieter than the
others. It holds from the next song that starts, multiplies with every level, and does not go through the curve. A song
not measured yet, and a streaming service's, play as they are. The channel's state in `SUBSCRIBE` and `INFO` has
`"loudness"`, and beside `"channels"` is how far the measuring is, `"loudness": {"measured": 12, "of": 20}`, which
`101 LOUDNESS` says again for each file.

### The sound outputs

`OUTPUT` comes when an output's state, name or mute changes:

    101 OUTPUT
    {"seq":7,"rev":12,"channel":1,"output":"lost","error":"Scarlett 2i2 USB: The sound output stopped: …",
     "outputs":[{"output":1,"name":"Scarlett 2i2 USB","state":"lost","muted":false,"error":"The sound output stopped: …"},
                {"output":2,"name":"System default (Built-in Audio)","state":"ok","muted":true,"error":null}]}

In `outputs`, each output's `state` is `ok`,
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

An output that the desks listen to has `"network": true`, and one whose sound has had gaps `"dropouts": n`, how many since the start.

### The headphones (PFL)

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
- A Spotify song plays there only while the arena has none, and ends when the arena starts one. None waits there: `LOADBG` and
  `MOVE … TO PFL`, with `PLAN` too, are `403` for one. It is never sent to a desk.
- The state in `SUBSCRIBE` and `INFO` has `"pfl":{"mastervolume":1.0,"blend":0.0,"lanes":["1-20"],"channels":[1],"player":{…},"output":{…},"outputs":[…]}`,
  the player as a lane's JSON; `INFO PFL` gives it alone. No `[pfl]`: no key. No session or game type holds any of it, and
  `SPECTRUM` (the loudness meter) is the arena's.

## Songs

A song's name, its *clip*, is its path in the [music folder](docs/files.md#the-media-folder) without the extension: `goals/rock-the-rink`. Others are
`spotify:track:<id>`, and `venue:<mark>` for a song of [a venue planned for](#a-venue-planned-for). A box has the songs of a USB stick under `USB/`, while it is in.
`404` is always: no such clip.

| Command | Reply |
|---|---|
| `CLS [folder]` | `200` and a line for each file, or those of that folder: `goals/rock-the-rink 184000`, its name (quoted when it needs it) and length |
| `CINF clip` | `201` and what is known of it, below |
| `MEDIA LIST` | `200` and every file as `CINF` gives it, by name, and the venue's songs that are not here |
| `MEDIA BEATS clip` | `201` and `{"clip","beats"}`: each beat, ms from the file's beginning (#406); empty when none are known: not measured yet, a song without a beat, or a Spotify song |
| `MEDIA EXPORT venue` | `201` and the songs as one JSON object, to plan with somewhere else (#177), see [A venue planned for](#a-venue-planned-for). `503` while the music folder is read for the first time |
| `WAVEFORM clip [SEEK ms] [LENGTH ms]` | (#94) `201` and `{"clip","peaks":[…]}`: how loud the file is along its length, 600 even parts, 0 to 100 (the loudest is 100), to draw it. With `LENGTH`, 600 parts of that part of it, to place a cut by (#98): the same scale, and `"seek"` and `"length"` in the answer; 0 past the end. Worked out when first asked for, then kept until the file changes. `404` for no such clip and for Spotify, which gives no sound ahead of time |
| `THUMBNAIL RETRIEVE clip` | (as in CasparCG) `201` and the song's cover in base64, a JPEG or a PNG as it is: the picture in the file, else a `.jpg` or `.png` beside it with the same name. `404` when there is none, and for Spotify, whose covers have an address (`art` in `CINF`) |
| `START ch-layer clip [ms]` | `201` and the song's start point on that lane, or `202`. `403` past the song's end or its end point there |
| `ENDPOINT ch-layer clip [ms\|NONE]` | (#77) `201` and its end point on that lane, or `NONE`; `202`. `403` at or before its start point there, or at or past its end |
| `POINTS clip` | (#122) `201` and `{"in":5000,"out":40000}`, the song's own in and out points, null for none |
| `POINTS clip [IN ms\|NONE] [OUT ms\|NONE]` | `202`. `403` when the in point is not before the out point, or either is past the song's end |
| `POINTS clip CHECKED` | `202`: a song marked `"check"` (a plan made at home) is right as it is |
| `GAIN clip [dB\|NONE]` | (#92) `201` and the song's own level in dB to a tenth (0.0 for none), or `202`. −20 to +10 |
| `LEVELS clip [ms dB …\|NONE]` | (#133) `201` and the points between which its level moves, `ms dB ms dB …` on one line (empty for none), or `202`: these are all of them now. `403` for more than 32, two at one place, a level outside −30 to +30, or one past the song's end |
| `SPONSOR clip ["name"\|NONE]` | (#403) `201` and `{"sponsor":"The Ice Bakery"}` (null for none), or `202`. One line of at most 60 characters |

**What `CINF` gives:** `clip`, `title`, `artist` (null when it has none) and `length`, and when they are known `style`, `tempo`, `isrc`, `composer`, `label`, `added`, `art`
(a streaming track's cover), `spotify` (the track confirmed for this file), `away` (the venue planned for does not have it) and `check`.

**Style, tempo and when it was added** (#134). `style` is the genre tag (ID3 `TCON`, Vorbis `GENRE`, MP4
`©gen`; the first of several), `tempo` whole beats a minute and `added` Unix seconds. The tempo is the file's BPM tag, else measured in the background in the same reading as the loudness; a song
goes as well at half or twice its tempo, so a slow or very fast one may be given the other. A streaming service's songs
are never measured and have neither style nor tempo. `added` is when the server first saw the file, or the file's own
time when it was there at the first scan; for a streaming track, when it was looked up.

**When the folder changes** `MEDIA` says so:

    101 MEDIA
    {"seq":7,"rev":12,"added":["goals/2027/rock-the-rink"],"removed":["pause/old"],"renamed":[{"from":"goals/rock-the-rink","to":"goals/2027/rock-the-rink"}]}

- `added`: clips that are new, files that are back, the new names of renamed files, and clips of which something is new (ask `CINF` again).
- `removed`: clips whose file is gone. A cue or waiting song with such a file has `"missing": true`.
- `renamed`: everything that held the old name now holds the new one. They are all at once: songs numbered anew can give `1` → `2` and `2` → `3`,
  and a name that another song has now is in `added` too, not in `removed` (#860). A song that was edited while a copy of it as it was is put
  beside it keeps its name.

After it, each lane that holds such a clip sends `LOADBG` and `WAITING` again. When a file's tempo has been measured: `TEMPO {"clip","tempo"}`.

### Start and end points

A **start point** is per song per lane. `LOADBG` and `PLAY lane clip` without `SEEK` use the song's last
start point on that lane (0 the first time); with `SEEK` they set it. The command's own event says it (`seek` in
LOADBG and WAITING, `position` in PLAY).

Setting one moves it wherever the song waits on that lane (cued, waiting), with `LOADBG` and `WAITING` events, and
`START` when it changed.

An **end point** (#77) is where a song stops on a lane, for a song whose good part ends before the file does. The song then ends there as if the file ended there:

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

A song's own **in and out points** (#122) belong to the song, not to a lane: the devices set them in Media, and a song added to any lane takes them. An in point
at 0 or an out point at the song's end is none.

- `LOADBG` without `SEEK` or `LENGTH`, and without `REPLACE`, gives the new entry the song's points as a part of its
  own: `SEEK in LENGTH out−in`, or with an in point alone `SEEK in` (it plays to its end point on the lane, or the
  file's). The entry is then changed for its place alone, as any other.
- Points set later do not change the songs already in the lanes.
- They are kept in the saved state over a restart, not in sessions, and go with a file that is renamed or moved.

### A song's own level

A song can have a level of its own (#92), in dB, wherever it plays: a quiet song on a shortcut with loud ones is put right without editing its file. It is the
song's, not a lane's, and a Spotify track has one as a file does.

- It multiplies with everything else: the lane's volume, duck, master volume, fades, and the channel's `LOUDNESS`
  (which comes first: the level goes on top of the matched song).
- It counts at once, also for a song that plays now (over 300 ms), and for every lane it is on.
- **What stops a raised song from clipping**: a song whose peaks are known (a file the scanner measured) is raised
  only as far as its peaks have room after the matching, to 1 dB under full, as `LOUDNESS` does. One whose peaks are
  not known (a file not measured yet, or Spotify, whose sound is never measured) is raised 6 dB at most. A lowered
  song is lowered as far as it says.
- Kept in the saved state, as the songs are; not in sessions or game types.

**A level that moves within a song** (#133) is set by points, as an envelope in music software: down under a spoken part, up again for the refrain. They are the
song's too, and Spotify's as well.

- `ms` is the place in the song, `dB` goes **on top of its `GAIN`**, −30 to +30 to a tenth; the two together stay within `GAIN`'s
  −20 to +10. Between two points it is a straight line in dB; before the first and after the last it is as that one.
- 1 to 32 points, in any order, no two at one place. `403` for others, or one past the song's end; `404` for no such clip.
- It follows the place the song has reached, so it holds after a `SEEK`, a pause, a start in the middle and in the headphones.
  A change counts at once for a song that plays (over 300 ms). What stops a raised song from clipping is as for `GAIN`.
- Kept in the saved state, not in sessions; a plan made at home takes them along (`levels` of its song), as it does `GAIN`.

**A song's sponsor** (#403) is kept as its points are: in the saved state, not in sessions, game types or plans, so it is set on the computer that plays in the arena.
What was played for it is in `PLAYLOG EXPORT … SPONSOR`.

## Streaming: Spotify

Spotify is for private listening: [decision 0013](../docs/decisions/0013-spotify-is-not-for-games.md).

`spotify:track:<id>` clips play in lanes like files (fades, duck, volume, curve and pause act on
them the same way), through Spotify's web player in a browser the server starts, its sound tapped into the lane.

Streaming services are reached with one command, `STREAMING`, the service named in it (#39). Only Spotify is built.

| Command | Reply |
|---|---|
| `STREAMING` | `201` and every service's status by its name: `{"spotify":{"service","state","user","text","url","redirect","sim","app","device","keep"}}` |
| `STREAMING SPOTIFY` | `201` and Spotify's status, `{"service":"spotify","state","user","text","url","redirect","sim","app","device","keep"}` (#733): `app` is the Client ID of the Spotify app or null, `device` the paired device that logged in, or is logging in, on a portable box, and `keep` whether that login is kept: null when this is no box |
| `STREAMING SPOTIFY LOGIN` | `201` and the sign-in page's address; the status goes to `login` with it in `url`. `503` when no Spotify app is set up (`APP`). On a box `403` for a connection that is no paired device; there it logs out whoever was logged in |
| `STREAMING SPOTIFY CODE <redirect-url>` | `202` once Spotify is asked (the status then goes `connecting`, `ready` or `error`); `403` for an address that is not the login's (another login's, cancelled, or no code), and on a box from another device than the one that began it |
| `STREAMING SPOTIFY FETCH` | (#511) `202`: Widevine, which the browser here lacks, is fetched from Google; the status goes to `fetching`, then `out`, or back to `module` with what went wrong. `501` where nothing has to be fetched |
| `STREAMING SPOTIFY LOGOUT` | `202`; the login is forgotten, also a kept one that waits for its device. A Spotify song that plays ends `FAILED` |
| `STREAMING SPOTIFY APP <client-id>` | (#733) `202`: the Client ID of the owner's Spotify app, kept in DATA/spotify. Another one than before logs out. `403` when it is not 32 letters and digits |
| `STREAMING SPOTIFY KEEP ON\|OFF` | (#733) `202`: the login is kept on this portable box, or not. `403` from any other than the login's device, for `OFF` too, and for `ON` from a device that is let in for a time and not kept (#770), also when the login is its own; `500` when it cannot be written (a full card; the login lasts until a restart), `501` when this is no box (the login is kept anyway) |
| `STREAMING LINK <url\|uri>` | The service comes from the link (only Spotify's for now). `201` and `[{"clip","title","artist","length","art"}]` for a track, an album or a playlist (`art`: the album cover's address, left out when there is none, #82) (200 tracks at most); `403` a link of no service here, `404` nothing found, or a playlist of somebody else's (`refused.spotify_not_yours`: Spotify gives the songs only to its owner and those who share in it, #922), `503` not logged in or Spotify not reached, or a login from before OV DJ asked for leave to read playlists (`refused.spotify_ask_again`) |
| `STREAMING TRACKS` | `200` and every streaming track the server knows, one `{"clip","title","artist","length","art","added"}` a line, by title (#42; `art` as for `LINK`, `added` when it is known, and `"away": true` for [a venue planned for](#a-venue-planned-for)); also with Spotify off or logged out. Files are not listed (`CLS` has them) |
| `STREAMING FIND clip` | (#176) Which Spotify track is this file? `201` and at most 10 suggestions, the likeliest first, `[{"clip","title","artist","length","art","by","longer"}]`: `by` is `isrc` (the recording's code in the file's tag) or `name` (artist and title), `longer` how many ms the track is longer than the file (below 0: shorter). `[]` when Spotify has nothing like it. `404` no such file, `503` not logged in or Spotify not reached. Nothing is kept: it only suggests |
| `STREAMING MATCH clip <url\|uri>\|NONE` | (#176) The DJ says which track the file is, or that it has none. `202`, and `MEDIA` names the file when that is news. `403` when it is not a track's link, `404` no such file. Works with Spotify off too |
| `STREAMING <other> …` | `404`: no such service here (any other name) |

`state` is `off` (no Spotify in this server), `module` (Widevine has to be fetched first, `text` says so or what went wrong), `fetching`, `out` (not logged in), `login` (waiting for the sign in), `connecting`,
`ready` or `error`; `text` says why, in words for the operator. The status comes as `101 STREAMING` with
`"service":"spotify"` on `STATE` when it changes, and is under `streaming` (by service) in the state of `SUBSCRIBE`
and `INFO` (without an address), the same object as the event's. Every Spotify command but the status is
`503 STREAMING FAILED` when the state is `off` (`STREAMING TRACKS` and `STREAMING MATCH` work still). The server listens on 127.0.0.1:8898 for the browser coming back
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
| `SESSION LOAD "name" [FRESH]` | `202`; `404` for no such session; `403` while any lane has a song playing, paused or covered; `500`, and a `WARNING` that says why, when its file is damaged and there is no good copy of it. FRESH starts a new game with it: Played cleared, the match 0–0, period 0, no clock and no OVR game |
| `SESSION NEW` | `202`: the lanes stay, everything in them goes (cue, waiting songs, Played, start points), the match from 0–0; `403` while a song plays |
| `SESSION RESTART` | (#98) `202`: a new game with the lanes as they are: each from the first song of its plan with nothing played, the match from 0–0, the teams kept, and the session stays the one loaded. `403` while a song plays |
| `SESSION DELETE "name"` | `202`; `404` for no such session |
| `SESSION PRIVATE ON\|OFF` | (#232) `202`: the session is private, and what is played is not logged (see [the play log](docs/files.md#the-play-log)). `403` while a song plays; only from an Admin. While it is private, `session` in the state and the `SESSION` event have `"private":true`. A new or loaded session, a new game and a server that starts are live |

Names match without regard to case, spaces or punctuation (`final 3` loads `Final 3`).

The state has `"session": {"name": "Final 3", "modified": false}`: the session loaded or saved last (null for a
new one), and whether the show differs from it. Starting a cued song is no change; its end is (it goes to Played).
When either changes:

    101 SESSION
    {"seq":9,"rev":21,"name":"Final 3","modified":true}

### The show again (`STATE`)

After LOAD, NEW and RESTART every device gets the show again in one event, `STATE`, and `MATCHINFO` on topic MATCH. `STATE` also comes after
`GAMETYPE LOAD` and `LANE MOVE`:

    101 STATE
    {"seq":8,"rev":20,"channels":{…},"match":{…}}

It is not all of [the state](#the-state). It has `channels`, `master`, `pfl`, `talking`, `points`, `gains`, `levels`, `sponsors`, `venues`, `transition`, `sport`, `show`,
`loudness`, `reading` and `match`: put these in place of what the device had, and one of them that is not there is gone. It does not have `session`, `warning`,
`streaming`, `setup`, `network`, `update`, `outputlevel`, `automation` or `alerts`: **keep those as they were**. Their own events tell when they change (`SESSION` and
`AUTOMATION` often come right after).

## Game types

A **game type** is the lanes of a game and what is prepared in them: a plain JSON file a club can keep, copy and
share. A device loads it (the web screen's Setup › Game type); the server's `default.toml` only describes the venue.

    {"format": "rinkdj-game-type", "version": 1, "name": "Standard", "description": "…",
     "lanes": [{"lane": "1-20", "name": "Break music", "color": "#a99cf0", "icon": "pause",
                "resume": true, "auto": true, "mix": 2000, "loop": true,
                "clips": ["pause/organ-loop", {"clip": "pause/breathe", "seek": 12000}]}]}

`lane` and `name` are needed; `resume`, `auto` and `loop` are false and `mix` as `LANE ADD` makes it when left
out. `clips` is the prepared playlist in order (the first is the cue): media-folder names or `spotify:track:` links,
with a start point (`seek`, ms) when not 0. `"pad": true`, from before buses, is still taken. `then` and `with` (#220) may only name lanes of the file. An unknown field is an error, so a typo does not pass.

| Command | Reply |
|---|---|
| `GAMETYPE CHECK {json}` | `201` and what loading would do, changing nothing: `{"name","description","added":[{"lane","name"}],"replaced":[{"lane","name","was"}],"removed":[{"lane","name"}],"missing":[{"lane","clip"}],"playing":["1-20"]}`. Refused as LOAD is for a bad file or a lacking channel |
| `GAMETYPE LOAD {json}` | `201` and `{"name","lanes":7,"missing":[{"lane","clip"}]}`: every lane is replaced by the file's, all or nothing, and every device gets [`101 STATE`](#the-show-again-state), as after `SESSION LOAD`. It is a new game (#682), as `SESSION RESTART` has it: 0–0, period 0, no clock and no game followed; the teams set by hand stay. Only when there was no lane at all does the match stay as it is |
| `GAMETYPE GET ["name"]` | `201` and the lanes as they are as a game type file (named after the session without a name), to save |
| `GAMETYPE SPORT word\|NONE` | (#441) `201` and `{"sport":"handball"}`: the sport of the game as it is, for the picture behind a device's game page. The devices get `101 GAMETYPE` with the same, and `show` |
| `GAMETYPE SHOW SCORE\|CLOCK ON\|OFF` | (#920) `201` and `{"show":{"score":false,"clock":true}}`: what a device's game page shows of the match. The devices get `101 GAMETYPE` with `sport` and `show` when it changed |

`"sport"` in the file (`"hockey"`) is the same: loading the file sets it, or takes it away when the file has none, and it is in the state
(`"sport"`) and in a saved session. It is a word of small letters. The devices have pictures for `hockey`, `bandy`, `skating`,
`handball`, `basketball`, `wrestling` and `hall` (any other in a hall), and a plain background for the rest.

`"show"` in the file (#920) is what the game page shows: `{"score":false,"clock":false}`. `score` is the teams, the score and the events (the Game sheet), `clock` the
period and the game clock. What is left out is shown, and so is all of it in a file without `show`. It is in the state (`"show"`, left out when all is shown) and in
a saved session. `CHECK` leaves out what nobody sees: without `score` the line of the game's site, unless the clock is shown and is the site's, and with neither the scoreboard's.

`"game"` in the file (#454) is how the game is played, as in `MATCH FORMAT`: `{"name":"Handball","periods":2,"length":"30:00",
"intermission":"10:00","overtime":"none","shootout":false}`. Loading the file sets it. A file without it leaves the format as it is, but
when its sport is another than that of the game type before it, or it shows neither score nor clock: then the format is the server's first (3×20).

`"automation"` in the file is the instances of [scripts](docs/automation.md) that belong to it.

Refusals name what is wrong, and nothing changes:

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

## A venue planned for

A DJ who plans at home takes the venue's list of songs along (#177, #178).

| Command | Reply |
|---|---|
| `VENUE IMPORT {json}` | `201` and `{"venue","made","songs"}`: a list that `MEDIA EXPORT` made is there, in place of that venue's older one, and is planned for from now. `403` when it is not such a list |
| `VENUE LIST` | `200` and a `{"venue","made","songs"}` a line, `"using": true` for the one planned for |
| `VENUE USE name\|NONE` | `202`; `404` for no such venue |
| `VENUE REMOVE name` | `202`; `404` for no such venue |

The export is for a DJ who plans somewhere else, such as at home; the device that asks saves it to a file.
`{"format":"ovdj-songs","version":1,"venue","made","songs":[{"clip","title","artist","length","isrc","mark"}]}`: `made` is
Unix seconds, `mark` the file's own mark (from its content, the same under another name), and `artist`, `isrc` and `mark`
are left out when there is none. It has only what the files say: no Spotify track, and not the ones confirmed for files here.
`503` while the music folder is read for the first time.

A change comes as `101 VENUE {"venues":[…]}` on `STATE` (ask `MEDIA LIST` and `STREAMING TRACKS` again); the lists are under
`venues` in the state while there are any. They are kept in `DATA/ovcp-venues.json`, with nothing of Spotify's in them.

A venue's song is the clip `venue:<mark>`, after its file's mark at the venue; `MEDIA LIST` and `CINF` have it (`CLS`, the music
folder, does not), unless the same file is here. It goes into lanes as any song. It is heard here through the Spotify track the
DJ confirms for it (`STREAMING FIND`, `STREAMING MATCH`), and is a Spotify song as far as playing goes: one at a time, dipped, never
measured. Its length stays the venue's file's. Until a track is confirmed its cue has `"unmatched": true`, `PLAY` is `404` and an
AUTO lane goes past it.

`"away": true` in `CINF`, `MEDIA LIST` and `STREAMING TRACKS`: the venue planned for does not have this song. It is something to
show, never a refusal.

**A plan made at home (#179).** While a venue is planned for (`VENUE`), `GAMETYPE GET` also writes `"venue"`, its name, and
`"songs"`, what each song of the lanes is and what the DJ set for it:

    {"clip":"venue:9f3a…","title":"Horn","length":8000,"mark":"9f3a…","in":500,"out":7000,"db":-3.5,"check":true}

`in`, `out`, `db` and `levels` are the song's `POINTS`, `GAIN` and `LEVELS`; `check` says it was heard at home in a version more than 0.5 s longer or
shorter than the file, or of unknown length. A Spotify song confirmed as one of the venue's songs is written as that one. Another
Spotify song has its address and the DJ's own settings, nothing else.

Where it is loaded, each song becomes the file there with that mark, under whatever name, else the file of its name. What was set
at home (`seek`, `end`, `length`, points and level) counts when the two are within 0.5 s of each other. If not, the song plays
whole, at the level it has there, and has `"check": true` in `CINF` and `MEDIA LIST` until its points are set or
`POINTS clip CHECKED` says they are right. The replies of `LOAD` and `CHECK` then also have `"venue"`, `"check":[clip]` and
`"uncovered":[clip]`: the plan's Spotify songs, which have `"away": true` until another game type is loaded. A missing song has its
`title`. While the music folder is first read such a file is refused (`403`, with the reason). On a computer where a venue is
planned for, opening the plan again changes no song's own points or level.

Using the venue's files first means less of Spotify is used, and shows where it is. It does not make the rest allowed at a game.

## The match

OVR is the Swedish federation's game reporting. OV DJ never connects to OVR itself; it reads the public pages of
stats.swehockey.se: `/Game/Events/{id}` (goals with assists, penalties, timeouts, goalie changes, the score and,
when final, shots, saves, PIM and PP) and `/Game/LineUps/{id}` (numbers, names, lines, goalies, coaches, referees).

| Command | Reply |
|---|---|
| `MATCH INFO` | `201` and the match state (below) |
| `MATCH SET [SCORE h a] [HOME h] [AWAY a] [PERIOD p] [CLOCK mm:ss] [RUN ON\|OFF] [HOMENAME "x"] [HOMECODE x] [AWAYNAME "x"] [AWAYCODE x]` | `202`, whatever feeds the match. A score is at most 999 and a period at most 99 (`403`). While an adapter feeds the game time a change holds until its next report. The team names by hand: see [Teams by hand](#teams-by-hand). `RUN ON` starts the clock by hand (#414): it goes on by itself to the period's end, and stands then. A stop keeps the part of a second that has gone, `RUN ON` while it goes changes nothing, and a clock past the period's end is brought back to it. After a restart of the server it goes on with the time that passed added, or stands at the period's end when that has passed, and a `WARNING` says which (#459). `MATCHINFO` has `running` when it starts, stops and ends, and a device counts on from `clock` in between. After that `PERIOD p` puts it at the start of that period, standing |
| `MATCH FORMAT` | (#289) `201` and `{"format":{…},"formats":[…]}`: how this game is played, and every format there is. The server's own are named by their shape (#620), with the breaks of the Swedish rules: `3×20`, `3×15`, `2×20`, `2×15`, and for pool play `3×8`, `2×12`, `2×8`, `1×16`, `1×15`. Two more keys, only in a format that has them: `"first_intermission"` when the first break is another than those after it (3×15: `04:00`, then `15:00`), and `"running_clock":true` when nothing stops the clock (pool play); it is there to be shown, and starts or stops nothing |
| `MATCH FORMAT USE "name"` | `202`: this game is played so. `404` for no such format. An `x` or `×`, with or without spaces, is the same: `3x20`. The names of before #620 (`Seniors`, `F14`, `Youth`) are still taken |
| `MATCH FORMAT SAVE "name" PERIODS n LENGTH mm:ss [INTERMISSION mm:ss] [OVERTIME NONE\|OPEN\|mm:ss] [SHOOTOUT ON\|OFF]` | `202`: the venue's own, made or changed, and used for this game. 1 to 4 periods. `403` for one of the server's own names, a time out of range, or a new one when the venue has 30 |
| `MATCH FORMAT REMOVE "name"` | `202`; a game that is played so goes on so. `403` for one of the server's own. An own one from before that has a name the server now has is instead of the server's, until it is removed |
| `MATCH GAME id` / `MATCH GAME OFF` | `202`: choose this game, by its number on the site followed, or none (its data goes too); another game starts from nothing (see `MATCHGAME`) |
| `MATCH GAMETIME OVR` / `PROFIXIO` / `GENIUS` / `GPIO` / `OFF` | `202`: that site feeds the game time (see [the sites](docs/match-sites.md)), the scoreboard does, or nothing (it goes on by hand from what it was); `501` for OVR on a server built without `ovr`, and for `GPIO` without a `[gametime.gpio]` |
| `MATCH MATCHDATA OVR` / `PROFIXIO` / `GENIUS` / `OFF` | The same for the match data: the events, the stats and the line-up |
| `MATCH OVR ON` / `MATCH OVR OFF` | The older words for `MATCH MATCHDATA OVR` / `OFF`; they leave the game time as it is |
| `MATCH LOG [n]` | `200` and the latest n events (all without n), oldest first, one JSON per line |
| `MATCH ROSTER` | `201` and `{"home","away","referees","linesmen"}`, each team `{"name","players":[{"number","first","last","position":"G\|D\|F\|P","line"}],"coaches":[{"role","name"}]}`; `404` before the line-up is read |
| `MATCH READ id`, `MATCH UNREAD id` | `202`: that event is marked as read out, or not. `404` for an id that is not in the game |
| `MATCH GAMES [YYYY-MM-DD]` | `201` and the day's games on the site followed, today without a date: `[{"id":"1195846","time":"10:30","home":"…","away":"…","league":"U14F Grupp B","arena":"…","status":"final\|live\|later"}]`. `500` when the site could not be read, `501` without the `ovr` feature |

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
- `OVR`: see "The connection to the site" below, when one of its fields changes. `connected` is true at the first page read, false after 3
  failed fetches in a row.

`SUBSCRIBE` and `INFO` (without an address) include the `MATCH INFO` object as `match`. The read-out text, in
Swedish or English, is built by the device from these fields, not by the server.

**Read marks** are shared by every device, and in memory only like the names.
Every MATCH event object (the `MATCH` event, `MATCH LOG`, the state's `events`) has `"read"` (false when new)
and `"changed"`. READ and UNREAD send the event again as `101 MATCH` with the new `read` (same id, the rest as
before) to every device subscribed to MATCH. A correction of a read event keeps `"read":true` and has
`"changed":true` (the device shows "ASSIST ADDED"/"CHANGED"); the next READ clears `changed`, as does UNREAD.
A correction of an unread event stays unread. A removed event has `read` as it was and `changed` false. The marks
are kept per game id: when another game is followed they are put aside, and following that game again brings back
its own marks (and `changed`) on its events still there, never another game's (event ids repeat between games). A
game never followed before has none. They are in memory only, so none after a restart.

**The day's games** are read from `/GamesByDate/{date}/ByTime/{district}` (`[ovr] district`, 15 is Stockholm) when asked and
the list is older than 60 s; by start time. `league` is the group heading without the district. Only games with
an events page are listed (the others cannot be followed). The list shows a result only for a finished game, so
`status` is `final` with a result (or for an earlier day, or 3 hours after the start), `live` once the start
time has passed, `later` before.

**The connection to the site** (#40) is the engine's, not a device's: every device follows it. It is on while a site feeds the game time or the match data. With it
feeding neither, polling stops (a page still on its way is dropped), and the game chosen and what was read of it stay; on again, polling goes on from there.
`OVR` and the state carry

    {"on":true|false,"source":"ovr"|"profixio"|"genius","game":"1195846"|null,"polling":true|false,"connected":true|false,"last_update":"2026-12-20 10:10:18"|null}

`source` is the site. `polling` is true when the connection is on, a game is chosen and the fetcher runs (feature `ovr`);
`last_update` is the site's "Last update" of the last page read. `OVR` is sent when one of them changes (so at
every new "Last update").

**Game time and match data** (#191) are two sections, each fed by one adapter or none; nothing is merged between them. What feeds them at the first start is in
[`default.toml`](docs/setup.md#defaulttoml-the-venue).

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
- `gametime` and `matchdata` say each section's `adapter` (`ovr`, `profixio` or `genius`, or `gpio` for the game time; null: none) and its `state` (null without an adapter): `ok`, `waiting`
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
(#870). That holds while the game time is the site's, also when it does not answer; once the clock or the period is set by hand, or `MATCH GAMETIME` is another,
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

### Teams by hand

For a game OVR does not report (an F10 poolspel), the teams can be set by hand: `MATCH SET HOMENAME "Testby HC"
HOMECODE TBY AWAYNAME "Provstads IF"`, any of them. A name is trimmed to 40 characters; `""` takes the team off. The
short form (the scoreboard's) is up to 4 letters or digits in capitals, made from the name's first three when not
given; `HOMECODE` alone changes the team set before (`403` when no team is shown). They are `home`/`away` in `MATCHINFO`
and the match state, shown **until OVR names the teams**: OVR's page then rules, and a name set while
it does holds until its next page (#191). They are kept as the score is (saved state, sessions); a new game (`SESSION LOAD … FRESH`,
`SESSION NEW`) keeps them, and following another OVR game (`MATCH GAME`) drops them with the
other values set by hand.

## Automation

[Lua scripts](docs/automation.md) in the engine: they hear what happens and send commands, also with no device connected. A **script** is a file; an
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

`PARAMS` comes last. A Viewer may only look, and a Volunteer also `RUN`. With `SUBSCRIBE STATE`: `101 AUTOMATION {"instances":[…]}` when one changes,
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

## The play log

What is in the log, and how its chain holds, is in [the play log](docs/files.md#the-play-log). All of these need an Admin.

| Command | Reply |
|---|---|
| `PLAYLOG` | `201` and `{"private","entries","hash"}`: the last entry's number and hash |
| `PLAYLOG GAMES` | `201` and the games with a play in them, newest first: `[{"game":37,"time","plays":58,"home","away","session","ovr"}]` |
| `PLAYLOG EXPORT [GAME n] [FROM yyyy-mm-dd] [TO yyyy-mm-dd] [AS CSV\|JSON\|TEXT]` | `201` and `{"name","text","plays","no_composer","no_isrc","no_end","entries","hash","ok"}`: the file's name and text, how many plays it has and how many lack a composer, an ISRC or an end, the log's last entry and hash, and whether the chain holds. `CSV` (the default) is in Swedish for STIM and SAMI, with `;` for a spreadsheet; `TEXT` is a set list. `404` for no such game |
| `PLAYLOG SPONSORS [GAME n] [FROM yyyy-mm-dd] [TO yyyy-mm-dd]` | (#403) `201` and the sponsors that something was played for: `[{"sponsor":"The Ice Bakery","plays":12,"heard":96000,"no_end":0}]`, `heard` in ms |
| `PLAYLOG EXPORT … SPONSOR name\|* [IN SV\|EN]` | (#403) The report to that sponsor, or of each: every play with date, time, game, title and how long it was heard, the count and the time in all, and the check sum. `CSV` or `TEXT`; in Swedish, or in English with `IN EN`. A play has the sponsor its song had when it was played (`"sponsor"` in the log's entry); a `PREVIEW` is not in it |
| `PLAYLOG VERIFY [hash]` | `201` and `{"ok","entries","hash","cut","faults":[{"entry","what"}]}`; with a hash also `"found"`, the entry that has it, or null. `cut` counts lines a power cut left unfinished: no fault |

## How things are

| Command | Reply |
|---|---|
| `STATUS` | (#532) `201` and `{"screens":2,"asking":false,"playing":{"clip","title","artist","position","length"},"sound":true,"game":false}`, for a panel on the computer itself: how many devices follow the engine (`SUBSCRIBE`), `asking`, true while a device that has not paired is connected and has said HELLO (#589: the box's display then shows the PIN), what plays (`clip` is what `THUMBNAIL` takes for its cover; null: nothing; of several, the lane that comes first), where it is and how long it is in ms (null: not known), `sound`, false when a channel has no output that works, and `game`, true while a game is under way, its intermissions too |
| `CHECK` | (#401) `201` and `{"is","checks"}`: whether what a game needs is in order. Each check is `{"check","is","says"}`. `check` is `sound`, `songs`, `spotify`, `ovr`, `scoreboard` (only where it feeds the game time), `automations` or `engine`. `is` is `ok`, `warn` (the game works without it), `bad` (something will be silent), `off` (not used here, not counted) or `wait` (not known yet: ask again); the outer `is` is the worst of them. `says` is one or more sentences, each `{"text","text_id","text_values"}`. `sound` also has `outputs`, the arena's and then the headphones': `{"channel","output","bus","name","state","muted"}` (`network` as in `OUTPUT`; `bus` null for one without a name), each to be tried with `MIXER channel OUTPUT output TEST`. `songs` also has `songs`, `lanes` and `missing`: `{"lane","name","clip","of","silent","why"}` a song, `of` being how many the lane has, `silent` that none of them is left, and `why` `file` or `unmatched` (a venue's song with nothing to hear it by). It changes nothing and asks no device or service: the answer is what the engine knows now. What belongs to a desk is the desk's to check. Also for a device that may only read |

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

### How Engine is (`HEALTH`)

`SUBSCRIBE HEALTH` (only by name, and only for a DJ or an Admin, else `403`: it names the devices) sends `101 HEALTH` with all there is, and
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

## A box

The engine on a portable box. On every other computer these are `501`. `OUTPUTLEVEL` needs a DJ, `UPDATE` alone a Viewer, and the rest an Admin.

| Command | Reply |
|---|---|
| `UPDATE` | (#490) `201` and `{"state","version","from","why","by":"screen"\|"stick","at","running","arch","port","quiet","source"}`. `source` is the address where the source of the version that runs is, left out when its image does not say (#991) |
| `UPDATE INSTALL` | `202`: installed when nothing plays and no game is on. `403` unless one is `ready` |
| `UPDATE LATER` | `202`: it stays, `ready`. `403` unless one is `waiting` |
| `NETWORK` | (#147) `201` and `{"wifi":"own"\|"venue","own","venue","password","address","country","new","qr"}` |
| `NETWORK SCAN` | `201` and `[{"name","signal","needs":"nothing"\|"password"\|"login"}]`, the strongest first |
| `NETWORK OWN ["name" "password"] [COUNTRY SE]` | `202`: the box makes its own network. `503` while it is being changed already, `403` and why for a password that is among the first to be guessed (#668) |
| `NETWORK JOIN "name" ["password"] [COUNTRY SE]` | `202`, as above: it joins that network. If it cannot, its own comes back |
| `OUTPUTLEVEL` | (#736) `201` and `{"level"}`: how loud the sound card is |
| `OUTPUTLEVEL HEADPHONES\|MIC\|LINE-10\|LINE+4` | `202` when the sound card has it, after a fade of a second; `500` when it did not take it |

**Updates.** The states are `none`, `checking`, `ready`, `waiting`, `installing`, `restarting`, `updated`, `back` and `refused` (with `why`); each change is
`101 UPDATE` with the same but `quiet`. The file is sent to the web port (`port`): `POST /update`, with `Authorization: Bearer TOKEN` from a
device that is an Admin (on the box itself none is needed). `200 {"ok":true}` when the kit has all of it, and installs it as after `UPDATE INSTALL`; else `{"error":"…"}`.

**The network.** The `202` comes about a second before the network changes. What came of it is `101 NETWORK {"wifi","own","venue","address","country","new","error"}` on
`STATE`, and `network` in the state (null on a server that is no kit); neither has the password. `NETWORK` alone answers with the password, and with `qr` (#764), a QR code (as `PAIR LINK` has it) by which a phone
joins the kit's own Wi-Fi: null on a venue's network. `country` is
the two letters that say which Wi-Fi channels may be used; without `COUNTRY` it stays. `new` is true while the kit has the network it made
at its first start: nobody has chosen one, and a device may offer to (#641). `ovdj-kit answer` does the
work as root, on `/run/ovdj-kit.sock` (`ovcp/src/kit.rs`).

**The output level.** `level` is the word in small letters. A change is `101 OUTPUTLEVEL {"level"}` on `STATE`, also when it was made on the box itself
(`ovdj-kit level`), and `outputlevel` in the state is `{"level"}`, null on a server that is no box. How many volts each gives is the box's
own to know (`packaging/kit/levels`).

## Events

An event is two lines: `101 NAME`, and its JSON. To the keys below come `"seq"`, which counts the events of this connection, and, when the event changed something,
`"rev"`, which counts the changes of the engine. A `seq` that is missing means that something was lost: `SUBSCRIBE` again.

| Event | Topic | |
|---|---|---|
| `ADMIN` | `STATE` | `{"name","admin"}`: a device is an Admin, or no longer. `ROLE` comes before it. [More](#pairing) |
| `ALERT` | `STATE` | An alert of a script is new, changed or over. [More](#automation) |
| `AUTOMATION` | `STATE` | `{"instances":[…]}`: an instance changed. [More](#automation) |
| `AUTOMATIONLOG` | `STATE` | A line of the scripts' log. [More](#automation) |
| `AUTOMATIONSCRIPTS` | `STATE` | `{"scripts":8}`: the scripts are others: ask `AUTOMATION SCRIPTS`. [More](#automation) |
| `BEATS` | `STATE` | `{"layer","match","joins"}`: how the lane will go over into its next song. [More](#a-lane-on-the-beat) |
| `COMING` | `STATE` | `{"layer","clip"}`: a press waits for this Spotify song to sound; `clip` null when it does, or is called off. The lane has `"coming"` meanwhile. [More](#playing) |
| `DELAY` | `STATE` | `{"layer","delay"}`: the pause between two songs of a mix began; null: it was called off. [More](#mixes) |
| `END` | `STATE` | `{"layer","clip","reason"}`, with `"fade"` while it is heard yet. `reason` is `FINISHED`, `STOPPED`, `REPLACED`, `CLEARED` or `FAILED`. [More](#playing) |
| `ENDPOINT` | `STATE` | `{"layer","clip","end"}`, null for none. [More](#start-and-end-points) |
| `GAIN` | `STATE` | `{"clip","db"}`, 0 for none. [More](#a-songs-own-level) |
| `GAMETYPE` | `STATE` | `{"sport","show"}`: the sport is another, or what the game page shows of the match (#920). [More](#game-types) |
| `HANDOVER` | `STATE` | `{"layer","to","mix"}`, with `"beat":true`: a lane hands over. [More](#hand-over) |
| `HEALTH` | `HEALTH` | How the engine is, every 10 s. [More](#how-engine-is-health) |
| `HUSH` | `STATE` | `{"fade"}`: everything that ended is silent in so long. [More](#playing) |
| `KEEP` | `STATE` | `{"name","left"}`: a device is kept (null), or let in for so many seconds. [More](#pairing) |
| `LANE` | `STATE` | `{"layer","name","resume","auto","mix","loop","volume"}` and what else is set; or `{"layer","removed":true}`. [More](#lanes) |
| `LEVELS` | `STATE` | `{"clip","levels":[[12000,0.0],[15000,-8.0]]}`, empty for none. [More](#a-songs-own-level) |
| `LOADBG` | `STATE` | `{"layer","clip","seek","hot"}`, what the song says of itself in a mix (`"end"`, `"auto"`, `"mix"`, …), and `"missing"` or `"unmatched"` when it is so; the lane's cue is another. `{"layer","clip":null}`: none. [More](#mixes) |
| `LOUDNESS` | `STATE` | `{"measured","of"}`: how far the measuring of the files is. [More](#mixer-curves-and-shapes) |
| `MATCH` | `MATCH` | An event of the game is new, corrected, read or taken back. [More](#the-match) |
| `MATCHFORMATS` | `MATCH` | `{"formats":[…]}`: the list changed. [More](#the-match) |
| `MATCHGAME` | `MATCH` | Another game is followed: the whole match state. [More](#the-match) |
| `MATCHINFO` | `MATCH` | The score, the clock, the teams or the penalties changed. [More](#the-match) |
| `MEDIA` | `STATE` | `{"added","removed","renamed"}`: the songs changed. [More](#songs) |
| `MIXER` | `STATE` | `{"channel","property","level","duration"}`, with `"layer"` for a lane; `"on"`, `"curve"` or `"target"` in place of a level. `channel` is a number, `"PFL"` or `"MASTER"`. [More](#levels-and-outputs) |
| `NETWORK` | `STATE` | A box's network changed, or could not. [More](#a-box) |
| `OUTPUT` | `STATE` | A sound output's state, name or mute changed. [More](#the-sound-outputs) |
| `OUTPUTLEVEL` | `STATE` | `{"level"}`, also when it was changed on the box itself. [More](#a-box) |
| `OVR` | `MATCH` | The connection to the site, or its last update, changed. [More](#the-match) |
| `PAIRED` | `STATE` | `{"name","role","readonly","by"}`, on a box also `"left"`: a device has paired. `by` is the device that made the link or the PIN; null for Engine's own PIN, and for what the computer itself made. [More](#pairing) |
| `USER` | `STATE` | (#925) `{}`: a user has come or gone, or is changed. Who, `USER LIST` says to an Admin. [More](#pairing) |
| `PASSWORD` | `STATE` | `{"set"}`: a box has a password, or none. [More](#pairing) |
| `PAUSE` | `STATE` | `{"layer","position"}`. [More](#playing) |
| `PLAY` | `STATE` | `{"layer","clip","position","length"}`, with `"in"`, `"mix":"dip"`, `"alongside"`, `"preview"` or `"once"` when they are so. [More](#playing) |
| `POINTS` | `STATE` | `{"clip","in","out"}`, null for none. [More](#start-and-end-points) |
| `READING` | `STATE` | `{"read","of"}`: how far the first reading of the music folder is; `read` null: done. [More](#songs) |
| `RESUME` | `STATE` | `{"layer","clip","position"}`, with `"paused"`, `"alongside"`, `"in"` or `"mix":"dip"` when they are so. [More](#playing) |
| `ROLE` | `STATE` | (#924) `{"name","role"}`: a device has another role. `KEEP` comes too when its time changed. [More](#pairing) |
| `SEEK` | `STATE` | `{"layer","clip","position","length"}`: the song goes on from there. [More](#playing) |
| `SESSION` | `STATE` | `{"name","modified"}`, with `"private":true`. [More](#sessions) |
| `SPECTRUM` | `SPECTRUM` | `{"channel","bands","lufs","peak"}`, 25 times a second. [More](#what-it-sounds-like-spectrum) |
| `SPONSOR` | `STATE` | `{"clip","sponsor"}`, null for none. [More](#songs) |
| `START` | `STATE` | `{"layer","clip","seek"}`. [More](#start-and-end-points) |
| `STATE` | `STATE` | The lanes, the songs' own and the match again, after a session, a game type or a lane that moved. **Not the whole state:** what it leaves out stays as it was. [More](#the-show-again-state) |
| `STREAMING` | `STATE` | Spotify's status changed. [More](#streaming-spotify) |
| `SUSPEND` | `STATE` | `{"layer","clip","position"}`: a song is covered, and comes back. [More](#playing) |
| `TALK` | `STATE` | `{"screen","channel"}`: a desk's microphone is on the air; `screen` null: it is over. [More](docs/network-sound.md#the-microphone) |
| `TEMPO` | `STATE` | `{"clip","tempo"}`: a file's tempo has been measured. [More](#songs) |
| `TIME` | `TIME` | `{"layer","position"}`: once a second for each lane that plays. [More](#the-connection) |
| `TRANSITION` | `STATE` | Another transition is armed, or which lanes would meet on the beat. [More](#transitions) |
| `UNPAIRED` | `STATE` | (#768) `{"name","why"}`: a device is forgotten, `why` being `forgotten` (by somebody), `time` (its 6 hours), `password` (a new one) or `user` (logged out or removed). [More](#pairing) |
| `UPDATE` | `STATE` | A box's update is in another state. [More](#a-box) |
| `VENUE` | `STATE` | `{"venues":[…]}`: ask `MEDIA LIST` and `STREAMING TRACKS` again. [More](#a-venue-planned-for) |
| `WAITING` | `STATE` | `{"layer","waiting":[…],"played":[…]}`. [More](#playing) |
| `WARNING` | `STATE` | `{"message"}`, for the operator. [More](#the-state) |

## The state

`SUBSCRIBE` and `INFO` give one JSON object. A device that subscribes starts from it, and keeps it up to date by the events.

| Key | |
|---|---|
| `channels` | By number: `name`, `mastervolume`, `duck`, `curve`, `loudness`, `muted`, `output`, `outputs` and `layers`, its lanes by number |
| `master` | `{"volume"}` |
| `pfl` | [The headphones](#the-headphones-pfl). Not there when the venue has none |
| `talking` | Whose microphone is on the air, while one is |
| `points`, `gains`, `levels`, `sponsors` | The songs' own, by clip |
| `transition` | What is armed |
| `sport` | When the game has one |
| `show` | `{"score","clock"}`: what the game page shows of the match, when it is not all of it (#920) |
| `loudness`, `reading` | How far the measuring, and the first reading, of the folder is, while there is something to tell |
| `venues` | The venues' lists, when there are any |
| `match` | As `MATCH INFO` |
| `session` | `{"name","modified"}`, with `"private":true`. `name` is null for a new one |
| `warning` | The last `WARNING` since the start, or null |
| `streaming` | By service, as `STREAMING` |
| `setup` | `{"file","message"}`: the `default.toml` the venue came from, and what to show when it has no channels |
| `network`, `update`, `outputlevel` | A box's, else null |
| `automation`, `alerts` | The instances, and the alerts told now. Not there when there are none |

**A lane** has `name`, `resume`, `auto`, `mix`, `loop`, `volume`, `foreground` (the song that plays or is paused), `suspended` (the one that is covered), `background` (the
cue), `waiting`, `played` (the newest first), `starts`, `ends` and `time`. When they are so: `delay`, `coming`, `color`, `icon`, `shuffle`, `hold`, `shape`, `then`, `match`, `joins`, `with`.

**A song of a lane** has `clip`; in `background` and `waiting` always `seek`, and elsewhere when the entry has a `LENGTH`; in `foreground` and `suspended` `position`, `length` and `paused`; in `background` `length` and `hot`. `"missing": true` is one whose file is gone,
`"unmatched": true` a venue's song that cannot be heard here.
