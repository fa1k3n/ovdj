//! The match: score, period and clock, set by hand until OVR is connected; then the game followed on OVR, its
//! events and line-up. Like the core it takes commands and the OVR edge's results, and gives replies and events
//! (topic MATCH). The read-out text is built by the screens, not here.
//!
//! Players' names are kept in memory only, for the running game.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::core::{Event, Reply};
use crate::line::{MatchOp, Topic};
use crate::ovr::{self, Change, Page, Roster};

/// Failed fetches in a row before OVR counts as down.
pub const FAILS: u32 = 3;

#[derive(Default)]
pub struct Game {
    /// The game chosen on OVR (its id on stats.swehockey.se).
    pub game: Option<String>,
    /// The OVR connection is on (`MATCH OVR ON`): the game chosen is polled. Server state, saved; `--ovr` is only
    /// its value at the first start.
    pub on: bool,
    pub connected: bool,
    fails: u32,
    /// The last page read for the game followed.
    pub page: Option<Page>,
    pub roster: Option<Roster>,
    pub score: (u32, u32),
    pub period: u32,
    /// The total game time (`27:00` is 7 minutes into the 2nd period), as of the last report.
    pub clock: Option<String>,
    pub final_: bool,
    /// The teams set by hand (`MATCH SET HOMENAME …`, #77), for a game without OVR: shown until OVR's page names
    /// the teams. Kept as the score is (state, sessions); a new game keeps them, another OVR game drops them.
    pub hand: (Option<ovr::Team>, Option<ovr::Team>),
    /// Read marks, shared by every screen: event id → (read, changed since it was read).
    marks: HashMap<String, (bool, bool)>,
    /// The read marks of the other games followed since the server started, by game id: following one of them
    /// again brings back its own marks, never another game's. In memory only.
    kept: HashMap<String, HashMap<String, (bool, bool)>>,
    /// Counts the game changes (`MATCH GAME`), so the fetcher starts afresh even after a switch away and back
    /// between two of its reads.
    pub switches: u64,
    /// The OVR fetcher is running (feature `ovr`): the game chosen is polled while the connection is on.
    pub poller: bool,
    /// The day's games can be fetched (feature `ovr`); without it `MATCH GAMES` is 501.
    pub lists: bool,
    /// The local date (`YYYY-MM-DD`), for `MATCH GAMES` without one; set by the edge.
    pub today: Option<String>,
    /// `MATCH GAMES`: date → the list's JSON rows and when it was read (ms on the hub's clock).
    games: HashMap<String, (Vec<Value>, u64)>,
}

/// How long a day's list is kept before it is read again.
pub const GAMES_FOR_MS: u64 = 60_000;

/// Seconds of `mm:ss`.
fn secs(clock: &str) -> u32 {
    clock.split_once(':').map_or(0, |(m, s)| m.parse::<u32>().unwrap_or(0) * 60 + s.parse::<u32>().unwrap_or(0))
}

fn mmss(secs: u32) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

/// What screens show as the period: 1–3, `OT` from the 4th on (0 before the game).
fn period_label(p: u32) -> Value {
    if p >= 4 { "OT".into() } else { p.into() }
}

/// The site shows the time within the period over the score; the events run over the whole game. A clock that is
/// before the period's start is within the period, and the periods before it are added.
fn total_clock(period: u32, clock: &str) -> String {
    let start = period.saturating_sub(1).min(3) * 1200;
    let s = secs(clock);
    if s < start { mmss(start + s) } else { clock.to_string() }
}

