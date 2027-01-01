# The music folder, and what the engine keeps

## The media folder

As in CasparCG, songs are files in one folder on the server, and the server indexes it by itself:

- Every file under the folder ending in `.mp3`, `.flac`, `.ogg`, `.oga`, `.wav`, `.m4a`, `.aac` or `.opus` is a
  clip, named by its path without the extension: `goals/rock-the-rink.mp3` is `goals/rock-the-rink`. Hidden
  files and folders (a leading `.`) are skipped. When two files give the same name, the first in order is used.
- Title, artist and length come from the tags; a file without a title is named after the file. A file that
  can't be read is left out and tried again at the next scan (it may still be being copied).
- The index is cached in the data folder (`media-index.json`), keyed by path, size and modification time, so a
  restart reads only new and changed files.
- The server waits at most 1 s for the folder to be read, then listens and reads on (a first start with a big folder, or
  one on a slow disk). Until then it has the songs of its last run; `PLAY` of one not seen yet is `404`, and lanes do not call
  it missing. The state has `"reading": {"read": 120, "of": 2000}` (new and changed files; `of` 0: not known yet), and STATE gets
  `READING` with the same twice a second. At the end comes `READING {"read": null}`, then `MEDIA` if anything changed,
  and `LOADBG` and `WAITING` of the lanes with songs that came or are not there.
- Files are read without holding up what plays: a song starts at once also while many new ones are copied in.
- The folder is watched: a new, changed or removed file shows within 2 s (scanned once the folder has been
  quiet for 0.3 s, at most 1.5 s after the first change).
- A removed file's clip leaves `CLS`, and lanes that hold it report it `"missing": true`; `PLAY` of it answers
  404 and it stays cued. A file with the same content under another name (now or later) is the same clip,
  renamed: lanes follow it to the new name, and so does a session or a game type saved before, when it is loaded (#383). Their
  files are not written again: the server keeps the old names (`"renamed"` in its state) until another file has one. Content means SHA-256 over the size and the first and
  last 64 KiB, so it is cheap on big files and network shares.
- The sound edge finds a clip's file through the index (`MediaIndex::path`, its `Locate`).

## Saved state

The server saves its state after every change to `DATA/ovcp-state.json`: the lanes (names, RESUME, volume), what
each holds (the cue, the songs waiting behind it, Played), AUTO and its MIX, LOOP, the start and end points, the mixer (master volume, duck, curve per channel), the match's
own values (the OVR game followed; score, period, clock and teams as last set by hand; never names or events from OVR),
what feeds the game time and the match data (`"adapters"`, not part of a session), and the session it came from. The file is written through a temporary file, flushed, renamed over the old one,
and the folder flushed; the last save but one is kept as `ovcp-state.json.bak`. One writer thread is fed the
latest snapshot, so an older one never lands over a newer one.

After a restart the lanes and what they hold are back, but nothing plays until someone presses a button (an AUTO
lane too): a song that was playing (or paused, or covered) is back in its lane as cued at its start point, and
what was cued then goes first among the waiting ones.

Files from before the lane model still load: a lane's `queue` becomes its waiting songs (the first of them the
cue when nothing was cued), and a lane without `auto` gets what the lanes built in then had (Intermission 1-10 and
Break music 1-20 ON with MIX 2000, others OFF). A lane without `loop` (a file from before #46) gets LOOP the same way.

**A damaged file** is kept aside as `ovcp-state.json.broken-TIME` and the backup used; with no usable backup the
server starts with no lanes. Either way every device is told:

    101 WARNING
    {"seq":4,"rev":9,"message":"ovcp-state.json was damaged (…), kept as ovcp-state.json.broken-1766230000; started from the backup of the last save but one"}

on topic `STATE`, and the state in `SUBSCRIBE` and `INFO` has `"warning": "…"` (the last warning, or null) until
the server restarts. A failed save (a full disk) and a damaged session file are warned about the same way.

## The play log

Every song the arena hears in a live session is logged, background music too, for the club's reports to STIM, SAMI and
IFPI. Nothing chooses which plays are told: every play is in the log, and every play is in the export. No device shows anything of
it but an Admin's. Not logged: what is only in the headphones, the microphone, and private sessions (`SESSION PRIVATE ON`).

`DATA/ovcp-play-log.txt` is only added to, one entry a line: the SHA-256 of the entry's JSON, a space, the JSON.

    5f0c… {"n":42,"prev":"91ab…","kind":"play","at":1798052401000,"time":"2026-12-23T20:00:01.000+01:00","run":37,"home":"Norrvik","away":"Hamnstad","lane":"1-60","name":"Home goal","clip":"goals/engine","source":"file","title":"Engine","composer":"A. Writer","isrc":"SEABC1234567","from":0}
    c27e… {"n":43,"prev":"5f0c…","kind":"end","at":1798052431000,"time":"2026-12-23T20:00:31.000+01:00","run":37,"play":42,"heard":30400,"reason":"STOPPED"}

- `kind` is `play`, `end` (of entry `play`: `heard` in ms to the end of its fade, without the time it was paused or covered, and
  why it ended), `game` (a new game begins), `private` or `live` (the log was switched off or on: the gap can be seen). `run` is
  the number of the entry that began the game. `trial` marks a `PREVIEW`. After a power cut a play may have no end.
- `prev` is the hash of the entry before, so an entry that is changed, moved or taken out shows, and where. Entries taken from the
  end show by `DATA/ovcp-play-log.head`, the last entry's number and hash.
- Whoever can write the file can also make it again whole, with a chain that holds. Its last hash is another one then. Every
  export has the last hash; `PLAYLOG VERIFY hash` says whether that entry is still in the log. So keep the reports that were sent.
- The composer (`TCOM`), the record label (`TPUB`) and the ISRC come from the file's tag; they are also in `CINF`. An ISWC is not read.
- OV DJ never deletes from the log, and it is not in a venue's export.

The commands are in [OVCP](../OVCP.md#the-play-log).
