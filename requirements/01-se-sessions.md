# Sessions (SE)

A session is everything a team's games need: the team names, the slots with their tracks and the queue, and the state of the game.
A DJ who plays for several teams (an A-team, juniors, another club) keeps one session for each.

These rows describe the old engine's sessions. #23 retired the engine; the OVCP server's sessions and saved state are RP-32 to RP-38 and RP-87 (requirements/06-rp-ovcp-protocol.md), and the desktop app's DC-40, DC-46 and DC-47. Only SE-16 still applies here.

| ID | Requirement | Pri | Ver | Status |
|---|---|---|---|---|
| SE-01 | The user shall be able to save the current setup and game as a named session. Replaced by RP-36 and DC-40. | M | T | Retired |
| SE-02 | A session shall hold the team names, every slot with its tracks, start points, play lengths and play order, the queue, and the state of the game: played marks, the next track of each slot, score, period and clock. Replaced by RP-36 and RP-86. | M | T | Retired |
| SE-03 | The user shall be able to save the current session again under its own name (Save) or under a new name (Save as). Replaced by RP-36 and DC-40. | M | T | Retired |
| SE-04 | The user shall be able to load a saved session and continue exactly where it was saved. Replaced by RP-36 and RP-37. | M | T | Retired |
| SE-05 | The user shall be able to load a saved session as a new game: the same setup, with the played marks cleared, the score 0–0, period 1 and the clock at 20:00. Replaced by RP-38 and DC-40. | M | T | Retired |
| SE-06 | Loading a session shall stop what plays. While music plays, the controller shall ask for a second click before it loads. Replaced by RP-38 and DC-40. | S | D | Retired |
| SE-07 | The user shall be able to delete a saved session, after a second click to confirm. Replaced by RP-36 and DC-40. | S | D | Retired |
| SE-08 | The list of saved sessions shall show each session's name, its teams, when it was saved and how many tracks it holds, newest first. Replaced by RP-87 and DC-47. | S | I | Retired |
| SE-09 | Every controller shall show the name of the current session and whether it has changes that are not saved. Replaced by RP-37 and DC-37. | S | I | Retired |
| SE-10 | The engine shall save the current game after every change, whether or not it is saved as a session, and a restart shall go on from there, with nothing playing until the user presses Play (SE-17). Replaced by RP-32 and RP-33. | M | T | Retired |
| SE-11 | The user shall be able to set the name and the short form (at most 4 characters) of the home and the away team. The scoreboard and the goal buttons shall show them. Replaced by RP-86 and DC-46. | M | T | Retired |
| SE-12 | A session or team change made from one controller shall show on every connected controller. Replaced by RP-24 and DC-14. | M | D | Retired |
| SE-13 | A session name shall be 1 to 60 characters. Saving under the name of another saved session shall ask before it overwrites that session. Replaced by RP-36 and DC-40. | S | T | Retired |
| SE-14 | Each session shall be stored as one JSON file in `~/.local/share/ovdj/sessions`, so that sessions can be backed up and copied between machines. Replaced by RP-36. | S | I | Retired |
| SE-15 | A session saved by an earlier version of the engine shall still load; what was added later gets its default. Replaced by RP-34. | S | A | Retired |
| SE-16 | Text that people type on any screen, such as session and team names, shall be shown as text and never read as markup. | M | T | Implemented |
| SE-17 | After a restart or a crash of the engine, and when a session is loaded to continue, nothing shall play by itself: the track that was playing shall wait, paused at where it was, until the user presses Play. While a track plays, the engine shall save where it is at least every 5 seconds. Replaced by RP-33. | M | T | Retired |

Verification so far:
- The engine's tests in `engine/src/sessions.rs` and `engine/src/game.rs` cover SE-01, SE-02, SE-11, SE-13 and SE-15.
- SE-17: the engine's tests in `engine/src/game.rs` and `engine/src/server.rs`, and the Robot test tagged SE-17 (it kills the engine and starts it again).
- The rest was demonstrated on a Fedora 45 machine on 2026-12-19 with two browser controllers: SE-03 to SE-10, SE-12, SE-14 and SE-16 (an away team named `<img src=x onerror=…>` showed as text).
- Those browser checks were one-off scripts and are not in the repository, so the rows stay Implemented rather than Verified.
- 2026-12-21 (#23): the engine and its tests are gone; the lines above refer to the removed engine. SE-16 is now checked by the Robot test "Team Names Are Shown As Text" in `clients/qt/tests/robot/suites/15_ovcp_desktop.robot`, against a real `ovdj-engine`.
