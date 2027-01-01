# Setting up a venue

## default.toml: the venue

As in CasparCG, the server's setup describes the **venue**, and nothing is built in. The **game type** (the lanes
and what is prepared in them) is not a server setting: a device loads it ([`GAMETYPE LOAD`](../OVCP.md#game-types)), and
the server keeps it in its saved state.

| | What | Where | How it changes |
|---|---|---|---|
| Venue | Channels and their outputs, ports, the media folder, OVR, the Spotify app | `default.toml` on the server | Edit the file and restart Engine |
| Game type | Lanes, what they hold, AUTO/MIX/LOOP/RESUME | Loaded from a device | OVCP commands while the server runs |

- The server reads `$XDG_CONFIG_HOME/ovdj/default.toml` (`~/.config/ovdj/default.toml`) at startup;
  `--config FILE` reads another file instead (which must be there). There is no OVCP command to load a setup:
  changing channels or outputs needs a restart.
- A mistake in the file stops the server at start, with exit code 78 and what is wrong last in the log. The user service then does not
  start it again (#451); after every other fault it does, 2 s later, for as long as it takes: a crash in a game, a taken port, an
  output or a media folder that is not there yet.
- **Nothing built in.** Without the file, or with a file that has no `[[channel]]`, the server starts with no
  channels and no lanes, opens no sound device, and says so in its log and in [the state](../OVCP.md#the-state) (`setup`).
- `[[channel]]` tables make the channels: `id` (1 and up, each once), its sound outputs (`output = "name"`, or
  `outputs = [{ name = "…", muted = true }, …]`; see [Sound outputs](#sound-outputs)) and `mono`. Any number of channels:
  channel 3 and up work.
- **The operator's headphones** (#215): `[pfl]`, with `outputs` as a channel's and `blend`; see [the headphones](../OVCP.md#the-headphones-pfl).
  They need outputs of their own: one that a channel has too stops the server at start.
- **The desks are an output** as a sound card is: `{ network = "desks" }`, on `[pfl]` or on a channel (then a desk hears what the
  arena does). It is one output, so only one of them has it. See [Sound over the network](network-sound.md).
- **No lanes in the file.** They come from the game type, or from the saved state: a saved state's lanes win over
  a fresh start, so after a restart the lanes are back; only a new state starts with none. Lanes saved on a
  channel the venue no longer has are left out, with a `WARNING`.
- **Channels have no priority between them.** Priority is between the layers within a channel. Channels on the
  same output are mixed, each with its own master volume and duck. The one exception: Spotify plays one track at
  a time, so a Spotify track on one channel ends one on another (see [Spotify](../OVCP.md#streaming-spotify)).
- An invalid file stops the server at start with an error that names the line and the key. Unknown keys are an
  error, so typos don't pass. Every key may be left out; command-line options override the file.
  `default.example.toml` shows them all (channels 1 and 2 on the default output), and can be used as it is.

The state in `SUBSCRIBE` and `INFO` has `"setup": {"file": "/home/op/.config/ovdj/default.toml", "message": null}`:
the file the venue came from (null: none), and, when it set up no channels, a message for the devices to show
instead of an empty page (`"No channels set up: add [[channel]] to … and restart Engine"`). `LANE ADD` on a
channel the venue lacks is `401 LANE ERROR channel 3 is not in Engine's setup (default.toml)`.

| Key | Default | |
|---|---|---|
| `paths.media` | none | The media folder. None: a few demo clips. `--media` |
| `paths.scripts` | `~/.config/ovdj/scripts` | The venue's own [scripts](automation.md). `--scripts` |
| `paths.data` | `$XDG_DATA_HOME/ovdj` or `~/.local/share/ovdj` | The server's own files (the media index cache). `--data` |
| `ovcp.address` | `127.0.0.1` | The address TCP and WebSocket listen on; `0.0.0.0` for other computers. `--listen`, `--ws` |
| `ovcp.tcp_port` | `5270` | OVCP over TCP. `--listen` |
| `ovcp.ws_port` | `5271` | OVCP over WebSocket. `--ws` |
| `ovcp.origins` | `[]` | Web pages (`"http://host:port"`) that may open the WebSocket besides the server's own pages and pages on its machine |
| `[[channel]]` `id`, `name`, `output` or `outputs`, `mono` | none | The venue's channels, what the devices call them (`Channel 1`), their sound outputs (each with `name`, or `network = "desks"`, and `muted`) and mono (`false`). No channels: no lanes |
| `[pfl]` `outputs`, `blend` | no table | The operator's headphones: their outputs, and how much of the arena is mixed in at the first start (`0.0`). No table: none |
| `[sound]` `buffer` | about 2048 | How many samples an output is handed at a time, see [Sound outputs](#sound-outputs) |
| `[mcp]` `enabled`, `address`, `port`, `gametypes` | `false`, `127.0.0.1`, `5272`, none | A language model that helps to plan, see [MCP](mcp.md) |
| `[notice]` `url`, `arena`, `language`, `format` | none, none, `"en"`, `"text"` | Who is told when something goes wrong, see [Notices](#notices) |
| `spotify.client_id` | none | Read, and not used: the app's Client ID is set in Setup › Spotify (`STREAMING SPOTIFY APP`) or with `--spotify-client-id`, and kept in DATA/spotify |
| `[gametime.ovr]` | no table | OVR feeds the game time (score, period, clock, penalties) at the first start, before there is a saved state (feature `ovr`); later starts keep what `MATCH GAMETIME` set. `--ovr`: both |
| `[gametime.gpio]` | no table | The arena's scoreboard on a GPIO of this computer (#533): `pin` (`27`, the GPIO's number), `running` (`"low"`: the level while the clock runs, or `"high"`), `debounce` (`20` ms), or `file`, a file with `1` while the clock runs, else `0`, in place of a pin. Read at every start, as it says what is wired; alone it also feeds the game time at the first start. The engine's user has to be in the group that may read the GPIOs (`gpio`) |
| `[matchdata.ovr]` | no table | OVR feeds the match data (events, line-ups); `MATCH MATCHDATA` |
| `ovr.district` | `15` | The district whose games `MATCH GAMES` lists, its number on the site; 15 is Stockholm |
| `ovr.game` | none | The game to follow at the first start, before there is a saved state, its id on the site; later starts keep what `MATCH GAME` chose. `--game`: at every start |
| `[gametime.profixio]`, `[gametime.genius]`, `[matchdata.…]` | no table | As with `ovr`, from another site (#467); all tables name the same one |
| `profixio.organisation` | `"SHF"` | The federation whose games are listed: `SHF` (handball) or `SBBF` (basketball) |
| `profixio.club`, `profixio.venue` | none | Only this club's games, or this hall's: their numbers on the site |
| `genius.competitions` | `[48974, 49288]` | The leagues whose games are listed; new numbers each season |
| `profixio.game`, `genius.game` | none | As `ovr.game` |

One adapter feeds each section. One that the server does not have, or a second one for a section (but for the scoreboard), stops the server at the start.
A file from before the sections, with `[ovr] follow = true`, still means both.

## Notices

`[notice]` names an address that is told when something goes wrong while nobody looks at a screen. Without it nothing is sent.

```toml
[notice]
url = "https://ntfy.sh/a-long-name-nobody-guesses"
arena = "The Ice Hall"
```

With [ntfy](https://ntfy.sh) it comes to a phone: install its app and subscribe to the same name. Whoever knows the name can read what is
sent there and send to it, so choose a long one; the server never writes it to its log. `format = "json"` is for a webhook: an object
with `text`, `arena`, `what` (the message's ID) and `time`. `language` is `"en"` or `"sv"`.
A portable kit opens no connection to other devices on its networks (#918), so there the address has to be on the internet.

| What happened | `what` |
|---|---|
| The server started again without having been stopped: a crash, or a power cut | `notice.crash` |
| An output that worked is lost | `notice.output` |
| OVR stopped answering while the game it follows is played | `notice.ovr` |
| A script failed and was switched off | `notice.script` |

A notice has the arena's name, the time and what happened, and never a song or a person. The same is not told again within 10 minutes. One
that does not get through, as when the network is gone too, is tried 5 times over about a quarter of an hour. The crash is known by the
file `running` in the data folder, which a proper stop takes away. A server that nobody starts again tells of nothing.

## Sound outputs

Each channel plays on one or more outputs, as CasparCG's consumers: its mix goes to every one of them.

```toml
[[channel]]
id = 1
mono = true            # both sides of a song to one: for a PA that takes one cable
outputs = [
  { name = "alsa_output.usb-Focusrite_Scarlett_2i2_USB-00.analog-stereo" },
  { name = "default", muted = true },     # a standby: open and in step, but silent
]

[[channel]]
id = 2
output = "default"     # one output: the same as outputs = [{ name = "default" }]
```

- **Names.** `default` is the system's default output. Any other is a device as `ovdj-engine --list-outputs`
  prints it: its id (first, stable over reboots and re-plugging: use this one) or its description in brackets
  (`Scarlett 2i2 USB`; the server keeps the id it stands for). The list comes from the sound server (PipeWire or
  PulseAudio, through cpal's PulseAudio host), so a connected Bluetooth speaker is there (`bluez_output.…`); on a
  machine without a sound server it is ALSA's devices. A name that is no output stops the server at start with
  the list of outputs found, unless it looks like an id (`alsa_output.…`, `bluez_output.…`): a device that is
  not plugged in yet starts `missing`.
- **Every output is opened at start**, so a missing standby shows before the game. Channels that name the same
  device are mixed into one stream there, each with its own master volume and duck.
- **A muted output gets silence, not nothing**: its stream stays open (a Bluetooth speaker stays connected) and
  the song moves on there too, so unmuting it makes the music heard from where it is, with no restart.
- **Health per output**: `ok`, `missing`, `lost`; a missing or lost output is tried again every 2 s, and as soon as its
  device is there again (looked for every 0.5 s), and comes back on
  the same device. A device that goes from the sound server's list is `lost` within half a second, even when the
  sound server moved its stream elsewhere without a word. The channel is heard while one unmuted output is `ok`.
- **How quick** (#279): `[sound] buffer = 256` hands an output that many samples at a time (64 to 8192; left out about 2048, as
  before). Fewer is quicker from a press to the sound: on the NUC about 190 ms with 2048, 50 ms with 512, 30 ms with 256 (#274);
  too few for the computer, and it crackles. The arena's songs in the headphones (`MIXER … PFL ON`, `PFL BLEND`) are then closer to
  the arena too: about 20 ms behind instead of 50 to 80. A device that does not take the number plays with the usual one, and the log
  says so.
- **Gaps** (#279). When the computer is late with the next samples the sound has a gap. The server notices it, for each of the
  computer's own outputs: a line in its log, and `"dropouts": n` for the output in `OUTPUT` and the state, how many since the start
  (left out while there is none). At most one is counted a second. If they come, make `[sound] buffer` larger.
- **No automatic fallback.** The server never unmutes, mutes or moves an output by itself: a device does (#60).
- **Drift.** Each device has its own clock, so two outputs of a channel drift apart a little over a game (a few
  ms): fine for a standby, not meant for two speaker systems in step. A Bluetooth output is about 0.2 s behind a
  wired one.
- **Spotify** plays on its channel's outputs as a file does: its tapped sound is one more voice of the channel.
- **The server's own sound only.** Other programs and system notifications are not OV DJ's business: keep them
  off the PA's output (another default output, or notifications off).
- Changing outputs means editing `default.toml` and restarting; a mute set over OVCP lasts until the next start.

The commands are under [Levels and outputs](../OVCP.md#levels-and-outputs).

**Bluetooth.** Ask the venue for an AUX or microphone input first: a cable is safer.
- The delay is about 100–250 ms with SBC: fine for music, barely noticeable on a horn.
- Pair and trust the speaker once (`bluetoothctl`: `pair`, `trust`, `connect`); the server then finds it by name
  whenever it is connected. Another phone that connects to a venue's speaker takes it over: say so to the venue.
- On a server without a screen, WirePlumber's seat monitoring must be off, or Bluetooth audio does not work
  without a desktop login: `~/.config/wireplumber/wireplumber.conf.d/51-bluez-no-seat.conf` with
  `wireplumber.profiles = { main = { monitor.bluez.seat-monitoring = disabled } }`, and user lingering
  (`loginctl enable-linger`, #13).
