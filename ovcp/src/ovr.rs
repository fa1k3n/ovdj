//! OVR, read from the public pages of stats.swehockey.se: the events page (`/Game/Events/{id}`) and the line-up
//! page (`/Game/LineUps/{id}`) parsed into plain data, and two parses compared. No I/O: the fetcher
//! (`ovr_fetch`, feature `ovr`) or a test hands in the HTML.
//!
//! The pages are not well-formed (a player's cell is often left open), so this reads them as a stream of tags
//! and text rather than as a tree. Players' names are children's names: they live in memory only and must never
//! be written to disk or to a log.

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
        let details = match &self.kind {
            Kind::Goal { score, situation, scorer, assists } => json!({
                "score": [score.0, score.1], "situation": situation, "scorer": player_json(scorer),
                "assists": assists.iter().map(Player::json).collect::<Vec<_>>(),
            }),
            Kind::Penalty { penalty, minutes, player, reason, from, to } => json!({
                "penalty": penalty, "minutes": minutes, "player": player_json(player), "reason": reason, "from": from, "to": to,
            }),
            Kind::Timeout => json!({}),
            Kind::GkIn(p) | Kind::GkOut(p) => json!({"player": player_json(p)}),
            Kind::Other { text, players } => json!({"text": text, "players": players.iter().map(Player::json).collect::<Vec<_>>()}),
        };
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

/// One events page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub home: Option<Team>,
    pub away: Option<Team>,
    pub score: Option<(u32, u32)>,
    /// The period shown over the score while the game runs.
    pub period: Option<u32>,
    pub clock: Option<String>,
    pub final_: bool,
    /// When it begins, `2026-12-20 10:05` (the site's local time).
    pub start: Option<String>,
    /// `Last update: …` as written (the site's local time).
    pub updated: Option<String>,
    /// Oldest first.
    pub events: Vec<Event>,
    pub stats: Option<Stats>,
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

// --- Reading HTML as tags and text ---

