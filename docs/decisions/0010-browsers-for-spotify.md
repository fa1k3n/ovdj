# 0010: Spotify plays through Firefox on x86_64 and Chromium on aarch64

- **Status:** accepted
- **Date:** 2026-12-26
- **Related issues:** #511, #144
- **Added to by:** [0017](0017-spotify-on-a-box.md), for a box

## Context

Spotify plays only in its own players. OV DJ Engine runs its web player in a browser, which needs Widevine, Google's copy protection. Firefox for Linux fetches Widevine by itself, but only on x86_64. OV DJ may not pass Widevine on.

## Decision

- **Linux on x86_64: Firefox.** It fetches Widevine itself.
- **Linux on aarch64 (the Raspberry Pi): Chromium**, with Google's Widevine for ARM. OV DJ Engine fetches it from Google onto the user's own computer, after a yes in Setup.
- **Windows 10 (2004 and later) and 11: Edge**, or Chrome when there is no Edge (#144). Both bring Widevine themselves.
- One place in the code chooses the browser: `find` in `spotify/src/browser.rs`.

## Consequences

- Do not move x86_64 to Chromium for the sake of one browser: the step where a person must say yes would come with it.
- Widevine is in no package, no image and no repository of ours.
- When it cannot be had, Spotify is off and Setup says why. All else works.
- On Windows the sound is taken from that browser alone, through WASAPI process loopback, with the browser turned down in Windows' volume mixer so that nobody hears it twice (SP-19).
- This says how Spotify plays, not where it may be used: it is for private listening, not for games.

## Where it is in the code

`spotify/src/browser.rs`, `spotify/src/widevine.rs`, `spotify/src/tap/windows.rs`, and [requirements/03-sp-spotify.md](../../requirements/03-sp-spotify.md) (SP-11, SP-16, SP-18 and SP-19).
