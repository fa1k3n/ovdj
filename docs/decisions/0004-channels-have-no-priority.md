# 0004: A channel is a way out, with no priority between channels

- **Status:** accepted
- **Date:** 2026-12-20
- **Related issues:** #58, #264

## Context

A goal song must silence the break music, but crowd sounds must be heard on top of both. One mechanism for both would need rules between channels as well as between lanes.

## Decision

- A channel is an output option: a mix that goes to one or more outputs. **Channels have no priority between them** and sound together.
- Priority is only between the lanes of one channel ([0007](0007-lanes-are-layers.md)).
- A channel can have several outputs, and each can be muted by itself.

## Consequences

- To let two things sound at once, put them on two channels. To let one silence the other, put them on the same one.
- A muted output gets silence, not nothing: it stays open and in step, so unmuting it is heard at once.
- One exception, from Spotify and not from us: it plays one track at a time, so a Spotify track on one channel ends one on another.
- The master level comes after all channels, as on a mixing desk. It is no priority either.

## Where it is in the code

`ovcp/src/core.rs`, `ovcp/src/speakers.rs`, and [Sound outputs](../../ovcp/docs/setup.md#sound-outputs). Requirement RP-13.
