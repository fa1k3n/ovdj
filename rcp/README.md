# rinkdj-rcp

The RinkDJ Control Protocol (RCP) core, draft 0.1: a CasparCG/AMCP-style text protocol. The spec is the
"RinkDJ Control Protocol (RCP) specification" doc.

- `src/line.rs`: lines to commands (quotes, escapes, `REQ`).
- `src/core.rs`: lanes as layers (a higher layer covers a lower one; resume lanes are suspended and come back),
  queues, Played, mixer levels. No network, disk or sound: it takes the time and gives events and audio instructions.
- `src/hub.rs`: replies and framing, `REQ` replies remembered for 60 s, subscriptions, `seq` and `rev`, `HELLO` takeover.
- `src/script.rs` and `tests/sessions/*.rcp`: session files played with a fake clock and fake audio
  (`>` send, `<` expect, `@ +ms` time, `[name]` another screen, `rename`/`missing` for the media scanner).
- `src/media.rs` (feature `media`): the media folder scanner, its cache and the watcher.
- `src/config.rs` (feature `server`): `rinkdj.toml`.

Try it by hand (fake audio):

    cargo run -p rinkdj-rcp --features server                      # demo clips; then: nc 127.0.0.1 5270
    cargo run -p rinkdj-rcp --features server -- --media ~/Music/rink   # the clips in a folder

Options: `--config FILE`, `--media DIR`, `--data DIR`, `--listen ADDR:PORT`. They override the config file.

Not built yet: the real audio engine behind it, WebSocket, LANE/SESSION/MATCH/LOCK/BEGIN (answered 501).

## The media folder

As in CasparCG, songs are files in one folder on the server, and the server indexes it by itself:

- Every file under the folder ending in `.mp3`, `.flac`, `.ogg`, `.oga`, `.wav`, `.m4a`, `.aac` or `.opus` is a
  clip, named by its path without the extension: `goals/rock-the-rink.mp3` is `goals/rock-the-rink`. Hidden
  files and folders (a leading `.`) are skipped. When two files give the same name, the first in order is used.
- Title, artist and length come from the tags; a file without a title is named after the file. A file that
  can't be read is left out and tried again at the next scan (it may still be being copied).
- The index is cached in the data folder (`media-index.json`), keyed by path, size and modification time, so a
  restart reads only new and changed files.
- The folder is watched: a new, changed or removed file shows within 2 s (scanned once the folder has been
  quiet for 0.3 s, at most 1.5 s after the first change).
- A removed file's clip leaves `CLS`, and lanes that hold it report it `"missing": true`; `PLAY` of it answers
  404 and it stays cued. A file with the same content under another name (now or later) is the same clip,
  renamed: lanes and queues follow it to the new name. Content means SHA-256 over the size and the first and
  last 64 KiB, so it is cheap on big files and network shares.
- `MediaIndex::path(clip)` gives the file a clip plays from, for the audio engine.

### Proposed spec addition: the `MEDIA` event

Topic `STATE`. Sent when the media folder changed:

    101 MEDIA
    {"seq":7,"rev":12,"added":["goals/2027/rock-the-rink"],"removed":["pause/old"],"renamed":[{"from":"goals/rock-the-rink","to":"goals/2027/rock-the-rink"}]}

- `added`: clips new in `CLS` (new files, files back again, the new names of renamed files) and clips whose
  file changed (ask `CINF` again).
- `removed`: clips whose file is gone; they are missing now.
- `renamed`: the old name has left `CLS`; everything that held it now holds the new name.

After it, each lane holding a renamed, missing or returned clip sends `LOADBG` (its cue) and `QUEUE` again.
A cue or queue entry whose file is gone carries `"missing": true` in `LOADBG`, `QUEUE` and `INFO`; the key is
left out otherwise.

## rinkdj.toml

The server's settings, in the spirit of `casparcg.config`. Every key may be left out; command-line options
override the file. `rinkdj.example.toml` shows them all. Unknown keys are an error, so typos don't pass.

| Key | Default | |
|---|---|---|
| `paths.media` | none | The media folder. None: a few demo clips. `--media` |
| `paths.data` | `$XDG_DATA_HOME/rinkdj` or `~/.local/share/rinkdj` | The server's own files (the media index cache). `--data` |
| `rcp.address` | `127.0.0.1` | The address RCP listens on; `0.0.0.0` for other computers. `--listen` |
| `rcp.tcp_port` | `5270` | RCP over TCP. `--listen` |
| `rcp.ws_port` | `5271` | RCP over WebSocket (not built yet). |
| `[[channel]]` `id`, `output` | none | The sound output of each channel (not used yet). |
| `spotify.client_id` | none | The Spotify app the server plays through (not used yet). |