/// A team by hand, as `MATCH SET` changes it: a name (trimmed, at most 40 characters; empty takes the team off)
/// and a short form (no spaces, at most 4 characters, in capitals; made from the name when there is none). A short
/// form alone changes the team set before; with none set it is `403`.
fn hand_team(was: Option<&ovr::Team>, name: Option<&str>, code: Option<&str>) -> Result<Option<ovr::Team>, u16> {
    if name.is_none() && code.is_none() {
        return Ok(was.cloned());
    }
    let name: String = match name {
        Some(n) => n.trim().chars().filter(|c| !c.is_control()).take(40).collect(),
        None => was.ok_or(403u16)?.name.clone(),
    };
    if name.is_empty() {
        return if code.is_some_and(|c| !c.trim().is_empty()) { Err(403) } else { Ok(None) };
    }
    let given = code.map(|c| c.chars().filter(|c| c.is_alphanumeric()).take(4).collect::<String>());
    let code = match given {
        Some(c) if !c.is_empty() => c,
        // The short form made before stays while only the name changes; a new name gets a new one.
        _ if code.is_none() && was.is_some_and(|w| w.name == name) => was.expect("was").code.clone(),
        _ => name.chars().filter(|c| c.is_alphanumeric()).take(3).collect(),
    };
    Ok(Some(ovr::Team { name, code: code.to_uppercase() }))
}

fn ev(name: &'static str, body: Value) -> Event {
    let Value::Object(body) = body else { unreachable!("events are objects") };
    Event { name, topic: Topic::Match, body }
}

impl Game {
    /// `MATCH INFO`, and `match` in SUBSCRIBE's and INFO's state.
    pub fn json(&self) -> Value {
        let page = self.page.as_ref();
        let Value::Object(mut m) = json!({"game": self.game, "ovr": self.connected}) else { unreachable!() };
        let Value::Object(info) = self.info() else { unreachable!() };
        m.extend(info);
        let Value::Object(link) = self.link() else { unreachable!() };
        m.extend(link);
        m.insert("updated".into(), page.and_then(|p| p.updated.clone()).into());
        m.insert("stats".into(), page.and_then(|p| p.stats.as_ref()).map_or(Value::Null, ovr::Stats::json));
        m.insert("events".into(), self.events().iter().map(|e| self.event_json(e)).collect::<Vec<_>>().into());
        Value::Object(m)
    }

    fn events(&self) -> &[ovr::Event] {
        self.page.as_ref().map_or(&[][..], |p| &p.events[..])
    }

    /// An event as screens get it: with its read mark, and whether it changed since it was read.
    fn event_json(&self, e: &ovr::Event) -> Value {
        let mut v = e.json();
        let (read, changed) = self.marks.get(&e.id).copied().unwrap_or_default();
        v["read"] = read.into();
        v["changed"] = changed.into();
        v
    }

    /// `OVR`'s body, and in the state: the connection on or off, the game chosen, whether it is polled, the link,
    /// the site's last update.
    fn link(&self) -> Value {
        json!({
            "on": self.on, "game": self.game, "polling": self.polling(), "connected": self.connected,
            "last_update": self.page.as_ref().and_then(|p| p.updated.clone()),
        })
    }

    /// `MATCHINFO`'s body: score, period, clock (total game time), teams and the penalties running.
    fn info(&self) -> Value {
        let team = |t: Option<&ovr::Team>| t.map_or(Value::Null, |t| json!({"name": t.name, "code": t.code}));
        let page = self.page.as_ref();
        json!({
            "score": {"home": self.score.0, "away": self.score.1}, "period": period_label(self.period), "clock": self.clock,
            "final": self.final_,
            "home": team(page.and_then(|p| p.home.as_ref()).or(self.hand.0.as_ref())),
            "away": team(page.and_then(|p| p.away.as_ref()).or(self.hand.1.as_ref())),
            "penalties": self.penalties(),
        })
    }

