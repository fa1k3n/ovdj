# OV DJ's architecture

OV DJ in C4, written in [LikeC4](https://likec4.dev) (#429), drawn from the code on `main` at d0df450 and not from the
documents. Each component names its files under `paths`. The purpose is the loops: what comes back to where it began, and
what stops it.

| File | What it holds |
|---|---|
| `specification.c4` | The kinds of element, the kind of use `shares` (only types and helpers), the tags |
| `landscape.c4` | The people and the systems around OV DJ |
| `engine.c4` | OV DJ Engine and its components, the service, the kit, the tray program, the files |
| `screens.c4` | OV DJ Desktop and OV DJ Web |
| `views.c4` | The landscape, the containers, the components |
| `loops.c4` | A view for each loop |
| `img/` | The views as pictures |

## The loops

Amber in the pictures: the loop can feed itself, and nothing in the code stops it in every case.

| | What goes round | What stops it |
|---|---|---|
| 1 | [A press, and what the screens show of it](img/loopPress.png) | No screen sends a command because of an event |
| 2 | [A key, and its light](img/loopSurfaces.png) | A light is no press |
| 3 | [The web screen reads the lanes again](img/loopWebReads.png) | INFO changes nothing. It makes the others dearer: a read of the state for each event and phone |
| 4 | [A song ends, and the next one starts](img/loopSongs.png) | On purpose. A lane whose songs all fail gives up after one round |
| 5 | [**A script hears what a script did**](img/loopScripts.png) | **Only 200 commands in 10 s.** Slower ones go on for ever |
| 6 | [The game, its clock, the alerts and the operator](img/loopGame.png) | OVR is only read; a person closes the loop |
| 7 | [**The music folder, its index and the measuring**](img/loopMedia.png) | **Nothing, when the data folder is inside the music folder** |
| 8 | [**Spotify's player stops, and is started again**](img/loopSpotify.png) | **Nothing:** the limit of five is never reached |
| 9 | [An output is lost, and comes back](img/loopOutput.png) | 2 s between tries. A loose cable starts the songs again each time |
| 10 | [**The announcer's voice, and the arena in the microphone**](img/loopVoice.png) | **The gate and the lowered music, no more** |
| 11 | [A connection is lost, and made again](img/loopReconnect.png) | Longer between tries, up to 5 s; a REQ is done once |
| 12 | [**The engine fails, and is started again**](img/loopRestart.png) | A mistake in `default.toml` is not tried again on Linux. **Other faults that stay, such as a taken port, are,** so that a crash in a game always ends well. On Windows five short runs |
| 13 | [A lane is moved, and moved back](img/loopUndo.png) | The Set list knows its own moves |
| 14 | [The parts of the engine that use each other](img/loopModules.png) | In the code, not in time: nine parts are one knot |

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

A change that adds a part, or a way for one part to reach another, changes the model too.
