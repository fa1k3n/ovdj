# 0003: Lanes, playlists and game types are loaded by a screen

- **Status:** accepted
- **Date:** 2026-12-20
- **Related issues:** #47, #49

## Context

Which lanes a game has depends on the sport and the club, not on the venue. The same arena has a hockey game on Saturday and a wrestling show on Sunday.

## Decision

- A **game type** is a file: the lanes and the songs prepared in them. It belongs to the screen, which keeps it and loads it with `GAMETYPE LOAD`.
- OV DJ Engine has no game type of its own and never chooses one. `default.toml` has no lanes.

## Consequences

- **Once loaded, the lanes live in the engine.** Every screen shows the same ones, and they are in the engine's saved state and its sessions. "Belongs to the screen" is about where they come from, not about who runs them.
- The game types that come with OV DJ are files of the screens (`clients/ovcp-web/gametypes/`). A new sport is a new file there, not a change of the engine.
- The engine checks the file and refuses it whole when it is wrong, when a song plays, or when it names a channel the venue lacks.
- A new file needs its line in `index.json` beside it.
- What only a screen needs (such as its shortcuts) is in the file's `client` part, which the engine never gets.

## Where it is in the code

`ovcp/src/gametype.rs`, `clients/ovcp-web/gametypes/`, and [Game types](../../ovcp/README.md#game-types-49). Requirement RP-62.
