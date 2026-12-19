# RinkDJ

Music for hockey games: goal songs, pause music, penalties and intermissions on big buttons, controlled at the same time from a
computer, a phone and a Stream Deck.

- `engine/`: the engine, in Rust. It owns the game, plays the audio and serves every controller over a WebSocket ([docs/protocol.md](docs/protocol.md)).
- `clients/web/`: the web client, which the engine serves at `http://ENGINE:7878/`. On a phone it is the phone remote.
- `clients/qt/`: the desktop client (Qt 6, C++ and QML), with its unit and Robot tests. See [clients/qt/README.md](clients/qt/README.md).
- `requirements/`: what RinkDJ must do, one file per area, with the tests that check each requirement.
- `design/`: the UX reference images and the clickable prototype.
- Next: the Qt/QML frontend, Spotify Connect and the Stream Deck.

## Run it (Fedora 45)

    sudo dnf install alsa-lib-devel          # for audio; without it build with --no-default-features (simulated playback)
    cargo build --release
    ./target/release/rinkdj-engine --demo    # the demo library; then open http://localhost:7878/

`--demo` generates audio for the demo's local tracks into `~/.local/share/rinkdj/demo`. Its Spotify and stream tracks are simulated until those backends exist.
The game is saved in `~/.local/share/rinkdj/game.json` after every change, and a restart goes on from there.
To run the engine as a user service, see `packaging/rinkdj-engine.service`.

## Licence

RinkDJ is free software under the GNU General Public License, version 3 ([LICENSE](LICENSE)).
