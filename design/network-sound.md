# Sound over the network: where it joins the mix (#160, for #90 and #158)

> Since #215 the headphones are no channel of `default.toml` but a bus of their own, `[pfl]`, and the desks are an output that
> either may have. What follows is the design of #90 as it was made; `ovcp/docs/network-sound.md` says how it is now.

Written after reading the server whole (2026-12-22), before either is built. #90 sends the headphone mix from the box to a
desk; #158 sends the speaker's voice from a desk to the box. Nothing here is built yet, and no delay below is measured
unless it says so.

## The mix as it is

```
file ─ Splice ─ amplify (loudness, GAIN) ─┐
                                          ├─ Mixed (fade × volume × duck × master) ─ Mono? ─ Tee ─┬─ Leg (mute) ─ output 1
Spotify ─ tap ─ Pcm ─ PcmSource ──────────┘                                                      └─ Leg (mute) ─ output 2
```

One such line per playing song (`ovcp/src/speakers.rs`). Four facts decide the rest:

1. **There is no finished mix of a channel anywhere.** The legs of all songs meet in the output's own mixer, on the sound
   card's callback. What is sent to a desk has to be mixed for it.
2. **The leg that asks first moves the song on**; the others take the same samples from a queue of at most half a second, and
   the oldest go when it is full. A leg with a clock of its own that runs fast would pull the arena's song ahead, and in the
   end make it skip.
3. **Duck and master are in each song's own gain**, not on the channel. Something that is not a song is not ducked by itself.
4. **A desk talks to the server in lines of text over TCP.** That connection cannot carry sound, and must not wait for it.

## One connection for sound

A second one beside the commands: a WebSocket at `/sound` on the server's web port, binary frames, Opus at 48 kHz, for both
directions. It opens with the token the desk was paired with, and belongs to that desk. A button is never behind a queue of
sound, and losing the sound leaves the commands alone. Sound that cannot be sent at once is thrown away, never queued.

## #90: the headphone mix to a desk

**Where:** a new kind of output beside the sound cards. In `speakers.rs` an output is a `Dev` with a `Stream`, and `Stream::add`
takes a leg. A `NetStream` is one more: a mixer of its own, read by a clock of its own every 20 ms, and encoded for the desk
that listens. Mute, fades, crossfades, levels, loudness and an output that comes and goes work for it as they do for a card.

- **The headphones are a channel** of `default.toml` with a mark, as #90 says. Its outputs are the box's headphone jack, the
  desk that listens, or both. All its controls are ordinary commands from the desk, so they are the same for both.
- **What the arena hears, blended in:** the arena's songs get one more leg each, on the headphones' output, with a level (the
  slider) where a leg has only mute today. That leg must **only follow**: it takes what the arena's legs have pulled and plays
  silence when there is nothing, so it can never move the arena's song (fact 2).
- **It does not count as an output of the arena.** With the arena's card gone and only the desk listening, the channel is
  still without sound: the banner, and `Core::replay` when the card is back, go by the cards alone.
- **Spotify never gets a leg on it**: its rules do not let the sound be passed on. `Speakers::voice` and `dev_up` both have to
  leave it out, by a mark on the voice (not `ear.measured`, which means something else). On the box's own jack it may be heard.
- **Spotify in the headphones must never stop the arena's.** Today a Spotify song that starts ends one on another channel
  (`end_spotify_elsewhere`). For the headphones' channel the core has to refuse instead.

**In the core:** Announce, Stop music and Stop now leave that channel out, and a desk that goes away ends what only it heard.
**On the desk:** a small buffer (about 100 ms; being late does not matter here), and the output chosen in Settings.

## #158: the voice to the box

**Where:** a voice of its own on the arena's channel, not a lane: it has no song, no place in a list, and covers nothing. It goes
through `Speakers::voice`, so it gets a leg on every output of the channel, the standby and mono included, and one on an output
that comes back.

```
desk's microphone ─ gate ─ Opus ─ /sound ─ decode ─ short buffer ─ Mixed (its own level × master) ─ Mono? ─ Tee ─ the outputs
```

- **Above the ducked music** without more work: duck is in the songs' gain (fact 3), so the voice only leaves it out.
- **The source** is like Spotify's (`Pcm::push_live` with `PcmSource`: silence when nothing has come, the oldest dropped when
  too much has), but in steps of a frame: `PcmSource` takes 2,048 samples at a time, 21 ms.
- **Left out of the headphone mix:** the speaker would hear themselves late.
- **Ducking belongs to the talking:** the server ducks when a desk begins to talk and brings the music back when it stops, when
  its connection goes, or when no sound has come for 300 ms. A desk that crashes must not leave the music at 20 %.
- **One desk at a time**, paired and with full rights; the state says which, for every screen.

**The delay, under 50 ms, is the hard part.** An estimate to check, not a promise:

| Step | About |
|---|---|
| Microphone buffer | 10 ms |
| Opus, 10 ms frames | 12 ms |
| Network, wired or good Wi-Fi | 1–5 ms |
| Buffer against uneven arrival | 10–20 ms |
| The box's output buffer | not known: the server takes the system's default today |

**Measured (2026-12-23, built):** see the end.

Two things can break it. The output buffer may need a fixed, smaller size, which affects all playback. And over TCP a lost
packet holds back all after it, often for longer than the whole budget: fine on a cable, not on busy Wi-Fi. If the first
measurement shows that, the voice goes over UDP, encrypted with a key handed out on the paired connection.

## The order to build it in (recommended)

1. **Measure** the voice's delay with a bare test: microphone to `/sound` to the output, on a cable and on the arena's kind of
   Wi-Fi. It decides WebSocket or UDP, and the output buffer.
2. **The headphones' channel on the box's own jack**: the mark, the core's rules, listening to a song. No network.
3. **The leg with a level that only follows**: the arena in the headphones. Its test: a follower that reads too fast, too slowly
   or not at all leaves the arena's samples as they were.
4. **`/sound` and `NetStream`**: the same mix on a desk.
5. **The voice**: talking, ducking and its ends, who talks, then the gate, the meter and the delay shown on the desk.

## For the owner, before step 4

- **A plain connection can be listened to** by others on the arena's network, as the commands can today. For music that hardly
  matters; for a microphone it might. Encrypting waits for #148 (the box's own HTTPS name) unless it is wanted sooner.
- **Which channel the voice goes to**, when a venue has several: recommended is the one with the music, with a choice in Setup.

## The voice as it was built (#158), and what was measured

The music's output buffer is 50 ms, which is the whole budget. Making it shorter would touch all playback, so the voice has a
stream of its own on the same card (2 × 5 ms). Opening that makes the sound server work in shorter steps, and the music skipped
about 5 ms; so it is opened once and kept.

From a virtual microphone to a virtual loudspeaker, both recorded in one file, server and desk on one computer. The "network" is
Linux's `netem` on the loopback; TCP throughout.

| Network | Measured | Heard |
|---|---|---|
| none | 38 ms (the first word 50 to 55) | clean |
| 5 ± 5 ms each way | 47 ms | clean |
| 5 ± 5 ms and 2 % lost | 78 ms, at worst 92 | in 6 s: gaps of 10, 18 and 228 ms |

So a WebSocket is good enough on a cable and on Wi-Fi that loses little. On Wi-Fi that loses packets the voice is late and has holes: TCP waits about 200 ms before it sends a
lost packet again. After 300 ms the server ends the talking, and the desk asks again while Announce is held. There UDP would help. Real Wi-Fi, a real microphone and a real sound card are not measured yet.
