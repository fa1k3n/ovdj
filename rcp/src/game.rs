//! The match: score, period and clock, set by hand until OVR is connected; then the game followed on OVR, its
//! events and line-up. Like the core it takes commands and the OVR edge's results, and gives replies and events
//! (topic MATCH). The read-out text is built by the screens, not here.
//!
//! Players' names are kept in memory only, for the running game.

use serde_json::{Map, Value, json};

use crate::core::{Event, Reply};
use crate::line::{MatchOp, Topic};
use crate::ovr::{self, Change, Page, Roster};

/// Failed fetches in a row before OVR counts as down.
pub const FAILS: u32 = 3;

#[derive(Default)]
pub struct Game {
    /// The game followed on OVR (its id on stats.swehockey.se).
    pub game: Option<String>,
    pub connected: bool,
    fails: u32,
    /// The last page read for the game followed.
    pub page: Option<Page>,
    pub roster: Option<Roster>,
    pub score: (u32, u32),
    pub period: u32,
    pub clock: Option<String>,
    pub final_: bool,
}

fn ev(name: &'static str, body: Value) -> Event {
    let Value::Object(body) = body else { unreachable!("events are objects") };
    Event { name, topic: Topic::Match, body }
}

impl Game {
    /// `MATCH INFO`, and `match` in SUBSCRIBE's and INFO's state.
    pub fn json(&self) -> Value {
        let team = |t: Option<&ovr::Team>| t.map_or(Value::Null, |t| json!({"name": t.name, "code": t.code}));
        let page = self.page.as_ref();
        json!({
            "game": self.game, "ovr": self.connected,
            "home": team(page.and_then(|p| p.home.as_ref())), "away": team(page.and_then(|p| p.away.as_ref())),
            "score": [self.score.0, self.score.1], "period": self.period, "clock": self.clock, "final": self.final_,
            "updated": page.and_then(|p| p.updated.clone()),
            "stats": page.and_then(|p| p.stats.as_ref()).map(ovr::Stats::json),
        })
    }

    pub(crate) fn info_event(&self) -> Event {
        ev("MATCHINFO", json!({"score": [self.score.0, self.score.1], "period": self.period, "clock": self.clock, "final": self.final_}))
    }

    fn shown(&self) -> ((u32, u32), u32, Option<String>, bool) {
        (self.score, self.period, self.clock.clone(), self.final_)
    }

    pub fn apply(&mut self, op: &MatchOp) -> Result<(Reply, Vec<Event>), u16> {
        let mut events = Vec::new();
        let reply = match op {
            MatchOp::Info => Reply::One(self.json().to_string()),
            MatchOp::Log(n) => {
                let all = self.page.as_ref().map_or(&[][..], |p| &p.events[..]);
                let from = all.len().saturating_sub(n.unwrap_or(all.len()));
                Reply::List(all[from..].iter().map(|e| e.json().to_string()).collect())
            }
            MatchOp::Roster => Reply::One(self.roster.as_ref().ok_or(404u16)?.json().to_string()),
            MatchOp::Set(s) => {
                // While OVR is connected its data rules.
                if self.connected {
                    return Err(403);
                }
                let before = self.shown();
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
                    if self.connected {
                        events.push(ev("OVR", json!({"connected": false})));
                    }
                    self.game = g.clone();
                    self.connected = false;
                    self.fails = 0;
                    self.page = None;
                    self.roster = None;
                    self.final_ = false;
                }
                Reply::Ok
            }
        };
        Ok((reply, events))
    }

    /// A page read for `game`. The first page after being down says `OVR` connected; then each change is a
    /// `MATCH` event (a removed one has `"removed":true` and no details), and score, period or clock changes a
    /// `MATCHINFO`. A page for a game no longer followed is dropped.
    pub fn page(&mut self, game: &str, page: Page) -> Vec<Event> {
        let mut out = Vec::new();
        if self.game.as_deref() != Some(game) {
            return out;
        }
        self.fails = 0;
        if !self.connected {
            self.connected = true;
            out.push(ev("OVR", json!({"connected": true})));
        }
        let old = self.page.take().map(|p| p.events).unwrap_or_default();
        for c in ovr::diff(&old, &page.events) {
            out.push(match c {
                Change::New(e) | Change::Corrected(e) => ev("MATCH", e.json()),
                Change::Removed(e) => {
                    ev("MATCH", json!({"id": e.id, "type": e.kind.name(), "period": e.period, "clock": e.clock, "team": e.team, "removed": true}))
                }
            });
        }
        let before = self.shown();
        let last_goal = page.events.iter().rev().find_map(|e| if let ovr::Kind::Goal { score, .. } = e.kind { Some(score) } else { None });
        self.score = page.score.or(last_goal).unwrap_or((0, 0));
        self.period = page.period.or(page.events.last().map(|e| e.period)).unwrap_or(self.period);
        self.clock = page.clock.clone().or(if page.final_ { None } else { self.clock.clone() });
        self.final_ = page.final_;
        if self.shown() != before {
            out.push(self.info_event());
        }
        self.page = Some(page);
        out
    }

    pub fn roster(&mut self, game: &str, roster: Roster) {
        if self.game.as_deref() == Some(game) {
            self.roster = Some(roster);
        }
    }

    /// A fetch failed; after [`FAILS`] in a row, `OVR` says not connected (and MATCH SET works again).
    pub fn failed(&mut self, game: &str) -> Vec<Event> {
        if self.game.as_deref() != Some(game) {
            return Vec::new();
        }
        self.fails += 1;
        if self.fails >= FAILS && self.connected {
            self.connected = false;
            return vec![ev("OVR", json!({"connected": false}))];
        }
        Vec::new()
    }

    /// For the state: `match` next to `channels`.
    pub fn state(&self, into: &mut Map<String, Value>) {
        into.insert("match".into(), self.json());
    }
}
