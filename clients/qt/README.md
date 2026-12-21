# RinkDJ desktop client (Qt)

The Qt 6 controller of `rinkdj-engine`: In-game, Planning, Tracks, Sessions and Settings, in the skins LCARS, Solarized Dark and Solarized Light. Requirements: [requirements/02-dc-desktop-client.md](../../requirements/02-dc-desktop-client.md).

## Build and run (Fedora)

```sh
sudo dnf install cmake ninja-build gcc-c++ qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtwebsockets-devel
cmake -S clients/qt -B clients/qt/build -G Ninja
cmake --build clients/qt/build
clients/qt/build/rinkdj-desktop                       # the engine at ws://127.0.0.1:7878/ws, or as set in Settings
clients/qt/build/rinkdj-desktop --engine nuc.local    # another engine, for this run only
clients/qt/build/rinkdj-desktop --rcp nuc.local:5270  # another RCP server, for this run only
```

Settings (skin, cover art, the engine's address, the Stream Deck switch) are kept in `~/.config/rinkdj/desktop.ini`. The RCP server's address is the key `rcp` there (default `127.0.0.1:5270`, `off` for none), and `rcp-name` the name the client says HELLO with (default `desktop-<hostname>`); no screen shows them yet.

### The Stream Deck helper

With the Stream Deck switch on (Settings; key `deck`, off by default), the client starts `rinkdj-deck --rcp <its RCP address>` ([deck/README.md](../../deck/README.md)), starts it again if it stops, and stops it when the switch goes off or the client quits. The helper's stdin stays open to the client, so it stops when the client goes, even after a crash. Settings shows whether it is connected and whether a deck is plugged in, and sets the deck's skin and brightness in the helper's own file, `~/.config/rinkdj/deck.json`. The program is `$RINKDJ_DECK`, else `rinkdj-deck` beside `rinkdj-desktop`, else on the PATH.

### In-game on RCP (#14)

With an RCP server configured (`--rcp HOST:PORT`, or `rcp=HOST:PORT` in desktop.ini), In-game is the RCP screen in the reference look of the approved mockups (`design/ux/14-*.png`), with the behaviour of the web screen (`clients/rcp-web`, requirements/05-rw-rcp-web.md). It has the score bar, now playing, the slot pads and sound-effect pads, Announce, Stop music, Stop now, and the Game sheet dock with events and line-ups from OVR. Planning, Tracks, Deck, Sessions and Settings stay the engine's for now. Without an RCP server (or with `--rcp off`), In-game is the engine's. Requirements DC-21 to DC-33.

- `RcpGame` (`src/rcpgame.*`) is the screen's model on `RcpClient`: what it shows, from the server's state and events only, and what its presses send. A press with no reply in 3 s is marked "Not delivered"; pressed again, it goes with the same REQ id. The rules are in `src/rcprules.*`, the same as the web screen's.
- Its lists are `KeyedModel`s (`src/keyedmodel.*`). Rows are kept across updates, so a tap is never lost to a redraw (#12).
- Covers, team crests and the arena picture are drawn in C++ (`src/rcpart.*`), so they show with every scene graph backend. The Barlow font and the arena picture come from `clients/rcp-web`.
- The QML is `qml/RcpInGame.qml` and the `Rcp*.qml` parts. The look's tokens are in `RcpLook.qml`: dark, or light with the skin Solarized Light. Pad text (Small, Medium, Large) is set in Settings › Look.
- To try it with a game from OVR without a server: `node clients/rcp-web/dev/fake.mjs --tcp 5280`, then `rinkdj-desktop --rcp 127.0.0.1:5280`.

### The RCP terminal

The client is moving to RCP (`rcp/README.md`). `RcpClient` is its one RCP connection: TCP to the RCP server, `HELLO 0.1`, `SUBSCRIBE`, and a cache of the lanes, match events, session, clips and sessions. It reconnects by itself, and every line it sends carries a `REQ` id. It sends a keepalive `PING` every 5 s, because the server closes a connection that is silent for 15 s. A PING with no reply within 10 s counts as a lost connection: the client connects again and says HELLO and SUBSCRIBE again. A hidden debug console shows that connection's traffic and lets you type RCP commands. Open it with **Ctrl+Shift+T**, or with `--rcp-terminal` at start. No screen shows or mentions it. In the console:
- → is a line sent, ← a reply, ⇐ an event.
- Tab completes commands, keywords, lanes (by address or name), clips, streaming tracks (by title or artist, shown as "title – artist", put in as their `spotify:track:…` id), match event ids and session names.
- Up and Down go through the history.
- "No TIME" hides the TIME events, and Pause stops the scrolling.
- The keepalive PINGs are hidden unless "Keepalive" is on.

## Layout

- `src/`: C++. `EngineClient` is the connection to the engine (state in, commands out). `RcpClient` is the RCP connection: `rcpline` (splitting and quoting) and `RcpFramer` (replies, lists, events) are its parts, and `RcpLog` and `RcpCompleter` belong to the RCP terminal. `Settings`, `Util`, the image providers (`CoverProvider`, `PhotoProvider`) and `Automation` (the test port) are beside them.
- `qml/`: the views. `Rink` is the skin singleton; its tokens are in `skins.json`.
- `fonts/`: Antonio, the LCARS font (SIL Open Font License, `fonts/OFL.txt`).
- The slot photos are the web client's (`clients/web/img/slots`), built into the program.

## Tests

```sh
cd clients/qt/build
ctest -L unit --output-on-failure    # Qt Test: tests/tst_*.cpp
ctest -L robot --output-on-failure   # Robot Framework: tests/robot (needs cargo build --release -p rinkdj-engine,
                                     # cargo build --release -p rinkdj-rcp --features server and
                                     # cargo build --release -p rinkdj-deck first)
```

The unit tests check the engine connection against a fake engine, the RCP connection against a fake RCP server, the RCP terminal's completion and log, the helpers, the pictures, the settings, the skins' contrast, the automation port and the Stream Deck helper's start and stop (with a fake helper).

The Robot tests start a fresh engine with the demo game (`--demo --no-audio --no-demo-audio`) and the client without a screen (`QT_QPA_PLATFORM=offscreen`), and drive the client through its automation port, which only exists when the client is started with `--automation PORT` and only answers on 127.0.0.1. A second WebSocket connection plays another controller. The RCP suite also starts `rinkdj-rcp` (demo clips, fake audio) on a free port. Every client gets `--rcp` with that port, or with a free port that nothing listens on, so a test never reaches a real RCP server. Each test is tagged with the requirement IDs it checks, so `tests/robot/run.sh --include DC-09` runs those of one requirement. The first run makes a venv in `tests/robot/.venv` with Robot Framework and websocket-client. Results, with screenshots, end up in `build/tests/robot-results` (via ctest) or `tests/robot/results`.
