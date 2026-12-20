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

### The RCP terminal

The client is moving to RCP (`rcp/README.md`). `RcpClient` is its one RCP connection: TCP to the RCP server, `HELLO 0.1`, `SUBSCRIBE`, and a cache of the lanes, match events, session, clips and sessions. It reconnects by itself, and every line it sends carries a `REQ` id. It sends a keepalive `PING` every 5 s, because the server closes a connection that is silent for 15 s. A PING with no reply within 10 s counts as a lost connection: the client connects again and says HELLO and SUBSCRIBE again. A hidden debug console shows that connection's traffic and lets you type RCP commands. Open it with **Ctrl+Shift+T**, or with `--rcp-terminal` at start. No screen shows or mentions it. In the console:
- → is a line sent, ← a reply, ⇐ an event.
- Tab completes commands, keywords, lanes (by address or name), clips, match event ids and session names.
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
