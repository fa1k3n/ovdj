<p align="center"><img src="assets/ovdj.svg" alt="OV DJ" width="128"></p>

# OV DJ

Music for hockey games: goal songs, break music, penalties and intermissions on big buttons, controlled at the same time from a
computer, a phone and a Stream Deck.

OV DJ ("On Venue DJ") has three parts:

- **OV DJ Engine** runs at the venue, between your music and the venue's sound system: it plays the music, keeps the
  lanes and knows the game. Its program is `ovdj-engine`.
- **OV DJ Desktop** is the app the music operator uses on a computer, `ovdj-desktop`: In-game, the Set list, Media and the
  Stream Deck.
- **OV DJ Web** is the same in a browser, on a computer, a tablet or a phone. The engine serves it.

OV DJ is independent: it is not made or approved by the Swedish Ice Hockey Association, whose game service (OVR) it reads.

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

![Media: the music library, the lanes, and one song as an editor; the chosen part is dragged onto a lane](assets/media.png)

In Media you find a song of the music folder or a Spotify link and listen to it. The songs are shown as a list, with
covers or as a grid, filtered by style, tempo and length; the tempo of your own files is measured when they do not say it.
Set what plays by the yellow edges, drag the yellow line for its level, and drag the chosen part onto a lane.
The in and out points belong to the song:
it has them in every lane it is added to, and there each place can still be cut shorter on its own.

## How it fits together

![Devices talk OVCP to one OV DJ Engine, which plays the music folder and Spotify to the arena](assets/architecture.svg)

OV DJ Engine plays the music and knows the game. The devices only show it and send commands, so a computer, a phone and a
Stream Deck can be used at the same time. They all speak the OV DJ Control Protocol (OVCP), a text protocol in the
manner of CasparCG's: over TCP, or in a WebSocket for the web screen, as a browser cannot open a TCP connection.
The commands are the same in both. See [ovcp/README.md](ovcp/README.md).

| Folder | What it is |
|---|---|
| `ovcp/` | OV DJ Engine, `ovdj-engine`, in Rust ([ovcp/README.md](ovcp/README.md)) |
| `spotify/`, `store/` | Parts of OV DJ Engine: Spotify through its web player, and files kept whole on disk |
| `clients/qt/` | The desktop app, in Qt 6 (C++ and QML), which also drives a Stream Deck: the XL, the 15-key one, the Neo, the Mini or the Pedal ([clients/qt/README.md](clients/qt/README.md)) |
| `clients/ovcp-web/` | The web screen, which OV DJ Engine serves at `http://SERVER:5271/`. On a phone it is the remote |
| `compliance/` | [The CE file for the OV DJ box](compliance/README.md): a draft, nothing in it is tested or declared |
| `docs/decisions/` | Why it is built as it is: [the decisions](docs/decisions/README.md), to read before changing the architecture |
| `requirements/` | What OV DJ must do, one file per area, with the tests that check it |
| `design/` | The pictures each screen was built from |
| `names/` | The names people see, for the engine. They are written once, in `clients/ovcp-web/names.js`; the manifest, the menu entry and the installer have them too, and a test says when they differ |
| `packaging/` | The RPMs, the services and the scripts for a development laptop |