#[derive(Debug)]
enum Tok {
    Open { name: String, attrs: String, empty: bool },
    Close(String),
    Text(String),
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|&e| e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        let c = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => ent
                .strip_prefix("#x")
                .or_else(|| ent.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Whitespace runs to one space, trimmed.
fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tokens(html: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut rest = html;
    while !rest.is_empty() {
        let Some(lt) = rest.find('<') else {
            push_text(&mut out, rest);
            break;
        };
        push_text(&mut out, &rest[..lt]);
        rest = &rest[lt..];
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.find("-->").map_or("", |e| &r[e + 3..]);
            continue;
        }
        let Some(gt) = rest.find('>') else { break };
        let tag = &rest[1..gt];
        rest = &rest[gt + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            out.push(Tok::Close(name.trim().to_ascii_lowercase()));
            continue;
        }
        if tag.starts_with('!') || tag.starts_with('?') {
            continue;
        }
        let empty = tag.ends_with('/');
        let tag = tag.trim_end_matches('/');
        let (name, attrs) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
        let name = name.to_ascii_lowercase();
        if name == "script" || name == "style" {
            let close = format!("</{name}");
            rest = rest.find(&close).map_or("", |e| &rest[e..]);
            continue;
        }
        out.push(Tok::Open { name, attrs: unescape(attrs), empty });
    }
    out
}

fn push_text(out: &mut Vec<Tok>, s: &str) {
    let t = squash(&unescape(s));
    if !t.is_empty() {
        out.push(Tok::Text(t));
    }
}

/// A table cell: its attributes, and its text in parts (a `<div>` or `<br>` starts a new part).
#[derive(Debug, Default)]
struct Cell {
    th: bool,
    parts: Vec<String>,
    open: bool,
}

impl Cell {
    fn text(&self) -> String {
        self.parts.join(" ")
    }
    fn add(&mut self, t: &str) {
        match self.parts.last_mut() {
            Some(p) if self.open => {
                p.push(' ');
                p.push_str(t);
            }
            _ => self.parts.push(t.into()),
        }
        self.open = true;
    }
}

/// The table rows, innermost first when nested. A `<td>` that is left open ends at the next `<td>`.
fn rows(toks: &[Tok]) -> Vec<Vec<Cell>> {
    let mut done = Vec::new();
    let mut stack: Vec<Vec<Cell>> = Vec::new();
    for t in toks {
        match t {
            Tok::Open { name, .. } if name == "tr" => stack.push(Vec::new()),
            Tok::Close(n) if n == "tr" => {
                if let Some(r) = stack.pop() {
                    done.push(r);
                }
            }
            Tok::Open { name, .. } if name == "td" || name == "th" => {
                if let Some(r) = stack.last_mut() {
                    r.push(Cell { th: name == "th", ..Cell::default() });
                }
            }
            Tok::Open { name, .. } | Tok::Close(name) if name == "div" || name == "br" => {
                if let Some(c) = stack.last_mut().and_then(|r| r.last_mut()) {
                    c.open = false;
                }
            }
            Tok::Text(s) => {
                if let Some(c) = stack.last_mut().and_then(|r| r.last_mut()) {
                    c.add(s);
                }
            }
            _ => {}
        }
    }
    done
}

/// `mm:ss` (minutes may run past 59 in overtime).
pub fn is_clock(s: &str) -> bool {
    s.split_once(':').is_some_and(|(m, sec)| {
        (1..=3).contains(&m.len()) && sec.len() == 2 && m.bytes().all(|b| b.is_ascii_digit()) && sec.bytes().all(|b| b.is_ascii_digit()) && sec < "60"
    })
}

fn secs(clock: &str) -> u32 {
    clock.split_once(':').map_or(0, |(m, s)| m.parse::<u32>().unwrap_or(0) * 60 + s.parse::<u32>().unwrap_or(0))
}

/// The number of an overtime here, and of the shots after it one more, however many periods the game has: what they are
/// in the game is for its format to say ([`crate::game::Format`]).
pub const OVERTIME: u32 = 4;

/// `1st period` → 1, `Overtime` → 4, shots after the game → 5.
fn period_of(s: &str) -> Option<u32> {
    let l = s.to_ascii_lowercase();
    if l.contains("period") {
        return l.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok();
    }
    if l.contains("overtime") {
        return Some(OVERTIME);
    }
    if l.contains("shot") || l.contains("shootout") {
        return Some(OVERTIME + 1);
    }
    None
}

/// `2 - 1` or `2-1`.
fn score_of(s: &str) -> Option<(u32, u32)> {
    let (h, a) = s.split_once('-')?;
    Some((h.trim().parse().ok()?, a.trim().parse().ok()?))
}

fn number(s: &str) -> Option<u32> {
    s.trim().parse().ok()
}

/// An events page; None when it is not one (an error page, a game that does not exist).
pub fn parse_events(html: &str) -> Option<Page> {
    let toks = tokens(html);
    let mut page = Page::default();
    let texts: Vec<&str> = toks.iter().filter_map(|t| if let Tok::Text(s) = t { Some(s.as_str()) } else { None }).collect();

    // `<title>TBY - PRV (0-1)</title>`: the teams' codes; the first `<h2>`: their names.
    let after = |name: &str| {
        toks.iter().position(|t| matches!(t, Tok::Open { name: n, .. } if n == name)).and_then(|i| match toks.get(i + 1) {
            Some(Tok::Text(s)) => Some(s.clone()),
            _ => None,
        })
    };
    let codes = after("title").map(|t| t.split('(').next().unwrap_or("").trim().to_string());
    let names = after("h2");
    if let (Some(c), Some(n)) = (codes, names) {
        if let (Some((hc, ac)), Some((hn, an))) = (c.split_once(" - "), n.split_once(" - ")) {
            page.home = Some(Team { name: hn.trim().into(), code: hc.trim().into() });
            page.away = Some(Team { name: an.trim().into(), code: ac.trim().into() });
        }
    }

    page.updated = texts.iter().find_map(|t| t.strip_prefix("Last update:")).map(|s| s.trim().to_string());
    page.updated.as_ref()?;

    // `<h3>2026-12-20 10:05</h3>`, over the box; an event's own time has seconds
    let shape = |s: &str| s.bytes().map(|b| if b.is_ascii_digit() { '0' } else { b as char }).collect::<String>();
    page.start = texts.iter().map(|t| t.trim()).find(|t| shape(t) == "0000-00-00 00:00").map(String::from);

    // The box between the teams' numbers: `0 - 2`, `(0-2)`, `1st period` or `Final Score`, and the clock.
    if let Some(i) = toks.iter().position(|t| matches!(t, Tok::Open { name, attrs, .. } if name == "td" && attrs.contains("tdInfoArea"))) {
        for t in toks[i + 1..].iter().take_while(|t| !matches!(t, Tok::Close(n) if n == "td")) {
            let Tok::Text(s) = t else { continue };
            if s.starts_with('(') || s.starts_with("Spectators") {
                continue;
            } else if page.score.is_none() && score_of(s).is_some() {
                page.score = score_of(s);
            } else if s.contains("Final") {
                page.final_ = true;
            } else if is_clock(s) {
                page.clock = Some(s.clone());
            } else if let Some(p) = period_of(s) {
                page.period = Some(p);
            }
        }
    }

    if page.final_ {
        // `Shots`, then the home team's number; later `Shots` again for the away team.
        let end = texts.iter().position(|t| t.starts_with("Last update")).unwrap_or(texts.len());
        let pick = |label: &str| -> [String; 2] {
            let v: Vec<String> = (0..end).filter(|&i| texts[i] == label).filter_map(|i| texts.get(i + 1).map(|s| s.to_string())).collect();
            [v.first().cloned().unwrap_or_default(), v.get(1).cloned().unwrap_or_default()]
        };
        let nums = |label: &str| pick(label).map(|s| number(&s));
        page.stats = Some(Stats { shots: nums("Shots"), saves: nums("Saves"), pim: nums("PIM"), pp: pick("PP") });
    }

    // The events, newest first on the page; a `1st period` row comes before its events.
    let mut period = None;
    let mut found = Vec::new();
    for row in rows(&toks) {
        let first = row.first().map(Cell::text).unwrap_or_default();
        if row.len() == 1 && row[0].th {
            if let Some(p) = period_of(&first) {
                period = Some(p);
            }
            continue;
        }
        if row.len() < 4 || !is_clock(&first) {
            continue;
        }
        let what = row[1].text();
        let team = row[2].text();
        let people = &row[3].parts;
        let lead = people.first().and_then(|p| Player::parse(p));
        let kind =
            if let Some((sc, sit)) = what.split_once('(').and_then(|(s, sit)| Some((score_of(s)?, sit.trim_end_matches(')').trim().to_string()))) {
                Kind::Goal { score: sc, situation: sit, scorer: lead, assists: people.iter().skip(1).filter_map(|p| Player::parse(p)).collect() }
            } else if what.ends_with("min") {
                let extra = row.get(4).map(|c| c.parts.clone()).unwrap_or_default();
                let span = extra.iter().find(|p| p.starts_with('(')).map(|p| p.trim_matches(['(', ')']).to_string());
                let (from, to) = match span.as_deref().and_then(|s| s.split_once('-')) {
                    Some((a, b)) => (Some(a.trim().to_string()), Some(b.trim().to_string())),
                    None => (None, None),
                };
                let minutes = what.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse::<u32>().ok()).sum();
                let reason = extra.iter().filter(|p| !p.starts_with('(')).cloned().collect::<Vec<_>>().join(" ");
                Kind::Penalty { penalty: what.clone(), minutes, player: lead, reason, from, to }
            } else if what == "TO" {
                Kind::Timeout
            } else if what.eq_ignore_ascii_case("GK In") {
                Kind::GkIn(lead)
            } else if what.eq_ignore_ascii_case("GK Out") {
                Kind::GkOut(lead)
            } else {
                Kind::Other { text: what.clone(), players: people.iter().filter_map(|p| Player::parse(p)).collect() }
            };
        let p = period.unwrap_or(secs(&first) / 1200 + 1);
        found.push(Event { id: String::new(), period: p, clock: first, team, kind });
    }
    found.reverse();
    // Oldest first; a stable sort keeps the page's order for events at the same second.
    found.sort_by_key(|e| secs(&e.clock));
    let mut seen: HashMap<String, u32> = HashMap::new();
    for e in &mut found {
        let key = format!("{}-{}-{}", e.clock.replace(':', ""), e.kind.name(), e.team);
        let n = seen.entry(key.clone()).or_insert(0);
        *n += 1;
        e.id = if *n == 1 { key } else { format!("{key}-{n}") };
    }
    page.events = found;
    Some(page)
}

