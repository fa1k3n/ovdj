# 0007: OVCP is layered: a lane is a layer, and a higher one covers a lower one

- **Status:** accepted
- **Date:** 2026-12-20
- **Related issues:** #36, #307

## Context

A goal interrupts the break music, which must come back where it was. Some moments matter more than others, and the order must be the same on every screen. CasparCG solves the same for pictures, with numbered layers on a channel.

## Decision

- A lane is a layer with the address `channel-layer`, such as `1-60`. **On one channel, a higher number covers a lower one.**
- A lane that is covered is suspended and comes back where it was if it is set to `RESUME`. Any other lane ends.
- Starting a lane ends those above it.
- Commands that play or stop name one lane. There is no "stop everything" command.

## Consequences

- A press of a lower lane also counts: it ends the higher ones, as somebody chose it now.
- A lane can start others with it (`LANE SET … WITH`, #220). They then sound together. That is set on the lane, not in the command.
- Who wins is seen in the number, and is the same for every screen. No screen has rules of its own about it.
- "Stop music" is one `STOP` for each lane, from the lowest up, so that no covered lane comes back in between. The clients do that.
- The protocol was called RCP until December 2026 (#307), and `docs/protocol.md` described an older engine and is gone. **The protocol is described in [ovcp/README.md](../../ovcp/README.md).**
- Not to be confused with the layers of the *code* (#560), which are in [the architecture](../architecture/README.md#the-layers).

## Where it is in the code

`ovcp/src/core.rs`, and [The lane model](../../ovcp/README.md#the-lane-model-36). Requirements RP-01 to RP-05 and RP-12.
