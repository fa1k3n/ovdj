# The sites a game is followed on

What the devices get of it is in [OVCP](../OVCP.md#the-match).

## OVR: hockey

**Poll rate.** The events page every 10 s, the line-up at the start and every 3 minutes until the game starts.
The site sends `cache-control: public,max-age=15`, and in a test on 2026-12-20 a change showed up about 10 s
(1–21 s) after its "Last update", with the goal and its assists in the same update. Asking faster gains nothing;
the cache is not bypassed. A finished game is read once a minute. The User-Agent is a plain `OVDJ/0.1`.

**Privacy.** The players are often children. Their names are kept in memory only, for the game being followed,
and are never written to disk or to a log; the fetcher logs counts, times, event types and team codes. Test pages
use invented names only. Ask the federation (Svenska Ishockeyförbundet; the site is made with Impleo IT Solutions)
before spreading an app that reads the site automatically.

## Profixio and Genius Sports: handball and basketball

The game feed is the same for every sport. What OVR is for hockey, **Profixio** is for Swedish handball (and basketball's lower leagues)
and **Genius Sports** for Basketligan. `MATCH GAMETIME` and `MATCH MATCHDATA` name the site, `MATCH GAMES` lists its games, and
everything else (`MATCH`, `MATCHINFO`, `MATCHGAME`, `OVR`, `MATCH ROSTER`, the scripts) is as with OVR. `source` in `OVR` and in the match
state is `ovr`, `profixio` or `genius`.

- **One game, on one site.** A section switched to another site takes the other section along, if a site feeds that too, and the game
  chosen on the old one goes. With both off the site last used stays, for `MATCH GAMES`.
- **Profixio**: the match page (`/app/lx/match/<id>`) once, for the teams, the start and the signed address of the match's JSON; the
  JSON every 10 s, and at once when the site's push connection (`wss`, the Pusher protocol) says that something happened. The push
  carries nothing that is used here: without it a goal is seen within 10 s. The clock between two events is counted from when the
  period began, as the site's own page does. The list is the first 25 of a day, so say whose: `club` or `venue` in `[profixio]`.
- **Genius Sports**: the game's JSON every 10 s, asked for only when it has changed. The site keeps it for 30 s (`max-age=30`; seen in
  a live game 2026-12-29), so what is shown can be 40 s old, and a script that plays at a goal is as late (#680). There is none before the game's table has begun:
  until then the teams and the start are the league's list's. In a break the period is the one before it, until the next has begun.
  A league whose list cannot be read is left out of `MATCH GAMES`, and the log says which; `500` only when none can (#614).
- **A game that has begun is not taken back by one bad answer** (#613): a page without events and period then counts as a failed fetch, as
  does Genius Sports' `403` or `404`. A page that says so 6 times in a row, about a minute, is believed: the table started the game over.
  That a game has begun is in the saved state, so this holds from the first reading after a restart too (#629).
- **After a restart** the teams, the score, the period and the clock are as the site said last, and the state is `stale` until it answers
  (#658). They are in the saved state; the events, the penalties and the players are not.
- **Events**: a goal has `points` when it is worth more than 1, and `situation` `7M` (a penalty throw), `2P`, `3P` or `FT` (a free
  throw). A suspension is a `penalty`. A basketball foul is a `foul`: nobody sits it out. Warnings, awarded throws and the like are
  `other`. The `id` is the site's own. Scripts hear one `goal` a team for each reading: of two baskets within 10 s, the last.
- **Line-ups**: `position` is `G` or `P`, without lines; handball's leaders have the roles `A` to `E`.
- **The format is the game's own** (`MATCH FORMAT`, the game type's `game`): with another length or number of periods the time left is
  wrong or missing.
- **Terms.** Both are read without a login, as anybody's browser reads them, and nothing is stored or passed on. Genius Sports' data is
  normally licensed: ask Svensk Basket (or Genius Sports) before a club depends on it. Names stay in memory only, as OVR's.
