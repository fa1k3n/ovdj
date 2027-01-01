# Where to start

Common tasks, and for each the files it touches, in the order to take them, and the tests that check it. Made from the pull requests that are named, so look at one of them for how it is done. Not every task needs every file.

What goes for all of them:

- **The issue first,** with its acceptance criteria, and the owner's yes where something new is seen or the protocol changes ([CONTRIBUTING.md](../CONTRIBUTING.md)).
- **New code goes in a module of its own,** not in `ovcp/src/core.rs`, `ovcp/src/hub.rs` or `clients/ovcp-web/app.js`, which are to be split (#933). They get the few lines that call it.
- **A new module of Engine or OV DJ Desktop** goes in its layer in `docs/architecture/layers.c4`. A test reads the code and fails when a module uses one that its layer may not, or is in none.
  When it is known who uses whom, write the picture's file anew: `OVDJ_WRITE_USES=1 cargo test -p ovdj-engine --test architecture`.
- **Last in each of them:** a [requirements row](#a-new-requirements-row), a step in [the acceptance test](acceptance-test.md) for what a person can see or hear, and [the architecture](architecture/README.md)'s `.c4` files when a part, a page or a connection is new.

| Task | |
|---|---|
| The protocol | [A new OVCP command or event](#a-new-ovcp-command-or-event) |
| Engine | [A new setting in default.toml](#a-new-setting-in-defaulttoml), [a new Lua automation](#a-new-lua-automation-shipped-with-ov-dj), [a new game type](#a-new-game-type) |
| The apps | [OV DJ Web](#a-new-page-or-control-in-ov-dj-web), [OV DJ Desktop](#a-new-page-or-control-in-ov-dj-desktop) |
| The box | [The box's kit](#a-change-to-the-boxs-kit) |
| The documents | [A requirements row](#a-new-requirements-row) |

## A new OVCP command or event

As in [#403](https://github.com/fa1k3n/ovdj/issues/403) (`SPONSOR`) and [#419](https://github.com/fa1k3n/ovdj/issues/419) (`TRANSITION`).

| | File | What |
|---|---|---|
| 1 | `ovcp/src/line.rs` | The line to a `Command`. **Who may send it** is here too: `needs` says the least role (Viewer, Volunteer, DJ, Admin), and a command that is not in it does not build; `for_scripts` says what a script may send |
| 2 | `ovcp/src/core.rs`, or `hub.rs` | What it does. The core has what plays, and knows no network, disk or sound; the hub has sessions, pairing and who gets what. An event is `fx.ev("NAME", json!({…}))` |
| 3 | `ovcp/src/state.rs` | If it is kept over a restart, in a session or in a game type (`gametype.rs`). A file from before has to load |
| 4 | `ovcp/src/why.rs`, `clients/ovcp-web/lang/engine.en.json`, `engine.sv.json` | Why it is refused, in words |
| 5 | `ovcp/src/watch.rs` | If the event changes what a device knows of the lanes: a device that goes by events alone has to end up with the same state |
| 6 | The protocol's reference, [`ovcp/OVCP.md`](../ovcp/OVCP.md) | In the same pull request |
| 7 | `clients/qt/src/ovcpcompleter.cpp` | The OVCP terminal's suggestions |
| 8 | `ovcp/src/mcp.rs` | Only if a model is to have it ([MCP](../ovcp/docs/mcp.md)): `planning()` says what it may send, and the tools are there |
| 9 | `clients/ovcp-web/dev/fake.mjs` | The fake server, if OV DJ Web uses it |
| 10 | `Secret` in `ovcp/src/line.rs`, and the pattern `secret` in `clients/qt/src/ovcpclient.cpp` | Only if it carries a password or a token: then Engine never prints it, and the OVCP terminal does not show it. No test fails when one is forgotten ([#878](https://github.com/fa1k3n/ovdj/issues/878)) |

**A command that needs the disk, the network or root** is not done in the hub, which would stand still meanwhile. It goes on as a job, and is answered when that is done. As in
[#741](https://github.com/fa1k3n/ovdj/pull/741) (the output level) and [#829](https://github.com/fa1k3n/ovdj/pull/829) (the password):

| | File | What |
|---|---|---|
| 1 | `ovcp/src/hub.rs` | A `JobOp`, put in `out.jobs` where the command is run. What it may answer is a `Done`, and `spotify_done` makes the reply of it |
| 2 | `ovcp/src/handle.rs`, `act()` | The list of the jobs that are the server's own, **and** which edge has it. One that is not in the list goes to Spotify's edge |
| 3 | `ovcp/src/spotify_edge.rs`, `run()` | In the list of those that are not Spotify's. Without it the server does not compile |
| 4 | The edge that does it: `ovcp/src/kit.rs` (asks `ovdj-kit`, which has root), `password.rs`, `wave.rs`, or a new one that `ovcp/src/main.rs` starts | The work itself |
| 5 | `ovcp/src/script.rs`, `sim_job()` | What the session files get for it, as they have no edge |

**Tests:** a session file `ovcp/tests/sessions/NN-name.ovcp`, lines sent and answers expected with a fake clock: most of it is tested there. `ovcp/tests/long_games.rs` plays made-up games: add the command to those it may send, if
it changes what plays. Unit tests beside the code. `ovcp/tests/server.rs` for what belongs to a connection.

    cargo test --locked -p ovdj-engine                     # the sessions, the core and the hub
    cargo test --locked -p ovdj-engine --all-features      # the server too

## A new setting in default.toml

As in [#533](https://github.com/fa1k3n/ovdj/issues/533) (`[gametime.gpio]`). Ask first whether it is the **venue's**: what belongs to the show is in a game type, and what the DJ chooses is set by a command
([decision 0001](decisions/0001-nothing-built-in.md)).

| | File | What |
|---|---|---|
| 1 | `ovcp/src/config.rs` | The key, its default and its check. A wrong value is told with its line, and stops Engine at the start, not in a game |
| 2 | `ovcp/default.example.toml` | The key with what it does, as a comment. A test in `config.rs` reads this file |
| 3 | `ovcp/src/main.rs` | To where it is used, and the option on the command line if there is one |
| 4 | The table of keys, [`ovcp/docs/setup.md`](../ovcp/docs/setup.md) | In the same pull request |
| 5 | `packaging/kit/ovdj-kit` | Only if the box has another value: it writes the box's own file |

**Tests:** the unit tests in `config.rs`, and `ovcp/tests/setup.rs`, which starts the program itself with a setup file. `cargo test --locked -p ovdj-engine --all-features`. The box: `packaging/kit/test.sh`.

## A new page or control in OV DJ Web

As in [#805](https://github.com/fa1k3n/ovdj/pull/805) (a page) and [#824](https://github.com/fa1k3n/ovdj/pull/824) (a control on it). First: does it belong in Web ([decision 0015](decisions/0015-web-runs-a-game-desktop-prepares.md)), and the questions in section 9 of [the GUI guide](gui-guide.md).

| | File | What |
|---|---|---|
| 1 | `clients/ovcp-web/index.html` | The page or the control. A page has its button in `#nav`, or in `#subnav` under Setup |
| 2 | A file of its own, as `health.js` and `sound.js` | What it does. A new file is named in four places: the list of scripts at the end of `index.html`; `texts()` in `clients/ovcp-web/dev/words.mjs`, or its missing Swedish is **not told**, neither there nor by `test.mjs`; `blink` in `clients/ovcp-web/dev/ui.mjs` (RW-40), the files that are asked for again when the network is away; and the `paths` in `docs/architecture/screens.c4` |
| 3 | `clients/ovcp-web/app.js` | Where it is shown and drawn. What decides something is a function without the page, so that a test can call it |
| 4 | `clients/ovcp-web/style.css` | Dark and light, a phone both ways, a tablet |
| 5 | `clients/ovcp-web/lang/web.sv.json` | The Swedish of every new text. `node clients/ovcp-web/dev/words.mjs sv` prints what is missing, in the files that it reads |
| 6 | `clients/ovcp-web/dev/fake.mjs` | The fake server's answers, and a way to bring about each state |

**Tests:** `node clients/ovcp-web/dev/test.mjs` (the functions and the texts, needs only node), then with a browser `clients/ovcp-web/dev/ui.mjs` (what it does), `clients/ovcp-web/dev/app.mjs` (phone and tablet, and a box's pages) and `clients/ovcp-web/dev/pairing.mjs`. `--shots DIR` gives the first two's pictures.

## A new page or control in OV DJ Desktop

As in [#746](https://github.com/fa1k3n/ovdj/pull/746) (a page in Setup) and [#741](https://github.com/fa1k3n/ovdj/pull/741) (a control). The same questions first.

| | File | What |
|---|---|---|
| 1 | `clients/qt/src/name.h`, `name.cpp` | What it knows and sends, as a class of its own. What decides something is here, not in QML |
| 2 | `clients/qt/src/main.cpp` | The class is given to QML |
| 3 | `clients/qt/qml/Name.qml` | How it looks, from the parts there are (`Txt`, `Btn`, `Panel`, …) and the colours of `OvcpLook` |
| 4 | `clients/qt/qml/OvcpNav.qml` and `Main.qml`, or `OvcpSettingsView.qml` | Where it is opened: a page, or a part of Setup |
| 5 | `clients/qt/CMakeLists.txt` | Every new `.cpp`, `.h` and `.qml` is listed here |
| 6 | `clients/qt/i18n/ovdj_sv.ts` | The new texts: `cmake --build BUILD -t update_translations`, then their Swedish |

**Tests:** `clients/qt/tests/tst_name.cpp`, listed in `clients/qt/tests/CMakeLists.txt`, for the class. `clients/qt/tests/robot/suites/NN_name.robot` for the app against a real Engine; a new suite is found by itself, and its tests have the requirement's ID as a tag. `clients/qt/tests/tst_language.cpp` says which text
has no Swedish.

    ctest --test-dir BUILD -L unit --output-on-failure
    clients/qt/tests/robot/run.sh --include DC-41          # the tests of one requirement

## A new game type

**For a sport that is there already** it is a file of data, and needs no code but the lists in the tests. The sports are `hockey`, `bandy`, `skating`, `handball`, `basketball`, `wrestling` and `hall`.

| | File | What |
|---|---|---|
| 1 | `clients/ovcp-web/gametypes/name.json` | The lanes, the sport, the game's format, the automations. No songs ([decision 0001](decisions/0001-nothing-built-in.md)) |
| 2 | `clients/ovcp-web/gametypes/index.json` | Its name and line in the apps' list, and its Swedish names under `sv` |
| 3 | `clients/qt/CMakeLists.txt` | In the list of `gametypes`: the desk has them built in |
| 4 | `packaging/check-rpm.sh` | The package has to have it. `packaging/ovdj.spec` takes every file of the folder |
| 5 | `ovcp/src/gametype.rs` | The tests there have a list of the shipped ones, and which of them are not hockey |
| 6 | `clients/qt/tests/tst_ovcpviews.cpp`, `thePresetsOfTheFolder` | The same list as the desk shows it (`theirs`), and the places in `presets()[…]` after it, which move by one |
| 7 | The list of game types in [`ovcp/OVCP.md`](../ovcp/OVCP.md#game-types), and in `packaging/ovdj.spec` | |

**For a new sport** also these, as in [#476](https://github.com/fa1k3n/ovdj/pull/476) (handball and basketball, [#454](https://github.com/fa1k3n/ovdj/issues/454) and [#455](https://github.com/fa1k3n/ovdj/issues/455)):

| | File | What |
|---|---|---|
| 1 | `clients/ovcp-web/bg/name.jpg`, and `body[data-sport=…]` in `clients/ovcp-web/style.css` | The picture behind In-game, in Web. It is drawn, not a photograph: in `design/backgrounds/index.html`, and `design/backgrounds/shoot.mjs` writes the file: give the sport its floor (`FLOOR`) in the first, and add it to the list in the second, or no file is written and nothing says so |
| 2 | `clients/qt/CMakeLists.txt` (the pictures' list) and `drawn` in `clients/qt/qml/OvcpBackdrop.qml` | The same picture in the desk |
| 3 | `clients/qt/qml/GameTypesPanel.qml`, `gt-sport` | The sport in the list to choose from |
| 4 | `periodWord`, `nextPeriodText` and where `S.sport` is asked for in `clients/ovcp-web/app.js` | What a period is called, and what the match has: a half, a quarter, baskets, penalties |
| 5 | Where `sport()` and `m_sport` are asked for in `clients/qt/src/ovcpgame.cpp` and `ovcpviews.cpp` | The same in the desk |
| 6 | `clients/ovcp-web/lang/web.sv.json`, `clients/qt/i18n/ovdj_sv.ts` | The Swedish of the new words |
| 7 | `ovcp/src/game.rs`, `ovcp/scripts/` | Only if its events or its clock are others than there are: #476 changed both, and `hub.rs` |
| 8 | The protocol's reference, [`ovcp/OVCP.md`](../ovcp/OVCP.md), `GAMETYPE SPORT` | The list of the sports that the devices have a picture for |

Engine itself takes any word for a sport (`GAMETYPE SPORT`), so nothing there fails when one of these is forgotten: look at both apps with the game type loaded.

**A new field** in the format is another task: `ovcp/src/gametype.rs`, `state.rs`, the protocol's reference, and what the desk shows before it is loaded (`clients/qt/src/ovcpgametypes.cpp`).

**Tests:** the tests in `gametype.rs` load every shipped file; `ovcp/tests/sessions/25-game-types.ovcp`; `clients/ovcp-web/dev/test.mjs`; and a Robot suite for what is special to it, as `clients/qt/tests/robot/suites/48_handball_basketball.robot`. The pictures are in `47_backgrounds.robot`, beside it.

## A new Lua automation shipped with OV DJ

As in [#405](https://github.com/fa1k3n/ovdj/issues/405) (the countdown).

| | File | What |
|---|---|---|
| 1 | `ovcp/scripts/name.lua` | The script: its name and texts in English and Swedish, its parameters, `run`. How one is written is in [`ovcp/docs/automation.md`](../ovcp/docs/automation.md) |
| 2 | `ovcp/src/automation.rs` | In the list of shipped scripts at the top. Something new that a script can hear or ask for is here too, and fed from `hub.rs` (`happen`) |
| 3 | `ovcp/src/line.rs`, `for_scripts` | Only if it sends a command that no script may send yet |
| 4 | `ovcp/tests/sessions/57-automation.ovcp` | The number of scripts and a line for each shipped one: it fails without the new one |
| 5 | The list of shipped scripts in the engine's pages | |
| 6 | `clients/qt/src/ovcpautomation.cpp`, `clients/qt/qml/AutomationView.qml` | Only for a new kind of parameter. The desk makes the form from the script |
| 7 | `clients/ovcp-web/gametypes/*.json` | If a game type is to have it |

**Tests:** a session file with a fake clock, as `ovcp/tests/sessions/62-countdown.ovcp`; the unit tests in `automation.rs`; `clients/qt/tests/robot/suites/38_automation.robot` for the form in the desk. Try it also with the computer's clock set in the middle, a pause, and a restart.

## A change to the box's kit

The kit is what makes a computer a box. Engine runs without rights of its own, and `ovdj-kit` does as root what it asks for on a socket.

| What | Files | As in |
|---|---|---|
| **The first start, the network, the sound** | `packaging/kit/ovdj-kit`. What the image does once at the very first start: `packaging/kit/image/files/usr/libexec/ovdj/ovdj-kit-first-start`. The units are in `packaging/kit/` and `packaging/kit/image/files/usr/lib/systemd/system/`; the order between them decides how soon there is music | [#841](https://github.com/fa1k3n/ovdj/pull/841) |
| **The firewall** | `packaging/kit/ovdj-kit.nft` (nothing passes between the networks), `packaging/kit/ovdj.xml` (the ports), `packaging/kit/ovdj-cable.xml` (the cable's zone). Then `compliance/` and the rows in `requirements/08-sec-security.sdoc` | [#721](https://github.com/fa1k3n/ovdj/pull/721) |
| **Updates** | `packaging/kit/image/files/usr/libexec/ovdj/ovdj-update`, `packaging/kit/image/make-update.py`, the keys in `packaging/kit/image/files/usr/share/ovdj/kit/keys/` | [#619](https://github.com/fa1k3n/ovdj/pull/619) |
| **The display and the button** | `packaging/kit/hardware/ovdj-panel`, and its Swedish in the table at the top | [#804](https://github.com/fa1k3n/ovdj/pull/804) |
| **Something that a device asks for** | `ovdj-kit answer`, `ovcp/src/kit.rs`, a [command](#a-new-ovcp-command-or-event) that is a job, then both apps | [#741](https://github.com/fa1k3n/ovdj/pull/741) |
| **What is in the image** | `packaging/kit/image/Containerfile`. What is under `packaging/kit/image/files/` goes in as it lies; what is in `packaging/kit/` is in the package, so a new file is listed in `packaging/ovdj.spec` | |

Then `packaging/kit/GUIDE.md`, which the owner of a box reads, and the KT or SEC row.

**Tests:** these need no box, and run on each push, on aarch64:

    packaging/kit/test.sh target/release/ovdj-engine DIR     # ovdj-kit with stand-ins for the system's programs; DIR from samples.py
    python3 packaging/kit/test_update.py                     # and test_usb.py, test_empty.py, test_panel.py, test_level.py

`packaging/kit/image/test-network.sh`, `test-start.sh`, `test-sound.sh` and `test-empty.sh` start the image itself, and run before the nightly build alone: run the one for your change by hand. Part G of the acceptance test is done on a real box.
**An update has to work from the version before**, and after a power cut in the middle.

## A new requirements row

As in [#798](https://github.com/fa1k3n/ovdj/pull/798) (the box) and any of those above.

| | File | What |
|---|---|---|
| 1 | `requirements/0N-….md`, or `07-kt-box.sdoc`, `08-sec-security.sdoc` | The row, in its area and in that area's form. Which area, and the fields, are in [requirements/README.md](../requirements/README.md). What is not agreed is **Draft**; only the owner approves |
| 2 | The test | It names the ID: a tag in Robot, `/// Requirements: RP-17.` over a Rust test |
| 3 | The row again | Its status and the name of the test |
| 4 | [The acceptance test](acceptance-test.md) | The step names the row, if it is tried by hand |

**The ID** is the next free one on `origin/main`, taken right before the push: others take numbers too. A row is never deleted, and its ID never used again.

**Tests:** `python3 requirements/check.py` checks the KT and SEC rows: that the tests and files they point at are there. **Nothing checks the rows in `01` to `06`**, so look yourself that the test named there exists.
