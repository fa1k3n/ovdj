<p align="center"><img src="assets/rinkdj.svg" alt="RinkDJ" width="128"></p>

# RinkDJ

Music for hockey games: goal songs, break music, penalties and intermissions on big buttons, controlled at the same time from a
computer, a phone and a Stream Deck.

- `rcp/`: the RinkDJ server, `rinkdj-rcp`, in Rust. It plays the music and speaks the RinkDJ Control Protocol (RCP) to every screen over TCP and WebSocket ([rcp/README.md](rcp/README.md)).
- `clients/rcp-web/`: the web screen, which the server serves at `http://SERVER:5271/`. On a phone or a tablet it is the remote.
- `clients/qt/`: the desktop app (Qt 6, C++ and QML), an RCP screen of the server (by default at `127.0.0.1:5270`), with its unit and Robot tests. See [clients/qt/README.md](clients/qt/README.md).
- `deck/`: `rinkdj-deck`, the Stream Deck XL helper, an RCP client started by the desktop app or on its own, next to Bitfocus Companion. See [deck/README.md](deck/README.md) and [requirements/04-sd-stream-deck.md](requirements/04-sd-stream-deck.md).
- `spotify/` and `store/`: crates of the server: Spotify through its web player, and files kept whole on disk.
- `requirements/`: what RinkDJ must do, one file per area, with the tests that check each requirement.
- `design/`: the UX reference images and the clickable prototype.
- Spotify: the server plays Spotify tracks through its own mix, using Spotify’s web player in a browser it starts without a window. It needs Spotify Premium, Firefox and your own Spotify app: create one at developer.spotify.com with the redirect URI `http://127.0.0.1:8898/login`, then start `rinkdj-rcp` once with `--spotify-client-id <Client ID>`. See [requirements/03-sp-spotify.md](requirements/03-sp-spotify.md).

The old engine (`rinkdj-engine`), its JSON WebSocket protocol and its web client were removed in #23; everything talks RCP.

## Design

The reference for the next look of RinkDJ ([design/reference/](design/reference/)):

| In-game | Planning |
|---|---|
| ![In-game: the slot pads, the match log and announcing](design/reference/in-game.png) | ![Planning: each slot as a lane of played, cued and up-next tracks](design/reference/planning.png) |
| ![In-game while announcing: the music is lowered to 20 %](design/reference/in-game-announcing.png) | ![Planning with the track inspector](design/reference/planning-inspector.png) |

## Run it (Fedora 45)

From a checkout, the server with its web screen:

    sudo dnf install alsa-lib-devel
    cargo run --release -p rinkdj-rcp --features server,sound,media,ovr,spotify -- \
        --sound --media ~/Music --web clients/rcp-web --ovr     # then open http://localhost:5271/

and the desktop app (see [clients/qt/README.md](clients/qt/README.md)), which connects to `127.0.0.1:5270`; another
server with `--rcp HOST[:PORT]` or in Settings › Server.

## Run it as a service

The RPM installs `/usr/bin/rinkdj-rcp`, `rinkdj-desktop` and `rinkdj-deck`, the web screen in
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
services `rinkdj-dev-rcp` (the server and its web screen) and `rinkdj-dev-desktop` (the desktop app). The old
`rinkdj-dev-engine` service is stopped and removed by `laptop-install.sh`.

## Licence

RinkDJ is free software under the GNU General Public License, version 3 ([LICENSE](LICENSE)).