    /// The penalties that started and whose end is after the clock (the last event's clock when there is none); none after the game.
    fn penalties(&self) -> Vec<Value> {
        let Some(page) = self.page.as_ref().filter(|_| !self.final_) else { return Vec::new() };
        let now = self.clock.as_deref().or(page.events.last().map(|e| e.clock.as_str())).map_or(0, secs);
        let side = |code: &str| {
            if page.home.as_ref().is_some_and(|t| t.code == code) {
                "home".into()
            } else if page.away.as_ref().is_some_and(|t| t.code == code) {
                "away".into()
            } else {
                Value::Null
            }
        };
        page.events
            .iter()
            .filter_map(|e| {
                let ovr::Kind::Penalty { minutes, player, from, to, .. } = &e.kind else { return None };
                let start = from.clone().unwrap_or_else(|| e.clock.clone());
                let end = to.clone().unwrap_or_else(|| mmss(secs(&start) + minutes * 60));
                (secs(&start) <= now && secs(&end) > now).then(|| {
                    json!({
                        "team": e.team, "side": side(&e.team), "number": player.as_ref().map(|p| p.number.to_string()),
                        "minutes": minutes, "start": start, "end": end,
                    })
                })
            })
            .collect()
    }

    pub(crate) fn info_event(&self) -> Event {
        ev("MATCHINFO", self.info())
    }

    fn shown(&self) -> Value {
        self.info()
    }

    /// Whether the game chosen is read from the site: the connection on, a game chosen, the fetcher running.
    pub fn polling(&self) -> bool {
        self.on && self.poller && self.game.is_some()
    }

    /// `OVR` when on/off, the game, polling, the link or the last update changed.
    fn link_event(&self, before: &Value) -> Option<Event> {
        let now = self.link();
        (now != *before).then(|| ev("OVR", now))
    }

    /// Whether the day's list for `date` was read in the last [`GAMES_FOR_MS`].
    pub fn games_fresh(&self, date: &str, now: u64) -> bool {
        self.games.get(date).is_some_and(|(_, at)| now.saturating_sub(*at) < GAMES_FOR_MS)
    }

    /// The day's list read for `date`, its status as of `today` and `time` (`hh:mm`, local).
    pub fn listed(&mut self, date: &str, games: &[ovr::Listed], today: &str, time: &str, now: u64) {
        let rows = games.iter().map(|g| g.json(g.status(date, today, time))).collect();
        self.games.insert(date.to_string(), (rows, now));
        self.lists = true;
    }

    pub fn apply(&mut self, op: &MatchOp) -> Result<(Reply, Vec<Event>), u16> {
        let mut events = Vec::new();
        let reply = match op {
            MatchOp::Info => Reply::One(self.json().to_string()),
            MatchOp::Log(n) => {
                let all = self.events();
                let from = all.len().saturating_sub(n.unwrap_or(all.len()));
                Reply::List(all[from..].iter().map(|e| self.event_json(e).to_string()).collect())
            }
            MatchOp::Read(id, read) => {
                let e = self.events().iter().find(|e| e.id == *id).ok_or(404u16)?.clone();
                self.marks.insert(id.clone(), (*read, false));
                events.push(ev("MATCH", self.event_json(&e)));
                Reply::Ok
            }
            MatchOp::Games(date) => {
                if !self.lists {
                    return Err(501);
                }
                let date = date.as_ref().or(self.today.as_ref()).ok_or(404u16)?;
                let (rows, _) = self.games.get(date).ok_or(500u16)?;
                Reply::One(Value::Array(rows.clone()).to_string())
            }
            MatchOp::Roster => Reply::One(self.roster.as_ref().ok_or(404u16)?.json().to_string()),
            MatchOp::Set(s) => {
                // While OVR is connected its data rules.
                if self.connected {
                    return Err(403);
                }
                let home = hand_team(self.hand.0.as_ref(), s.home_name.as_deref(), s.home_code.as_deref())?;
                let away = hand_team(self.hand.1.as_ref(), s.away_name.as_deref(), s.away_code.as_deref())?;
                let before = self.shown();
                self.hand = (home, away);
                self.score = (s.home.unwrap_or(self.score.0), s.away.unwrap_or(self.score.1));
                self.period = s.period.unwrap_or(self.period);
                if s.clock.is_some() {
                    self.clock = s.clock.clone();
                }
                if self.shown() != before {
                    events.push(self.info_event());
                }
                Reply::Ok
            }
            MatchOp::Game(g) => {
                if *g != self.game {
                    events = self.switch(g.clone());
                }
                Reply::Ok
            }
            MatchOp::Ovr(on) => {
                // Nothing would read the site: say so rather than look on.
                if *on && !self.poller {
                    return Err(501);
                }
                events.extend(self.set_on(*on));
                Reply::Ok
            }
        };
        Ok((reply, events))
    }

