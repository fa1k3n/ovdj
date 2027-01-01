//! The game feed (#467): what is known of a game that a site reports, whichever sport and site. Each site has its parser, which
//! gives these: OVR ([`crate::ovr`], hockey), Profixio ([`crate::profixio`], handball and the lower basketball leagues) and
//! Genius Sports ([`crate::genius`], Basketligan). Plain data and the comparison of two readings; no I/O.
//!
//! Players' names are often children's names: they live in memory only and must never be written to disk or to a log.

use serde::Deserialize;
use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

/// A player as the site writes it: `21. Testsson, Anna`.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub number: u32,
    pub first: String,
    pub last: String,
}

impl Player {
    /// `21. Testsson, Anna`; None when there is no number (a team penalty, a timeout).
    pub fn parse(s: &str) -> Option<Player> {
        let (n, rest) = s.split_once('.')?;
        let number = n.trim().parse().ok()?;
        let (last, first) = rest.split_once(',').unwrap_or((rest, ""));
        Some(Player { number, first: first.trim().into(), last: last.trim().into() })
    }

    pub fn json(&self) -> Value {
        json!({"number": self.number, "first": self.first, "last": self.last})
    }
}

fn player_json(p: &Option<Player>) -> Value {
    p.as_ref().map_or(Value::Null, Player::json)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// `score` is the score after the goal; `situation` is `EQ`, `PP1`, `SH1`, `EN`… as written.
    Goal {
        score: (u32, u32),
        /// How much it was worth: 1, and in basketball 1 to 3.
        points: u32,
        situation: String,
        scorer: Option<Player>,
        assists: Vec<Player>,
    },
    /// `penalty` as written (`2 min`, `2+10 min`); `player` is None for a team penalty; `from`/`to` the span,
    /// which OVR shortens when a power-play goal ends it.
    Penalty {
        penalty: String,
        minutes: u32,
        player: Option<Player>,
        reason: String,
        from: Option<String>,
        to: Option<String>,
    },
    Timeout,
    /// A foul in basketball: no time to sit out, so not a penalty.
    Foul {
        player: Option<Player>,
        reason: String,
    },
    GkIn(Option<Player>),
    GkOut(Option<Player>),
    /// Anything else, kept as written.
    Other {
        text: String,
        players: Vec<Player>,
    },
}

