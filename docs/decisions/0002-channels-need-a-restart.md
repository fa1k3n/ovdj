# 0002: Channels are the venue's setup, and are not reloaded while the engine runs

- **Status:** accepted
- **Date:** 2026-12-20
- **Related issues:** #47, #58

## Context

A channel is a cable to the venue's sound system. It changes when somebody moves cables, not during a game. Reloading it live means closing and opening sound devices while music may play.

## Decision

`default.toml` is read once, at the start. To change channels or their outputs, edit the file and restart OV DJ Engine.

## Consequences

- No code watches the file, and no OVCP command reloads it.
- What does change during a game has its own commands and needs no restart: levels, mutes, lanes, and where the game time comes from.
- A mute of an output set over OVCP lasts until the next start; then the file says again. A channel's own mute and level are saved.
- A restart keeps the game: lanes, songs and score come back from the saved state. Nothing plays until somebody presses.

## Where it is in the code

`ovcp/src/config.rs`, `ovcp/src/main.rs`, and [Sound outputs](../../ovcp/docs/setup.md#sound-outputs).
