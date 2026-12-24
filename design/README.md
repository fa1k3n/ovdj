# UX reference

## The new reference (2026-12-19)

`reference/` holds the reference for the next look of OV DJ Desktop, and `../assets/ovdj.svg` is its icon: a record with a hockey stick as the tonearm.
- `in-game.png` and `in-game-announcing.png`: In-game, with the track that plays as a waveform, the slot pads, a match log, **Announce**, which lowers the music (to 20 %) while the speaker talks, **Stop music**, and a read-out of the selected event in Swedish or English.
- `planning.png` and `planning-inspector.png`: Planning as lanes, one per slot, each with its played, cued and up-next tracks, and a track inspector with the start point, length, BPM, key, energy and tags.

These go beyond what OV DJ Desktop does today; the requirements for the new parts are still to be written.

## The RCP terminal (2026-12-20)

`rcp-terminal.html`, rendered to `ux/rcp-terminal.png` (as built: `ux/rcp-terminal-qt.png`): the desktop app's hidden debug console for RCP (#28). It has times, the arrows → sent, ← reply and ⇐ event, a colour per kind, a filter for TIME events, and a completion list over the input line.

## Game types (#49, 2026-12-20)

`mockup-49/index.html`, rendered by `mockup-49/shoot.mjs` to `ux/49-gametype-setup.png`, `-preview.png` and `-empty.png`:
Setup › Game type on the web screen. The pads now (with their colours and icons, sound effects dashed), the shipped
game types and "From a file" to load, each through a preview (the pads after, the pads gone, songs missing from the
music folder) and a confirm; "Save this setup" as a file. A server with no pads shows a banner on every view with
one button: "Load the standard game type". No lanes, channels or RCP words on screen.

## Standby output (#60, 2026-12-21)

`mockup-60/index.html`, rendered by `mockup-60/shoot.mjs` to `ux/60-standby-lost.png`, `-standby.png`, `-back.png`,
`-nostandby.png` and `-setup.png`: when a channel's sound output is lost and a muted standby output is ready, the red
banner asks in plain words ("Sound lost on the Scarlett 2i2 — switch to laptop output?") with one big button. While on
standby a calm banner says so; once the main output is back it offers "Switch back to …" (never automatic). Setup ›
Screen has "When the sound is lost": Ask (the default) or Switch at once. No channels or RCP words on screen.

## The level meter (#109, 2026-12-21)

`mockup-109/index.html` (over a screenshot of In-game with invented songs, `mockup-109/base.png`), rendered by
`mockup-109/shoot.mjs` to `ux/109-meter-file.png`, `-loud.png`, `-quiet.png`, `-spotify.png` and `-zoom.png`; as
built: `ux/109-meter-built.png`. A round meter at the right end of In-game's top, beside the landscape: the short-term
loudness in the middle (a decimal LUFS), a ring for the peak now (−48 to 0 dBFS; green, yellow from −18, red from −6),
a line at the highest recent peak that is held and then falls slowly, and under it the level aimed at in Setup. Not
shown while a Spotify song plays: Spotify's sound is never measured. The time and Pause move to its left.

## The song list: views and filters (#134, 2026-12-22)

`mockup-134/index.html` (over screenshots of Media and the Set list with invented songs), rendered by
`mockup-134/shoot.mjs` to `ux/134-views.png`, `-media.png` and `-setlist.png`: the song list as a plain list, with
covers, or as a grid of covers; Filter (from, style, tempo, length, used) and the sorting under the search; a mark on
every song for where it comes from. In the Set list's lanes only Spotify's songs are marked. Agreed by the owner on 2026-12-22; as built: `ux/134-built-list.png`,
`-grid.png`, `-filter.png`, `-setlist.png`, `-timeline.png` and `-small-light.png`.

## The Lanes column of Media (#181, 2026-12-22)

`mockup-181/index.html` (over a screenshot of Media with invented songs), rendered by `mockup-181/shoot.mjs` to
`ux/181-sheet.png` and, in the window, `ux/181-a.png`, `-b.png` and `-c.png`: three proposals. A, the In-game pads,
small; B, the covers of what is in each lane; C, how long each lane is. In all of them the chosen part itself is
dragged, so the bar over it and the I-beam button are gone. The owner picked A on 2026-12-22. As built: `ux/181-built-drag.png`,
`-lanes.png` and `-small-light.png`.

`mockup-330/index.html` (over screenshots of the Set list and In-game with invented songs), rendered by `mockup-330/shoot.mjs` to
`ux/330-*.png`: the lane another goes over to, as a chip with its icon and colour (#330).
