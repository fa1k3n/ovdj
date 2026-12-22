<p align="center"><img src="assets/rinkdj.svg" alt="RinkDJ" width="128"></p>

# RinkDJ

Music for hockey games: goal songs, break music, penalties and intermissions on big buttons, controlled at the same time from a
computer, a phone and a Stream Deck.

![In-game: the pads with their covers, the song that plays as a landscape of its sound, Announce and the score](assets/in-game.png)

- **One press per moment of the game.** Each pad has its own queue. A goal song covers the break music, which comes back where it was.
- **Mixes.** Parts of songs follow each other with a clean cut, a crossfade or a pause, and fade out at the end.
- **Announce** lowers the music while you hold it.
- **Music from your own folder and from Spotify,** through the same mix.
- **The game sheet:** goals, penalties and line-ups from the league's game service (OVR), with the score and the clock.

![In-game with the game sheet open: the events of the game, the score and a power play](assets/in-game-game-sheet.png)

![The set list: each pad is a lane, and each frame is what one press plays, a song or a mix](assets/planning.png)

In the Set list each pad is a lane of what its presses play. Songs and whole mixes are dragged into place, and stay in that order when a lane is shuffled.

![The set list by the second: the songs of a mix with their waveforms, a cut, a crossfade and a fade-out](assets/planning-timeline.png)

Its timeline shows the lanes by the second. Drop a crossfade or a delay between two songs to make them a mix, cut a song in two
with the scissors, drag where songs start and end, delete what you select, and press Space to hear it.

![Media: the music library, a song's own in and out points on its waveform, and the lanes to add it to](assets/media.png)

In Media you find a song of the music folder or a Spotify link, listen to it and set where it begins and ends. Those
in and out points belong to the song: it has them in every lane it is added to, and there each place can still be cut
shorter on its own.

## How it fits together

![Screens talk RCP to one server, which plays the music folder and Spotify to the arena](assets/architecture.svg)

One server plays the music and knows the game. The screens only show it and send commands, so a computer, a phone and a
Stream Deck can be used at the same time. They all speak the RinkDJ Control Protocol (RCP), a text protocol in the
manner of CasparCG's: over TCP, or in a WebSocket for the web screen, as a browser cannot open a TCP connection.
The commands are the same in both. See [rcp/README.md](rcp/README.md).

| Folder | What it is |
|---|---|
| `rcp/` | The server, `rinkdj-rcp`, in Rust ([rcp/README.md](rcp/README.md)) |
| `spotify/`, `store/` | Parts of the server: Spotify through its web player, and files kept whole on disk |
| `clients/qt/` | The desktop app, in Qt 6 (C++ and QML), which also drives a Stream Deck: the XL, the 15-key one, the Neo, the Mini or the Pedal ([clients/qt/README.md](clients/qt/README.md)) |
| `clients/rcp-web/` | The web screen, which the server serves at `http://SERVER:5271/`. On a phone it is the remote |
| `requirements/` | What RinkDJ must do, one file per area, with the tests that check it |
| `design/` | The pictures each screen was built from |
| `packaging/` | The RPMs, the services and the scripts for a development laptop |

Without the desktop app, Bitfocus Companion can drive the server from a Stream Deck
([rcp/README.md](rcp/README.md#bitfocus-companion-sd-16)).

## Run it (Fedora 45)

From a checkout, the server with its web screen:

    sudo dnf install alsa-lib-devel
    cargo run --release -p rinkdj-rcp --features server,sound,media,ovr,spotify -- \
        --sound --media ~/Music --web clients/rcp-web --ovr     # then open http://localhost:5271/

and the desktop app (see [clients/qt/README.md](clients/qt/README.md)), which connects to `127.0.0.1:5270`; another
server with `--rcp HOST[:PORT]` or in Setup › Server.

## Spotify

**For private listening, not for games.** By [Spotify's rules](https://developer.spotify.com/policy):

- it is for personal, non-commercial use, and not licensed for playing in public, such as in an arena;
- an app must not mix or overlap its songs with other sound, which RinkDJ's crossfades and sound effects do;
- an app must not analyse its songs, which RinkDJ's picture of the sound may count as.

Spotify can shut off an app or an account that breaks them. Use your own files at games, with the licences your arena
needs for them. RinkDJ is not made or approved by Spotify.

It needs Spotify Premium, Firefox and your own Spotify app: create one at developer.spotify.com with the redirect URI
`http://127.0.0.1:8898/login`, start `rinkdj-rcp` once with `--spotify-client-id <Client ID>`, then log in under Setup ›
Spotify. The server runs Spotify's web player in a browser without a window and takes its sound into the mix. See
[requirements/03-sp-spotify.md](requirements/03-sp-spotify.md).

## Run it as a service

The RPM installs `/usr/bin/rinkdj-rcp` and `rinkdj-desktop`, the web screen in
`/usr/share/rinkdj/rcp-web` and the user service `rinkdj-rcp` (`packaging/rinkdj-rcp.service`), which it does not
enable. The server plays through the user's PipeWire session, so it is a user service, not a system one, and needs
linger to run without a login:

    systemctl --user enable --now rinkdj-rcp
    loginctl enable-linger                   # keep it running after you log out, and start it at boot
    journalctl --user -u rinkdj-rcp          # its log: the media folder, pairing PINs for other computers

Without linger, systemd stops the server, and the music, when the user logs out. Spotify also needs Firefox,
`pulseaudio-utils` and PipeWire with `pipewire-pulseaudio`; the RPM recommends them. Spotify runs on Linux only so
far. On Windows the tap would need WASAPI process loopback and the player Edge or Chrome (`spotify/src/tap.rs`,
`spotify/src/browser.rs`).

Then open http://localhost:5271/. Its venue (`packaging/rinkdj-rcp-start`): with `~/.config/rinkdj/default.toml`
(copy and edit `/usr/share/rinkdj/default.toml`) everything comes from that file, such as the channels, the media
folder and `address = "0.0.0.0"` for screens on other computers; without it the shipped one (channels 1 and 2), the
media folder `~/Music`, only this computer can connect (ports 5270 and 5271), and the OVR connection is on at the
first start; after that it stays as Setup › OVR connection left it (saved in the state). Nothing is built in: the lanes come from a game type a screen loads, and are kept in the saved state. A one-off option:
`systemctl --user edit rinkdj-rcp`, then `ExecStart=` and `ExecStart=/usr/libexec/rinkdj/rinkdj-rcp-start --game ID`.

## On the laptop (development)

`packaging/laptop-deploy.sh` builds this checkout for the laptop's Fedora, copies it there and starts the user
services `rinkdj-dev-rcp` (the server and its web screen) and `rinkdj-dev-desktop` (the desktop app).

## Licence

RinkDJ is free software under the GNU General Public License, version 3 ([LICENSE](LICENSE)).
