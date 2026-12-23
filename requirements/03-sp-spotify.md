# SP: Spotify

The OVCP server (`ovdj-engine`, built with the feature `spotify`) plays Spotify tracks through its own mix, as it plays local files: the same sound output, fades, volume, start and end points. It runs Spotify’s own web player (the Web Playback SDK) in a browser it starts itself, without a window, and takes that browser’s sound into its mix, much as CasparCG’s HTML producer runs a browser as a source. Spotify Premium and the owner’s own Spotify app (a free developer app) are needed. The code is the `spotify/` crate; RP-51 to RP-55, RP-78, RP-79, RP-81 and RP-82 are the server's side in OVCP terms.

Until #23 the old engine did this; its librespot fallback (`--spotify-player librespot`) went with it. The verification notes below that name the engine refer to the removed engine.

| ID | Requirement | Pri | Ver | Status |
|----|-------------|-----|-----|--------|
| SP-01 | The OVCP server plays Spotify tracks through its own sound output, in lanes like local files, from the song's start point to its end point (RP-51). | M | T | Implemented |
| SP-02 | Fades, pause, duck, volume and a lane covering another and resuming work the same for Spotify tracks as for local files (RP-51, RP-53). | M | T | Implemented |
| SP-03 | The user logs in to Spotify once, from any screen. The server opens Spotify's own sign-in page. When the browser is on another computer than the server, the user pastes the address the browser ends up at into the screen; the desktop app also catches it on 127.0.0.1:8898 (DC-41). | M | D | Implemented |
| SP-04 | The server remembers the login across restarts until the user logs out, and keeps it only in its data folder, readable by the server's user alone. It never puts a password or token in a log, an OVCP message or git. | M | I | Implemented |
| SP-05 | Every screen shows whether Spotify is logged in, and as whom, or why not (`STREAMING SPOTIFY`, RP-52). | M | T | Implemented |
| SP-06 | A Spotify track is added to a lane by pasting its link (`https://open.spotify.com/track/…` or `spotify:track:…`, `STREAMING LINK`). The server fetches its title, artist and length from Spotify. | M | T | Implemented |
| SP-07 | Every track of a Spotify playlist or album is added to a lane by pasting its link. | S | T | Implemented |
| SP-08 | When a Spotify track cannot play (not logged in, no network, not available), it ends `FAILED` on every screen as a file does (RP-55), and an AUTO lane goes on to the next song (RP-60). | M | T | Implemented |
| SP-09 | A Spotify track starts playing within 2 seconds of the button press on the arena's network. The next track of the slot is fetched in advance. | S | D | Draft |
| SP-10 | The tests run without a Spotify account, against a simulated Spotify. | M | I | Implemented |
| SP-11 | Spotify tracks play through Spotify’s web player in a browser that the server starts, stops and restarts by itself, with no window. The browser’s sound reaches the speakers only through the server’s mix. When the page loads twice and one copy leaves, the other keeps the player; a browser whose page stays away for 30 s is started again; the log says when the player comes and goes. | M | D | Implemented |
| SP-12 | The server logs in with the owner’s own Spotify app, given once with `--spotify-client-id` and kept in the data folder. Without it, the login explains how to create one. | M | T | Implemented |
| SP-13 | A Spotify track's album art is shown as its cover (#82): the server takes it from the Web API when the track is looked up (an album's from the album), keeps it with the tracks it learned, and looks it up for tracks kept without one (RP-88). Art from the tags of music-folder files is not done (follow-up). | S | T | Implemented |
| SP-14 | Before Spotify is turned on, Setup says what Spotify's rules allow: private, non-commercial listening, no mixing with other sound, no analysis, and that Spotify can shut it off; the button to log in says it is understood. Logged in, a line of it stays. It links to Spotify's own rules. The README says the same. | M | T | Implemented |
| SP-15 | Spotify's sound is never measured (its rules, #109): the server leaves a Spotify voice out of the loudness and peaks it sends (RP-107), and In-game hides the level meter while a Spotify song plays (DC-65). | M | T | Implemented | `spectrum.rs` (`a_tone_is_as_loud_as_bs_1770_says_and_spotify_is_not_measured`), `16_ovcp_spotify.robot` |
| SP-16 | On a computer whose browser cannot play Spotify (Linux on ARM, such as a Raspberry Pi: Firefox has no Widevine there, #146; and Windows, where its sound cannot be caught yet, #144), Spotify is off and Setup says why; the music folder plays as usual. | M | T | Implemented | `service.rs` (`a_computer_without_widevine_says_why_it_plays_no_spotify`) |
| SP-17 | Spotify's sound is never sent over the network (its rules, #90): a desk that listens elsewhere, to the headphones or to a channel of the arena, gets silence for it, and with no output of the server's own a Spotify song is refused there. | M | T | Implemented | `speakers.rs` (`the_desks_are_an_output_of_the_headphones_while_one_listens`, `the_desks_can_hear_a_channel_of_the_arena`) |

**Verification (2026-12-20, Fedora 44 laptop):** with a real Spotify Premium account through the web player: the login, the player starting without a window, a track starting in 150–550 ms, fade, pause and resume through the engine’s mix (SP-01, SP-02, SP-04, SP-11, SP-12). Engine unit tests: `spotify/webapi.rs`, `spotify/browser.rs` and `spotify/tap.rs`. Only Linux (PipeWire) is built so far; see `spotify/tap.rs` for Windows and macOS.

**Verification (2026-12-19, Fedora 45):**
- Engine unit tests (`spotify.rs`, `game.rs`): links, the login check, the sample buffer and failed tracks, against the simulation.
- Robot suite `09_spotify.robot`: 8 tests against `--spotify-sim`.
- Not yet tried with a real Spotify Premium account: SP-01, SP-02, SP-04 and the real lookup in SP-06 and SP-07.
- SP-09 is not done: the next track is not fetched in advance.

**Verification (2026-12-21, #23):** the engine and its Robot suite `09_spotify.robot` are gone. The desktop app's side is ported to `16_ovcp_spotify.robot`, against `ovdj-engine --spotify-sim`: not logged in (SP-05, SP-10), logging in by pasting the address and by the browser coming back on this computer (SP-03, SP-05), logging out (SP-04, SP-05), a track link and an album link added to a pad, and a link that is not Spotify refused (SP-06, SP-07). SP-08 is checked in the server's tests: `14-spotify.ovcp`, `core::a_spotify_failure_ends_the_lanes_playing_it`, `sound::a_spotify_track_that_cannot_play_is_reported` (RP-55) and `20-loop-failures.ovcp`, `failures.rs` (RP-60). The tests of the `spotify/` crate (`webapi.rs`, `browser.rs`, `tap.rs`) stay.
