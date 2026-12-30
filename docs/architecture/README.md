# OV DJ's architecture

OV DJ in C4, written in [LikeC4](https://likec4.dev) (#429), drawn from the code on `main` at d0df450 and not from the
documents. Each component names its files under `paths`. The purpose is the loops: what comes back to where it began, and
what stops it.

Why it is built this way is in [the decisions](../decisions/README.md).

| File | What it holds |
|---|---|
| `specification.c4` | The kinds of element, the kind of use `shares` (only types and helpers), the tags |
| `landscape.c4` | The people and the systems around OV DJ |
| `engine.c4` | OV DJ Engine and its components, the service, the kit, the tray program, the files |
| `screens.c4` | OV DJ Desktop and OV DJ Web |
| `views.c4` | The landscape, the containers, the components |
| `loops.c4` | A view for each loop |
| `layers.c4` | The code in layers: each source file in one, the layer each is on, and what it may use besides |
| `uses.c4` | Who uses whom. Written from the code by the test, not by hand |
| `layer-views.c4` | The layers, and a view for each cause of a cycle or a break |
| `img/` | The views as pictures |

## The loops

Amber in the pictures: the loop can feed itself, and nothing in the code stops it in every case.

| | What goes round | What stops it |
|---|---|---|
| 1 | [A press, and what the screens show of it](img/loopPress.png) | No device sends a command because of an event |
| 2 | [A key, and its light](img/loopSurfaces.png) | A light is no press |
| 3 | [The web screen reads the lanes again](img/loopWebReads.png) | INFO changes nothing. It makes the others dearer: a read of the state for each event and phone |
| 4 | [A song ends, and the next one starts](img/loopSongs.png) | On purpose. A lane whose songs all fail gives up after one round |
| 5 | [A script hears what a script did](img/loopScripts.png) | Scripts that answer each other are off after 20 rounds in a minute, and one that sends 200 commands in 10 s |
| 6 | [The game, its clock, the alerts and the operator](img/loopGame.png) | OVR is only read; a person closes the loop |
| 7 | [The music folder, its index and the measuring](img/loopMedia.png) | The index is written only when something is new, and the watcher does not look at the data folder |
| 8 | [Spotify's player stops, and is started again](img/loopSpotify.png) | Five times in a row, then Setup says so. A page that was there for a minute begins the count anew |
| 9 | [An output is lost, and comes back](img/loopOutput.png) | 2 s between tries. A loose cable starts the songs again each time |
| 10 | [**The announcer's voice, and the arena in the microphone**](img/loopVoice.png) | **The gate and the lowered music, no more** |
| 11 | [A connection is lost, and made again](img/loopReconnect.png) | Longer between tries, up to 5 s; a REQ is done once |
| 12 | [**The engine fails, and is started again**](img/loopRestart.png) | A mistake in `default.toml` is not tried again on Linux. **Other faults that stay, such as a taken port, are,** so that a crash in a game always ends well. On Windows five short runs |
| 13 | [A lane is moved, and moved back](img/loopUndo.png) | The Set list knows its own moves |
| 14 | [The parts of the engine that use each other](img/loopModules.png) | In the code, not in time, and file by file nothing goes round any more: [the layers](#the-layers) |

## The layers

The layers are strict (#560): a file uses its own layer and the one **right under it**, plus Shared and the crates. No call goes up and
none skips a layer. What a layer may use besides is written in `layers.c4` with the reason (`also`, `why`) and is drawn amber and
dashed. A lower layer that has something to tell a higher one does it through an interface of its own. From the top down:

- **[OV DJ Engine](img/layersEngine.png):** Start · Edges (network, disk, sound, media, Spotify, OVR, MCP), and beside them the automation ·
  Way to the hub · Hub · Rules and state. Under all of them: Shared and the crates. The line, the audio instructions, and the
  plain types, limits and checks that several layers need are in Shared (`line.rs`, `audio.rs`, `words.rs`, `instance.rs`). An edge has its turn on
  the hub through `door.rs`, which has a door for each kind of news, and never sees the hub itself or the rules. The hub tells the scripts
  what happened through `ports.rs`, the interfaces it owns: it does not know who is behind them, and a script never sees the core.
  From the hub down, and in the automation, nothing reaches the disk, the network, a thread or the time of day: the time is handed in. (The
  automation reads a stopwatch, to end a script that takes too long.) The session files of the tests stand beside the edges.
- **[OV DJ Desktop](img/layersDesktop.png):** Start · Pages (QML) · Controllers and own sound · Views · Connection. The drivers of the
  controllers are beside the views and know keys and bytes only; Shared is under all. The Stream Deck, the DJ controller and the jog wheel are
  devices of the same views as the pages. Pages and controllers have the connection as one of the views, `ovcplink`, which only
  passes on. Only the hidden terminal sends a line from QML, by the log's view.

Allowed besides, for the owner to see: the start, which makes and joins the parts (both programs); the trial of the engine and the test port of the
desktop, which are there for tests; the pages, which show and set the controllers in Setup; and the controllers, which have their drivers.

`ovcp/tests/architecture.rs` reads the uses from the code (`use` and paths in Rust, `#include` in C++, the names that
`main.cpp` gives to QML) and fails on a use up or past a layer, on a new cycle, and on a source file without a place.
Its list `KNOWN` of breaks that wait for their issue is empty. What the test cannot see, and is still to do:

| | What goes round or crosses | Breaks | Issue |
|---|---|---|---|
| 1 | Stop music, Stop now, Announce and Hand over, worked out in both clients | not seen by the test | #466 |

What the test does not see: a method called on a value that another module handed over, signals joined in `main.cpp`, and a
rule written twice in two languages.

## The other views

[The landscape](img/index.png) · [the containers](img/containers.png) · [the engine](img/engineEdges.png) ·
[OV DJ Desktop](img/desktopComponents.png) · [OV DJ Web](img/webComponents.png)

## How to check and render it

With LikeC4 1.61.1, from the root of the repository. The first may not print `ERROR` or `Invalid`; the second opens the
views in a browser; the third needs Playwright's Chromium.

```
npx --yes likec4@1.61.1 validate docs/architecture
npx --yes likec4@1.61.1 start docs/architecture
npx --yes likec4@1.61.1 export png --flat --description -o <folder> docs/architecture
```

A change that adds a part, or a way for one part to reach another, changes the model too. For the layers the test says so. A new
file gets its place in `layers.c4`, and `uses.c4` is written again with

```
OVDJ_WRITE_USES=1 cargo test -p ovdj-engine --test architecture
```
