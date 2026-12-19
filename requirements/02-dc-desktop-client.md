# DC: Desktop client

The Qt desktop client (`clients/qt`) is one controller of the engine, like the web client and the phone. Everything about the game lives in the engine; the desktop client shows it and sends commands.
How each requirement is checked: the unit tests in `clients/qt/tests` and the Robot tests in `clients/qt/tests/robot`, tagged with the requirement's ID.

| ID | Requirement | Pri | Ver | Status |
|----|-------------|-----|-----|--------|
| DC-01 | The desktop client runs on Fedora 45 with Qt 6, and uses nothing that keeps it from building for Windows and macOS. | M | T | Draft |
| DC-02 | The client connects to the engine at an address the user can change (default `ws://127.0.0.1:7878/ws`), shows whether it is connected, and reconnects by itself when the engine comes back. | M | T | Implemented |
| DC-03 | The In-game view has a pad for each slot and a Fade out pad. A pad shows the slot's name, what plays or comes next, and how many of its tracks have played. Pressing a pad plays the slot. | M | T | Implemented |
| DC-04 | Now playing shows the title, the artist, the slot it came from and the position, with Pause or Play, Next and Fade out. | M | T | Implemented |
| DC-05 | The scoreboard shows the teams' short forms, the score, the period and the clock. Clicking a score adds a goal, right-clicking takes one away, clicking the clock starts or stops it and clicking the period goes to the next one. | M | T | Implemented |
| DC-06 | F1 to F8 play the slots in order, Space pauses or plays, and Esc fades out. They do nothing while the user types in a text field. | M | T | Implemented |
| DC-07 | The Planning view shows every slot's tracks as played, playing, next or waiting. Clicking a track makes it next, or un-grays a played one. It shows the queue, where clicking a track plays it, and offers Reshuffle and New game. New game asks for a second click. | M | T | Implemented |
| DC-08 | The Tracks view shows a slot's tracks with their start points. The start of the selected track can be moved by half a second, and the track can be previewed from its start. | S | T | Implemented |
| DC-09 | The Sessions view saves, saves as, loads, loads as a new game and deletes sessions, and sets the teams, as in requirements/01-se-sessions.md. | M | T | Implemented |
| DC-10 | The skins LCARS, Solarized Dark and Solarized Light can be chosen, and the client remembers the choice on that computer. In every skin, text keeps a contrast of at least 4.5:1 against its background. | M | T | Implemented |
| DC-11 | Cover art can be switched off, and the client remembers that on that computer. | S | T | Implemented |
| DC-12 | The pads of the goal, pause, penalty, power play and intermission slots show the slot photos, toned to the slot's colour, with their credits in the Settings view. | C | I | Implemented |
| DC-13 | Text from the engine, such as titles and names, is shown as text, never as markup (SE-16). | M | T | Implemented |
| DC-14 | A change made on another controller shows in the client within a second. | M | T | Implemented |
| DC-15 | The client can be driven by tests only when started with `--automation PORT`, and then only from the same computer (127.0.0.1). | M | T | Implemented |

Verification so far (2026-12-19, Fedora 45, Qt 6.12):
- `ctest` in `clients/qt/build` passes. That is 6 unit test suites and 36 Robot tests, tagged with the IDs DC-02 to DC-15 and SE-01, SE-03 to SE-07, SE-09, SE-11 to SE-13 and SE-16.
- DC-01 stays Draft: the client has only been built on Fedora so far.
- DC-12 is checked by inspection: the screenshots in the Robot results.