impl Kind {
    pub fn name(&self) -> &'static str {
        match self {
            Kind::Goal { .. } => "goal",
            Kind::Penalty { .. } => "penalty",
            Kind::Timeout => "timeout",
            Kind::Foul { .. } => "foul",
            Kind::GkIn(_) => "gk_in",
            Kind::GkOut(_) => "gk_out",
            Kind::Other { .. } => "other",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Stable across updates: the clock, the type, the team, and a count when those repeat. Players are left
    /// out, so an assist added later is a correction of the same event.
    pub id: String,
    pub period: u32,
    /// `mm:ss`, running over the whole game (27:55 is in the 2nd period).
    pub clock: String,
    pub team: String,
    pub kind: Kind,
}

impl Event {
    /// The `MATCH` event's body (and a `MATCH LOG` line).
    pub fn json(&self) -> Value {
        let mut details = match &self.kind {
            Kind::Goal { score, situation, scorer, assists, .. } => json!({
                "score": [score.0, score.1], "situation": situation, "scorer": player_json(scorer),
                "assists": assists.iter().map(Player::json).collect::<Vec<_>>(),
            }),
            Kind::Penalty { penalty, minutes, player, reason, from, to } => json!({
                "penalty": penalty, "minutes": minutes, "player": player_json(player), "reason": reason, "from": from, "to": to,
            }),
            Kind::Timeout => json!({}),
            Kind::Foul { player, reason } => json!({"player": player_json(player), "reason": reason}),
            Kind::GkIn(p) | Kind::GkOut(p) => json!({"player": player_json(p)}),
            Kind::Other { text, players } => json!({"text": text, "players": players.iter().map(Player::json).collect::<Vec<_>>()}),
        };
        if let Kind::Goal { points, .. } = self.kind
            && points != 1
        {
            details["points"] = points.into();
        }
        json!({"id": self.id, "type": self.kind.name(), "period": self.period, "clock": self.clock, "team": self.team, "details": details})
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Team {
    pub name: String,
    /// The short code the events use, like `AIKg`.
    pub code: String,
}

/// Per team, home first. Only on a final page.
#[derive(Clone, Debug, PartialEq)]
pub struct Stats {
    pub shots: [Option<u32>; 2],
    pub saves: [Option<u32>; 2],
    pub pim: [Option<u32>; 2],
    /// As written, like `25,00%` or `N/A`.
    pub pp: [String; 2],
}

impl Stats {
    pub fn json(&self) -> Value {
        json!({"shots": self.shots, "saves": self.saves, "pim": self.pim, "pp": self.pp})
    }
}

/// What a site says of the game, at one reading.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub home: Option<Team>,
    pub away: Option<Team>,
    pub score: Option<(u32, u32)>,
    /// The period shown over the score while the game runs.
    pub period: Option<u32>,
    /// How many periods come before overtime, as this site numbers them: a higher number is an overtime, and the shots after it.
    pub regular: u32,
    pub clock: Option<String>,
    /// The clock runs over the whole game. Else it is within the period, as on OVR.
    pub total: bool,
    /// Where the period begins on the total clock and how long it is, seconds. None: the site does not say, and the format does.
    pub span: Option<(u32, u32)>,
    pub final_: bool,
    /// When it begins, `2026-12-20 10:05` (the site's local time).
    pub start: Option<String>,
    /// `Last update: …` as written (the site's local time).
    pub updated: Option<String>,
    /// Oldest first.
    pub events: Vec<Event>,
    pub stats: Option<Stats>,
}

impl Default for Page {
    fn default() -> Self {
        Page {
            home: None,
            away: None,
            score: None,
            period: None,
            regular: 3,
            clock: None,
            total: false,
            span: None,
            final_: false,
            start: None,
            updated: None,
            events: Vec::new(),
            stats: None,
        }
    }
}

/// What changed between two parses of the same game.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    New(Event),
    /// Sent again with the same id: an assist added, a penalty's span shortened, a player's number fixed.
    Corrected(Event),
    /// Taken back in OVR (a goal disallowed, a mistake deleted).
    Removed(Event),
}

/// Removed events first, then new and corrected ones, oldest first.
pub fn diff(old: &[Event], new: &[Event]) -> Vec<Change> {
    let before: HashMap<&str, &Event> = old.iter().map(|e| (e.id.as_str(), e)).collect();
    let now: HashSet<&str> = new.iter().map(|e| e.id.as_str()).collect();
    let mut out: Vec<Change> = old.iter().filter(|e| !now.contains(e.id.as_str())).map(|e| Change::Removed(e.clone())).collect();
    for e in new {
        match before.get(e.id.as_str()) {
            None => out.push(Change::New(e.clone())),
            Some(b) if *b != e => out.push(Change::Corrected(e.clone())),
            Some(_) => {}
        }
    }
    out
}

/// Profixio's own settings (#467): handball, and the lower leagues of basketball.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profixio {
    /// The federation, as its page is called: `SHF` (handball) or `SBBF` (basketball).
    pub organisation: String,
    /// The games that `MATCH GAMES` lists: this club's, or those in this hall; their numbers on the site. The site shows the first
    /// 25 of a day, and a Saturday has hundreds.
    pub club: Option<u32>,
    pub venue: Option<u32>,
    /// As OVR's.
    pub game: Option<String>,
}

impl Default for Profixio {
    fn default() -> Self {
        Profixio { organisation: "SHF".into(), club: None, venue: None, game: None }
    }
}

/// Genius Sports' own settings (#467): Basketligan.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Genius {
    /// The leagues whose games `MATCH GAMES` lists, their numbers on the site; new ones each season.
    pub competitions: Vec<u32>,
    /// As OVR's.
    pub game: Option<String>,
}

impl Default for Genius {
    fn default() -> Self {
        // SBL Herr and SBL Dam, 2026–27
        Genius { competitions: vec![48974, 49288], game: None }
    }
}

/// `mm:ss` (minutes may run past 59 in overtime).
pub fn is_clock(s: &str) -> bool {
    s.split_once(':').is_some_and(|(m, sec)| {
        (1..=3).contains(&m.len()) && sec.len() == 2 && m.bytes().all(|b| b.is_ascii_digit()) && sec.bytes().all(|b| b.is_ascii_digit()) && sec < "60"
    })
}

pub(crate) fn secs(clock: &str) -> u32 {
    clock.split_once(':').map_or(0, |(m, s)| m.parse::<u32>().unwrap_or(0) * 60 + s.parse::<u32>().unwrap_or(0))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    Goalie,
    Defence,
    Forward,
    /// On the field or the court, where the site says no more.
    Player,
}

