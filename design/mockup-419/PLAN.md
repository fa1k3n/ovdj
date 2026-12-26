# Build plan: an armed transition (#419)

After #351 (shortcuts) and #414 (alerts). Nothing is hard-wired in In-game: a transition button is a shortcut with an action, and
the action, a script and OVCP all do the same thing.

The names below are proposals where the issue does not give them.

## 1. Engine: one armed transition
- State in the engine, one for the whole box: `cut`, `crossfade` with a length, or `beat` with a number of beats and the length of
  the crossfade it becomes when the songs do not fit. Cut at every start; not in sessions or game types.
- **A press uses it:** `PLAY ch-layer` from a screen or a deck, what is the event `pressed` today, when the lane takes over from
  another on its bus. With nothing playing it plays no part. A `PLAY` with a `MIX` or a `TRANSITION` of its own uses that.
- **A script's play does not use it** unless it asks: a goal song from OVR must not become soft because someone armed a crossfade.
- **Cut** is today's behaviour to the millisecond: the new song at once, the covered one out in 0.8 s.
- **On the beat** uses the matching of #220, also for a lane that covers another; `TEMPO`, `NO BEATS` and `SPOTIFY` make it a
  crossfade. Two Spotify songs dip.
- **The way back** (waits for the owner's answer): the covered lane comes back with what is armed then, begun before the end of
  the song. An automatic hand-over (`THEN`) keeps its own setting.

## 2. OVCP
| Line | |
|---|---|
| `TRANSITION` | `201 {"kind":"crossfade","length":4000}` |
| `TRANSITION ARM CUT\|CROSSFADE [ms]\|BEAT [n] [MIX ms]` | `202`. 4000 ms and 8 beats without a number |
| `PLAY ch-layer … TRANSITION CUT\|CROSSFADE [ms]\|BEAT [n]\|ARMED` | that play only; what is armed stays |
| `101 TRANSITION {…}` | when it changes, with `SUBSCRIBE STATE`; `"transition"` in the state |

For each lane the state says what a press would do now (`cut`, `crossfade`, `beat`), for the sign in the corner. A read-only
screen may read and not arm. MCP: a tool that reads and one that arms.

## 3. Lua
| | |
|---|---|
| `ovdj.transition()` | `{kind = "crossfade", length = 4}` |
| `ovdj.arm{kind = "crossfade", length = 4}` | arms it; also `{kind = "cut"}`, `{kind = "beat", beats = 8}` |
| `ovdj.on("transition_armed", fn)` | `kind`, `length`, `beats`; only when it is another than before |
| `ovdj.play(lane, {transition = "beat"})` | that play only; also a table as `ovdj.arm` takes, or `"armed"` |

A script that arms in its own `transition_armed` is held by the limits there are.

## 4. The shortcut (Desktop, on #351's model)
- A new kind of action, `arm`: Cut, Crossfade with its length, On the beat, or the next in turn. The length is a setting of the
  action, 4 s at first, changed only in the shortcut editor.
- A new setting of a shortcut: **Shows** symbol, or symbol and name. The symbol alone is a square in its cell.
- **A new size, XS:** a quarter of a cell, so four fit in the place of an S. Only for a shortcut that shows its symbol alone; one
  that is given its name becomes an S. At 1366 x 768 the button is 67 px square, and the free space round it takes the press too
  (90 x 67 px). Never for a shortcut with Stop now.
- The grid's places are then in halves of a cell (12 x 6, or 12 x 8 with the fourth row). S, M and L stay on whole cells. A
  layout saved by #351 is read as it is. An S dragged onto a cell with XS in it trades places with all of them.
- While editing, an XS has no room for the sizes on it: they are in its menu and in the editor.
- Lit while its transition is armed. With two crossfade buttons the one with the armed length is lit; when a script armed a
  length no button has, all crossfade buttons are lit.
- **Armed is white and lit** (dark in the Light look): blue is the headphones' colour and means nothing else (GUI guide, #420).
- A tooltip: name and length.
- The deck keys take the same action.

### One bar for Pause, Stop music and Stop now (the owner, 2026-12-26)
- **One bar at the bottom of every page**, In-game too: the cover, the song, its lane and state, the time left, and the three
  controls. A thin orange line along its top shows how far the song has come. Nothing of it stays under Announce, and Pause leaves
  the top of In-game.
- **Shown only while something is heard in the arena:** a song, a sound effect or Spotify; a horn alone shows it. It stays while a
  song is paused, for Resume is there, and until a fade has ended. It slides in and out in 150 ms. What is heard only in the
  headphones does not show it.
- 52 px high; each control is 126 x 44 px, 12 px between them. Capsules with a symbol and a word; no other control has that shape.
  It stands over the bottom strip, 32 px on every page (the status line; in In-game the score, 38 px today), so it is at the same
  place everywhere. An open Game sheet lies over it upwards, never on it.
- **In-game keeps the room free** when the bar is hidden, so no shortcut moves when music starts or ends: a cell is 148 px high at
  1366 x 768. The other pages get shorter from below while it shows; what is scrolled stays where it is.
- It shows the lane that "now playing" shows today (`buildNow()`). It works also while In-game is being edited.
- Stopping never depends on it: Esc is Stop music, and the Stream Deck keeps its Stop keys.
- The word is 15 px, 13 px when it is long ("Stoppa musiken").
- **This changes #351 as merged in PR #421:** the built-in shortcuts `stop` and `stopnow` are left out of `standard()`, and dropped
  from a saved layout when it is read. Their cells are free.
- The *actions* Stop music and Stop now stay in the shortcut editor. Such a shortcut is an ordinary one and can be removed.
- OV DJ Web gets the same bar in a step of its own.

## 5. What comes with the program
- The shipped **game type** Hockey brings the three buttons as XS shortcuts in a row under Announce: Cut, Crossfade 4 s, On the beat. A script cannot make
  a shortcut, so it is not a script.
- The Hand over shortcut and deck key go. In a saved layout, Hand over becomes one button that arms the next in turn, in the same
  place.
- The automatic hand-over stays the shipped script `hand-over`, with the chip of #330.
- OV DJ Web follows what is armed, as the engine does it. It has no shortcuts of its own (they are the Desktop's part of the
  game type), so buttons there are a later step.

## 6. Tests and documents
- Engine: a session file per transition, with and without something playing, the way back, Spotify, songs that do not fit, a
  restart; script tests of the three calls and the event; a goal from OVR while a crossfade is armed.
- Desktop: unit tests of reading a layout saved with `stop` and `stopnow` in it; Robot tests: the bar comes with a song and with a horn alone, stays when paused, goes at the end, is on every page, and works while editing.
- Desktop: unit tests of the action and the lit button; a Robot suite that arms, presses, edits the length and removes a button.
- `ovcp/README.md`, the requirement tables, Swedish texts, and A38 steps 1 to 4 in `docs/acceptance-test.md`.

One PR for 1 to 3, one for 4 to 6.