    /// The OVR connection on or off. Off stops polling (a page still on its way is dropped) and OVR is no
    /// longer connected, so MATCH SET works; the game chosen and what was read of it stay, for when it is on again.
    pub fn set_on(&mut self, on: bool) -> Vec<Event> {
        let link = self.link();
        self.on = on;
        self.fails = 0;
        if !on {
            self.connected = false;
        }
        self.link_event(&link).into_iter().collect()
    }

    /// Follow another game (or none): everything of the old one goes (its events, line-up, teams, score, period,
    /// clock, penalties, the values set by hand) and the new one starts from nothing, with its own read marks if
    /// it was followed before. The screens get `MATCHGAME` with the whole match state, to replace what they
    /// have, then `OVR` and `MATCHINFO` as they changed.
    fn switch(&mut self, g: Option<String>) -> Vec<Event> {
        let link = self.link();
        let before = self.shown();
        let marks = std::mem::take(&mut self.marks);
        if let Some(old) = self.game.take()
            && !marks.is_empty()
        {
            self.kept.insert(old, marks);
        }
        self.marks = g.as_ref().and_then(|g| self.kept.remove(g)).unwrap_or_default();
        self.game = g;
        self.switches += 1;
        self.connected = false;
        self.fails = 0;
        self.page = None;
        self.roster = None;
        self.score = (0, 0);
        self.period = 0;
        self.clock = None;
        self.final_ = false;
        self.hand = (None, None);
        let mut events = vec![ev("MATCHGAME", self.json())];
        events.extend(self.link_event(&link));
        if self.shown() != before {
            events.push(self.info_event());
        }
        events
    }

    /// A page read for `game`. The first page after being down says `OVR` connected; then each change is a
    /// `MATCH` event (a removed one has `"removed":true` and no details), and score, period or clock changes a
    /// `MATCHINFO`. A page for a game no longer followed is dropped.
    pub fn page(&mut self, game: &str, page: Page) -> Vec<Event> {
        let mut out = Vec::new();
        if self.game.as_deref() != Some(game) || !self.on {
            return out;
        }
        self.fails = 0;
        let link = self.link();
        let before = self.shown();
        self.connected = true;
        let first = self.page.is_none();
        let old = self.page.take().map(|p| p.events).unwrap_or_default();
        let changes = ovr::diff(&old, &page.events);
        // The first page of a game followed again: its kept marks stay on the events that are still there.
        if first {
            self.marks.retain(|id, _| page.events.iter().any(|e| e.id == *id));
        }
        let last_goal = page.events.iter().rev().find_map(|e| if let ovr::Kind::Goal { score, .. } = e.kind { Some(score) } else { None });
        self.score = page.score.or(last_goal).unwrap_or((0, 0));
        self.period = page.period.or(page.events.last().map(|e| e.period)).unwrap_or(self.period);
        // The total game time: the site's clock within the period, or the last one kept, and never before the
        // last event.
        let last_event = page.events.last().map(|e| e.clock.clone());
        let clock = page.clock.as_deref().map(|c| total_clock(self.period, c)).or(self.clock.clone());
        self.clock = if page.final_ {
            None
        } else {
            match (clock, last_event) {
                (Some(c), Some(e)) => Some(if secs(&e) > secs(&c) { e } else { c }),
                (c, e) => c.or(e),
            }
        };
        self.final_ = page.final_;
        self.page = Some(page);
        out.extend(self.link_event(&link));
        for c in changes {
            out.push(match c {
                Change::New(e) => {
                    if !first {
                        self.marks.remove(&e.id);
                    }
                    ev("MATCH", self.event_json(&e))
                }
                Change::Corrected(e) => {
                    // A read event that changes stays read, and says it changed.
                    if let Some(m) = self.marks.get_mut(&e.id).filter(|m| m.0) {
                        m.1 = true;
                    }
                    ev("MATCH", self.event_json(&e))
                }
                Change::Removed(e) => {
                    let (read, _) = self.marks.remove(&e.id).unwrap_or_default();
                    ev(
                        "MATCH",
                        json!({"id": e.id, "type": e.kind.name(), "period": e.period, "clock": e.clock, "team": e.team, "removed": true, "read": read, "changed": false}),
                    )
                }
            });
        }
        if self.shown() != before {
            out.push(self.info_event());
        }
        out
    }

