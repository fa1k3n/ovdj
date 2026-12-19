# SP: Spotify

The engine plays Spotify tracks itself, as it plays local files. It uses librespot, an open-source Spotify client, so the music comes out of the same sound output with the same fades, volume, start points and play lengths. Spotify Premium is needed.

| ID | Requirement | Pri | Ver | Status |
|----|-------------|-----|-----|--------|
| SP-01 | The engine plays Spotify tracks through its own sound output, starting at the track's start point and stopping at its play length, like a local file. | M | T | Implemented |
| SP-02 | Fade out, pause, volume and a goal's interruption and resume work the same for Spotify tracks as for local files. | M | T | Implemented |
| SP-03 | The user logs in to Spotify once, from any controller. The engine opens Spotify's own sign-in page. When the browser is on another computer than the engine, the user pastes the address the browser ends up at into the controller. | M | D | Implemented |
| SP-04 | The engine remembers the login across restarts until the user logs out, and keeps it only in its data folder, readable by the engine's user alone. It never puts a password or token in a log, a controller message or git. | M | I | Implemented |
| SP-05 | Every controller shows whether Spotify is logged in, and as whom, or why not. | M | T | Implemented |
| SP-06 | A Spotify track is added to a slot or the queue by pasting its link (`https://open.spotify.com/track/…` or `spotify:track:…`). The engine fetches its title, artist and length from Spotify. | M | T | Implemented |
| SP-07 | Every track of a Spotify playlist or album is added to a slot by pasting its link. | S | T | Implemented |
| SP-08 | When a Spotify track cannot play (not logged in, no network, not available), the engine tells every controller, marks nothing as played and goes on as when the track ends. | M | T | Implemented |
| SP-09 | A Spotify track starts playing within 2 seconds of the button press on the arena's network. The next track of the slot is fetched in advance. | S | D | Draft |
| SP-10 | The tests run without a Spotify account, against a simulated Spotify. | M | I | Implemented |

**Verification (2026-12-19, Fedora 45):**
- Engine unit tests (`spotify.rs`, `game.rs`): links, the login check, the sample buffer and failed tracks, against the simulation.
- Robot suite `09_spotify.robot`: 8 tests against `--spotify-sim`.
- Not yet tried with a real Spotify Premium account: SP-01, SP-02, SP-04 and the real lookup in SP-06 and SP-07.
- SP-09 is not done: the next track is not fetched in advance.
