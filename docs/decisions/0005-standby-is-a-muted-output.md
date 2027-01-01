# 0005: The standby is a muted output, and a device switches to it

- **Status:** accepted
- **Date:** 2026-12-20
- **Related issues:** #58, #60

## Context

A sound card can come loose in the middle of a game. The music must go on somewhere else, at the same place in the song. An engine that decides by itself can also decide wrongly, with a full arena listening.

## Decision

- The standby is an ordinary output of the channel, with `muted = true` in `default.toml`. The sound goes to both all the time.
- When the main output is lost, **a device** unmutes the standby and then mutes the lost one (`MIXER ch OUTPUT n MUTE`).
- OV DJ Engine has no failover logic. It reports how each output is, and changes a mute only when it is told.

## Consequences

- The main output is the channel's first in `default.toml`. The others are its standbys.
- With no device connected, nothing switches.
- Each device has a setting: ask first (the default), or switch at once. Two devices that both switch send the same command, which does no harm.
- Going back to the main output is always a person's press.
- The engine does try a lost output again every 2 s. That is the same output coming back, not a failover.
- Two outputs drift apart by some milliseconds in a game. Good for a standby, not for two loudspeaker systems in step.

## Where it is in the code

`standbyPlan` in `clients/ovcp-web/app.js` and in `clients/qt/src/ovcprules.cpp`, and [Sound outputs](../../ovcp/docs/setup.md#sound-outputs).
