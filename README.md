<p align="center"><img src="assets/rinkdj.svg" alt="RinkDJ" width="128"></p>

# RinkDJ

Music for hockey games: goal songs, break music, penalties and intermissions on big buttons, controlled at the same time from a
computer, a phone and a Stream Deck.

- `engine/`: the engine, in Rust. It owns the game, plays the audio and serves every controller over a WebSocket ([docs/protocol.md](docs/protocol.md)).
- `clients/web/`: the web client, which the engine serves at `http://ENGINE:7878/`. On a phone it is the phone remote.
- `clients/qt/`: the desktop client (Qt 6, C++ and QML), with its unit and Robot tests. See [clients/qt/README.md](clients/qt/README.md).
- `requirements/`: what RinkDJ must do, one file per area, with the tests that check each requirement.
- `design/`: the UX reference images and the clickable prototype.
- Spotify: the engine plays Spotify tracks through its own mix, using Spotify’s web player in a browser it starts without a window. It needs Spotify Premium, Firefox and your own Spotify app: create one at developer.spotify.com with the redirect URI `http://127.0.0.1:8898/login`, then start the engine once with `--spotify-client-id <Client ID>`. See [requirements/03-sp-spotify.md](requirements/03-sp-spotify.md).
- Stream Deck: the engine drives a Stream Deck XL; the clients have a Deck view with the same keys. `rinkdj-deck` ([deck/](deck/README.md)) drives one over RCP instead, started by the desktop app or on its own, next to Bitfocus Companion. See [requirements/04-sd-stream-deck.md](requirements/04-sd-stream-deck.md).

## Design

The reference for the next look of RinkDJ ([design/reference/](design/reference/)):

| In-game | Planning |
|---|---|
| ![In-game: the slot pads, the match log and announcing](design/reference/in-game.png) | ![Planning: each slot as a lane of played, cued and up-next tracks](design/reference/planning.png) |
| ![In-game while announcing: the music is lowered to 20 %](design/reference/in-game-announcing.png) | ![Planning with the track inspector](design/reference/planning-inspector.png) |

## Run it (Fedora 45)

    sudo dnf install alsa-lib-devel          # for audio; without it build with --no-default-features (simulated playback)
    cargo build --release
    ./target/release/rinkdj-engine --demo    # the demo library; then open http://localhost:7878/

`--demo` generates audio for the demo's local tracks into `~/.local/share/rinkdj/demo`. Its Spotify and stream tracks are simulated until those backends exist.
The game is saved in `~/.local/share/rinkdj/game.json` after every change, and a restart goes on from there.

## Run it as a service

The RPM installs the engine as a user service (`packaging/rinkdj-engine.service`):

    systemctl --user enable --now rinkdj-engine
    loginctl enable-linger                   # keep it running after you log out, and start it at boot

Without linger, systemd stops the engine, and the music, when the user logs out. Spotify also needs Firefox,
`pulseaudio-utils` and PipeWire with `pipewire-pulseaudio`; the RPM recommends them.

Spotify runs on Linux only so far. On Windows the tap would need WASAPI process loopback and the player Edge or
Chrome (`spotify/src/tap.rs`, `spotify/src/browser.rs`).

## The RCP server and its web screen

`rinkdj-rcp` is the engine's successor: the RinkDJ Control Protocol server ([rcp/README.md](rcp/README.md)), which
also serves the new web screen (`clients/rcp-web`). From a checkout:

    cargo run --release -p rinkdj-rcp --features server,sound,media,ovr,spotify -- \
        --sound --media ~/Music --web clients/rcp-web --ovr     # then open http://localhost:5271/

The RPM installs it as `/usr/bin/rinkdj-rcp`, the web screen in `/usr/share/rinkdj/rcp-web` and the user service
`rinkdj-rcp` (`packaging/rinkdj-rcp.service`), which it does not enable. The server plays through the user's
PipeWire session, so it is a user service, not a system one, and needs linger to run without a login:

    systemctl --user enable --now rinkdj-rcp # stops rinkdj-engine: they share the sound output and the data folder
    loginctl enable-linger                   # keep it running after you log out, and start it at boot
    journalctl --user -u rinkdj-rcp          # its log: the media folder, pairing PINs for other computers

Then open http://localhost:5271/. Its venue (`packaging/rinkdj-rcp-start`): with `~/.config/rinkdj/default.toml`
(copy and edit `/usr/share/rinkdj/default.toml`) everything comes from that file, such as the channels, the media
folder and `address = "0.0.0.0"` for screens on other computers; without it the shipped one (channels 1 and 2), the
media folder `~/Music`, only this computer can connect (ports 5270 and 5271), and the OVR connection is on at the
first start; after that it stays as Setup › OVR connection left it (saved in the state). Nothing is built in: the lanes come from a game type a screen loads, and are kept in the saved state. A one-off option:
`systemctl --user edit rinkdj-rcp`, then `ExecStart=` and `ExecStart=/usr/libexec/rinkdj/rinkdj-rcp-start --game ID`.

## Licence

RinkDJ is free software under the GNU General Public License, version 3 ([LICENSE](LICENSE)).