A language model can help to plan a show, over MCP. It is off until you switch it on
([ovcp/README.md](ovcp/README.md#mcp-planning-with-a-language-model-318)).

Without the desktop app, Bitfocus Companion can drive OV DJ Engine from a Stream Deck
([ovcp/README.md](ovcp/README.md#bitfocus-companion-sd-16)).

## Run it (Fedora 45)

From a checkout, OV DJ Engine with its web screen:

    sudo dnf install alsa-lib-devel
    cargo run --release -p ovdj-engine --features server,sound,media,ovr,spotify -- \
        --sound --media ~/Music --web clients/ovcp-web --ovr     # then open http://localhost:5271/

and the desktop app (see [clients/qt/README.md](clients/qt/README.md)), which connects to `127.0.0.1:5270`; another
Engine with `--ovcp HOST[:PORT]` or in Setup › OV DJ Engine.

## Spotify

**Spotify is for private listening. Use your own files at games.** By [Spotify's rules](https://developer.spotify.com/policy):

- it is for personal, non-commercial use, and not licensed for playing in public, such as in an arena;
- an app must not mix or overlap its songs with other sound, which OV DJ's crossfades and sound effects do;
- an app must not analyse its songs, so OV DJ does not measure them: no landscape and no level meter.

Spotify can shut off an app or an account that breaks them. Use your own files at games, with the licences your arena
needs for them. OV DJ Desktop is not made or approved by Spotify.

On a Raspberry Pi or another 64-bit ARM computer with Linux it plays through Chromium. That needs Widevine, Google's copy protection, which
OV DJ may not pass on: **Setup › Spotify** fetches it from Google, once somebody has said yes. Google's terms hold for it.

It needs Spotify Premium, Firefox (on ARM: Chromium) and your own Spotify app: create one at developer.spotify.com with the redirect URI
`http://127.0.0.1:8898/login`, start `ovdj-engine` once with `--spotify-client-id <Client ID>`, then log in under Setup ›
Spotify. OV DJ Engine runs Spotify's web player in a browser without a window and takes its sound into the mix. See
[requirements/03-sp-spotify.md](requirements/03-sp-spotify.md).

## Run it as a service

There are two packages: `ovdj-desktop`, the app, and `ovdj-engine`, which has `/usr/bin/ovdj-engine`, OV DJ Web in
`/usr/share/ovdj/ovcp-web` and the user service `ovdj-engine` (`packaging/ovdj-engine.service`), which it does not
enable. It plays through the user's PipeWire session, so it is a user service, not a system one, and needs
linger to run without a login:

    sudo dnf install ./ovdj-*.fc45.x86_64.rpm   # both, from the nightly builds; or one of the two
    systemctl --user enable --now ovdj-engine
    loginctl enable-linger                   # keep it running after you log out, and start it at boot
    journalctl --user -u ovdj-engine          # its log: the media folder, pairing PINs for other computers

Until December 2026 the app was called Puckspin and the service `ovdj`. The packages take the place of the old one, the
service still answers to `ovdj`, and the app moves its settings and presets the first time it starts.

Without linger, systemd stops OV DJ Engine, and the music, when the user logs out. Spotify also needs Firefox (on ARM: Chromium),
`pulseaudio-utils` and PipeWire with `pipewire-pulseaudio`; the RPM recommends them. For Windows,
see below.

On a tablet the web screen can be an app: open it, then Share › Add to Home Screen in Safari, or Install in Chrome. The app
pairs once more, as Safari keeps its data apart.

Then open http://localhost:5271/. Its venue (`packaging/ovdj-engine-start`): with `~/.config/ovdj/default.toml`
(copy and edit `/usr/share/ovdj/default.toml`) everything comes from that file, such as the channels, the media
folder and `address = "0.0.0.0"` for other devices; without it the shipped one (channels 1 and 2), the
music folder of your desktop (`~/Music`, or what your language calls it), only this computer can connect (ports 5270 and 5271), and OVR feeds the game time and the match data at the
first start; after that it stays as Setup › Game time and match data left it (saved in the state). Nothing is built in: the lanes come from a game type a device loads, and are kept in the saved state. A one-off option:
`systemctl --user edit ovdj-engine`, then `ExecStart=` and `ExecStart=/usr/libexec/ovdj/ovdj-engine-start --game ID`.

After a crash the engine starts again by itself. With a mistake in `default.toml` it does not start, and does not try again: the
last lines of `journalctl --user -u ovdj-engine` say which line of the file is wrong. Correct it, and then
`systemctl --user restart ovdj-engine`.

## On a Raspberry Pi

A 64-bit Raspberry Pi with Fedora can run OV DJ Engine; the desk runs on another computer. For it there is
`ovdj-engine-….aarch64.rpm` (the engine, its web screen and the user service, without OV DJ Desktop), in the
[nightly builds](https://github.com/fa1k3n/ovdj/releases/tag/nightly):

    sudo dnf install ./ovdj-engine-*.fc45.aarch64.rpm

It is set up and started as above. Spotify plays there through Chromium, see [Spotify](#spotify).

A portable kit to lend to others, with its own Wi-Fi and sample songs, is the package `ovdj-kit` beside it:
[packaging/kit/GUIDE.md](packaging/kit/GUIDE.md).

## On Windows

OV DJ Desktop and OV DJ Engine run on Windows 10 and 11. The installer, `ovdj-…-windows-x64.exe`, is in the
[nightly builds](https://github.com/fa1k3n/ovdj/releases/tag/nightly) and asks which of them to install: both on this
computer, only OV DJ Desktop (then set the engine's address in Setup › OV DJ Engine), or only OV DJ Engine. It is not signed, so SmartScreen
warns: press More info, then Run anyway. It needs no administrator; installed for everybody it can also open the firewall for
OV DJ Engine on private networks (TCP 5270 and 5271).

OV DJ Engine is an icon in the tray, and starts with Windows if you want. Its menu opens the web screen (http://localhost:5271/), the
setup, the log (with the PIN for pairing), and restarts or quits it. It plays the Music folder to the default sound output. To
change that, or to let other devices in (`address = "0.0.0.0"`), pick Change the setup…, save, then Restart.

Spotify plays through Edge, or Chrome when there is no Edge, without a window; it needs Windows 10 version 2004 or later. In Windows'
volume mixer that browser is turned down to 0 while OV DJ Engine runs, which is as it should be: OV DJ Engine makes it loud again in its own mix,
and gives the browser its volume back when it stops. If your own Edge is silent after OV DJ Engine was ended by force, turn it up in the volume mixer.

The settings are in `%APPDATA%\ovdj-desktop`, the presets in `Documents\OV DJ`, and OV DJ Engine's setup, state and log in
`%APPDATA%\ovdj`; they stay when the programs are removed. A Stream Deck works here only while Elgato's Stream Deck app is
closed.

To build it: `packaging\windows\build.cmd C:\Qt\6.10.3\msvc2022_64`, with Visual Studio's C++ tools, CMake, Ninja, Rust,
Inno Setup 6 and Qt.

## On the laptop (development)

`packaging/laptop-deploy.sh` builds this checkout for the laptop's Fedora, copies it there and starts the user
services `ovdj-engine-dev` (OV DJ Engine and its web screen) and `ovdj-desktop-dev` (the desktop app).

## Latency

How long it takes from a command, or a press on the desk, until the sound changes is measured with `bench/latency/measure.py` and
kept in [bench/latency/results.csv](bench/latency/results.csv) (#274). Each run adds one row per action; rows are never changed.

- **Read it:** `median_ms`, `p95_ms` (19 of 20 are faster) and `worst_ms` of `runs` tries. Compare only rows with the same `host`
  and `path`: `monitor` is until PipeWire gives the sound to the output, `cable` is through a real card and a cable back into it, so
  it has the card's own time too. `monitor buffer 256`: with `--buffer 256`, Engine's `[sound] buffer`. `cycle_frames` is how many samples PipeWire handles at a time (48 000 a second). A `+` after the
  commit: measured with changes that were not committed.
- "pfl after arena, same song" is no latency, but how much later the headphones play the same moment than the arena.
- **Run it** on a computer that does nothing else: `bench/latency/build.sh`, then `bench/latency/measure.py --host nuc` (about 8
  minutes). It says `WORSE` for an action that is more than 20 % or 5 ms slower than in the last run on the same host and path.
  While the output's buffer is as long as now (2026-12), the median itself moves by some ms from run to run: measure
  again before you look for a cause.
- `bench/latency/after-merge.sh nuc` is for a timer at night: it measures main if something that matters has changed, and puts the
  rows in a pull request from the branch `latency-results`.

## Accept it by hand

The owner's test, step by step, of everything built so far: [docs/acceptance-test.md](docs/acceptance-test.md).

How the screens are made, and what every mockup and UI change follows: [docs/gui-guide.md](docs/gui-guide.md).

How the parts meet, and the loops among them: [docs/architecture](docs/architecture/README.md).

## Licence

OV DJ is free software under the GNU General Public License, version 3 ([LICENSE](LICENSE)).
