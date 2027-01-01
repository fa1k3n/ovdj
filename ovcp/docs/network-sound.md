# Sound over the network

With `--sound` the web port also has `/sound`, a WebSocket of its own: a command never waits behind sound. It carries what
`{ network = "desks" }` plays (the headphones, or a channel of the arena) to desks, and a desk's microphone to the arena, each on a connection of its own. `HELLO`'s reply says on which
port (`"sound":5271`; over an encrypted connection to a box, its encrypted port). A desk sends one text message, `{"token":"…"}`, its token from pairing, as a DJ or an Admin (on the server's
own machine none is needed), and gets `{"ok":true}`, or `{"error":"not paired"}` and the end. Sound
is in binary messages: a kind (1 byte), a number (4 bytes, the low one first), and what it carries.

| Kind | From | |
|---|---|---|
| 1 | server | what the desks hear: packet *number*, its Opus (48 kHz, both sides, 20 ms) |
| 2 | desk | packet *number* has come |
| 3 | desk | the speaker's voice: packet *number*, its Opus (48 kHz, one side, 10 ms) |
| 4 | server | voice packet *number* has come, and is heard in so many µs (4 bytes; all ones: on no output) |

A desk answers every packet. With 15 unanswered (300 ms) the server leaves packets out until it hears from the desk again, so what
is heard is never far behind. A desk silent for 5 s is gone. The desks' output is `off`
while none listens (its JSON has `"network":true`); when the last one leaves and the headphones have no other, what was listened to ends. **Spotify is never sent**:
its rules do not let its sound be passed on. The connection is not encrypted (#148).

## The microphone

(#158) A connection for talking says so in its first message: `{"token":"…","voice":true}`, for which a Volunteer is enough (and `"name"` on
the server's own machine, where no token is needed). Then:

- `{"talk":true,"duck":0.2}`, and `"channel":n` for another than the arena's first. Reply `{"talk":true}`: the music of every
  channel goes down to `duck` in 300 ms, and what the desk sends is heard. Or `{"talk":false,"by":"tablet"}`: someone else talks.
- `{"talk":false}`: over, and the music comes back in 800 ms to what it was. A desk that is gone, forgotten, or sends nothing for
  300 ms has the same end (the last is told `{"talk":false}`), so it sends silence too while nobody speaks.
- The state in `SUBSCRIBE` and `INFO` has `"talking":{"screen":"laptop","channel":1}` meanwhile, and `101 TALK` with the same says
  when it begins and ends (`"screen":null`).

The voice is as loud as the channel's master volume says and is not ducked. It has a short stream of its own on each output
(PipeWire or PulseAudio), about 40 ms from microphone to loudspeaker on a cable. When the first desk with a microphone comes that stream is opened,
and the music may skip a few ms, once. A sound card used without a sound server may take only one stream: then the voice goes
among the music, about 40 ms later.
