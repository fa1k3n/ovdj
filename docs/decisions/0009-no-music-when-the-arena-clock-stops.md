# 0009: No music starts by itself because the arena's clock stops

- **Status:** accepted
- **Date:** 2026-12-28
- **Related issues:** #533, #552

## Context

A contact from the arena's scoreboard tells OV DJ Engine when the game clock runs. It was tempting to start the break music at each stop. But the clock is stopped by hand, a little after the whistle, and a stop can be a goal, an icing or a fight. The contact cannot tell which music is wanted, if any.

## Decision

- A stop or a start of the arena's clock **never starts or stops music by itself**. The DJ does.
- The input only drives the game clock and the period.

## Consequences

- The automation "Music when play stops" was removed, and is not to be built again on this input.
- Automations that go by the **game's time** still work, where the user or the game type has set them: one minute left, a penalty ends, and the intermission's music when the **period is over**. The last is not the same as a stop: the period's time must be used up. As two clocks differ a little, a stop with 1 s left counts, and one with up to 5 s left when it has stood for a minute (#552).
- This is about what OV DJ ships. A script that a venue writes can still hear the clock (the event `clock`, with `running`), at its own risk.
- No text may promise that the music stops by itself when play starts. A song can end by itself after the seconds that were chosen for it.

## Where it is in the code

`ovcp/src/scoreboard.rs`, `ovcp/src/game.rs`, `ovcp/scripts/`, and [Match and OVR](../../ovcp/README.md#match-and-ovr). Requirement RP-210, acceptance test A61.
