# MCP: planning with a language model

The engine can be an [MCP](https://modelcontextprotocol.io) server, so that a language model such as Claude helps to set up and plan a
show: "make a game type for an F14 game", "put more rock in Break music". It is **off** until `default.toml` says otherwise:

```toml
[mcp]
enabled = true
```

Restart the engine; its log says where it listens. In Claude Code on the same computer:

```
claude mcp add --transport http ovdj http://127.0.0.1:5272/mcp
```

Another MCP client that takes an HTTP address is given the same one. The transport is Streamable HTTP, for MCP 2026-07-28 and the
versions before it (2025-11-25 and earlier).

| Tool | What it does |
|---|---|
| `show_info` | The buses (channels) and their lanes: name, switches, how many songs, whether it plays |
| `lane_songs` | The songs of a lane, in order |
| `check_before_game` | Whether the show is ready for the game (`CHECK`): outputs, songs that are not found, Spotify, OVR and the automations |
| `find_music` | Searches the music folder by words, style or folder; sorts by name, length, tempo or when it was added |
| `add_songs`, `remove_song` | Puts songs on a lane, takes one off |
| `add_lane`, `rename_lane` | Makes a lane, gives one another name |
| `list_game_types`, `read_game_type` | The game types saved on the engine's computer |
| `save_game_type` | Saves the lanes as they are as a game type |
| `make_game_type` | Makes a game type of lanes and songs, and saves it. The lanes in use stay as they are: load it in OV DJ |

**What it cannot do.** There is no tool that plays, stops, announces, mixes, removes a lane, or loads a game type or a session, and
the engine refuses those commands from MCP whatever is asked. A lane that plays, is paused or is covered is not changed.
Otherwise the tools send the commands a device sends, with the same refusals, and every device shows the change at once. A change has no undo.

**What a model gets to know.** Song names, titles and artists from the music folder, the lanes and the game types. They go to whoever runs
the model. Of Spotify it gets nothing: a Spotify song on a lane is `(a Spotify song)`, and none can be found or added.

**From another computer.** Set `address = "0.0.0.0"` in `[mcp]` (or one address of the engine's) and open the port in the firewall. The program must then show the token of a
[paired device](pairing.md) with every request. Make one for it on the engine's computer:

```
(echo PAIR; sleep 1) | nc 127.0.0.1 5270                       # shows the PIN
(echo 'PAIR 123456 "Planner"'; sleep 1) | nc 127.0.0.1 5270    # with that PIN: shows the token. READONLY after the name: it changes nothing; the first is an Admin, others are Volunteers until `ROLE`
claude mcp add --transport http ovdj http://ADDRESS:5272/mcp --header "Authorization: Bearer TOKEN"
```

`UNPAIR "Planner"` takes it back at once. The connection is not encrypted, as OVCP's is not: only on a network you trust. A web page is refused,
as for the WebSocket (`ovcp.origins`), and so is a name that is not the computer's own: use its address.

**The game types' files** are in `OV DJ` in the user's documents, where OV DJ Desktop on the same computer has them, or in `gametypes` in the
engine's data folder when there is no such folder; `gametypes` in `[mcp]` names another. A Desktop on another computer does not see
them: open the file there. A file that is replaced leaves a `.bak`, and keeps Desktop's own part (the look of In-game, the
Stream Deck's keys).
