# Decisions

An ADR (architecture decision record) is one page about one decision: why it was needed, what was decided, and what follows from it.
They are here so that nobody has to find a decision again, or undoes it by mistake because the reason was only in a chat.

| | Decision | Status |
|---|---|---|
| [0001](0001-nothing-built-in.md) | Channels come from `default.toml`, and nothing is built in | accepted |
| [0002](0002-channels-need-a-restart.md) | Channels are the venue's setup, and are not reloaded while the engine runs | accepted |
| [0003](0003-game-types-belong-to-the-screen.md) | Lanes, playlists and game types are loaded by a device | accepted |
| [0004](0004-channels-have-no-priority.md) | A channel is a way out, with no priority between channels | accepted |
| [0005](0005-standby-is-a-muted-output.md) | The standby is a muted output, and a device switches to it | accepted |
| [0006](0006-stream-deck-in-the-client.md) | The Stream Deck belongs to the client, not to the engine | accepted |
| [0007](0007-lanes-are-layers.md) | OVCP is layered: a lane is a layer, and a higher one covers a lower one | accepted |
| [0008](0008-no-commands-for-the-wrestling-card.md) | The card of a wrestling show gets no OVCP commands of its own | accepted |
| [0009](0009-no-music-when-the-arena-clock-stops.md) | No music starts by itself because the arena's clock stops | accepted |
| [0010](0010-browsers-for-spotify.md) | Spotify plays through Firefox on x86_64 and Chromium on aarch64 | accepted |
| [0011](0011-releases-are-signed-by-hand.md) | The owner signs releases by hand, and CI signs nightly builds | accepted |
| [0012](0012-box-meters-read-the-output.md) | The box's level meters read its sound output, not OVCP | accepted |
| [0013](0013-spotify-is-not-for-games.md) | Spotify is not for games, and no business music service is built in | accepted |
| [0014](0014-every-screen-pairs.md) | Every device pairs, also on the box's own Wi-Fi | accepted |
| [0015](0015-web-runs-a-game-desktop-prepares.md) | OV DJ Web runs a game and sets up a box; OV DJ Desktop also prepares | accepted |
| [0016](0016-how-a-device-gets-in.md) | How a device gets in to a box: encrypted, by PIN, QR code or password, and for how long | accepted |
| [0017](0017-spotify-on-a-box.md) | Spotify plays on a box, and the login belongs to the device that made it | accepted |
| [0018](0018-output-level-is-a-choice.md) | The box's output level is a choice, not a slider | accepted |
| [0019](0019-health-stays-on-the-box.md) | The box's health stays on the box, and its headphones are the network to the desks | accepted |
| [0020](0020-a-box-takes-its-owners-key.md) | A box takes updates signed with its owner's key, beside ours | accepted |

## Rules

- **Read them before you change the architecture**, the protocol, or what belongs to the engine and what to a device.
- **An accepted decision is not changed by the way.** Write a new ADR that supersedes it, and let the owner accept it.
- The owner accepts a decision, by merging the pull request that has it as `accepted`.
- An ADR says why. How it works now is in [the protocol](../../ovcp/OVCP.md), [the engine's pages](../../ovcp/README.md) and [the architecture](../architecture/README.md), and what it must do
  in [requirements/](../../requirements/README.md). When they disagree with an accepted ADR, one of them is wrong: ask.

## Numbers and names

Copy [template.md](template.md) to `NNNN-short-title.md`, with the next free number in four digits, and add it to the table above. A number is
never used again, also when the decision no longer holds.

| Status | Meaning |
|---|---|
| proposed | Written, and the owner has not decided |
| accepted | It holds |
| superseded by NNNN | It no longer holds. The page stays, and points to the one that took its place |

Facts that become old, such as "not built yet", are corrected in place. The decision itself is not.