    pub fn roster(&mut self, game: &str, roster: Roster) {
        if self.game.as_deref() == Some(game) {
            self.roster = Some(roster);
        }
    }

    /// A fetch failed; after [`FAILS`] in a row, `OVR` says not connected (and MATCH SET works again).
    pub fn failed(&mut self, game: &str) -> Vec<Event> {
        if self.game.as_deref() != Some(game) || !self.on {
            return Vec::new();
        }
        self.fails += 1;
        if self.fails >= FAILS && self.connected {
            let link = self.link();
            self.connected = false;
            return self.link_event(&link).into_iter().collect();
        }
        Vec::new()
    }

    /// For the state: `match` next to `channels`.
    pub fn state(&self, into: &mut Map<String, Value>) {
        into.insert("match".into(), self.json());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::MatchSet;

    /// Requirements: RP-45.
    #[test]
    fn the_clock_runs_over_the_whole_game() {
        // The site's clock within the 2nd period, and one already over the whole game.
        assert_eq!(total_clock(2, "07:00"), "27:00");
        assert_eq!(total_clock(2, "27:00"), "27:00");
        assert_eq!(total_clock(1, "09:30"), "09:30");
        assert_eq!(total_clock(4, "02:10"), "62:10");
        assert_eq!((period_label(0), period_label(3), period_label(4), period_label(5)), (json!(0), json!(3), json!("OT"), json!("OT")));
    }

    /// Requirements: RP-86.
    #[test]
    fn teams_by_hand_are_cleaned_shown_until_ovr_names_them_and_go_with_another_game() {
        let set = |g: &mut Game, s: MatchSet| g.apply(&MatchOp::Set(s)).map(|(_, e)| e);
        let mut g = Game { on: true, poller: true, ..Game::default() };
        let ev = set(
            &mut g,
            MatchSet {
                home_name: Some("  Testby HC ".into()),
                away_name: Some("Norrby IK".into()),
                away_code: Some("nor k".into()),
                ..MatchSet::default()
            },
        )
        .unwrap();
        assert_eq!(ev[0].name, "MATCHINFO");
        assert_eq!(
            (ev[0].body["home"].clone(), ev[0].body["away"].clone()),
            (json!({"name": "Testby HC", "code": "TES"}), json!({"name": "Norrby IK", "code": "NORK"}))
        );
        // A short form alone changes the team set before; a new name alone gets a new short form.
        set(&mut g, MatchSet { home_code: Some("tby".into()), ..MatchSet::default() }).unwrap();
        assert_eq!(g.json()["home"], json!({"name": "Testby HC", "code": "TBY"}));
        set(&mut g, MatchSet { away_name: Some("Hammarby Ö".into()), ..MatchSet::default() }).unwrap();
        assert_eq!(g.json()["away"], json!({"name": "Hammarby Ö", "code": "HAM"}));
        // Nothing changed: no event. An empty name takes the team off; a short form for no team is refused.
        assert!(set(&mut g, MatchSet { home_code: Some("TBY".into()), ..MatchSet::default() }).unwrap().is_empty());
        set(&mut g, MatchSet { away_name: Some("".into()), ..MatchSet::default() }).unwrap();
        assert_eq!(g.json()["away"], Value::Null);
        assert_eq!(set(&mut g, MatchSet { away_code: Some("X".into()), ..MatchSet::default() }).unwrap_err(), 403);
        let long = "x".repeat(50);
        set(&mut g, MatchSet { away_name: Some(long), ..MatchSet::default() }).unwrap();
        assert_eq!(g.json()["away"]["name"].as_str().unwrap().len(), 40);
        // OVR's page names the teams: they are shown, and while OVR is connected the names cannot be set.
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        assert_eq!((g.json()["home"].clone(), g.hand.0.clone()), (Value::Null, None), "another game drops the names by hand");
        set(&mut g, MatchSet { home_name: Some("Hemby".into()), ..MatchSet::default() }).unwrap();
        assert_eq!(g.json()["home"]["name"], json!("Hemby"));
        g.page("1", ovr::parse_events(include_str!("../tests/ovr/events-live-1.html")).unwrap());
        assert_eq!(g.json()["home"], json!({"name": "Testby HC", "code": "TBY"}));
        assert_eq!(set(&mut g, MatchSet { home_name: Some("X".into()), ..MatchSet::default() }).unwrap_err(), 403);
    }

    /// Requirements: RP-47.
    #[test]
    fn read_marks_follow_corrections() {
        let page = |assists: usize| {
            let mut p = ovr::parse_events(include_str!("../tests/ovr/events-live-1.html")).unwrap();
            let ovr::Kind::Goal { assists: a, .. } = &mut p.events[4].kind else { panic!() };
            a.extend((0..assists).map(|n| ovr::Player { number: n as u32, first: "A".into(), last: "B".into() }));
            p
        };
        let mut g = Game { on: true, poller: true, ..Game::default() };
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        g.page("1", page(0));
        let id = "0724-goal-PRV".to_string();
        let (_, ev) = g.apply(&MatchOp::Read(id.clone(), true)).unwrap();
        assert_eq!((ev[0].body["read"].clone(), ev[0].body["changed"].clone()), (json!(true), json!(false)));
        let ev = g.page("1", page(1));
        let m = ev.iter().find(|e| e.name == "MATCH").unwrap();
        assert_eq!((m.body["id"].as_str(), m.body["read"].clone(), m.body["changed"].clone()), (Some(id.as_str()), json!(true), json!(true)));
        // Unread, then corrected again: no changed.
        g.apply(&MatchOp::Read(id.clone(), false)).unwrap();
        let ev = g.page("1", page(2));
        assert_eq!(ev.iter().find(|e| e.name == "MATCH").unwrap().body["changed"], json!(false));
        assert_eq!(g.apply(&MatchOp::Read("nope".into(), true)).err(), Some(404));
        assert_eq!(g.apply(&MatchOp::Games(None)).err(), Some(501));
    }

    /// Requirements: RP-48.
    #[test]
    fn another_game_starts_from_nothing_with_its_own_marks() {
        let live = || ovr::parse_events(include_str!("../tests/ovr/events-live-1.html")).unwrap();
        let goal = "0724-goal-PRV".to_string();
        let mut g = Game { on: true, poller: true, ..Game::default() };
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        g.page("1", live());
        g.apply(&MatchOp::Read(goal.clone(), true)).unwrap();
        assert_eq!(g.score, (0, 1));

        // Another game, nothing on it yet: the old game's events, teams, score and clock go.
        let (_, ev) = g.apply(&MatchOp::Game(Some("2".into()))).unwrap();
        assert_eq!(ev.iter().map(|e| e.name).collect::<Vec<_>>(), ["MATCHGAME", "OVR", "MATCHINFO"]);
        let st = &ev[0].body;
        assert_eq!((st["game"].clone(), st["events"].clone(), st["home"].clone()), (json!("2"), json!([]), Value::Null));
        assert_eq!((st["score"].clone(), st["clock"].clone(), st["period"].clone()), (json!({"home": 0, "away": 0}), Value::Null, json!(0)));
        let mut empty = live();
        empty.events.clear();
        empty.score = None;
        g.page("2", empty);
        assert!(g.json()["events"].as_array().unwrap().is_empty());
        assert_eq!(g.apply(&MatchOp::Read(goal.clone(), true)).err(), Some(404));

        // Back to the first game: its own read mark comes back with its events.
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        g.page("1", live());
        let events = g.json()["events"].as_array().unwrap().clone();
        assert_eq!(events.iter().filter(|e| e["read"] == json!(true)).map(|e| e["id"].clone()).collect::<Vec<_>>(), [json!(goal)]);

        // A game never followed has none of them, though its events have the same ids.
        g.apply(&MatchOp::Game(Some("3".into()))).unwrap();
        g.page("3", live());
        assert!(g.json()["events"].as_array().unwrap().iter().all(|e| e["read"] == json!(false)));

        // OFF: nothing of any game.
        let (_, ev) = g.apply(&MatchOp::Game(None)).unwrap();
        assert_eq!((ev[0].name, ev[0].body["game"].clone(), ev[0].body["events"].clone()), ("MATCHGAME", Value::Null, json!([])));
        assert_eq!((g.score, g.period, g.clock.clone(), g.roster.is_none()), ((0, 0), 0, None, true));
        // The same game again changes nothing.
        assert!(g.apply(&MatchOp::Game(None)).unwrap().1.is_empty());
    }

    /// Requirements: RP-80.
    #[test]
    fn the_ovr_connection_is_on_or_off_and_keeps_the_game() {
        let live = || ovr::parse_events(include_str!("../tests/ovr/events-live-1.html")).unwrap();
        let mut g = Game::default();
        // Nothing reads the site: ON is refused, OFF is fine.
        assert_eq!(g.apply(&MatchOp::Ovr(true)).err(), Some(501));
        assert!(g.apply(&MatchOp::Ovr(false)).unwrap().1.is_empty(), "already off");
        g.poller = true;
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        // Off: the game is chosen but not polled, and a page is dropped.
        assert!(!g.polling());
        assert!(g.page("1", live()).is_empty());
        let (_, ev) = g.apply(&MatchOp::Ovr(true)).unwrap();
        assert_eq!((ev[0].name, ev[0].body["on"].clone(), ev[0].body["polling"].clone()), ("OVR", json!(true), json!(true)));
        g.page("1", live());
        assert!(g.connected);
        assert_eq!(g.apply(&MatchOp::Set(Default::default())).err(), Some(403));
        // Off again: not connected (MATCH SET works), the game and what was read of it kept.
        let (_, ev) = g.apply(&MatchOp::Ovr(false)).unwrap();
        assert_eq!(ev.len(), 1);
        assert_eq!(
            ev[0].body,
            json!({"on": false, "game": "1", "polling": false, "connected": false, "last_update": "2026-12-20 10:20:00"})
                .as_object()
                .unwrap()
                .clone()
        );
        assert_eq!((g.game.as_deref(), g.score), (Some("1"), (0, 1)));
        assert!(g.apply(&MatchOp::Set(Default::default())).is_ok());
        assert!(g.failed("1").is_empty() && g.page("1", live()).is_empty(), "nothing read while off");
        // On again: the same page only says connected, nothing new.
        g.apply(&MatchOp::Ovr(true)).unwrap();
        let ev = g.page("1", live());
        assert_eq!(ev.iter().map(|e| e.name).collect::<Vec<_>>(), ["OVR"]);
        // MATCH GAME OFF: no game, the connection stays on, nothing polled.
        g.apply(&MatchOp::Game(None)).unwrap();
        assert_eq!((g.on, g.polling(), g.json()["on"].clone()), (true, false, json!(true)));
    }
}
