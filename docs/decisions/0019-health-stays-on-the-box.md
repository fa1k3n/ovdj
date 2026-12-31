# 0019: The box's health stays on the box, and its headphones are the network to the desks

- **Status:** accepted
- **Date:** 2026-12-31
- **Related issues:** #737, #773, #215

## Context

In the box test the temperature, the power and the dropouts were read by hand over `ssh`. They belong in the apps. Such numbers can also be kept for months,
or sent to whoever makes the box, as many products do. They tell when a venue plays, which devices are there and what they are called.

The same test showed that nothing on a box could be listened to before the arena hears it: v1 has one sound output, the arena's, and no headphones were set up.

## Decision

**Health**

- **A rolling window in memory:** the last hour by 10 seconds, and this game by the minute, 4 hours of it at the most. It is gone when Engine stops.
- **Nothing is kept for good:** not on the card, not in a log.
- **Nothing is sent anywhere,** but to a paired device with full access that asks for it. Not to us either.
- It is OV DJ Engine's, so a computer that runs Engine has the same, with what can be measured there.

**Headphones**

- **On a box the headphones (PFL) are the network to the desks:** the DJ listens in the laptop's headphones, on OV DJ Desktop, and the arena hears the box.
- Each laptop turns it on once, so that none begins to play into the hall by itself.
- Headphones that somebody has set up otherwise on a box stay as they are.

[0012](0012-box-meters-read-the-output.md) stands beside this and does not change: the display's meters are read on the box, and nothing of the sound is
kept. They show what goes out to the arena, never the headphones.

## Consequences

- After a power cut there is no health from before it. A fault that comes now and then has to be looked at while it is there.
- Nobody can see from afar how a box is. Whoever helps a venue asks what the page says.
- A new number in Health follows the same rules. To keep or send any of it needs a new decision.
- Health and headphones over the network need a device with full access; one that only looks gets neither.
- The headphones come about a tenth of a second late: good to choose and check a song by, not to match beats by.
- Spotify is silent in them, as its sound is never sent over the network (SP-17).
- v2 needs no headphone jack for this.
- **As of 2026-12-31:** Health is built. The headphones of a box are PR #778, not on `main` yet.

## Where it is in the code

`ovcp/src/health.rs`, `ovcp/src/vitals.rs`, `clients/qt/qml/HealthPage.qml` and `clients/ovcp-web/health.js`; requirements RP-229, DC-187 and RW-53.
[How Engine is](../../ovcp/README.md#how-engine-is-health-737) and [the headphones](../../ovcp/README.md#the-headphones-pfl-215). `[pfl]` in the box's
`default.toml`, to come with #773.
