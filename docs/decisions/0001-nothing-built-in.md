# 0001: Channels come from `default.toml`, and nothing is built in

- **Status:** accepted
- **Date:** 2026-12-20
- **Related issues:** #47

## Context

The engine had six lanes and two channels in its code. A venue with another sound system, or a game with other needs, had to work around them. CasparCG has the other way: its config file says what there is.

## Decision

- The channels come only from `default.toml` (`~/.config/ovdj/default.toml`), or from the file given with `--config FILE`.
- Nothing is built in. Without a file, or with one that has no `[[channel]]`, OV DJ Engine starts with **no channels and no lanes**, and opens no sound device.
- There is no OVCP command that makes a channel or loads a setup.

## Consequences

- An empty engine is not a fault. It says so in its log and to the devices (`setup.message`), and a device shows that instead of an empty page.
- The installed service starts with the shipped `/usr/share/ovdj/default.toml` (channels 1 and 2) when the user has no file. That is `--config` too, not something built in.
- A mistake in the file, or a key it does not know, stops the engine at start and names the line.
- Lanes that were saved come back after a restart ([0003](0003-game-types-belong-to-the-screen.md)). Only a new state has none.

## Where it is in the code

`ovcp/src/config.rs`, `packaging/ovdj-engine-start`, and [default.toml: the venue](../../ovcp/docs/setup.md#defaulttoml-the-venue). Requirements RP-01 and RP-58.
