# Hardening: breaking OV DJ on purpose (#352)

Five programs that try to break the engine and its clients. They only find faults; each becomes an issue with the labels
**hardening** and **bug**, and a regression test in the pull request that mends it.

| | |
|---|---|
| `fuzz.py` | games of made-up OVCP commands from three desks, over TCP and the WebSocket: odd orders, wrong arguments, repeats, bytes that are no command, restarts and kills, files that come and go |
| `attacks.py` | one by one: connections that never read or never end, 1200 at once, half a request from four addresses that take every place, a full disk, damaged files and game types, wicked Lua scripts, MCP, secrets in the log, an address for notices that hangs, one or two goal songs while a song waits for its beat, the button on the kit's box while the engine restarts or hangs, the computer's clock set in a game and in the warm-up (needs a C compiler), eight minutes of a busy evening |
| `monkey.py` | OV DJ Desktop through `--automation`: clicks, drags, keys, texts, resizing, the engine going away, another desk that works meanwhile |
| `web.py` | the same at OV DJ Web in a headless browser (found as `clients/ovcp-web/dev/browser.mjs` says) |
| `failures.py` | what goes wrong at a venue (#591): the sound card is pulled out in a song, a USB stick stops answering (needs a C compiler), the internet goes in a Spotify song, the desk's Wi-Fi goes in a game, the power goes in a song, in each part of an update and at each step of a change of the box's network (`kit_network.py`), the site that a game is followed on answers badly, also right after a restart, or has a foul that was entered late (`game_sites.py`) |

    cargo build --release --locked -p ovdj-engine --features server,sound,media,ovr,spotify,mcp
    cmake -S clients/qt -B clients/qt/build -G Ninja && cmake --build clients/qt/build --target ovdj-desktop
    bench/hardening/attacks.py
    bench/hardening/fuzz.py --minutes 120 --jobs 3
    bench/hardening/fuzz.py --sound --minutes 60
    bench/hardening/monkey.py --minutes 120 --jobs 2
    bench/hardening/web.py --minutes 60
    bench/hardening/failures.py

**`failures.py`** needs PipeWire, WirePlumber, `pactl`, `pacat`, Node, `openssl`, `unshare`, `ip` and `tc`, and for the power QEMU with `/dev/kvm`. `KNOWN` in it lists the tests that fail today, with
their issues; they do not fail the run. Nothing leaves the computer: the sound server has no hardware and no network, Spotify is a stand-in, and the desk's network is a namespace of the test's own.
The power is cut on a virtual machine whose disk loses what was not flushed. Not covered: the real `bootc` and greenboot (stand-ins), systemd's start of the box, a card that lies about a flush, and Spotify's own player.

**What counts as broken:** a crash; no reply, or one that is not OVCP; a command that takes over 2 s; a screen that goes by the events
and shows something else than the engine's `INFO` (`screen.py`, as `ovcp/src/watch.rs` in the engine's own tests); songs that come or go with no
command for it; a restart, a session or a game type that brings back something else; memory that grows; an error of the client's own code.

**A fault** is played again, made as few steps as it takes, and written to `~/.cache/ovdj-hardening/faults/` (`$OVDJ_HARDENING`), with its
seed. `--replay FILE` plays it. Only the clock is not the same from one time to the next, so `"again"` says how often it came back.

**It keeps to itself.** The build has the features of the package (`packaging/`), or what is tested is not what the arena has. The engine
gets a proxy that is not there, so it never reaches OVR's site or Spotify. Each run has an engine of its own on free ports of 127.0.0.1, with its own home, settings, music (made up) and data; the
sound is not played. With `--sound` it is, on a PipeWire output that nobody hears, and a lane that says it plays must be heard there. The desk has no display, session bus or browser. The programs run at the lowest priority and wait while `cmake`,
`ninja`, `cargo` or `rustc` runs. Nothing is written in `/tmp`.

**The engine's own long games** find what these cannot, as their clock is simulated and every seed gives the same again. Build the test once and
start it without cargo, or everything here waits for it: `GAMES=6000 SEED=7000000 target/release/build/ovdj-engine/…/out/long_games-…`.

**Known faults** that are not mended yet are left out of the games, or they would hide the next one. Take each out when it is mended:

| | Left out |
|---|---|

The rest are left out in `KNOWN` in `fuzz.py`, or where the fault shows, with a line here for each.

**In CI** (#851) `fuzz.py` plays for 10 minutes in every full run (`.github/workflows/full.yml`), each day from a seed of its own. It ends with 1 when it found a fault, and the run is red. A fault that has its issue
and is not mended yet goes in `OPEN` in `fuzz.py` with the issue's number: it is still told, and does not fail the run. What was found is among the run's artifacts, for `--replay`.

OVR's pages, damaged by seed, are read in `ovcp/tests/ovr_damage.rs`, also without a network: `GAMES=5000 SEED=7`.

`python3 bench/hardening/test_hardening.py` tests the harness itself.
