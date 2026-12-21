# SD: Stream Deck

A Stream Deck XL (32 keys, 8 × 4) plugged into the computer that runs RinkDJ. The deck is one more controller: it shows the game's state and sends the same commands as the others.

**Architecture (#21, #23).** The deck is driven by `rinkdj-deck` (`deck/`), a small helper that is an ordinary RCP client of `rinkdj-rcp`. The desktop app starts and stops it; it also runs on its own, next to Bitfocus Companion. Until #23 the old engine had a deck of its own (a layout of the engine's slots); the rows that applied only to that are Retired, and the rest now mean the helper.

| ID | Requirement | Pri | Ver | Status |
|----|-------------|-----|-----|--------|
| SD-01 | `rinkdj-deck` finds a Stream Deck XL when it starts or when it is plugged in later, and finds it again after it is unplugged and plugged back, without a restart. | M | D | Implemented |
| SD-02 | `rinkdj-deck` runs as usual without a Stream Deck. The desktop app's Settings show whether a deck is plugged in (SD-12). | M | T | Implemented |
| SD-03 | The default layout has a key for each of the first eight slots in the top row; Fade out, Pause or Play, Next and Auto-advance; +1 and −1 for each team; the clock and the period; and the track that plays, with its time left. Replaced by SD-13 and SD-14. | M | T | Retired |
| SD-04 | A slot's key shows its icon, its name and its colour, and the track that comes next. The key of the slot that plays is lit. A slot whose tracks have all played is gray. Replaced by SD-14 and SD-17. | M | T | Retired |
| SD-05 | The keys follow a change made on any controller within a second. Replaced by SD-14. | M | T | Retired |
| SD-06 | A key press acts within 100 ms. New game is a key that must be held for 2 seconds (SD-15). | M | T | Implemented |
| SD-07 | The deck uses a skin (LCARS, Solarized Dark or Solarized Light), and its brightness can be set. The helper keeps them in its own file, `~/.config/rinkdj/deck.json`, set in the desktop app's Settings and read again when it changes. | S | T | Implemented |
| SD-08 | The Deck view of the web and desktop clients shows the same keys as the engine's deck and can press them, also when no deck is plugged in. No replacement: the desktop app has no Deck view (DC-37). | S | T | Retired |
| SD-09 | The package installs a udev rule, so that the user can use the deck without root. | M | I | Implemented |
| SD-10 | The key pictures and the key layout are tested without a deck. | M | I | Implemented |
| SD-11 | `rinkdj-deck` drives the deck as an RCP client: `HELLO 0.1 deck-<host>`, SUBSCRIBE, a keepalive PING every 5 s, REQ-tagged commands, and a reconnect with backoff. It runs with the desktop app or on its own (`--rcp HOST:PORT`, default 127.0.0.1:5270). Without the server every key is gray and does nothing. | M | T | Implemented |
| SD-12 | The desktop app's Settings have a Stream Deck switch (off by default, remembered). On, the app starts `rinkdj-deck --rcp <its RCP address>`, starts it again if it stops, and shows whether it is connected and whether a deck is plugged in; off, or when the app quits or crashes, the helper stops. | M | T | Implemented |
| SD-13 | The helper's keys map to lanes by role, as the web screen's pads: a tap plays a lane's cue, and stops a playing lane with an 800 ms fade; a sound-effect pad (SD-18; before #65, channel 2) plays its one sound by name, ALONGSIDE. Stop music sends `STOP lane MIX 800` lane by lane, the lowest layer first; Stop now the same with `MIX 0`; Announce ducks every channel and brings them back. | M | T | Implemented |
| SD-14 | A lane key shows the lane's name and state from the RCP state and events: cued (with the song), playing with the time left (lit), covered, paused, or nothing cued (gray). Now playing shows the top lane, the title and the time left. The keys follow a change from any screen within a second. | M | T | Implemented |
| SD-15 | A key that changes the score (Home/Away +1/−1) or starts a new game acts only when held for 2 seconds. While OVR is connected the score keys are gray (the score is OVR's). | M | T | Implemented |
| SD-16 | Bitfocus Companion can drive RinkDJ by sending RCP lines over TCP (documented with examples in `deck/README.md`). | S | I | Implemented |
| SD-17 | A lane key shows the lane's own colour (`COLOR`) and icon (`ICON`, one of RCP's 18 built-in names, drawn with the deck's pictures, or SVG path data) when the server has them, in every skin; without them, or with one the deck cannot use, the key picks both by the lane's name as before. The keys follow a `LANE` change from any screen within a second. | S | T | Implemented |
| SD-18 | The sound-effect pads are the lanes set `PAD ON` (#49), as on the web screen: they go on the bottom row after the lane pads, play their one sound by name `ALONGSIDE`, and stop with a fade while they play. Every other lane is a lane pad, whatever its channel. | S | T | Implemented |
| SD-19 | A lane's own icon is drawn only when it is SVG path data (path commands, numbers, commas and spaces), clipped to the icon's box; anything else is never put in the key's picture. | M | T | Implemented |

**Verification (2026-12-19, Fedora 45):**
- Engine unit tests (`deck/`): the layout, the key commands, the hold and the key pictures in every skin.
- Robot suite `08_deck.robot`: 7 tests, with no deck plugged in.
- Not yet tried on a real Stream Deck XL: SD-01, the device part of SD-06, and SD-09.

**Verification of the helper (2026-12-20, Fedora 45, #21):**
- `cargo test -p rinkdj-deck`: the key layout, every key's commands and faces from a fake RCP state (SD-03, SD-13 to SD-15), the settings file (SD-07), the RCP framing, the key pictures in every skin (SD-10), and `tests/rcp.rs` against a real RCP hub on a free port: a pad press sends `PLAY 1-60` and the key lights from the PLAY event with the time left, a second press stops it, Announce ducks, a short press of +1 does nothing and a 2 s hold sets the score, the settings file is read again when it changes, and without a server nothing acts (SD-11, SD-13 to SD-15).
- Qt unit test `tst_deckhelper`: start, status lines, restart, stop and the settings file, with a fake helper (SD-07, SD-12).
- Robot suite `11_deck_helper.robot`: the desktop app starts the real helper against a real rinkdj-rcp when the switch goes on, stops it when it goes off, on quit and on a crash, starts it again when it stops, and keeps the setting (SD-11, SD-12, SD-07).
- No deck on the test machine: the device side of SD-01, SD-06 and SD-14 (the pictures on a real deck, key presses from it) is not tried on hardware.

**Verification of the lane's look (2026-12-21, Fedora 45, #65):**
- `cargo test -p rinkdj-deck`: the colour and icon checks (`face::tests`), the keys' look from the lane or picked by its name, the sound-effect pads from `PAD ON` and the keys following a `LANE` change (`keys::tests`), every RCP icon having a picture inside its box, lane colours drawn as they are in every skin with ink that reads on them, and path icons drawn clipped with markup kept out (`render::tests`, rendered to an image buffer); `tests/rcp.rs` sets `COLOR`, `ICON`, `PAD ON` and then `NONE` on another screen of a real RCP hub and sees the keys follow (SD-17 to SD-19).
- Not tried on a real Stream Deck XL.

**#23 (2026-12-21):** the engine, its deck and the Robot suite `08_deck.robot` are gone; the "Verification (2026-12-19)" lines above refer to the removed engine. The helper's checks are the ones listed since #21 (`cargo test -p rinkdj-deck`, `tst_deckhelper`, `11_deck_helper.robot`).
