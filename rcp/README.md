# rinkdj-rcp

The RinkDJ Control Protocol (RCP) core, draft 0.1: a CasparCG/AMCP-style text protocol. The spec is the
"RinkDJ Control Protocol (RCP) specification" doc.

- `src/line.rs`: lines to commands (quotes, escapes, `REQ`).
- `src/core.rs`: lanes as layers (a higher layer covers a lower one; resume lanes are suspended and come back),
  queues, Played, mixer levels. No network, disk or sound: it takes the time and gives events and audio instructions.
- `src/hub.rs`: replies and framing, `REQ` replies remembered for 60 s, subscriptions, `seq` and `rev`, `HELLO` takeover.
- `src/script.rs` and `tests/sessions/*.rcp`: session files played with a fake clock and fake audio
  (`>` send, `<` expect, `@ +ms` time, `[name]` another screen).
- `src/sound.rs`: the sound edge. It carries out the core's audio instructions: a voice per lane, fades as gain
  ramps, pause and resume with fades, duck × lane volume × master volume. Clip names go to files through `Locate`
  (`Folder` for now; the media scanner's index later). The device is behind a trait: rodio with feature `sound`,
  a fake in the tests.
- `src/server.rs` (feature `server`): TCP (5270) and WebSocket (5271, `/rcp`) on one hub.

Try it by hand (fake audio, demo clips):

    cargo run -p rinkdj-rcp --features server     # then: nc 127.0.0.1 5270, or a WebSocket to ws://127.0.0.1:5271/rcp

With sound, the clips being the files in a folder (`goals/a` is `DIR/goals/a.mp3`, or `.flac .ogg .wav .m4a .opus`):

    cargo run -p rinkdj-rcp --features server,sound -- --sound --media DIR

Not built yet: the media scanner (#6), Spotify in the sound edge (a `spotify:` clip ends `FAILED` with `--sound`),
LANE/SESSION/MATCH/LOCK/BEGIN (answered 501).

## Proposed additions to the spec

**The sound output.** The server says how each channel's sound output is, so every screen can warn the operator:

    101 OUTPUT
    {"seq":7,"rev":12,"channel":1,"output":"lost","error":"The sound output stopped: …"}

on topic `STATE`, when it changes. `output` is `ok`, `missing` (no device found yet; tried again every 2 s),
`lost` (the device went away while running; tried again every 2 s) or `off` (no sound on purpose, as without
`--sound`). `error` is what went wrong last, in words for the operator, or null. The channel's state in
`SUBSCRIBE` and `INFO` (all, or a channel) has the same as `"output": {"state": "ok", "error": null}`. When the
output comes back, the lanes that were playing start again where the clock says they are; paused lanes come back
paused, covered lanes stay covered.

For now every channel plays on the default output, so channel 2 reports the same as channel 1.

**A song that cannot play** (no file, or one that cannot be decoded) ends `END … FAILED` at once, and the next
song is cued but not started, as the core already does.

**WebSocket framing.** A text message holds one or more complete lines (`\r\n` or `\n`). The server sends what
one command or tick gives a screen as one message, so a `101` and its JSON always arrive together.