// --- The line-up page ---

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    Goalie,
    Defence,
    Forward,
}

impl Position {
    fn code(self) -> &'static str {
        match self {
            Position::Goalie => "G",
            Position::Defence => "D",
            Position::Forward => "F",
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

/// A line-up page; None when it is not one.
pub fn parse_lineup(html: &str) -> Option<Roster> {
    let toks = tokens(html);
    let start = toks.iter().position(|t| matches!(t, Tok::Text(s) if s.starts_with("Last update")))?;
    let mut r = Roster::default();
    let mut group = String::new();
    let mut row: Vec<Player> = Vec::new();
    let mut center = false;
    // What the last open tag was, and what the next text is for.
    let mut in_th = false;
    let mut in_strong = false;
    let mut in_h3 = false;
    let mut in_player = false;
    let mut officials: Option<bool> = None; // Some(true) referees, Some(false) linesmen
    let mut armed = false;
    let mut role: Option<String> = None;

    let flush = |r: &mut Roster, row: &mut Vec<Player>, group: &str, center: bool| {
        let Some(team) = r.teams.last_mut() else {
            row.clear();
            return;
        };
        let g = group.to_ascii_lowercase();
        let position = if g.contains("goal") {
            Position::Goalie
        } else if center {
            Position::Forward
        } else {
            Position::Defence
        };
        let line = if position == Position::Goalie { None } else { g.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok() };
        team.players.extend(row.drain(..).map(|player| Rostered { player, position, line }));
    };

    for t in &toks[start + 1..] {
        match t {
            Tok::Open { name, attrs, empty } => match name.as_str() {
                "tr" => {
                    flush(&mut r, &mut row, &group, center);
                    center = false;
                }
                "td" | "th" => {
                    in_th = name == "th";
                    if attrs.contains("text-align: center") {
                        center = true;
                    }
                    if officials.is_some() {
                        if *empty {
                            officials = None;
                        } else {
                            armed = true;
                        }
                    }
                }
                "strong" => in_strong = true,
                "h3" => in_h3 = true,
                "div" if attrs.contains("lineUpPlayer") => in_player = true,
                _ => {}
            },
            Tok::Close(name) => match name.as_str() {
                "tr" => {
                    flush(&mut r, &mut row, &group, center);
                    center = false;
                }
                "strong" => in_strong = false,
                "h3" => in_h3 = false,
                "div" => in_player = false,
                _ => {}
            },
            Tok::Text(s) => {
                if in_player {
                    row.extend(Player::parse(s));
                } else if in_h3 {
                    // `Testby HC (Black)`: the team and its jersey colour.
                    let name = match s.rfind(" (") {
                        Some(i) if s.ends_with(')') => &s[..i],
                        _ => s.as_str(),
                    };
                    r.teams.push(Lineup { name: name.trim().into(), players: Vec::new(), coaches: Vec::new() });
                    group.clear();
                } else if in_strong && s.ends_with(':') {
                    role = Some(s.trim_end_matches(':').trim().into());
                } else if in_strong && s.starts_with("Referee") {
                    officials = Some(true);
                } else if in_strong && s.starts_with("Linesm") {
                    officials = Some(false);
                } else if in_strong && in_th {
                    group = s.clone();
                } else if let Some(role) = role.take() {
                    if let Some(team) = r.teams.last_mut() {
                        team.coaches.push((role, s.clone()));
                    }
                } else if armed {
                    let names = s.split(',').map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
                    if officials == Some(true) {
                        r.referees.extend(names)
                    } else {
                        r.linesmen.extend(names)
                    }
                    officials = None;
                    armed = false;
                }
            }
        }
    }
    flush(&mut r, &mut row, &group, center);
    Some(r)
}

// --- The day's games (`/GamesByDate/{date}/ByTime/{district}`) ---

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

fn minutes_of(hhmm: &str) -> Option<u32> {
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

/// A row of the day's list: a group heading, or a game.
fn games_row(c: Vec<(String, Option<String>)>, league: &mut String, out: &mut Vec<Listed>) {
    if c.len() == 1 && !c[0].0.is_empty() {
        // `U14F Grupp B, Stockholms Ishockeyförbund`: the district after the last comma goes.
        let t = &c[0].0;
        *league = match t.rfind(", ") {
            Some(i) if t[i..].to_lowercase().contains("förbund") => t[..i].trim().to_string(),
            _ => t.trim().to_string(),
        };
    } else if c.len() >= 4 && minutes_of(&c[0].0).is_some() {
        let Some(id) = c[2].1.clone() else { return };
        let Some((home, away)) = c[1].0.split_once(" - ") else { return };
        out.push(Listed {
            id,
            time: c[0].0.clone(),
            home: home.trim().into(),
            away: away.trim().into(),
            league: league.clone(),
            arena: c[3].0.clone(),
            result: score_of(&c[2].0),
        });
    }
}

/// The day's list, by start time; None when it is not such a page. Games without a link to an events page
/// (not reported on the site) are left out: they cannot be followed.
pub fn parse_games(html: &str) -> Option<Vec<Listed>> {
    let toks = tokens(html);
    if !toks.iter().any(|t| matches!(t, Tok::Text(s) if s == "Games By Date")) {
        return None;
    }
    let mut out = Vec::new();
    let mut league = String::new();
    // The rows, each cell's text and the events id linked from it; nested tables are not used on this page.
    let mut cells: Vec<(String, Option<String>)> = Vec::new();
    let mut in_cell = false;
    for t in &toks {
        match t {
            Tok::Open { name, .. } if name == "tr" => {
                cells.clear();
                in_cell = false;
            }
            Tok::Close(n) if n == "tr" => {
                games_row(std::mem::take(&mut cells), &mut league, &mut out);
                in_cell = false;
            }
            Tok::Open { name, .. } if name == "td" || name == "th" => {
                cells.push((String::new(), None));
                in_cell = name == "td";
            }
            Tok::Open { name, attrs, .. } if name == "a" && in_cell => {
                if let Some(i) = attrs.find("/Game/Events/") {
                    let id: String = attrs[i + 13..].chars().take_while(char::is_ascii_digit).collect();
                    if let Some(c) = cells.last_mut().filter(|_| !id.is_empty()) {
                        c.1 = Some(id);
                    }
                }
            }
            Tok::Text(s) if in_cell => {
                if let Some(c) = cells.last_mut() {
                    if !c.0.is_empty() {
                        c.0.push(' ');
                    }
                    c.0.push_str(s);
                }
            }
            _ => {}
        }
    }
    out.sort_by_key(|g| minutes_of(&g.time));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE1: &str = include_str!("../tests/ovr/events-live-1.html");
    const LIVE2: &str = include_str!("../tests/ovr/events-live-2.html");
    const FINAL: &str = include_str!("../tests/ovr/events-final.html");
    const LINEUP: &str = include_str!("../tests/ovr/lineup.html");
    const GAMES: &str = include_str!("../tests/ovr/games-by-date.html");

    fn p(number: u32, first: &str, last: &str) -> Player {
        Player { number, first: first.into(), last: last.into() }
    }

    /// Requirements: RP-44.
    #[test]
    fn a_live_page() {
        let page = parse_events(LIVE1).unwrap();
        assert_eq!(page.home, Some(Team { name: "Testby HC".into(), code: "TBY".into() }));
        assert_eq!(page.away.as_ref().unwrap().code, "PRV");
        assert_eq!((page.score, page.period, page.clock.as_deref(), page.final_), (Some((0, 1)), Some(1), Some("09:30"), false));
        assert_eq!(page.updated.as_deref(), Some("2026-12-20 10:20:00"));
        assert_eq!(page.stats, None);
        let ids: Vec<&str> = page.events.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["0000-gk_in-TBY", "0000-gk_in-PRV", "0106-penalty-TBY", "0614-penalty-TBY", "0724-goal-PRV", "0930-timeout-TBY"]);
        let e = &page.events[2];
        assert_eq!(
            e.kind,
            Kind::Penalty {
                penalty: "2 min".into(),
                minutes: 2,
                player: Some(p(5, "Dora", "Låtsas Berg")),
                reason: "Interference".into(),
                from: Some("01:06".into()),
                to: Some("03:06".into())
            }
        );
        let Kind::Penalty { player, reason, .. } = &page.events[3].kind else { panic!() };
        assert_eq!((player, reason.as_str()), (&None, "Too many players on the ice"));
        assert_eq!(
            page.events[4].kind,
            Kind::Goal { score: (0, 1), situation: "PP1".into(), scorer: Some(p(21, "Anna", "Testsson")), assists: vec![] }
        );
        assert_eq!(page.events[1].kind, Kind::GkIn(Some(p(30, "Iris", "Dummy"))));
        assert_eq!(page.events[5].kind, Kind::Timeout);
        assert!(page.events.iter().all(|e| e.period == 1));
    }

    /// Requirements: RP-44.
    #[test]
    fn a_later_page_corrects_adds_and_removes() {
        let a = parse_events(LIVE1).unwrap();
        let b = parse_events(LIVE2).unwrap();
        assert_eq!((b.score, b.period, b.clock.as_deref()), (Some((0, 2)), Some(2), Some("20:00")));
        let d = diff(&a.events, &b.events);
        let short: Vec<(&str, &str)> = d
            .iter()
            .map(|c| match c {
                Change::New(e) => ("new", e.id.as_str()),
                Change::Corrected(e) => ("corrected", e.id.as_str()),
                Change::Removed(e) => ("removed", e.id.as_str()),
            })
            .collect();
        assert_eq!(
            short,
            [
                ("removed", "0930-timeout-TBY"),
                ("corrected", "0614-penalty-TBY"),
                ("corrected", "0724-goal-PRV"),
                ("new", "1706-goal-PRV"),
                ("new", "2000-gk_out-TBY"),
                ("new", "2000-gk_in-TBY"),
            ]
        );
        // The assist came in a later update.
        let Change::Corrected(g) = &d[2] else { panic!() };
        let Kind::Goal { assists, .. } = &g.kind else { panic!() };
        assert_eq!(assists, &[p(9, "Beda", "Provare")]);
        // Two assists, and the 2nd period from its heading.
        let Change::New(g) = &d[3] else { panic!() };
        assert_eq!(g.json()["details"]["assists"][1]["number"], 17);
        assert_eq!(b.events.iter().find(|e| e.id == "2000-gk_in-TBY").unwrap().period, 2);
        assert!(diff(&b.events, &b.events).is_empty());
    }

    /// Requirements: RP-46.
    #[test]
    fn a_final_page_has_stats() {
        let page = parse_events(FINAL).unwrap();
        assert!(page.final_);
        assert_eq!((page.score, page.clock.as_deref()), (Some((3, 3)), None));
        assert_eq!(
            page.stats,
            Some(Stats { shots: [Some(19), Some(11)], saves: [Some(8), Some(16)], pim: [Some(4), Some(0)], pp: ["N/A".into(), "0,00%".into()] })
        );
        // A goal and a timeout at the same second are two events.
        let at: Vec<&str> = page.events.iter().filter(|e| e.clock == "28:06").map(|e| e.id.as_str()).collect();
        assert_eq!(at, ["2806-goal-TBY", "2806-timeout-PRV"]);
        let Kind::Goal { situation, .. } = &page.events.iter().find(|e| e.id == "2557-goal-TBY").unwrap().kind else { panic!() };
        assert_eq!(situation, "SH1");
    }

    /// Requirements: RP-44.
    #[test]
    fn the_same_event_twice_gets_a_count() {
        let row =
            |team: &str| format!(r#"<tr><td>12:00</td><td>2 min</td><td>{team}</td><td>4. A, B<td>Holding<br />(12:00 - 14:00)</td></td></tr>"#);
        let html =
            format!("<title>X - Y (0-0)</title><h2>Ex - Why</h2><h2>Last update: 2026-12-20 10:00:00</h2><table>{}{}</table>", row("X"), row("X"));
        let page = parse_events(&html).unwrap();
        let ids: Vec<&str> = page.events.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["1200-penalty-X", "1200-penalty-X-2"]);
        assert_eq!(page.events[0].period, 1);
    }

    /// Requirements: RP-44.
    #[test]
    fn not_an_events_page() {
        assert_eq!(parse_events("<html><body>Something went wrong</body></html>"), None);
        assert_eq!(parse_lineup("<html></html>"), None);
    }

    /// Requirements: RP-44.
    #[test]
    fn a_lineup() {
        let r = parse_lineup(LINEUP).unwrap();
        assert_eq!(r.referees, ["Olle Domarsson", "Pia Visselberg"]);
        assert!(r.linesmen.is_empty());
        assert_eq!(r.teams.len(), 2);
        let (home, away) = (&r.teams[0], &r.teams[1]);
        assert_eq!((home.name.as_str(), away.name.as_str()), ("Testby HC", "Provstads IF"));
        assert_eq!(home.coaches, [("Head Coach".to_string(), "Tränarsson, Kalle".to_string())]);
        assert_eq!(away.coaches.len(), 2);
        let pos = |t: usize, n: u32| r.player(t, n).map(|x| (x.position, x.line));
        assert_eq!(pos(0, 1), Some((Position::Goalie, None)));
        assert_eq!(pos(0, 31), Some((Position::Goalie, None)));
        assert_eq!(pos(0, 5), Some((Position::Defence, Some(1))));
        assert_eq!(pos(0, 8), Some((Position::Forward, Some(1))));
        assert_eq!(pos(0, 6), Some((Position::Defence, Some(2))));
        assert_eq!(pos(0, 12), Some((Position::Forward, Some(2))));
        assert_eq!(pos(1, 21), Some((Position::Forward, Some(1))));
        assert_eq!(pos(1, 3), Some((Position::Defence, Some(1))));
        assert_eq!(pos(1, 2), Some((Position::Defence, Some(2))));
        assert_eq!(pos(1, 30), Some((Position::Goalie, None)));
        assert_eq!(r.player(1, 21).unwrap().player, p(21, "Anna", "Testsson"));
        assert_eq!(home.players.len(), 9);
        assert_eq!(away.players.len(), 10);
        assert_eq!(r.json()["away"]["players"][0]["position"], "F");
    }

    /// Requirements: RP-44.
    #[test]
    fn entities_and_clocks() {
        assert_eq!(unescape("a &amp; b &#xD;&#xA;&#246; &bogus x"), "a & b \r\nö &bogus x");
        assert!(is_clock("07:24") && is_clock("65:00") && !is_clock("7:60") && !is_clock("TO") && !is_clock("12:3"));
    }

    /// Requirements: RP-49.
    #[test]
    fn the_days_games() {
        let games = parse_games(GAMES).unwrap();
        // Only the games with an events page, by start time.
        assert_eq!(games.len(), 18);
        assert!(games.windows(2).all(|w| w[0].time <= w[1].time));
        let g = games.iter().find(|g| g.id == "1195908").unwrap();
        assert_eq!(
            g,
            &Listed {
                id: "1195908".into(),
                time: "09:30".into(),
                home: "Försöksviks HC".into(),
                away: "Ritningsbo IF".into(),
                league: "U13P Grupp A Nord".into(),
                arena: "Testhallen 1".into(),
                result: Some((4, 2)),
            }
        );
        let later = games.iter().find(|g| g.id == "1198724").unwrap();
        assert_eq!((later.time.as_str(), later.result), ("14:10", None));
        assert_eq!(g.status("2026-12-20", "2026-12-20", "14:12"), "final");
        assert_eq!(later.status("2026-12-20", "2026-12-20", "14:12"), "live");
        assert_eq!(later.status("2026-12-20", "2026-12-20", "14:09"), "later");
        assert_eq!(later.status("2026-12-20", "2026-12-20", "17:10"), "final");
        assert_eq!(later.status("2026-12-20", "2026-12-21", "08:00"), "final");
        assert_eq!(later.status("2026-12-21", "2026-12-20", "23:00"), "later");
        assert_eq!(g.json("final")["league"], "U13P Grupp A Nord");
        assert_eq!(parse_games("<html><body>Something went wrong</body></html>"), None);
    }
}
