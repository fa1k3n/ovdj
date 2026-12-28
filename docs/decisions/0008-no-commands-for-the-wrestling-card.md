# 0008: The card of a wrestling show gets no OVCP commands of its own

- **Status:** accepted
- **Date:** 2026-12-27
- **Related issues:** #453

## Context

The card (the matches of a show in order, with the entrances ready) could live in the engine, with commands such as `CARD SET` and `CARD GO`. That makes the protocol larger for one sport, before a real show has used the card.

## Decision

- **No new OVCP command, event or state for the card.** It is built from what is there: lanes, `PLAY`, and the game type's `client` part.
- What cannot work without the engine knowing the card is left out and named, never solved with a new command.
- The card is frozen as it was built in PR #534 until a real show has used it.

## Consequences

- Two desks do not share the card: each has its own match that is now.
- OV DJ Web, Companion and automations have no card. They see the wrestlers as ordinary lanes.
- A saved session does not keep the card. A game type does.
- The other sports keep to the same: ask first whether lanes and a game type are enough.

## Where it is in the code

`clients/qt/qml/Card*.qml`, `clients/ovcp-web/gametypes/wrestling.json`, and acceptance tests A55 and A60.
