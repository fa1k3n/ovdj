# Requirements

One file per area. A requirement is never closed or deleted.

| Status | Meaning |
|---|---|
| Draft | Written, not yet agreed |
| Approved | Agreed, not yet built |
| Implemented | Built, verification not yet passed |
| Verified | Verification (T, I, D or A) has passed |
| Deprecated | No longer applies. Keep the row and name the replacement ID if there is one |

IDs are stable. Never reuse an ID. Priority: M must, S should, C could. Verification: T test, I inspection, D demonstration, A analysis.

| File | Area |
|---|---|
| [01-se-sessions.md](01-se-sessions.md) | Sessions: saving and loading the setup and game of each team |
| [02-dc-desktop-client.md](02-dc-desktop-client.md) | Desktop client: the Qt controller |
| [03-sp-spotify.md](03-sp-spotify.md) | Spotify: playing Spotify tracks in the engine |
| [04-sd-stream-deck.md](04-sd-stream-deck.md) | Stream Deck: the Stream Deck XL as a controller |
| [05-rw-rcp-web.md](05-rw-rcp-web.md) | RCP web screen: the browser screen over RCP |
| [06-rp-rcp-protocol.md](06-rp-rcp-protocol.md) | RCP server: lanes, the lane model, mixer, connections, pairing, saved state, sessions, media, sound output, match and OVR, Spotify |
