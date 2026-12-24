# A lane hands over to another (#220)

A goal song carries the celebration; while the players line up it goes over into the background track: by a crossfade, or
beat on beat, as a DJ mixes. This says how it is built and which library stretches the songs. Only what is said to be
measured has been.

## Which library stretches a song

Tried on the NUC (Core i7-8559U), 2026-12-23: one stereo song at 48 kHz, 8 % faster and 8 % slower, 10 ms at a time as a
sound card asks for it, on one core. The song was made up: drums at 125 a minute over a bass and a chord, and for the notes
a chord of nine steady ones. "Longest" is the work of the longest single part, which must be done before those 10 ms are over.

| | Load, one core | Longest | A drum's attack over the 10 ms before it | A steady note wavers | Licence |
|---|---|---|---|---|---|
| The song itself | | | 31 dB | 0 % | |
| **Signalsmith Stretch 1.3.1**, work spread | **3.9 %** | **0.5 ms** | **25 dB** | **1.7 %** | MIT |
| Rubber Band 4.0.0, finer | 17 % | 24 to 35 ms | 27 to 28 dB | 5 % | GPL 2+ |
| Rubber Band 4.0.0, finer, short window | 5.9 % | 8 to 9 ms | 19 to 23 dB | 18 % | GPL 2+ |
| Rubber Band 4.0.0, faster | 5.7 % | 1.6 ms | 12 to 13 dB | 50 % | GPL 2+ |
| SoundTouch 2.4.0 | 0.6 % | 0.4 ms | 31 dB | 16 % | LGPL 2.1+ |

- Rubber Band is Fedora's package; built from its single file, with its own FFT, the finer engine took 22 %.
- Rubber Band's finer engine has the sharpest drums of those that keep a note whole, but does its work in lumps of two or three
  times the 10 ms there are, and a Raspberry Pi 4, several times slower, could hardly do it at all.
- SoundTouch cuts and pastes: the drums are perfect but moved by up to 7 ms, and held notes waver.
- **Chosen: Signalsmith Stretch.** Every beat within 1 ms of where it should be, an even load, and three header files that need
  nothing else, on Linux, ARM and Windows alike. Its Rust crate makes its bindings with clang at every build; ours are seven
  functions written by hand (`stretch/`), so nothing new is needed to build.

In OV DJ's own code: `cargo run --release -p ovdj-stretch --example load` gives 4.3 % of one core, 0.44 ms for 10 ms of
sound and 1 in 100 over 0.54 ms, on a NUC busy with other work. **On a Raspberry Pi 4 it is not measured yet**; run the same
line there. At a quarter to a fifth of the NUC's speed it would be about 20 % of a core.

## How a stretched song is played

`Warp` (`stretch/src/lib.rs`) gets the song and a list of its moments, each with when it is to be heard. Between two of them it
goes evenly, so a song follows another one beat by beat, also when a live drummer drifts. After the last moment 40 ms go over
into the song itself: from there it is the file's own samples, and costs nothing.

The stretcher is about 150 ms behind what it reads. That is worked off when the song is made ready, on the sound thread, and
not in the sound card's callback.

## What is planned

1. **This:** the library and `Warp`.
2. **Where the beats are:** measured with the loudness, kept in the media index.
3. **The hand-over in RCP:** `LANE SET ch-layer THEN ch-layer MIX ms`, `… BEAT n`, `… OFF`; `PLAY ch-layer THEN`; and a shortcut
   that starts several lanes with one press. In game types and sessions.
4. **Beat on beat** (done; between the songs of the kit each clear hit is within 2 ms): the song that comes in is ready and silent, and starts on a beat of the one that goes, counted by that song's
   own samples and not by a clock. Past ±8 %, with a Spotify song, or where no beat is known: a crossfade, and the screens say so.
5. **OV DJ Desktop, the Stream Deck and the web screen** (done; pictures in `design/ux/220-*.png`).
6. **The decision is a script's (#335).** The engine asks the automation about a minute before a song ends (`song_ending`), and at
   once when it fails. What `ovdj.handover` says is kept for the lane (`armed` in `core.rs`) and done at the out point as before, so
   the timing is not Lua's. The lane's `then` is a copy of what its instance does, for what must be known earlier: a Spotify song
   made ready, whether the beats match, the chip. The hub keeps the two the same, whichever was changed.
