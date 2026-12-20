# Sessions (SE)

A session is everything a team's games need: the team names, the slots with their tracks and the queue, and the state of the game.
A DJ who plays for several teams (an A-team, juniors, another club) keeps one session for each.

| ID | Requirement | Pri | Ver | Status |
|---|---|---|---|---|
| SE-01 | The user shall be able to save the current setup and game as a named session. | M | T | Implemented |
| SE-02 | A session shall hold the team names, every slot with its tracks, start points, play lengths and play order, the queue, and the state of the game: played marks, the next track of each slot, score, period and clock. | M | T | Implemented |
| SE-03 | The user shall be able to save the current session again under its own name (Save) or under a new name (Save as). | M | T | Implemented |
| SE-04 | The user shall be able to load a saved session and continue exactly where it was saved. | M | T | Implemented |
| SE-05 | The user shall be able to load a saved session as a new game: the same setup, with the played marks cleared, the score 0–0, period 1 and the clock at 20:00. | M | T | Implemented |
| SE-06 | Loading a session shall stop what plays. While music plays, the controller shall ask for a second click before it loads. | S | D | Implemented |
| SE-07 | The user shall be able to delete a saved session, after a second click to confirm. | S | D | Implemented |
| SE-08 | The list of saved sessions shall show each session's name, its teams, when it was saved and how many tracks it holds, newest first. | S | I | Implemented |
| SE-09 | Every controller shall show the name of the current session and whether it has changes that are not saved. | S | I | Implemented |
| SE-10 | The engine shall save the current game after every change, whether or not it is saved as a session, and a restart shall go on from there, with nothing playing until the user presses Play (SE-17). | M | T | Implemented |
| SE-11 | The user shall be able to set the name and the short form (at most 4 characters) of the home and the away team. The scoreboard and the goal buttons shall show them. | M | T | Implemented |
| SE-12 | A session or team change made from one controller shall show on every connected controller. | M | D | Implemented |
| SE-13 | A session name shall be 1 to 60 characters. Saving under the name of another saved session shall ask before it overwrites that session. | S | T | Implemented |
| SE-14 | Each session shall be stored as one JSON file in `~/.local/share/rinkdj/sessions`, so that sessions can be backed up and copied between machines. | S | I | Implemented |
| SE-15 | A session saved by an earlier version of the engine shall still load; what was added later gets its default. | S | A | Implemented |
| SE-16 | Text that people type, such as session and team names, shall be shown as text and never read as markup. | M | T | Implemented |
| SE-17 | After a restart or a crash of the engine, and when a session is loaded to continue, nothing shall play by itself: the track that was playing shall wait, paused at where it was, until the user presses Play. While a track plays, the engine shall save where it is at least every 5 seconds. | M | T | Implemented |

Verification so far:
- The engine's tests in `engine/src/sessions.rs` and `engine/src/game.rs` cover SE-01, SE-02, SE-11, SE-13 and SE-15.
- SE-17: the engine's tests in `engine/src/game.rs` and `engine/src/server.rs`, and the Robot test tagged SE-17 (it kills the engine and starts it again).
- The rest was demonstrated on a Fedora 45 machine on 2026-12-19 with two browser controllers: SE-03 to SE-10, SE-12, SE-14 and SE-16 (an away team named `<img src=x onerror=…>` showed as text).
- Those browser checks were one-off scripts and are not in the repository, so the rows stay Implemented rather than Verified.
