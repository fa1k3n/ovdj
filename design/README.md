# UX reference

## The new reference (2026-12-19)

`reference/` holds the reference for the next look of RinkDJ, and `../assets/rinkdj.svg` is its icon: a record with a hockey stick as the tonearm.
- `in-game.png` and `in-game-announcing.png`: In-game, with the track that plays as a waveform, the slot pads, a match log, **Announce**, which lowers the music (to 20 %) while the speaker talks, **Stop music**, and a read-out of the selected event in Swedish or English.
- `planning.png` and `planning-inspector.png`: Planning as lanes, one per slot, each with its played, cued and up-next tracks, and a track inspector with the start point, length, BPM, key, energy and tags.

These go beyond what RinkDJ does today; the requirements for the new parts are still to be written. The rest of this file describes the earlier mock-up.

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

## The earlier mock-up

`mockup.html` shows five views (game = in-game, plan = planning, tracks, deck, phone = in-game as a phone remote) in three skins (lcars, solarized-dark, solarized-light).
Open it with `?view=game&theme=lcars`. `node design/shoot.mjs` renders every view in every skin to `design/ux/<view>-<theme>.png`.

A skin is:
- **tokens**: colours (background, panels, text, accent, one colour per cue category), fonts, text case, corner radii and spacing;
- **decoration** (optional): extra frame pieces. LCARS adds the elbows and bars and pill-shaped pads; Solarized adds none.

The layout and the components are shared by every skin. In the Qt/QML frontend a skin is planned as a `Theme` singleton
holding the tokens, plus an optional frame component, which is loaded by name. A frontend that isn't Qt reads the same tokens from JSON.

All teams, tracks and artists are made up.

Several controllers can run at once against one engine: for example Planning on the computer, In-game on a phone, and the Stream Deck.
The engine owns all state (playing, played, next, queue) and pushes every change to all of them,
so a track started from any controller is marked played on every one.

Cover art is shown wherever a track appears: in now playing, in the pads, in the slot lists, in the queue, in the tracks table, and optionally on Stream Deck keys.
Played tracks show their cover in grayscale. Cover art is a setting with each controller (the "Cover art" switch); `?covers=0` shows it off,
and `ux/game-solarized-dark-nocovers.png` is that render. The covers in the mockup are made up (abstract pictures from a hash of the title).

The hockey feel is shared by every skin, which gives it its colours through the tokens `--ice`, `--boards`, `--rblue`, `--rred`, `--led` and `--sb`:
- a scoreboard header (score, period, game clock, power play) in LED-style digits;
- the In-game pads laid out on a rink: the boards around them, the blue lines in the column gaps, the red centre line and the goal lines along the edges. On the phone the rink runs vertically, with the lines between the rows;
- a hockey pictogram for each slot (goal net, puck, penalty stopwatch, 5v4, timeout T, ice resurfacer, skate, fade), also on the Stream Deck keys.

## Clickable prototype

`prototype/` is the same design made clickable, with the engine's behaviour simulated in the page and no audio:
the slots play and gray out, goals add to the score and interrupt and then resume the music, fade, next, the queue,
Planning edits, New game, the Stream Deck keys and the phone view (any window under 1000 px wide) all work.
`skins.css` is the mockup's CSS, copied once (data-theme became data-skin, and LCARS uses the Antonio web font). `proto.css` and `app.js` are the prototype's own.
