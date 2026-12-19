# RinkDJ desktop client (Qt)

The Qt 6 controller of `rinkdj-engine`: In-game, Planning, Tracks, Sessions and Settings, in the skins LCARS, Solarized Dark and Solarized Light. Requirements: [requirements/02-dc-desktop-client.md](../../requirements/02-dc-desktop-client.md).

## Build and run (Fedora)

```sh
sudo dnf install cmake ninja-build gcc-c++ qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtwebsockets-devel
cmake -S clients/qt -B clients/qt/build -G Ninja
cmake --build clients/qt/build
clients/qt/build/rinkdj-desktop                       # the engine at ws://127.0.0.1:7878/ws, or as set in Settings
clients/qt/build/rinkdj-desktop --engine nuc.local    # another engine, for this run only
```

Settings (skin, cover art, the engine's address) are kept in `~/.config/rinkdj/desktop.ini`.

## Layout

- `src/`: C++. `EngineClient` is the connection to the engine (state in, commands out); `Settings`, `Util`, the image providers (`CoverProvider`, `PhotoProvider`) and `Automation` (the test port) are beside it.
- `qml/`: the views. `Rink` is the skin singleton; its tokens are in `skins.json`.
- `fonts/`: Antonio, the LCARS font (SIL Open Font License, `fonts/OFL.txt`).
- The slot photos are the web client's (`clients/web/img/slots`), built into the program.

## Tests

```sh
cd clients/qt/build
ctest -L unit --output-on-failure    # Qt Test: tests/tst_*.cpp
ctest -L robot --output-on-failure   # Robot Framework: tests/robot (needs cargo build --release first)
```

The unit tests check the engine connection against a fake engine, the helpers, the pictures, the settings, the skins' contrast and the automation port.

The Robot tests start a fresh engine with the demo game (`--demo --no-audio --no-demo-audio`) and the client without a screen (`QT_QPA_PLATFORM=offscreen`), and drive the client through its automation port, which only exists when the client is started with `--automation PORT` and only answers on 127.0.0.1. A second WebSocket connection plays another controller. Each test is tagged with the requirement IDs it checks, so `tests/robot/run.sh --include DC-09` runs those of one requirement. The first run makes a venv in `tests/robot/.venv` with Robot Framework and websocket-client. Results, with screenshots, end up in `build/tests/robot-results` (via ctest) or `tests/robot/results`.