impl Position {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Position::Goalie => "G",
            Position::Defence => "D",
            Position::Forward => "F",
            Position::Player => "P",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rostered {
    pub player: Player,
    pub position: Position,
    /// 1 for `1st Line`; None for goalies.
    pub line: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lineup {
    pub name: String,
    pub players: Vec<Rostered>,
    /// (role, name), like (`Head Coach`, `Tränarsson, Kalle`).
    pub coaches: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roster {
    /// Home first.
    pub teams: Vec<Lineup>,
    pub referees: Vec<String>,
    pub linesmen: Vec<String>,
}

impl Roster {
    pub fn json(&self) -> Value {
        let team = |t: &Lineup| {
            json!({
                "name": t.name,
                "players": t.players.iter().map(|r| json!({"number": r.player.number, "first": r.player.first, "last": r.player.last, "position": r.position.code(), "line": r.line})).collect::<Vec<_>>(),
                "coaches": t.coaches.iter().map(|(role, name)| json!({"role": role, "name": name})).collect::<Vec<_>>(),
            })
        };
        json!({"home": self.teams.first().map(team), "away": self.teams.get(1).map(team), "referees": self.referees, "linesmen": self.linesmen})
    }

    /// The player with this number in a team (0 home, 1 away).
    pub fn player(&self, team: usize, number: u32) -> Option<&Rostered> {
        self.teams.get(team)?.players.iter().find(|r| r.player.number == number)
    }
}

// --- The day's games ---

/// A game in the day's list.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    /// The id for `MATCH GAME`, from the link to its events page.
    pub id: String,
    /// The start, `hh:mm`.
    pub time: String,
    pub home: String,
    pub away: String,
    /// The group heading above it, without the district (`U14F Grupp B`).
    pub league: String,
    pub arena: String,
    /// The final score; the list shows none while the game runs.
    pub result: Option<(u32, u32)>,
}

/// How long after its start a game without a result still counts as live.
const LIVE_FOR: u32 = 3 * 60;

pub(crate) fn minutes_of(hhmm: &str) -> Option<u32> {
    let (h, m) = hhmm.split_once(':')?;
    Some(h.trim().parse::<u32>().ok()? * 60 + m.trim().parse::<u32>().ok()?)
}

impl Listed {
    /// `final` (a result, an earlier day, or more than 3 hours after the start), `live` (started, no result yet)
    /// or `later`. `today` and `now` (`hh:mm`) are the local date and time.
    pub fn status(&self, date: &str, today: &str, now: &str) -> &'static str {
        if self.result.is_some() || date < today {
            return "final";
        }
        if date > today {
            return "later";
        }
        match (minutes_of(&self.time), minutes_of(now)) {
            (Some(start), Some(now)) if now >= start + LIVE_FOR => "final",
            (Some(start), Some(now)) if now >= start => "live",
            _ => "later",
        }
    }

    pub fn json(&self, status: &str) -> Value {
        json!({"id": self.id, "time": self.time, "home": self.home, "away": self.away, "league": self.league, "arena": self.arena, "status": status})
    }
}

/// Three or four letters for each team of a site that has none, and never the same for both: the events name the team by them. The
/// word that is most its own: of `IK Sävehof` it is `SÄV`.
pub fn codes(home: &str, away: &str) -> (String, String) {
    let one = |name: &str, n: usize| -> String {
        let words: Vec<String> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_uppercase).collect();
        let own = words.iter().find(|w| w.chars().count() > 3).or(words.first());
        own.map_or("?".into(), |w| w.chars().take(n).collect())
    };
    let (h, a) = (one(home, 3), one(away, 3));
    if h != a {
        return (h, a);
    }
    let (h, a) = (one(home, 4), one(away, 4));
    if h != a { (h, a) } else { (format!("{}1", one(home, 3)), format!("{}2", one(away, 3))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Requirements: RP-216.
    #[test]
    fn two_teams_never_have_the_same_code() {
        let of = |h: &str, a: &str| {
            let (h, a) = codes(h, a);
            format!("{h} {a}")
        };
        assert_eq!(of("IK Testhof", "Provstads HK"), "TES PRO");
        assert_eq!(of("HK 08", "BK"), "HK BK");
        assert_eq!(of("Provstad HK", "Provbergs IF"), "PRO1 PRO2");
        assert_eq!(of("Provstad HK", "Prosta IF"), "PROV PROS");
        assert_eq!(of("", ""), "?1 ?2");
    }
}
