# RinkDJ desktop client (Qt)

The Qt 6 desktop app of RinkDJ, a screen of the RCP server `rinkdj-rcp` ([rcp/README.md](../../rcp/README.md)): In-game, Planning, Tracks, Sessions and Settings, in the skins LCARS, Solarized Dark and Solarized Light. It talks only RCP; the old engine and its mode (`--engine`, `--rcp off`) were removed in #23. Requirements: [requirements/02-dc-desktop-client.md](../../requirements/02-dc-desktop-client.md).

## Build and run (Fedora)

```sh
sudo dnf install cmake ninja-build gcc-c++ qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtwebsockets-devel
cmake -S clients/qt -B clients/qt/build -G Ninja
cmake --build clients/qt/build
clients/qt/build/rinkdj-desktop                       # the RCP server at 127.0.0.1:5270, or as set in Settings › Server
clients/qt/build/rinkdj-desktop --rcp nuc.local:5270  # another RCP server, for this run only
```

Settings (skin, cover art, the server's address, the Stream Deck switch) are kept in `~/.config/rinkdj/desktop.ini`. The RCP server's address is the key `rcp` there (default `127.0.0.1:5270`; an old `rcp=off` from the engine's days means the default), set in Settings › Server, and `rcp-name` the name the client says HELLO with (default `desktop-<hostname>`).

### The Stream Deck helper

With the Stream Deck switch on (Settings; key `deck`, off by default), the client starts `rinkdj-deck --rcp <its RCP address>` ([deck/README.md](../../deck/README.md)), starts it again if it stops, and stops it when the switch goes off or the client quits. The helper's stdin stays open to the client, so it stops when the client goes, even after a crash. Settings shows whether it is connected and whether a deck is plugged in, and sets the deck's skin and brightness in the helper's own file, `~/.config/rinkdj/deck.json`. The program is `$RINKDJ_DECK`, else `rinkdj-deck` beside `rinkdj-desktop`, else on the PATH.

### In-game (#14) and the other views (#23)

In-game is the RCP screen in the reference look of the approved mockups (`design/ux/14-*.png`), with the behaviour of the web screen (`clients/rcp-web`, requirements/05-rw-rcp-web.md). It has the score bar, now playing, the slot pads and sound-effect pads, Announce, Stop music, Stop now, and the Game sheet dock with events and line-ups from OVR. Requirements DC-21 to DC-36. Planning, Tracks, Sessions and Settings (`RcpViews`, `src/rcpviews.*`, and `Rcp*View.qml`) keep the app's own look and talk RCP too (DC-37 to DC-49); Settings › Game type is `RcpGameTypes`. There is no Deck view: the Stream Deck is the helper's.

- `RcpGame` (`src/rcpgame.*`) is the screen's model on `RcpClient`: what it shows, from the server's state and events only, and what its presses send. A press with no reply in 3 s is marked "Not delivered"; pressed again, it goes with the same REQ id. The rules are in `src/rcprules.*`, the same as the web screen's.
- Its lists are `KeyedModel`s (`src/keyedmodel.*`). Rows are kept across updates, so a tap is never lost to a redraw (#12).
- Covers, team crests and the arena picture are drawn in C++ (`src/rcpart.*`), so they show with every scene graph backend. The Barlow font and the arena picture come from `clients/rcp-web`.
- The QML is `qml/RcpInGame.qml` and the `Rcp*.qml` parts. The look's tokens are in `RcpLook.qml`: dark, or light with the skin Solarized Light. Pad text (Small, Medium, Large) is set in Settings › Look.
- To try it with a game from OVR without a server: `node clients/rcp-web/dev/fake.mjs --tcp 5280`, then `rinkdj-desktop --rcp 127.0.0.1:5280`.

### The RCP terminal

`RcpClient` is the client's one RCP connection: TCP to the RCP server, `HELLO 0.1`, `SUBSCRIBE`, and a cache of the lanes, match events, session, clips and sessions. It reconnects by itself, and every line it sends carries a `REQ` id. It sends a keepalive `PING` every 5 s, because the server closes a connection that is silent for 15 s. A PING with no reply within 10 s counts as a lost connection: the client connects again and says HELLO and SUBSCRIBE again. A hidden debug console shows that connection's traffic and lets you type RCP commands. Open it with **Ctrl+Shift+T**, or with `--rcp-terminal` at start. No screen shows or mentions it. In the console:
- → is a line sent, ← a reply, ⇐ an event.
- Tab completes commands, keywords, lanes (by address or name), clips, streaming tracks (by title or artist, shown as "title – artist", put in as their `spotify:track:…` id), match event ids and session names.
- Up and Down go through the history.
- "No TIME" hides the TIME events, and Pause stops the scrolling.
- The keepalive PINGs are hidden unless "Keepalive" is on.

## Layout

- `src/`: C++. `RcpClient` is the RCP connection: `rcpline` (splitting and quoting) and `RcpFramer` (replies, lists, events) are its parts, and `RcpLog` and `RcpCompleter` belong to the RCP terminal. `Settings`, `Util`, the image providers (`CoverProvider`, `RcpArtProvider` and the others in `rcpart`) and `Automation` (the test port) are beside them.
- `qml/`: the views. `Rink` is the skin singleton; its tokens are in `skins.json`.
- `fonts/`: Antonio, the LCARS font (SIL Open Font License, `fonts/OFL.txt`).

## Tests

```sh
cd clients/qt/build
ctest -L unit --output-on-failure    # Qt Test: tests/tst_*.cpp
ctest -L robot --output-on-failure   # Robot Framework: tests/robot (needs
                                     # cargo build --release -p rinkdj-rcp --features server,spotify,
                                     # cargo build --release -p rinkdj-deck and node first)
```

The unit tests check the RCP connection, In-game and the other views against a fake RCP server, the RCP terminal's completion and log, the helpers, the pictures, the settings, the skins' contrast, the automation port and the Stream Deck helper's start and stop (with a fake helper).

The Robot tests start the client without a screen (`QT_QPA_PLATFORM=offscreen`) and drive it through its automation port, which only exists when the client is started with `--automation PORT` and only answers on 127.0.0.1. Each suite has its own server on free ports: a real `rinkdj-rcp` (demo clips, fake audio; `target/release/rinkdj-rcp`, or `$RINKDJ_RCP`), or for suite 13 the web screen's fake server (`node clients/rcp-web/dev/fake.mjs --tcp`, a game from OVR with invented names), so a test never reaches a real server on this computer. The Stream Deck helper is `target/release/rinkdj-deck`, or `$RINKDJ_DECK`. The suites:

- `10_rcp_terminal`: the RCP connection and the hidden terminal.
- `11_deck_helper`: the Stream Deck helper started and stopped by the app.
- `12_rcp_ingame`, `13_rcp_game_sheet`: In-game, its pads, the Game sheet, the sound banners.
- `14_rcp_views`: Planning, Tracks, Sessions, Settings and Game type.
- `15_rcp_desktop`: the server's address, the automation port, keys while typing, skins, cover art, text shown as text, a change from another RCP client.
- `16_rcp_spotify`: the Spotify login and links, against `rinkdj-rcp --spotify-sim`.

Each test is tagged with the requirement IDs it checks, so `tests/robot/run.sh --include DC-41` runs those of one requirement. The first run makes a venv in `tests/robot/.venv` with what `tests/robot/requirements.txt` lists. Results, with screenshots, end up in `build/tests/robot-results` (via ctest) or `tests/robot/results`.
