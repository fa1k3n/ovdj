# 0012: The box's level meters read its sound output, not OVCP

- **Status:** accepted
- **Date:** 2026-12-28
- **Related issues:** #532

## Context

The display of the OV DJ box shows two level meters. The engine's `SPECTRUM` is for each channel, has no left and right, and leaves Spotify out of its levels (it has only the bands of the picture). More in it would make the protocol larger for one display.

## Decision

- The meters are **left and right of what goes out of the box**, not one for each channel.
- The display's service reads them from the sound output itself: the monitor of the PipeWire sink that the box plays on.
- OVCP does not change for them.

## Consequences

- The meters show what is heard, Spotify included.
- **That differs from SP-15**, which says that Spotify's sound is never measured, because of Spotify's rule against analysing its content. The
  requirement is about what the engine sends to the screens, and In-game hides its own meter during a Spotify song. The owner has not yet said
  whether the box is an exception.
- The display's service needs access to the box's PipeWire, and shows no meters without it.
- Screens on other computers cannot get these levels. They have `SPECTRUM`.
- **As of 2026-12-28:** decided and approved as a picture, not on `main` yet.

## Where it is in the code

To come with #532, in `packaging/kit/hardware/`. See also SP-15 in [requirements/03-sp-spotify.md](../../requirements/03-sp-spotify.md).
