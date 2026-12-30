# 0006: The Stream Deck belongs to the client, not to the engine

- **Status:** accepted
- **Date:** 2026-12-20, in the desktop app itself since 2026-12-21
- **Related issues:** #21, #81

## Context

The first engine drove the Stream Deck itself. But the deck sits at the operator's desk, which may be another computer than the one with the sound, and it is one more device: it shows the game and sends commands.

## Decision

OV DJ Desktop drives the Stream Deck, over its own OVCP connection. OV DJ Engine has no code for it.

## Consequences

- The same holds for DJ controllers and the jog wheel: a controller belongs to the desk.
- A key does what the same button on the screen does. It needs no command of its own.
- Without OV DJ Desktop, a deck is driven by Bitfocus Companion, which speaks OVCP like any client.
- Checks of the desk's own things (deck, controllers, microphone) are made in the desktop app.

## Where it is in the code

`clients/qt/src/deck*`, `clients/qt/src/streamdeck.*`, `clients/qt/src/mididevice.*`, and [requirements/04-sd-stream-deck.md](../../requirements/04-sd-stream-deck.md).
