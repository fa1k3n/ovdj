# Automation: the scripts

The commands that fill in scripts and turn them on are in [OVCP](../OVCP.md#automation).

A **script** is a Lua file (#335). It gives a table:

```lua
return {
  name = "Goal song",                       -- or {en = "Goal song", sv = "Mållåt"}, as every label
  line = "{side}: {lane}",                  -- what an instance is called in one line
  params = {
    side = { type = "choice", of = { "home", "away" }, default = "home", order = 1 },
    lane = { type = "lane", label = "Lane", order = 2 },
    wait = { type = "seconds", default = 0, max = 10, order = 3 },
  },
  run = function(p)                         -- called when the instance starts; sends nothing itself
    ovdj.on("goal", function(e)
      if e.side == p.side then
        ovdj.after(p.wait * 1000, function() ovdj.play(p.lane) end)
      end
    end)
  end,
}
```

A parameter's `type` is `lane`, `choice`, `seconds`, `number`, `text`, `toggle`, `time` (`"18:45"`; with `seconds = true` also `"23:59:50"`) or `players`; beside it `label`, `default`,
`of` and `labels` (choice), `min`, `max`, `optional`, `order`, and `when = {how = "beat"}`: shown only when another has that value.
`players` (#402) are players of a team, each with a song: `[{"number":17,"clip":"goals/x"}]`, each number (0 to 99) once, with
`side = "home"` or `"away"`. Nothing else of a player is taken: names are never saved, a device shows them from `MATCH ROSTER`. The
songs follow files that are renamed.

| `ovdj` | |
|---|---|
| `on(event, fn)` | calls `fn(e)` when it happens |
| `after(ms, fn)` | calls `fn` once, later |
| `send("PLAY 1-20")` | any [command](../OVCP.md) it may send; gives `true` and what it answered, or `false` and the refusal |
| `play(lane, {clip=, from=, mix=, once=})`, `stop(lane)`, `fade(lane, s)`, `pause(lane)`, `resume(lane)` | the same as the commands; seconds |
| `transition()`, `arm({kind = "crossfade", length = 4})` | how the next press goes over, and to arm it (see [Transitions](../OVCP.md#transitions)): also `{kind = "cut"}` and `{kind = "beat", beats = 8, length = 4}`, or only the word. `play(lane, {transition = "beat"})` uses one for that play and leaves what is armed; `"armed"` uses the armed one. Without it a script's play is a cut, whatever is armed |
| `handover(from, to, "crossfade", s)`, `handover(from, to, "beat", n)` | `PLAY from THEN to …` |
| `announce(true)` | lowers every bus of the arena, as for an announcement; `false` brings them back |
| `state()` | `lanes["1-20"]` (`bus`, `state`, `clip`, `title`, `position`, `length`, `left`, `next`), `score`, `period`, `overtime`, `clock`, `left`, `running`, `final`, `home`, `away`, `periods`, `intermission` (as the game's format has it), `penalties` (those running: `side`, `number`, `minutes`, `left`, `ends`); seconds. `wall` is the time of day in seconds, and `start` when the game followed begins, `"18:45"`, when OVR has it and it is today |
| `alert({text=, ends=, id=, deck=, chime=})` | tells the operator and the announcer (see [Alerts](../OVCP.md#automation)): `text` is words, or `{en = …, sv = …}`; `ends` a time, `"18:45"`, or a number of seconds, and the devices count down to it (without it 20 s, not counted). `deck = true`, `chime = true`. With an `id` of its own the same alert can be said again with other words or another time, and `alert({id = "x"})` takes it away. At most 5 at a time; they go when the script is off. (`until` is a word of Lua's own, so it is `ends`) |
| `log(…)` | a line in the log |

| Event | `e` |
|---|---|
| `run` | a shortcut runs this instance (`AUTOMATION RUN`). Of the shipped ones: `alert` tells it now, `period-end` takes over now, and `countdown` starts the warm-up and counts from there |
| `song_start` | `lane`, `clip`, `title` |
| `song_ending` | `lane`, `clip`, `title`, `left` (s), `failed`. Told once for each song, 10 s before the lane's hand-over begins or 70 s before the end, whichever is earlier; and at the moment it fails. `ovdj.handover` from this lane is then **done when the song ends**, at the right moment, less the crossfade. The first instance to say so counts. When none does, the lane goes on as without a hand-over |
| `song_end` | `lane`, `clip`, `title` and `why`: `finished`, `stopped`, `covered` (by another lane), `replaced` (by another song in its lane), or a failure |
| `lane_start`, `lane_stop` | `lane`: it is heard from now on, or no longer |
| `pressed` | `lane`: a device or a deck pressed it (`PLAY lane`) |
| `transition_armed` | `kind`, `length` (s), `beats`: another transition than before is armed |
| `goal` | `side` (`home`, `away`), `score`, `points` (1; in basketball 1 to 3), and `number`, who scored, when the site says it with the goal. Only from the site the game is followed on (OVR, Profixio, Genius Sports), once each; not those from before the game was followed |
| `penalty` | `side`, `team`, `number`, `minutes`; as `goal`. A suspension in handball |
| `timeout` | `side`, and `taken`, how many that team has had; as `goal` |
| `foul` | `side`, `number`: basketball; as `goal` |
| `period_start`, `period_end` | `period`, `overtime`; at the end also `last` (the last of the format, or overtime), `final` (the game is over) and `score`. By OVR or by hand |
| `clock` | the game clock, when it is another or starts or stops: `clock`, `left` (s), `period`, `overtime`, `running` (by hand and by the scoreboard; nothing from OVR alone). By hand every second while it goes. OVR's comes in steps of 10 s or more and is late: a script that waits for a moment waits from the last step |
| `time` | `time`, `"18:45"`: every minute of the clock on the wall. `set` is true when somebody set the computer's clock, 2 s or more: a script that waits for a time of the day with `after` plans again then |

## The shipped scripts

They are in `ovcp/scripts/`:

| Script | |
|---|---|
| `hand-over` | when a song of `from` ends, `to` takes over: `how` `crossfade` (`length`, s) or `beat` (`beats`) |
| `goal-song` | a goal from OVR plays the lane `home` or `away`; in that lane the song of the player who scored, when `home_players` or `away_players` has one that can be played. Not when that lane was played in the last `again` seconds (180): OVR is often later than the DJ. `choose` (1 to 15 s, 5) is for the devices: how long they ask who scored at a press of the lane before they play the team's song |
| `countdown` | alerts that count down to the entrance (from `ahead` s before it, 120) and to `start` (empty: OVR's). With the lane `warmup`, and only while it plays, `home` takes over from it `before` s ahead (120), in a crossfade of `fade` s; with `away` that one comes first and `home` `gap` s later. `quiet`: all fades out so that it is silent at the start. A press of another shortcut, or a stop, takes over |
| `one-minute` | an alert `before` s (60) before the end of each period |
| `penalty-ends` | an alert `before` s (10) before a penalty is over, with the player's number and side. Only from OVR |
| `intermission-ends` | an alert `before` s (120) before the intermission is over: from the period's end, as long as the game's format says or `length` |
| `alert` | an alert with a text of your own, `before` s ahead of a time of the day or of a moment of a period. One to copy |
| `lane-at` | plays `lane` at `time` (`"18:45"` or `"23:59:50"`), every day while it is on: its next song, or its first when it has played them all or is paused. Not when the lane plays already |
| `period-end` | when a period ends, `to` takes over from what plays on its bus, or starts: `wait`, `length` (s), and `last`: after the last period too |

A script that is a lane's hand-over says which parameters it has for it: `handover = {from = "from", to = "to", how = "how",
length = "length", beats = "beats"}`. The lane then has it as its `then`: the other lane is made ready at the press, and the devices
show it. Such an instance has `"handover":"1-60"`, the lane it counts for, in `AUTOMATION LIST`.

## What a script can and cannot do

- **What it may send:** what plays (`PLAY`, `STOP`, `PAUSE`, `RESUME`, `CALL`, `LOADBG`, `CUE`, `CLEAR`, `MOVE`, `SHUFFLE`, `TRANSITION`), the levels (`MIXER`), a lane's settings (`LANE SET`), the score and clock (`MATCH SET`), and what reads those. Not sessions,
  game types, lanes to add or remove, pairing, logins or the automation: `503`. The headphones neither.
- **What it cannot reach:** files, programs, the network, other scripts. There is no `io`, `os`, `require`, `load`, `pcall`,
  `setmetatable` or text patterns.
- **Limits:** 200 000 steps, 1 s and 4 MB for each call, 200 commands in 10 s. What it hands over in one call
  (`ovdj.alert`, and what the file says of itself) is at most 10 000 values and 256 kB of text together. A text has at
  most 20 languages. A script that goes over one, or fails, is off with
  the reason in `error` and the log. The music goes on. Nor may scripts answer each other for ever (#448): when 20 commands of a script
  within a minute led to its next one, through what the engine told of them, it and those between are off, and each `error` names the
  others. What a person does, the clock, OVR and a song that ends by itself begin anew, and `ovdj.after` alone is no answer: a script
  that counts down goes on. It is tried again at `ON`, when its file changes, and at the next start.
- An instance whose lane is gone is off until the lane is there again. `LANE MOVE` is followed.
- **Files:** `*.lua` in `~/.config/ovdj/scripts` (`[paths] scripts`, or `--scripts DIR`). A changed file is read within 2 s and its
  instances start again. At most 200 files of 64 KB. They are changed only there, on the computer that runs the engine: no command
  and no MCP tool makes, changes or removes one (#339). To change a shipped one, save its text (`AUTOMATION SCRIPT`) there under
  another name.
