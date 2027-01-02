//! The match, read as two sections (#191): the **game time** ([`GameTime`]: what a venue's scoreboard shows) and
//! the **match data** ([`Record`]: the game's events; the line-up). Each is fed by one adapter or none, switched while
//! the server runs ([`TimeAdapter`], [`DataAdapter`], [`Game::feed`]). Nothing is merged: when the two disagree about
//! the score the screens are told (`mismatch`). `MATCH SET` always works; an adapter's next report replaces what it set.
//!
//! Like the core it takes commands and the OVR edge's results, and gives replies and events (topic MATCH). The
//! read-out text is built by the screens, not here.
//!
//! Players' names are kept in memory only, for the running game, whatever the adapter.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value, json};

use crate::core::{Event, Reply};
use crate::feed::{self, Change, Page, Roster};
use crate::line::{MatchOp, Topic};
use crate::words::mmss;

pub(crate) use crate::words::secs;
pub use crate::words::{Adapters, DataAdapter, Format, OVR, Overtime, Source, TimeAdapter};

/// Failed fetches in a row before OVR counts as down.
pub const FAILS: u32 = 3;
/// So many readings in a row that say a begun game has not begun (#613), about a minute, and it is so: the table started it over.
pub const BLANKS: u32 = 6;

/// The game time: what a venue's scoreboard shows, whichever adapter gives it. Shaped by what score tables send, as
/// they send the most; an adapter that does not know a field leaves it None. A table counts a period down: its clock
/// here is the periods before it and what is gone of this one ([`GameTime::left`] gives the time left back).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameTime {
    pub score: (u32, u32),
    /// 0 before the game, 1 to the format's last, then overtime, then the shots after it.
    pub period: u32,
    /// The total game time (`27:00` is 7 minutes into the 2nd period), as of the last report.
    pub clock: Option<String>,
    /// Whether the clock runs. OVR and by hand do not say.
    pub running: Option<bool>,
    /// How long the overtime is, in seconds. OVR and by hand do not say.
    pub overtime: Option<u32>,
    /// Where the period begins on the total clock and how long it is, seconds, when the site says so ([`Page::span`]): that holds,
    /// whatever the format says (#870).
    pub span: Option<(u32, u32)>,
    pub final_: bool,
    /// Each penalty given, running or not: [`GameTime::running_penalties`] are those of now.
    pub penalties: Vec<Penalty>,
    /// The timeouts taken, home and away.
    pub timeouts: (u32, u32),
}

/// What the site said last of the game followed ([`Game::last_said`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LastSaid {
    pub time: Option<GameTime>,
    pub home: Option<feed::Team>,
    pub away: Option<feed::Team>,
}

/// A penalty as a scoreboard has it: a side and a number, no name (that is the line-up's, by the number).
#[derive(Clone, Debug, PartialEq)]
pub struct Penalty {
    /// The team's short form, as the adapter has it.
    pub team: String,
    /// `home` or `away`; None when the team is neither.
    pub side: Option<&'static str>,
    /// None for a team penalty.
    pub number: Option<String>,
    pub minutes: u32,
    /// Total game time; its time left is `end` less the clock.
    pub start: String,
    pub end: String,
}

/// A penalty or a foul as the site has it, by number and never by name (RP-50).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Given<'a> {
    /// The site's own where it has one; OVR's are made of the time and the place on the page, and move when one is entered late.
    pub id: &'a str,
    pub clock: &'a str,
    pub team: &'a str,
    /// None for a team's own.
    pub number: Option<u32>,
    /// None: a foul.
    pub minutes: Option<u32>,
}

impl GameTime {
    /// The time left in the period, seconds: None before the game, after it, without a clock, in an overtime of
    /// unknown length, or when the clock is not within the period.
    pub fn left(&self, f: &Format) -> Option<u32> {
        let (end, clock) = (self.end(f)?, secs(self.clock.as_deref()?));
        if clock < self.start(f) { None } else { end.checked_sub(clock) }
    }

    /// Where the period begins on the total clock, seconds.
    fn start(&self, f: &Format) -> u32 {
        self.span.map_or(f.before(self.period), |(from, _)| from)
    }

    /// The clock is at the period's end or past it, as when the format was changed for one with shorter periods (#845).
    fn is_over(&self, f: &Format) -> bool {
        self.end(f).zip(self.clock.as_deref()).is_some_and(|(end, c)| secs(c) >= end)
    }

    /// Where the period ends on the total clock, seconds; None before the game and in an overtime of unknown length.
    fn end(&self, f: &Format) -> Option<u32> {
        let length = match self.span {
            Some((_, length)) => length,
            None if self.period > f.periods => self.overtime(f)?,
            None => f.length,
        };
        (self.period > 0).then(|| self.start(f) + length)
    }

    /// How long the overtime is: as reported, else as the format has it.
    pub fn overtime(&self, f: &Format) -> Option<u32> {
        self.overtime.or(if let Overtime::Length(s) = f.overtime { Some(s) } else { None })
    }

    /// The penalties that have started and whose end is after the clock; none after the game.
    pub fn running_penalties(&self) -> impl Iterator<Item = &Penalty> {
        let now = self.clock.as_deref().map_or(0, secs);
        self.penalties.iter().filter(move |p| !self.final_ && secs(&p.start) <= now && secs(&p.end) > now)
    }

    /// What OVR's page says; `was` is what its page before said.
    fn from_page(page: &Page, was: Option<&GameTime>, f: &Format) -> GameTime {
        let last_goal = page.events.iter().rev().find_map(|e| if let feed::Kind::Goal { score, .. } = e.kind { Some(score) } else { None });
        let period =
            page.period.or(page.events.last().map(|e| e.period)).map(|p| f.site_period(p, page.regular)).or(was.map(|w| w.period)).unwrap_or(0);
        // The total game time: the site's clock within the period, or the last one kept, and never before the
        // last event.
        let last_event = page.events.last().map(|e| e.clock.clone());
        let clock =
            page.clock.as_deref().map(|c| if page.total { c.to_string() } else { f.total_clock(period, c) }).or(was.and_then(|w| w.clock.clone()));
        let clock = match (clock, last_event) {
            (Some(c), Some(e)) => Some(if secs(&e) > secs(&c) { e } else { c }),
            (c, e) => c.or(e),
        };
        let side = |code: &str| {
            let is = |t: &Option<feed::Team>| t.as_ref().is_some_and(|t| t.code == code);
            if is(&page.home) {
                Some("home")
            } else if is(&page.away) {
                Some("away")
            } else {
                None
            }
        };
        let penalties = page.events.iter().filter_map(|e| {
            let feed::Kind::Penalty { minutes, player, from, to, .. } = &e.kind else { return None };
            let start = from.clone().unwrap_or_else(|| e.clock.clone());
            let end = to.clone().unwrap_or_else(|| mmss(secs(&start) + minutes * 60));
            Some(Penalty {
                team: e.team.clone(),
                side: side(&e.team),
                number: player.as_ref().map(|p| p.number.to_string()),
                minutes: *minutes,
                start,
                end,
            })
        });
        let timeouts = |s: &str| page.events.iter().filter(|e| e.kind == feed::Kind::Timeout && side(&e.team) == Some(s)).count() as u32;
        GameTime {
            score: page.score.or(last_goal).unwrap_or((0, 0)),
            period,
            clock: clock.filter(|_| !page.final_),
            running: None,
            overtime: None,
            span: page.span,
            final_: page.final_,
            penalties: penalties.collect(),
            timeouts: (timeouts("home"), timeouts("away")),
        }
    }
}

/// What the clock by hand did (see [`Game::run`]).
pub enum Ran {
    No,
    /// It went on.
    On,
    /// It came to the period's end, and stands.
    Over(Event),
}

/// The match data: the game's record as its adapter last gave it.
#[derive(Default)]
pub struct Record {
    events: Vec<feed::Event>,
    /// The score of the record, which may differ from the game time's.
    score: (u32, u32),
    stats: Option<feed::Stats>,
}

/// The venue's scoreboard on an input of this computer (#533): all it says is whether the game clock runs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Board {
    /// None: the input cannot be read.
    pub running: Option<bool>,
    /// It could be read once.
    read: bool,
}

/// A period is over when so little is left at a stop, seconds: the engine's count and the scoreboard's may differ a little.
const NEARLY: u32 = 5;
/// So little that the period is over at once: a clock put right by hand is set in whole seconds (#552).
const LAST: u32 = 1;
/// And a start is the next period's when it has been over for so long, ms. Before that it is the same period's last seconds.
const BETWEEN: u64 = 60_000;

#[derive(Default)]
pub struct Game {
    /// The time now, ms, and when the clock by hand was started, stopped or set, with what it said then, in ms: the part of a
    /// second that has gone is kept over a stop (#469).
    now: u64,
    ran: (u64, u64),
    /// The clock by hand has gone on by itself: what it said when somebody last started or set it (#477).
    pub from: Option<String>,
    /// What feeds the game time, and the match data. Server state (`MATCH GAMETIME`, `MATCH MATCHDATA`).
    pub gametime: Option<TimeAdapter>,
    pub matchdata: Option<DataAdapter>,
    /// The game time, as its adapter last gave it, or as set by hand since.
    pub time: GameTime,
    /// The game time was last set by hand: no report has come since.
    pub time_set: bool,
    /// The period or the clock was, and not only the score: the format then says where the period is.
    pub clock_set: bool,
    /// Somebody stopped the clock, and it has not been started since: another format does not start it, though the arena's goes (#999).
    pub halted: bool,
    /// The scoreboard's input, when one is wired.
    pub board: Option<Board>,
    /// How this game is played (#289), and the venue's own formats beside those built in.
    pub format: Format,
    pub formats: Vec<Format>,
    /// The match data, once its adapter gave some for this game.
    record: Option<Record>,
    /// What OVR's last page says of the game time, whichever adapter feeds it.
    site_time: Option<GameTime>,
    /// The site that `game` is on and `MATCH GAMES` lists: the one that feeds something, or did last.
    pub source: Source,
    /// The game chosen, its id on the site.
    pub game: Option<String>,
    /// OVR answers: the last page was read.
    pub connected: bool,
    fails: u32,
    /// Readings in a row without anything of a game that has begun ([`BLANKS`]).
    blanks: u32,
    /// The site has said that the game followed has begun: saved, as a restart forgets the page itself (#629).
    pub begun: bool,
    /// The last page read for the game followed.
    pub page: Option<Page>,
    pub roster: Option<Roster>,
    /// Home and away as the site named them before a restart (#658), until its first page.
    named: (Option<feed::Team>, Option<feed::Team>),
    /// The teams set by hand (`MATCH SET HOMENAME …`, #77), for a game without OVR: shown while OVR feeds nothing or
    /// has not named the teams, and until its next page. Kept as the score is (state, sessions); a new game keeps them, another OVR game drops them.
    pub hand: (Option<feed::Team>, Option<feed::Team>),
    /// Home and away: the team was set by hand since OVR's last page.
    hand_set: (bool, bool),
    /// Read marks, shared by every screen: event id → (read, changed since it was read).
    marks: HashMap<String, (bool, bool)>,
    /// The read marks of the other games followed since the server started, by game id: following one of them
    /// again brings back its own marks, never another game's. In memory only.
    kept: HashMap<(Source, String), HashMap<String, (bool, bool)>>,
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

/// A team by hand, as `MATCH SET` changes it: a name (trimmed, at most 40 characters; empty takes the team off)
/// and a short form (no spaces, at most 4 characters, in capitals; made from the name when there is none). A short
/// form alone changes the team set before; with none set it is `403`.
fn hand_team(was: Option<&feed::Team>, name: Option<&str>, code: Option<&str>) -> Result<Option<feed::Team>, u16> {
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
    Ok(Some(feed::Team { name, code: code.to_uppercase() }))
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
        m.insert("stats".into(), self.record.as_ref().and_then(|r| r.stats.as_ref()).map_or(Value::Null, feed::Stats::json));
        m.insert("formats".into(), self.all_formats());
        m.insert("events".into(), self.events().iter().map(|e| self.event_json(e)).collect::<Vec<_>>().into());
        Value::Object(m)
    }

    /// Every format there is, those built in first, each with whether it is one. The venue's own of the same name, from before
    /// it was built in, is instead of it.
    fn all_formats(&self) -> Value {
        let one = |f: &Format, built_in: bool| {
            let mut v = Value::from(f.clone());
            v["built_in"] = built_in.into();
            v
        };
        let hidden = |f: &&Format| !self.formats.iter().any(|o| o.is(&f.name));
        Format::built_in().iter().filter(hidden).map(|f| one(f, true)).chain(self.formats.iter().map(|f| one(f, false))).collect::<Vec<_>>().into()
    }

    /// This game is played so from now on. The game goes on where it is: an overtime stays one, and what OVR has
    /// said is read again with the new format, unless the game time was set by hand since. The same format again changes nothing.
    pub fn play_as(&mut self, f: Format) -> Vec<Event> {
        if f == self.format {
            return Vec::new();
        }
        let (link, before) = (self.link(), self.shown());
        let over = self.time.is_over(&self.format);
        let was = std::mem::replace(&mut self.format, f);
        if self.time.period > was.periods {
            self.time.period = self.time.period - was.periods + self.format.periods;
        }
        // the site's period stays for as long as the game time is the site's, also while it does not answer (#959)
        if self.clock_set || !self.by_site() {
            self.time.span = None;
        }
        if let Some(page) = &self.page {
            self.site_time = Some(GameTime::from_page(page, None, &self.format));
        }
        // a clock that was past the end of a period made too short by mistake is within it again, and the arena's goes; one that was
        // stopped by hand stands
        if over && !self.halted && self.gametime == Some(TimeAdapter::Gpio) {
            self.as_the_board();
        }
        self.take_site(&link, &before, !self.time_set, false)
    }

    /// What the site's last page says, whichever section it feeds. None: nothing read.
    pub(crate) fn site(&self) -> Option<&GameTime> {
        self.site_time.as_ref().filter(|_| self.on())
    }

    /// A team's goal that made its score `n`: what it was worth, and the number of who made it, when the site says it. The page has
    /// the score after each goal, and the first with that many for the team is the one.
    pub(crate) fn scored(&self, home: bool, n: u32) -> Option<(u32, Option<u32>)> {
        let goals = self.page.as_ref()?.events.iter().filter_map(|e| match &e.kind {
            feed::Kind::Goal { score, points, scorer, .. } => Some((if home { *score } else { (score.1, score.0) }, *points, scorer)),
            _ => None,
        });
        let (_, points, who) = goals.filter(|(s, ..)| s.0 == n).min_by_key(|(s, ..)| s.1)?;
        Some((points, who.as_ref().map(|p| p.number)))
    }

    /// A team's penalties and fouls that the site has, by the game clock: one that is entered late is among the others (#689).
    pub(crate) fn given(&self, home: bool) -> Vec<Given<'_>> {
        let Some(page) = &self.page else { return Vec::new() };
        let is = |t: &Option<feed::Team>, e: &feed::Event| t.as_ref().is_some_and(|t| t.code == e.team);
        let of = |e: &&feed::Event| if home { is(&page.home, e) } else { is(&page.away, e) && !is(&page.home, e) };
        let mut all = Vec::new();
        for e in page.events.iter().filter(of) {
            let (player, minutes) = match &e.kind {
                feed::Kind::Penalty { player, minutes, .. } => (player, Some(*minutes)),
                feed::Kind::Foul { player, .. } => (player, None),
                _ => continue,
            };
            all.push(Given { id: &e.id, clock: &e.clock, team: &e.team, number: player.as_ref().map(|p| p.number), minutes });
        }
        all
    }

    /// Nothing is read of this game yet, or OVR has not answered for a while: the next page has more than what happens now.
    pub(crate) fn catching_up(&self) -> bool {
        self.page.is_none() || !self.connected
    }

    fn events(&self) -> &[feed::Event] {
        self.record.as_ref().map_or(&[][..], |r| &r.events[..])
    }

    /// An event as screens get it: with its read mark, and whether it changed since it was read.
    fn event_json(&self, e: &feed::Event) -> Value {
        let mut v = e.json();
        let (read, changed) = self.marks.get(&e.id).copied().unwrap_or_default();
        v["read"] = read.into();
        v["changed"] = changed.into();
        v
    }

    /// Whether OVR feeds a section: the game chosen is followed there.
    pub fn on(&self) -> bool {
        self.by_site() || self.matchdata.is_some()
    }

    /// OVR feeds the game time.
    pub fn by_site(&self) -> bool {
        self.gametime.and_then(TimeAdapter::source).is_some()
    }

    /// Whether the clock runs, as far as anything says: OVR does not, but the scoreboard's input beside it does.
    pub fn runs(&self) -> Option<bool> {
        self.time.running.or(self.board.filter(|_| self.by_site()).and_then(|b| b.running))
    }

    /// Whether the line-up is wanted from OVR.
    pub fn lineup_wanted(&self) -> bool {
        self.matchdata.is_some()
    }

    /// `OVR`'s body, and in the state: the connection on or off, the game chosen, whether it is polled, the link,
    /// the site's last update.
    fn link(&self) -> Value {
        json!({
            "on": self.on(), "source": self.source, "game": self.game, "polling": self.polling(), "connected": self.connected,
            "last_update": self.page.as_ref().and_then(|p| p.updated.clone()),
        })
    }

    /// Whether a section is up to date: `ok`, `waiting` (nothing read of this game yet) or `stale` (OVR no longer
    /// answers: the last that was read stays); None for one without an adapter.
    fn state_of(&self, on: bool, read: bool) -> Option<&'static str> {
        on.then_some(match (self.connected, read) {
            (true, _) => "ok",
            (false, false) => "waiting",
            (false, true) => "stale",
        })
    }

    /// The game time's state, whichever adapter feeds it.
    fn time_state(&self) -> Option<&'static str> {
        match (self.gametime, self.board) {
            (Some(TimeAdapter::Gpio), Some(Board { running: Some(_), .. })) => Some("ok"),
            (Some(TimeAdapter::Gpio), Some(Board { read: true, .. })) => Some("stale"),
            (Some(TimeAdapter::Gpio), _) => Some("waiting"),
            _ => self.state_of(self.by_site(), self.site_time.is_some()),
        }
    }

    /// The teams shown: OVR's when it feeds a section and names them, unless set by hand since; else those set by hand
    /// (else OVR's last).
    fn team(&self, home: bool) -> Option<&feed::Team> {
        let page = self.named_by_site(home);
        let (hand, set) = if home { (self.hand.0.as_ref(), self.hand_set.0) } else { (self.hand.1.as_ref(), self.hand_set.1) };
        if self.on() && !set { page.or(hand) } else { hand.or(page) }
    }

    /// A team as the site has it.
    fn named_by_site(&self, home: bool) -> Option<&feed::Team> {
        match &self.page {
            Some(p) => {
                if home {
                    p.home.as_ref()
                } else {
                    p.away.as_ref()
                }
            }
            None => {
                if home {
                    self.named.0.as_ref()
                } else {
                    self.named.1.as_ref()
                }
            }
        }
    }

    /// What the site has said of the game followed, to be shown after a restart until it answers again (#658): the teams and the game
    /// time, less what was set by hand since. No events and no players: those are kept in memory only (RP-50).
    pub fn last_said(&self) -> LastSaid {
        LastSaid {
            time: self.site_time.clone().filter(|_| self.by_site() && !self.time_set),
            home: self.named_by_site(true).filter(|_| !self.hand_set.0).cloned(),
            away: self.named_by_site(false).filter(|_| !self.hand_set.1).cloned(),
        }
    }

    /// As it was before a restart. The site has not answered yet.
    pub fn said_before(&mut self, was: LastSaid) {
        if self.game.is_none() {
            return;
        }
        self.named = (was.home, was.away);
        if let Some(t) = was.time.filter(|_| self.by_site()) {
            self.time = t.clone();
            (self.from, self.clock_set) = (None, false); // what was saved as set by hand was before the site said this (#999)
            self.site_time = Some(t);
        }
    }

    /// `MATCHINFO`'s body: the game time, the teams, and for each section its adapter and whether it is up to date.
    fn info(&self) -> Value {
        let team = |t: Option<&feed::Team>| t.map_or(Value::Null, |t| json!({"name": t.name, "code": t.code}));
        let score = |(h, a): (u32, u32)| json!({"home": h, "away": a});
        let t = &self.time;
        let penalties: Vec<Value> = t
            .running_penalties()
            .map(|p| json!({"team": p.team, "side": p.side, "number": p.number, "minutes": p.minutes, "start": p.start, "end": p.end}))
            .collect();
        let record = self.record.as_ref().filter(|_| self.matchdata.is_some()).map(|r| r.score);
        json!({
            "score": score(t.score), "period": self.format.label(t.period), "clock": t.clock, "left": t.left(&self.format).map(mmss),
            "running": t.running, "overtime": t.overtime(&self.format).map(mmss),
            "span": t.span.map(|(from, length)| json!({"from": mmss(from), "length": mmss(length)})), "final": t.final_, "format": self.format,
            "timeouts": score(t.timeouts), "penalties": penalties,
            "home": team(self.team(true)), "away": team(self.team(false)),
            "gametime": {"adapter": self.gametime, "state": self.time_state()},
            "scoreboard": self.board.map(|b| json!({"running": b.running})),
            "matchdata": {
                "adapter": self.matchdata, "state": self.state_of(self.matchdata.is_some(), self.record.is_some()),
                "score": record.map(score),
            },
            "mismatch": record.is_some_and(|r| r != t.score),
        })
    }

    pub(crate) fn info_event(&self) -> Event {
        ev("MATCHINFO", self.info())
    }

    fn shown(&self) -> Value {
        self.info()
    }

    /// Whether the game chosen is read from the site: OVR feeds a section, a game chosen, the fetcher running.
    pub fn polling(&self) -> bool {
        self.on() && self.poller && self.game.is_some()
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
    pub fn listed(&mut self, site: Source, date: &str, games: &[feed::Listed], today: &str, time: &str, now: u64) {
        let rows = games.iter().map(|g| g.json(g.status(date, today, time))).collect();
        if site == self.source {
            self.games.insert(date.to_string(), (rows, now));
        }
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
                // Always, whatever feeds the match: it holds until the adapter's next report.
                let time = s.home.is_some() || s.away.is_some() || s.period.is_some() || s.clock.is_some() || s.run.is_some();
                let names = (s.home_name.is_some() || s.home_code.is_some(), s.away_name.is_some() || s.away_code.is_some());
                // A side it says nothing of keeps its team by hand; a short form alone is for the team shown.
                let was = |home: bool, hand: &Option<feed::Team>, set: bool| if set { self.team(home).cloned() } else { hand.clone() };
                let home = hand_team(was(true, &self.hand.0, names.0).as_ref(), s.home_name.as_deref(), s.home_code.as_deref())?;
                let away = hand_team(was(false, &self.hand.1, names.1).as_ref(), s.away_name.as_deref(), s.away_code.as_deref())?;
                let before = self.shown();
                self.hand = (home, away);
                self.hand_set = (self.hand_set.0 || names.0, self.hand_set.1 || names.1);
                self.time_set |= time;
                self.clock_set |= s.period.is_some() || s.clock.is_some();
                let gone = self.gone();
                // a new period or another time while the scoreboard runs: it goes on from there
                let goes = self.gametime == Some(TimeAdapter::Gpio) && self.board.is_some_and(|b| b.running == Some(true));
                let set = (s.period.is_some() || s.clock.is_some()) && s.period.unwrap_or(self.time.period) > 0;
                let run = s.run.or((goes && set).then_some(true));
                let t = &mut self.time;
                t.score = (s.home.unwrap_or(t.score.0), s.away.unwrap_or(t.score.1));
                if let Some(p) = s.period {
                    (t.period, t.span) = (p, None);
                }
                if s.clock.is_some() {
                    t.clock = s.clock.clone();
                } else if s.period.is_some() && t.running.is_some() {
                    // a new period by hand begins from its start, and its clock waits to be started
                    // (and before the game there is none)
                    (t.clock, t.running) = if t.period > 0 { (Some(mmss(self.format.before(t.period))), Some(false)) } else { (None, None) };
                }
                // The game goes on after all.
                t.final_ &= s.period.is_none() && s.clock.is_none() && run != Some(true);
                if let Some(run) = run {
                    t.running = Some(run);
                    if run {
                        t.period = t.period.max(1);
                        // no clock yet, or not one of this period, or one that has gone to its end: from its start
                        let from = t.start(&self.format);
                        let over = || s.clock.is_none() && t.is_over(&self.format);
                        if t.clock.as_deref().is_none_or(|c| secs(c) < from || over()) {
                            t.clock = Some(mmss(from));
                        }
                    }
                }
                self.halted = self.time.running != Some(true) && (self.halted || s.run == Some(false));
                let mut again = false;
                if s.period.is_some() || s.clock.is_some() || s.run.is_some() {
                    // the same second as before: what had gone of it has gone
                    let clock = self.time.clock.as_deref().map_or(0, secs) as u64;
                    let same = s.period.is_none() && s.clock.is_none() && gone / 1000 == clock;
                    self.ran = (self.now, if same { gone } else { clock * 1000 });
                    // a second that begins again reads as before, and the screens have to begin it again too (#489)
                    again = self.time.running == Some(true) && self.ran.1 != gone;
                    self.from = self.time.clock.clone().filter(|_| self.time.running == Some(true));
                }
                if again || self.shown() != before {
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
            MatchOp::Formats => Reply::One(json!({"format": self.format, "formats": self.all_formats()}).to_string()),
            MatchOp::UseFormat(name) => {
                let f = self.formats.iter().cloned().chain(Format::built_in()).find(|f| f.is(name));
                let f = f.or_else(|| Format::by_old_name(name).map(|(now, _)| now)).ok_or(404u16)?;
                events = self.play_as(f);
                Reply::Ok
            }
            MatchOp::SaveFormat(f) => {
                let own = self.formats.iter().position(|o| o.is(&f.name));
                if !f.good() || own.is_none() && Format::built_in().iter().any(|b| b.is(&f.name)) {
                    return Err(403);
                }
                match own {
                    Some(i) => self.formats[i] = f.clone(),
                    None if self.formats.len() >= 30 => return Err(403),
                    None => self.formats.push(f.clone()),
                }
                events = vec![ev("MATCHFORMATS", json!({"formats": self.all_formats()}))];
                events.extend(self.play_as(f.clone()));
                Reply::Ok
            }
            MatchOp::RemoveFormat(name) => {
                let built_in = Format::built_in().iter().any(|b| b.is(name));
                // A game that is played so goes on so.
                let at = self.formats.iter().position(|f| f.is(name)).ok_or(if built_in { 403u16 } else { 404 })?;
                self.formats.remove(at);
                events = vec![ev("MATCHFORMATS", json!({"formats": self.all_formats()}))];
                Reply::Ok
            }
            MatchOp::GameTime(a) => {
                events = self.feed((*a, self.matchdata))?;
                Reply::Ok
            }
            MatchOp::MatchData(a) => {
                events = self.feed((self.gametime, *a))?;
                Reply::Ok
            }
        };
        Ok((reply, events))
    }

    /// Switch the adapters. A section keeps what it has until its new adapter gives something: OVR takes over at once
    /// when it is connected, else at the next page read. The game time without an adapter goes on by hand from what it
    /// was; match data without one is kept for when it is on again, its own score not shown. OVR feeding nothing stops
    /// the polling (a page still on its way is dropped); the game chosen stays.
    pub fn feed(&mut self, (time, data): Adapters) -> Result<Vec<Event>, u16> {
        // Nothing would read the site: say so rather than look on.
        let site = time.and_then(TimeAdapter::source);
        let asked = site.filter(|_| self.gametime != time).or(data.filter(|_| self.matchdata != data));
        if asked.is_some() && !self.poller {
            return Err(501);
        }
        if time == Some(TimeAdapter::Gpio) && self.board.is_none() {
            return Err(501);
        }
        // One game is followed, on one site: the other section comes along to the site asked for, and a game chosen on another goes.
        let (time, data) = match asked {
            Some(s) => (if site.is_some() { Some(s.into()) } else { time }, data.map(|_| s)),
            None => (time, data),
        };
        let mut out = asked.filter(|s| *s != self.source).map_or(Vec::new(), |s| self.go_to(s));
        let (link, before) = (self.link(), self.shown());
        let (new_time, new_data) = (self.gametime != time, self.matchdata != data);
        (self.gametime, self.matchdata) = (time, data);
        if !self.on() {
            self.connected = false;
            self.fails = 0;
        }
        if new_time && time == Some(TimeAdapter::Gpio) {
            self.as_the_board();
        }
        out.extend(self.take_site(&link, &before, new_time, new_data));
        Ok(out)
    }

    /// Another site from now on: the game chosen, and the day's lists, were the old one's.
    fn go_to(&mut self, s: Source) -> Vec<Event> {
        let events = if self.game.is_some() { self.switch(None) } else { Vec::new() };
        self.source = s;
        self.games.clear();
        events
    }

    /// The site as saved, or as the engine was started, before a game on it is chosen.
    pub fn start_on(&mut self, s: Source) {
        self.go_to(s);
    }

    /// What OVR's last page has, into the sections named that OVR feeds, and the events for all that changed.
    fn take_site(&mut self, link: &Value, before: &Value, time: bool, data: bool) -> Vec<Event> {
        let mut out = Vec::new();
        out.extend(self.link_event(link));
        if self.connected {
            if let Some(t) = self.site_time.as_ref().filter(|_| time && self.gametime.and_then(TimeAdapter::source).is_some()) {
                self.time = t.clone();
                self.from = None;
                (self.time_set, self.clock_set) = (false, false);
            }
            if data && self.matchdata.is_some() {
                out.extend(self.take_record());
            }
        }
        if self.shown() != *before {
            out.push(self.info_event());
        }
        out
    }

    /// Follow another game (or none): everything of the old one goes (its events, line-up, teams, score, period,
    /// clock, penalties, the teams set by hand) and the new one starts from nothing, with its own read marks if
    /// it was followed before. The game time stays when it is not OVR's: the wrong game followed, and changed for
    /// the right one, does not touch the scoreboard. The screens get `MATCHGAME` with the whole match state, to replace what they
    /// have, then `OVR` and `MATCHINFO` as they changed.
    fn switch(&mut self, g: Option<String>) -> Vec<Event> {
        let link = self.link();
        let before = self.shown();
        let marks = std::mem::take(&mut self.marks);
        if let Some(old) = self.game.take()
            && !marks.is_empty()
        {
            self.kept.insert((self.source, old), marks);
        }
        self.marks = g.as_ref().and_then(|g| self.kept.remove(&(self.source, g.clone()))).unwrap_or_default();
        self.game = g;
        self.switches += 1;
        self.connected = false;
        (self.fails, self.blanks, self.begun) = (0, 0, false);
        self.page = None;
        self.named = (None, None);
        self.roster = None;
        self.record = None;
        self.site_time = None;
        self.time = match self.gametime {
            Some(a) if a.source().is_some() => GameTime::default(),
            // and a clock by hand that goes, goes on (#457)
            _ => GameTime {
                score: self.time.score,
                period: self.time.period,
                clock: self.time.clock.take(),
                running: self.time.running,
                span: self.time.span,
                ..GameTime::default()
            },
        };
        self.from = self.from.take().filter(|_| !self.by_site());
        self.time_set &= !self.by_site();
        self.clock_set &= self.time_set;
        self.hand = (None, None);
        self.hand_set = (false, false);
        let mut events = vec![ev("MATCHGAME", self.json())];
        events.extend(self.link_event(&link));
        if self.shown() != before {
            events.push(self.info_event());
        }
        events
    }

    /// Whether a page read for `game` has lost the game (#613): it has begun, and the page has no events and no period. A site may answer so
    /// once by mistake, so it counts as a failed reading; when it goes on ([`BLANKS`]) the page is right.
    pub fn blank(&mut self, site: Source, game: &str, page: &Page) -> bool {
        if site != self.source || self.game.as_deref() != Some(game) || !self.on() {
            return false;
        }
        let begun = !page.events.is_empty() || page.period.unwrap_or(0) > 0 || page.final_;
        self.blanks = if begun || !self.begun { 0 } else { self.blanks + 1 };
        if self.blanks > 0 && self.blanks < BLANKS {
            return true;
        }
        self.begun = begun;
        false
    }

    /// A page read for `game`. The first page after being down says `OVR` connected; then each change is a
    /// `MATCH` event (a removed one has `"removed":true` and no details), and score, period or clock changes a
    /// `MATCHINFO`. A page for a game no longer followed is dropped.
    pub fn page(&mut self, site: Source, game: &str, mut page: Page) -> Vec<Event> {
        if site != self.source || self.game.as_deref() != Some(game) || !self.on() {
            return Vec::new();
        }
        // An event sent twice is one, as it was told last: the screens keep them by their ids.
        let mut ids = HashSet::new();
        page.events.reverse();
        page.events.retain(|e| ids.insert(e.id.clone()));
        page.events.reverse();
        self.fails = 0;
        let (link, before) = (self.link(), self.shown());
        self.connected = true;
        self.site_time = Some(GameTime::from_page(&page, self.site_time.as_ref(), &self.format));
        self.page = Some(page);
        self.hand_set = (false, false);
        self.take_site(&link, &before, true, true)
    }

    /// The last page's events, stats and score into the match data; gives a `MATCH` event for each change.
    fn take_record(&mut self) -> Vec<Event> {
        let Some(page) = &self.page else { return Vec::new() };
        let mut out = Vec::new();
        let first = self.record.is_none();
        let changes = feed::diff(self.events(), &page.events);
        // The first page of a game followed again: its kept marks stay on the events that are still there.
        if first {
            self.marks.retain(|id, _| page.events.iter().any(|e| e.id == *id));
        }
        let score = self.site_time.as_ref().map_or((0, 0), |t| t.score);
        self.record = Some(Record { events: page.events.clone(), score, stats: page.stats.clone() });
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
        out
    }

    pub fn roster(&mut self, site: Source, game: &str, roster: Roster) {
        if site == self.source && self.game.as_deref() == Some(game) {
            self.roster = Some(roster);
        }
    }

    /// OVR follows a game that has begun and is not over.
    pub fn under_way(&self) -> bool {
        self.connected && self.site_time.as_ref().is_some_and(|t| t.period > 0 && !t.final_)
    }

    /// When the game followed begins, as OVR has it: `2026-12-20 10:05`.
    pub fn starts(&self) -> Option<&str> {
        self.page.as_ref()?.start.as_deref()
    }

    /// While the clock by hand goes: when it was started, on the hub's clock, and what it said then, ms (#459).
    pub fn going(&self) -> Option<(u64, u64)> {
        (self.time.running == Some(true)).then_some(self.ran)
    }

    /// The server is back, and the clock by hand, which said `said` ms when it was started, has gone for `away` ms: it goes on from there. When the period
    /// would be over by then, or an overtime of unknown length has gone for an hour, it stands. Gives whether it goes on.
    pub fn go_on(&mut self, said: u64, away: u64) -> bool {
        // never before what was saved last: a computer without a battery clock may have an earlier time after a power cut
        let saved = self.time.clock.as_deref().map_or(0, secs) as u64 * 1000;
        let gone = (said + away).max(saved);
        self.from = Some(mmss((said / 1000) as u32));
        let is = (gone / 1000) as u32;
        let end = self.time.end(&self.format);
        let on = is < end.unwrap_or(self.format.before(self.time.period) + 3600);
        if let Some(clock) = if on { Some(is) } else { end } {
            self.time.clock = Some(mmss(clock));
        }
        self.time.running = Some(on);
        self.ran = (self.now, if on { gone } else { self.time.clock.as_deref().map_or(0, secs) as u64 * 1000 });
        on
    }

    /// Where the clock by hand is, ms.
    fn gone(&self) -> u64 {
        let clock = self.time.clock.as_deref().map_or(0, secs) as u64 * 1000;
        match self.time.running {
            Some(true) => self.ran.1 + self.now.saturating_sub(self.ran.0),
            // set by something else since it stopped
            _ if self.ran.1 / 1000 != clock / 1000 => clock,
            _ => self.ran.1,
        }
    }

    /// The clock by hand goes on (#414), to the period's end, and one that is past it, as when the periods were made shorter,
    /// is brought back to it (#458). In an overtime of unknown length it goes until it is stopped.
    pub fn run(&mut self, now: u64) -> Ran {
        self.now = now;
        if self.time.running != Some(true) {
            // the scoreboard stopped with a few seconds left, and has stood for so long that the period is over (#552)
            let stands = self.gametime == Some(TimeAdapter::Gpio) && self.board.is_some_and(|b| b.running == Some(false));
            return if stands && self.nearly(NEARLY) && now.saturating_sub(self.ran.0) >= BETWEEN {
                self.end_period();
                Ran::Over(self.info_event())
            } else {
                Ran::No
            };
        }
        let was = self.time.clock.as_deref().map_or(0, secs);
        let is = (self.gone() / 1000) as u32;
        if let Some(end) = self.time.end(&self.format).filter(|end| is >= *end) {
            self.time.clock = Some(mmss(end));
            self.time.running = Some(false);
            self.ran = (now, end as u64 * 1000);
            return Ran::Over(self.info_event());
        }
        if is == was {
            return Ran::No;
        }
        self.time.clock = Some(mmss(is));
        Ran::On
    }

    /// What the scoreboard's input says now; None: it cannot be read. While it feeds the game time the clock follows it, and else
    /// only the screens and the scripts are told.
    pub fn scoreboard(&mut self, running: Option<bool>) -> Vec<Event> {
        let before = self.shown();
        let was = self.board.unwrap_or_default();
        self.board = Some(Board { running, read: was.read || running.is_some() });
        if self.gametime == Some(TimeAdapter::Gpio) {
            match (was.running, running) {
                (Some(false), Some(true)) => self.play_starts(),
                // the first that is heard of it, or again after a fault
                (None, Some(_)) => self.as_the_board(),
                (Some(true), Some(false)) => {
                    self.as_the_board();
                    if self.nearly(LAST) {
                        self.end_period();
                    }
                }
                _ => {}
            }
        }
        if self.shown() == before { Vec::new() } else { vec![self.info_event()] }
    }

    /// The clock stands, with `most` seconds or less left of the period.
    fn nearly(&self, most: u32) -> bool {
        self.time.running == Some(false) && !self.time.final_ && self.time.left(&self.format).is_some_and(|l| (1..=most).contains(&l))
    }

    /// The arena's period is over, and this count was a little behind: the clock goes to the period's end. It has stood since it did.
    fn end_period(&mut self) {
        if let Some(end) = self.time.end(&self.format) {
            self.time.clock = Some(mmss(end));
            self.ran.1 = end as u64 * 1000;
        }
    }

    /// The clock runs or stands as the scoreboard does, in the period it is in.
    fn as_the_board(&mut self) {
        match self.board.and_then(|b| b.running) {
            // after a restart nobody has said yet that it stands, and the period may be over (#579)
            Some(false) if self.time.running == Some(true) || self.time.running.is_none() && self.time.period > 0 && !self.time.final_ => {
                self.set_run(None, false)
            }
            Some(true) if self.time.running != Some(true) && self.time.period > 0 && !self.time.is_over(&self.format) => self.set_run(None, true),
            _ => {}
        }
    }

    /// The scoreboard starts: the first period, the next one after a break, or the game goes on.
    fn play_starts(&mut self) {
        self.halted = false;
        let f = &self.format;
        let period = self.time.period;
        let over = self.time.is_over(f);
        if period == 0 {
            return self.set_run(Some(1), true);
        }
        let ended = (over || self.time.left(f).is_some_and(|l| l <= NEARLY)) && self.now.saturating_sub(self.ran.0) >= BETWEEN;
        let more = period < f.periods || period == f.periods && f.overtime != Overtime::None;
        if ended && more {
            self.set_run(Some(period + 1), true);
        } else if !over {
            self.set_run(None, true);
        }
    }

    fn set_run(&mut self, period: Option<u32>, run: bool) {
        let set = crate::line::MatchSet { period, run: Some(run), ..Default::default() };
        let halted = self.halted;
        self.apply(&MatchOp::Set(set)).expect("the clock can always be set");
        self.halted &= halted; // that was the scoreboard, and nobody here
    }

    /// A fetch failed; after [`FAILS`] in a row, `OVR` says not connected and the sections it feeds are `stale`: they
    /// keep what was read last (or is set by hand meanwhile) until OVR answers again.
    pub fn failed(&mut self, site: Source, game: &str) -> Vec<Event> {
        if site != self.source || self.game.as_deref() != Some(game) || !self.on() {
            return Vec::new();
        }
        self.fails += 1;
        if self.fails >= FAILS && self.connected {
            let (link, before) = (self.link(), self.shown());
            self.connected = false;
            return self.take_site(&link, &before, false, false);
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
    use crate::ovr;

    /// Both sections from OVR, and the fetcher running.
    fn from_ovr() -> Game {
        Game { gametime: Some(TimeAdapter::Ovr), matchdata: Some(DataAdapter::Ovr), poller: true, ..Game::default() }
    }

    /// Requirements: RP-174.
    #[test]
    fn who_scored_is_told_from_the_score_after_the_goal() {
        let goal = |home: u32, away: u32, n: Option<u32>| {
            let scorer = n.map(|number| feed::Player { number, first: "A".into(), last: "B".into() });
            let kind = feed::Kind::Goal { score: (home, away), points: 1, situation: "EQ".into(), scorer, assists: vec![] };
            feed::Event { id: format!("{home}-{away}"), period: 1, clock: "01:00".into(), team: "T".into(), kind }
        };
        let mut g = Game { page: None, ..Game::default() };
        assert_eq!(g.scored(true, 1), None);
        let events = vec![goal(0, 1, Some(9)), goal(1, 1, Some(17)), goal(1, 2, Some(4)), goal(2, 2, None)];
        g.page = Some(Page { events, ..Page::default() });
        let all = |home: bool| (1..=3).map(|n| g.scored(home, n).and_then(|g| g.1)).collect::<Vec<_>>();
        assert_eq!(all(true), [Some(17), None, None], "the second is not told yet, and there is no third");
        assert_eq!(all(false), [Some(9), Some(4), None]);
    }

    fn live(n: u32) -> Page {
        ovr::parse_events(if n == 1 { include_str!("../tests/ovr/events-live-1.html") } else { include_str!("../tests/ovr/events-live-2.html") })
            .unwrap()
    }

    fn names(ev: &[Event]) -> Vec<&'static str> {
        ev.iter().map(|e| e.name).collect()
    }

    /// Requirements: RP-45.
    #[test]
    fn the_clock_runs_over_the_whole_game() {
        // The site's clock within the 2nd period, and one already over the whole game.
        let f = Format::default();
        assert_eq!(f.total_clock(2, "07:00"), "27:00");
        assert_eq!(f.total_clock(2, "27:00"), "27:00");
        assert_eq!(f.total_clock(1, "09:30"), "09:30");
        assert_eq!(f.total_clock(4, "02:10"), "62:10");
        assert_eq!((f.label(0), f.label(3), f.label(4), f.label(5)), (json!(0), json!(3), json!("OT"), json!("OT")));
    }

    /// A game whose clock the scoreboard starts and stops, stood at 0:00 of nothing.
    fn on_the_board() -> Game {
        let mut g = Game { board: Some(Board::default()), ..Game::default() };
        g.feed((Some(TimeAdapter::Gpio), None)).unwrap();
        assert_eq!(g.json()["gametime"], json!({"adapter": "gpio", "state": "waiting"}));
        g.scoreboard(Some(false));
        g
    }

    /// At `s` seconds the scoreboard says so; gives the period, the clock and whether it runs.
    fn at(g: &mut Game, s: u64, runs: impl Into<Option<bool>>) -> (u32, String, Option<bool>) {
        g.run(s * 1000);
        if let Some(r) = runs.into() {
            g.scoreboard(Some(r));
        }
        (g.time.period, g.time.clock.clone().unwrap_or_default(), g.time.running)
    }

    /// Requirements: RP-210.
    #[test]
    fn the_scoreboard_starts_and_stops_the_clock_and_the_next_period() {
        let mut g = on_the_board();
        let is = |p: u32, c: &str, r: bool| (p, c.to_string(), Some(r));
        assert_eq!(at(&mut g, 10, true), is(1, "00:00", true), "the first start is the first period");
        assert_eq!(at(&mut g, 70, false), is(1, "01:00", false));
        assert_eq!(at(&mut g, 100, true), is(1, "01:00", true), "it stood meanwhile");
        // stopped with 2 s left, and started soon after: the same period, to its end
        assert_eq!(at(&mut g, 100 + 1138, false), is(1, "19:58", false));
        assert_eq!(at(&mut g, 1260, true), is(1, "19:58", true));
        assert_eq!(at(&mut g, 1263, None), is(1, "20:00", false));
        // the arena's stop comes a little later, and is no news; a start at once is not a new period
        assert_eq!(at(&mut g, 1264, false), is(1, "20:00", false));
        assert_eq!(at(&mut g, 1270, true), is(1, "20:00", false));
        assert_eq!(at(&mut g, 1300, false), is(1, "20:00", false));
        assert_eq!(at(&mut g, 2200, true), is(2, "20:00", true), "after the intermission");
        // the engine's count is 3 s behind at the end of the 2nd: the 3rd begins all the same
        assert_eq!(at(&mut g, 2200 + 1197, false), is(2, "39:57", false));
        assert_eq!(at(&mut g, 4400, true), is(3, "40:00", true));
        assert_eq!(at(&mut g, 5601, None), is(3, "60:00", false));
        at(&mut g, 5602, false);
        assert_eq!(at(&mut g, 5800, true), is(4, "60:00", true), "the overtime");
    }

    /// Requirements: RP-210 (#552): the period is over when the arena's is, not first when the next one starts.
    #[test]
    fn a_period_is_over_at_the_last_stop_when_the_count_is_a_little_behind() {
        let is = |p: u32, c: &str, r: bool| (p, c.to_string(), Some(r));
        let mut g = on_the_board();
        at(&mut g, 0, true);
        assert_eq!(at(&mut g, 1199, false), is(1, "20:00", false), "a second short: over at once");
        assert_eq!(at(&mut g, 1220, true), is(1, "20:00", false), "a start at once is not a new period");
        at(&mut g, 1221, false);
        assert_eq!(at(&mut g, 2200, true), is(2, "20:00", true));
        // 3 s short: it may be a stop in play, and is one when it goes on
        assert_eq!(at(&mut g, 2200 + 1197, false), is(2, "39:57", false));
        assert_eq!(at(&mut g, 3397 + 59, None), is(2, "39:57", false));
        assert_eq!(at(&mut g, 3397 + 59, true), is(2, "39:57", true));
        assert_eq!(at(&mut g, 3397 + 60, false), is(2, "39:58", false));
        assert_eq!(at(&mut g, 3457 + 59, None), is(2, "39:58", false));
        assert!(matches!(g.run((3457 + 60) * 1000), Ran::Over(_)), "it stands for a minute: over, and told once");
        assert!(matches!(g.run((3457 + 61) * 1000), Ran::No));
        assert_eq!(at(&mut g, 3457 + 62, None), is(2, "40:00", false));
        // the next one a moment after that, as the clock has stood for longer
        assert_eq!(at(&mut g, 3457 + 70, true), is(3, "40:00", true));
        // by hand a clock stands where it was put
        g.feed((None, None)).unwrap();
        g.apply(&MatchOp::Set(MatchSet { clock: Some("59:59".into()), run: Some(false), ..Default::default() })).unwrap();
        assert_eq!(at(&mut g, 9000, None), is(3, "59:59", false));
    }

    /// The engine is restarted in the minute after the arena's last stop (#579). Requirements: RP-210.
    #[test]
    fn a_period_is_over_after_a_restart_when_the_count_is_a_little_behind() {
        let is = |p: u32, c: &str, r: bool| (p, c.to_string(), Some(r));
        let after = |clock: &str| {
            let mut g = Game { board: Some(Board::default()), gametime: Some(TimeAdapter::Gpio), ..Game::default() };
            g.time = GameTime { period: 1, clock: Some(clock.into()), ..GameTime::default() };
            g
        };
        let mut g = after("19:56");
        assert_eq!(at(&mut g, 1, false), is(1, "19:56", false));
        assert_eq!(at(&mut g, 60, None), is(1, "19:56", false), "a minute from the restart, as nobody knows how long it stood");
        assert!(matches!(g.run(61_000), Ran::Over(_)));
        assert_eq!(at(&mut g, 100, true), is(2, "20:00", true));
        // the arena goes on within the minute: a stop in play
        let mut g = after("19:56");
        at(&mut g, 1, false);
        assert_eq!(at(&mut g, 30, true), is(1, "19:56", true));
        // elsewhere in the period it only stands, and before the game there is nothing to stand
        let mut g = after("12:00");
        at(&mut g, 1, false);
        assert_eq!(at(&mut g, 900, None), is(1, "12:00", false));
        let mut g = Game { board: Some(Board::default()), gametime: Some(TimeAdapter::Gpio), ..Game::default() };
        assert_eq!(at(&mut g, 1, false), (0, String::new(), None));
    }

    /// Requirements: RP-210.
    #[test]
    fn a_scoreboard_goes_with_what_is_set_by_hand() {
        let mut g = on_the_board();
        let set = |g: &mut Game, s: MatchSet| drop(g.apply(&MatchOp::Set(s)).unwrap());
        at(&mut g, 0, true);
        g.run(5000);
        set(&mut g, MatchSet { clock: Some("10:00".into()), ..Default::default() });
        assert_eq!(at(&mut g, 7, None), (1, "10:02".into(), Some(true)), "corrected, and it goes on");
        set(&mut g, MatchSet { period: Some(2), ..Default::default() });
        assert_eq!(at(&mut g, 9, None), (2, "20:02".into(), Some(true)), "another period, while the arena's runs");
        set(&mut g, MatchSet { home: Some(1), ..Default::default() });
        assert_eq!(at(&mut g, 10, None).1, "20:03");
        // before the game again: a clock that runs for the warm-up is put away
        set(&mut g, MatchSet { period: Some(0), ..Default::default() });
        assert_eq!(at(&mut g, 12, None), (0, "".into(), None));
        assert_eq!(at(&mut g, 13, false), (0, "".into(), None));
        assert_eq!(at(&mut g, 14, true), (1, "00:00".into(), Some(true)));
        // by hand: the input is not heard
        g.feed((None, None)).unwrap();
        assert_eq!(at(&mut g, 16, false), (1, "00:02".into(), Some(true)));
        // and back: as the arena has it
        g.feed((Some(TimeAdapter::Gpio), None)).unwrap();
        assert_eq!(at(&mut g, 18, None), (1, "00:02".into(), Some(false)));
        // a fault: it goes on as it was, and is right again when the input is
        at(&mut g, 20, true);
        assert_eq!(g.scoreboard(None).len(), 1);
        assert_eq!((g.json()["gametime"]["state"].clone(), g.json()["scoreboard"].clone()), (json!("stale"), json!({"running": null})));
        assert_eq!(at(&mut g, 25, false), (1, "00:07".into(), Some(false)));
    }

    /// Requirements: RP-210. Past the period's end, as when the format was changed for one with shorter periods, the period is over (#845).
    #[test]
    fn a_clock_past_the_periods_end_is_a_period_that_is_over() {
        let short = || Format::built_in()[1].clone();
        let in_the = |period: u32| {
            let mut g = on_the_board();
            at(&mut g, 0, true);
            g.apply(&MatchOp::Set(MatchSet { period: Some(period), ..Default::default() })).unwrap();
            at(&mut g, 17 * 60, false);
            g.play_as(short());
            g
        };
        let mut g = in_the(1);
        assert_eq!(at(&mut g, 1100, true), (2, "15:00".into(), Some(true)), "the next period, and never this one again");
        let mut g = in_the(1);
        assert_eq!(at(&mut g, 1030, true), (1, "17:00".into(), Some(false)), "as at the period's end: not within a minute");
        // back after a restart while the arena's clock runs
        let mut g = in_the(1);
        g.board = Some(Board::default());
        assert_eq!(at(&mut g, 1100, true), (1, "17:00".into(), Some(false)));
        // and after the last one there is no next
        let mut g = in_the(3);
        g.format.overtime = Overtime::None;
        assert_eq!(at(&mut g, 1100, true), (3, "57:00".into(), Some(false)));
    }

    /// Requirements: RP-216. The site says how long its periods are: a format with longer ones puts nothing before them (#870).
    #[test]
    fn a_sites_own_period_holds_whatever_the_format_says() {
        let handball = Format { name: "2×30".into(), periods: 2, length: 1800, ..Format::default() };
        let mut g = from_ovr();
        g.format = handball.clone();
        g.game = Some("1".into());
        let page =
            |clock: &str| Page { period: Some(2), regular: 2, clock: Some(clock.into()), total: true, span: Some((1500, 1500)), ..Page::default() };
        let said = |g: &Game| (g.time.clock.clone().unwrap(), g.time.left(&g.format).map(mmss).unwrap());
        for (clock, left) in [("25:02", "24:58"), ("29:50", "20:10"), ("30:00", "20:00"), ("49:00", "01:00"), ("50:00", "00:00")] {
            g.page(Source::Ovr, "1", page(clock));
            assert_eq!(said(&g), (clock.into(), left.into()));
        }
        assert_eq!(g.json()["span"], json!({"from": "25:00", "length": "25:00"}));
        // another format changes nothing of it, and a clock by hand is within the site's period too
        g.play_as(Format::default());
        assert_eq!(said(&g).1, "00:00");
        g.apply(&MatchOp::Set(MatchSet { clock: Some("40:00".into()), ..Default::default() })).unwrap();
        assert_eq!(said(&g).1, "10:00");
        // a period by hand is the format's
        g.apply(&MatchOp::Set(MatchSet { period: Some(2), clock: Some("25:00".into()), ..Default::default() })).unwrap();
        assert_eq!((g.json()["span"].clone(), said(&g).1), (Value::Null, "15:00".into()));
        // OVR's clock is within the period, as before
        g.page(Source::Ovr, "1", Page { period: Some(2), clock: Some("05:00".into()), ..Page::default() });
        assert_eq!((said(&g), g.json()["span"].clone()), (("25:00".into(), "15:00".into()), Value::Null));
    }

    /// Requirements: RP-216. Another format while the site does not answer, and the same one again (#959).
    #[test]
    fn a_format_takes_the_sites_period_only_from_a_game_time_by_hand() {
        let (halves, other) = (
            Format { name: "2×30".into(), periods: 2, length: 1800, ..Format::default() },
            Format { name: "2×28".into(), periods: 2, length: 1680, ..Format::default() },
        );
        let game = || {
            let mut g = from_ovr();
            g.format = halves.clone();
            g.game = Some("1".into());
            g.page(
                Source::Ovr,
                "1",
                Page { period: Some(2), regular: 2, clock: Some("28:00".into()), total: true, span: Some((1500, 1500)), ..Page::default() },
            );
            g
        };
        let left = |g: &Game| g.time.left(&g.format).map(mmss);
        let mut g = game();
        for _ in 0..FAILS {
            g.failed(Source::Ovr, "1");
        }
        assert!(!g.connected);
        // the score put right meanwhile says nothing of the clock
        g.apply(&MatchOp::Set(MatchSet { home: Some(3), ..Default::default() })).unwrap();
        g.play_as(other.clone());
        assert_eq!((left(&g), g.time.span), (Some("22:00".into()), Some((1500, 1500))), "the site's, though it does not answer");
        // by hand: the same format is no news, and another one takes over
        let by_hand: [fn(&mut Game); 2] = [
            |g| drop(g.feed((None, None)).unwrap()),
            |g| drop(g.apply(&MatchOp::Set(MatchSet { clock: Some("28:00".into()), ..Default::default() })).unwrap()),
        ];
        for hand in by_hand {
            let mut g = game();
            hand(&mut g);
            assert!(g.play_as(halves.clone()).is_empty());
            assert!(g.apply(&MatchOp::SaveFormat(halves.clone())).unwrap().1.iter().all(|e| e.name == "MATCHFORMATS"));
            assert_eq!(left(&g), Some("22:00".into()));
            g.play_as(other.clone());
            assert_eq!((left(&g), g.time.span), (Some("28:00".into()), None), "its 2nd period begins at 28:00");
        }
    }

    /// Requirements: RP-210. A short format chosen by mistake while the arena's clock stands, and put right when it goes (#959).
    #[test]
    fn a_format_put_right_goes_on_as_the_arena_does() {
        let mut g = on_the_board();
        let long = g.format.clone();
        at(&mut g, 0, true);
        at(&mut g, 17 * 60, false);
        g.play_as(Format::built_in()[1].clone());
        assert_eq!(at(&mut g, 1030, true), (1, "17:00".into(), Some(false)));
        g.play_as(long);
        assert_eq!(at(&mut g, 1040, None), (1, "17:10".into(), Some(true)));
        // stopped by hand, it stands over the same detour (#999), until the arena's starts anew
        let (short, long) = (Format::built_in()[1].clone(), g.format.clone());
        g.apply(&MatchOp::Set(MatchSet { run: Some(false), ..Default::default() })).unwrap();
        for (now, f) in [(1040, &short), (1042, &long)] {
            g.play_as(f.clone());
            assert_eq!(at(&mut g, now + 1, None), (1, "17:10".into(), Some(false)));
        }
        g.play_as(short);
        at(&mut g, 1044, false);
        at(&mut g, 1045, true);
        g.play_as(long);
        assert_eq!(at(&mut g, 1055, None), (1, "17:20".into(), Some(true)), "the arena has started since");
        // one that was stopped by hand stands, whatever the format
        g.apply(&MatchOp::Set(MatchSet { clock: Some("01:00".into()), run: Some(false), ..Default::default() })).unwrap();
        g.play_as(Format::built_in()[1].clone());
        assert_eq!(at(&mut g, 1050, None), (1, "01:00".into(), Some(false)));
    }

    /// Requirements: RP-210.
    #[test]
    fn beside_ovr_the_scoreboard_only_says_whether_the_clock_runs() {
        let mut g = from_ovr();
        assert_eq!(g.feed((Some(TimeAdapter::Gpio), None)).map(drop), Err(501), "no input");
        assert_eq!(g.json()["scoreboard"], Value::Null);
        let clock = g.time.clock.clone();
        g.board = Some(Board::default());
        assert_eq!(g.scoreboard(Some(true))[0].body["scoreboard"], json!({"running": true}));
        g.run(60_000);
        assert_eq!((g.time.clock.clone(), g.time.running, g.runs()), (clock, None, Some(true)), "the time is OVR's");
        assert!(g.scoreboard(Some(true)).is_empty(), "nothing new");
        g.scoreboard(Some(false));
        assert_eq!(g.runs(), Some(false));
    }

    /// Requirements: RP-86.
    #[test]
    fn teams_by_hand_are_cleaned_shown_until_ovr_names_them_and_go_with_another_game() {
        let set = |g: &mut Game, s: MatchSet| g.apply(&MatchOp::Set(s)).map(|(_, e)| e);
        let mut g = from_ovr();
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
        // OVR's page names the teams: they are shown, and a name set by hand holds until its next page.
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        assert_eq!((g.json()["home"].clone(), g.hand.0.clone()), (Value::Null, None), "another game drops the names by hand");
        set(&mut g, MatchSet { home_name: Some("Hemby".into()), ..MatchSet::default() }).unwrap();
        assert_eq!(g.json()["home"]["name"], json!("Hemby"));
        g.page(Source::Ovr, "1", ovr::parse_events(include_str!("../tests/ovr/events-live-1.html")).unwrap());
        assert_eq!(g.json()["home"], json!({"name": "Testby HC", "code": "TBY"}));
        // A short form alone is for the team shown; the other side stays OVR's.
        set(&mut g, MatchSet { home_code: Some("TES".into()), ..MatchSet::default() }).unwrap();
        assert_eq!((g.json()["home"].clone(), g.json()["away"]["code"].clone()), (json!({"name": "Testby HC", "code": "TES"}), json!("PRV")));
        set(&mut g, MatchSet { home_name: Some("X".into()), ..MatchSet::default() }).unwrap();
        assert_eq!(g.json()["home"]["name"], json!("X"));
        assert_eq!(names(&g.page(Source::Ovr, "1", live(1))), ["MATCHINFO"]);
        assert_eq!(g.json()["home"]["code"], json!("TBY"));
    }

    /// Requirements: RP-47.
    #[test]
    fn read_marks_follow_corrections() {
        let page = |assists: usize| {
            let mut p = ovr::parse_events(include_str!("../tests/ovr/events-live-1.html")).unwrap();
            let feed::Kind::Goal { assists: a, .. } = &mut p.events[4].kind else { panic!() };
            a.extend((0..assists).map(|n| feed::Player { number: n as u32, first: "A".into(), last: "B".into() }));
            p
        };
        let mut g = from_ovr();
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        g.page(Source::Ovr, "1", page(0));
        let id = "0724-goal-PRV".to_string();
        let (_, ev) = g.apply(&MatchOp::Read(id.clone(), true)).unwrap();
        assert_eq!((ev[0].body["read"].clone(), ev[0].body["changed"].clone()), (json!(true), json!(false)));
        let ev = g.page(Source::Ovr, "1", page(1));
        let m = ev.iter().find(|e| e.name == "MATCH").unwrap();
        assert_eq!((m.body["id"].as_str(), m.body["read"].clone(), m.body["changed"].clone()), (Some(id.as_str()), json!(true), json!(true)));
        // Unread, then corrected again: no changed.
        g.apply(&MatchOp::Read(id.clone(), false)).unwrap();
        let ev = g.page(Source::Ovr, "1", page(2));
        assert_eq!(ev.iter().find(|e| e.name == "MATCH").unwrap().body["changed"], json!(false));
        assert_eq!(g.apply(&MatchOp::Read("nope".into(), true)).err(), Some(404));
        assert_eq!(g.apply(&MatchOp::Games(None)).err(), Some(501));
    }

    /// Requirements: RP-48.
    #[test]
    fn another_game_starts_from_nothing_with_its_own_marks() {
        let live = || ovr::parse_events(include_str!("../tests/ovr/events-live-1.html")).unwrap();
        let goal = "0724-goal-PRV".to_string();
        let mut g = from_ovr();
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        g.page(Source::Ovr, "1", live());
        g.apply(&MatchOp::Read(goal.clone(), true)).unwrap();
        assert_eq!(g.time.score, (0, 1));

        // Another game, nothing on it yet: the old game's events, teams, score and clock go.
        let (_, ev) = g.apply(&MatchOp::Game(Some("2".into()))).unwrap();
        assert_eq!(ev.iter().map(|e| e.name).collect::<Vec<_>>(), ["MATCHGAME", "OVR", "MATCHINFO"]);
        let st = &ev[0].body;
        assert_eq!((st["game"].clone(), st["events"].clone(), st["home"].clone()), (json!("2"), json!([]), Value::Null));
        assert_eq!((st["score"].clone(), st["clock"].clone(), st["period"].clone()), (json!({"home": 0, "away": 0}), Value::Null, json!(0)));
        let mut empty = live();
        empty.events.clear();
        empty.score = None;
        g.page(Source::Ovr, "2", empty);
        assert!(g.json()["events"].as_array().unwrap().is_empty());
        assert_eq!(g.apply(&MatchOp::Read(goal.clone(), true)).err(), Some(404));

        // Back to the first game: its own read mark comes back with its events.
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        g.page(Source::Ovr, "1", live());
        let events = g.json()["events"].as_array().unwrap().clone();
        assert_eq!(events.iter().filter(|e| e["read"] == json!(true)).map(|e| e["id"].clone()).collect::<Vec<_>>(), [json!(goal)]);

        // A game never followed has none of them, though its events have the same ids.
        g.apply(&MatchOp::Game(Some("3".into()))).unwrap();
        g.page(Source::Ovr, "3", live());
        assert!(g.json()["events"].as_array().unwrap().iter().all(|e| e["read"] == json!(false)));

        // OFF: nothing of any game.
        let (_, ev) = g.apply(&MatchOp::Game(None)).unwrap();
        assert_eq!((ev[0].name, ev[0].body["game"].clone(), ev[0].body["events"].clone()), ("MATCHGAME", Value::Null, json!([])));
        assert_eq!((g.time.score, g.time.period, g.time.clock.clone(), g.roster.is_none()), ((0, 0), 0, None, true));
        // The same game again changes nothing.
        assert!(g.apply(&MatchOp::Game(None)).unwrap().1.is_empty());
    }

    /// Requirements: RP-80.
    #[test]
    fn the_ovr_connection_is_on_while_ovr_feeds_a_section_and_keeps_the_game() {
        let time = |a| MatchOp::GameTime(a);
        let data = |a| MatchOp::MatchData(a);
        let mut g = Game::default();
        // Nothing reads the site: OVR is refused, off is fine.
        assert_eq!(g.apply(&time(Some(TimeAdapter::Ovr))).err(), Some(501));
        assert_eq!(g.apply(&data(Some(DataAdapter::Ovr))).err(), Some(501));
        assert!(g.apply(&data(None)).unwrap().1.is_empty(), "already off");
        g.poller = true;
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        // Off: the game is chosen but not polled, and a page is dropped.
        assert!(!g.polling());
        assert!(g.page(Source::Ovr, "1", live(1)).is_empty());
        let (_, ev) = g.apply(&data(Some(DataAdapter::Ovr))).unwrap();
        assert_eq!((ev[0].name, ev[0].body["on"].clone(), ev[0].body["polling"].clone()), ("OVR", json!(true), json!(true)));
        assert_eq!(names(&g.apply(&time(Some(TimeAdapter::Ovr))).unwrap().1), ["MATCHINFO"], "on already");
        g.page(Source::Ovr, "1", live(1));
        assert!(g.connected);
        // One of the two off: still read for the other. Both off: not connected, the game and what was read of it kept.
        assert_eq!(names(&g.apply(&data(None)).unwrap().1), ["MATCHINFO"]);
        assert!(g.on() && g.connected);
        let (_, ev) = g.apply(&time(None)).unwrap();
        assert_eq!(names(&ev), ["OVR", "MATCHINFO"]);
        assert_eq!(
            ev[0].body,
            json!({"on": false, "source": "ovr", "game": "1", "polling": false, "connected": false, "last_update": "2026-12-20 10:20:00"})
                .as_object()
                .unwrap()
                .clone()
        );
        assert_eq!((g.game.as_deref(), g.time.score), (Some("1"), (0, 1)));
        assert!(g.failed(Source::Ovr, "1").is_empty() && g.page(Source::Ovr, "1", live(1)).is_empty(), "nothing read while off");
        // On again: the same page only says connected, nothing new.
        g.feed(OVR).unwrap();
        assert_eq!(names(&g.page(Source::Ovr, "1", live(1))), ["OVR", "MATCHINFO"], "up to date again");
        // MATCH GAME OFF: no game, the connection stays on, nothing polled.
        g.apply(&MatchOp::Game(None)).unwrap();
        assert_eq!((g.on(), g.polling(), g.json()["on"].clone()), (true, false, json!(true)));
    }

    /// Requirements: RP-151.
    #[test]
    fn a_game_is_played_as_its_format_says() {
        let [_, youth, f14, ..] = Format::built_in();
        assert_eq!((f14.label(2), f14.label(3)), (json!(2), json!("OT")));
        assert_eq!((youth.total_clock(2, "05:00"), f14.total_clock(3, "01:10")), ("20:00".into(), "41:10".into()));
        let t = |period, clock: &str| GameTime { period, clock: Some(clock.into()), ..GameTime::default() };
        assert_eq!(t(2, "20:00").left(&youth), Some(600));
        assert_eq!(t(3, "41:10").left(&f14), None, "an overtime nobody has said the length of");
        assert_eq!(t(3, "41:10").left(&Format { overtime: Overtime::Length(300), ..f14.clone() }), Some(230));
        // OVR's overtime comes after the format's last period, and is read again when the format is chosen later.
        let mut g = from_ovr();
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        g.page(Source::Ovr, "1", Page { period: Some(ovr::OVERTIME), clock: Some("01:10".into()), score: Some((1, 1)), ..Page::default() });
        assert_eq!((g.info()["period"].clone(), g.info()["clock"].clone()), (json!("OT"), json!("61:10")));
        g.apply(&MatchOp::UseFormat("f14".into())).unwrap();
        assert_eq!((g.time.period, g.info()["period"].clone(), g.info()["clock"].clone()), (3, json!("OT"), json!("41:10")));
        // By hand since: what was set stays.
        g.apply(&MatchOp::Set(MatchSet { period: Some(2), clock: Some("30:00".into()), ..MatchSet::default() })).unwrap();
        g.apply(&MatchOp::UseFormat("3x20".into())).unwrap();
        assert_eq!((g.format.name.as_str(), g.time.period, g.time.clock.as_deref()), ("3×20", 2, Some("30:00")));
        assert!(serde_json::from_value::<Format>(json!({"name": "x", "periods": 9, "length": "20:00", "intermission": "15:00"})).is_err());
    }

    /// Named by their shape and not by an age (#620), and nothing that was saved before is lost.
    /// Requirements: RP-151.
    #[test]
    fn the_formats_are_named_by_their_shape() {
        let listed = |g: &Game| g.all_formats().as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let mut g = Game::default();
        assert_eq!(listed(&g), ["3×20", "3×15", "2×20", "2×15", "3×8", "2×12", "2×8", "1×16", "1×15"]);
        assert_eq!(g.all_formats()[1]["first_intermission"], json!("04:00"));
        for f in Format::built_in() {
            assert_eq!(f.name, format!("{}×{}", f.periods, f.length / 60));
            assert_eq!(serde_json::from_value::<Format>(f.clone().into()).unwrap(), f);
        }
        // pool play ends with its last period
        assert_eq!((g.all_formats()[6]["running_clock"].clone(), g.all_formats()[6]["overtime"].clone()), (json!(true), json!("none")));
        assert_eq!(g.all_formats()[0].get("running_clock"), None);
        // the old names are still taken, and a game saved with one is played by the new
        for (old, now) in [("Seniors", "3×20"), ("youth", "3×15"), ("F14", "2×20")] {
            g.apply(&MatchOp::UseFormat(old.into())).unwrap();
            assert_eq!(g.format.name, now);
        }
        let saved = |name: &str, length: &str| json!({"name": name, "periods": 2, "length": length, "intermission": "15:00", "overtime": "open", "shootout": true});
        let read = |v: Value| serde_json::from_value::<Format>(v).unwrap();
        assert_eq!(read(saved("F14", "20:00")), Format::built_in()[2]);
        assert_eq!(read(saved("F14", "12:00")).name, "F14", "somebody's own, and not what F14 was");
        assert_eq!(read(saved("F12", "20:00")).name, "F12", "the venue's own name stays");
        // the venue's own 2 x 20 from before is instead of the one built in, until it is removed
        assert!(g.apply(&MatchOp::SaveFormat(Format { name: "2x20".into(), ..Format::default() })).is_err());
        g.formats = vec![Format { intermission: 120, ..read(saved("2 x 20", "20:00")) }];
        assert_eq!(listed(&g), ["3×20", "3×15", "2×15", "3×8", "2×12", "2×8", "1×16", "1×15", "2 x 20"]);
        g.apply(&MatchOp::UseFormat("2×20".into())).unwrap();
        assert_eq!(g.format.intermission, 120);
        g.apply(&MatchOp::SaveFormat(Format { intermission: 180, ..g.format.clone() })).unwrap();
        g.apply(&MatchOp::RemoveFormat("2×20".into())).unwrap();
        assert_eq!(listed(&g), ["3×20", "3×15", "2×20", "2×15", "3×8", "2×12", "2×8", "1×16", "1×15"]);
        assert!(g.apply(&MatchOp::RemoveFormat("2×20".into())).is_err());
    }

    /// The model is shaped by what a score table sends, a period counted down; OVR and a total clock fill the same.
    /// Requirements: RP-114.
    #[test]
    fn the_time_left_in_the_period_comes_from_the_total_clock() {
        let left = |period, clock: Option<&str>, overtime| {
            GameTime { period, clock: clock.map(String::from), overtime, ..GameTime::default() }.left(&Format::default()).map(mmss)
        };
        assert_eq!(left(1, Some("00:00"), None).as_deref(), Some("20:00"));
        assert_eq!(left(2, Some("27:00"), None).as_deref(), Some("13:00"));
        assert_eq!(left(2, Some("40:00"), None).as_deref(), Some("00:00"), "the period's end");
        assert_eq!(left(4, Some("61:10"), Some(300)).as_deref(), Some("03:50"));
        assert_eq!(left(4, Some("61:10"), None), None, "an overtime of unknown length");
        assert_eq!((left(0, None, None), left(0, Some("00:00"), None), left(1, None, None)), (None, None, None));
        assert_eq!((left(2, Some("05:00"), None), left(1, Some("27:00"), None)), (None, None), "a clock from another period");
    }

    fn hand(run: Option<bool>, period: Option<u32>, clock: Option<&str>) -> MatchOp {
        MatchOp::Set(MatchSet { run, period, clock: clock.map(String::from), ..MatchSet::default() })
    }

    /// Time passes for a clock by hand, as the hub has it: in steps of 50 ms.
    fn pass(g: &mut Game, ms: u64) -> bool {
        let (from, mut over) = (g.now, false);
        for at in (from..=from + ms).step_by(50) {
            over |= matches!(g.run(at), Ran::Over(_));
        }
        over
    }

    /// #469. Requirements: RP-183.
    #[test]
    fn a_stop_of_the_clock_by_hand_loses_no_part_of_a_second() {
        let mut g = Game::default();
        g.apply(&hand(None, Some(1), Some("00:00"))).unwrap();
        for _ in 0..20 {
            g.apply(&hand(Some(true), None, None)).unwrap();
            pass(&mut g, 1800);
            g.apply(&hand(Some(false), None, None)).unwrap();
            pass(&mut g, 700);
        }
        assert_eq!(g.time.clock.as_deref(), Some("00:36"));
        // started again and again while it goes: it goes on as if nobody had
        for _ in 0..8 {
            g.apply(&hand(Some(true), None, None)).unwrap();
            pass(&mut g, 900);
        }
        assert_eq!(g.time.clock.as_deref(), Some("00:43"));
        // set by hand, it is at the start of that second
        g.apply(&hand(None, None, Some("05:00"))).unwrap();
        pass(&mut g, 950);
        assert_eq!(g.time.clock.as_deref(), Some("05:00"));
        // to the second it shows: the second begins again, and the screens are told so (#489)
        assert_eq!(g.apply(&hand(None, None, Some("05:00"))).unwrap().1.len(), 1);
        assert_eq!(g.apply(&hand(Some(true), None, None)).unwrap().1.len(), 0);
        pass(&mut g, 950);
        assert_eq!(g.time.clock.as_deref(), Some("05:00"));
    }

    /// #457. Requirements: RP-183.
    #[test]
    fn the_clock_by_hand_goes_on_when_a_game_is_chosen_or_taken_away() {
        let mut g = Game { poller: true, matchdata: Some(DataAdapter::Ovr), ..Game::default() };
        g.apply(&hand(Some(true), Some(1), Some("19:50"))).unwrap();
        pass(&mut g, 1500);
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        pass(&mut g, 1500);
        assert_eq!((g.time.clock.as_deref(), g.time.running), (Some("19:53"), Some(true)));
        g.apply(&MatchOp::Game(None)).unwrap();
        assert!(pass(&mut g, 8000), "the period ends");
        assert_eq!((g.time.clock.as_deref(), g.time.running), (Some("20:00"), Some(false)));
    }

    /// #458. Requirements: RP-183.
    #[test]
    fn a_clock_by_hand_past_the_periods_end_stands_at_it_and_the_period_is_over() {
        let short = Format { name: "Short".into(), length: 900, ..Format::default() };
        let mut g = Game::default();
        g.apply(&hand(Some(true), Some(1), Some("18:00"))).unwrap();
        pass(&mut g, 2000);
        g.apply(&MatchOp::SaveFormat(short)).unwrap();
        assert!(pass(&mut g, 100));
        assert_eq!((g.time.clock.as_deref(), g.time.running, g.time.left(&g.format)), (Some("15:00"), Some(false), Some(0)));
        g.apply(&MatchOp::UseFormat(Format::default().name)).unwrap();
        g.apply(&hand(Some(true), Some(1), Some("20:01"))).unwrap();
        assert!(pass(&mut g, 100));
        assert_eq!(g.time.clock.as_deref(), Some("20:00"));
        // started once more, the period begins from its start
        g.apply(&hand(Some(true), None, None)).unwrap();
        assert!(!pass(&mut g, 1050));
        assert_eq!(g.time.clock.as_deref(), Some("00:01"));
    }

    /// Requirements: RP-114, RP-115.
    #[test]
    fn each_section_has_what_its_own_adapter_gives() {
        let mut g = Game { poller: true, matchdata: Some(DataAdapter::Ovr), ..Game::default() };
        g.apply(&MatchOp::Set(MatchSet { home: Some(3), period: Some(1), ..MatchSet::default() })).unwrap();
        // The right game chosen while the score is kept by hand: the score stays.
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        assert_eq!(g.time.score, (3, 0));
        let ev = g.page(Source::Ovr, "1", live(1));
        assert_eq!(ev.iter().filter(|e| e.name == "MATCH").count(), 6);
        let m = g.json();
        assert_eq!((m["score"].clone(), m["clock"].clone()), (json!({"home": 3, "away": 0}), Value::Null), "OVR does not touch it");
        assert_eq!(m["matchdata"], json!({"adapter": "ovr", "state": "ok", "score": {"home": 0, "away": 1}}));
        assert_eq!((m["gametime"].clone(), m["mismatch"].clone()), (json!({"adapter": null, "state": null}), json!(true)));
        assert_eq!(m["home"]["code"], json!("TBY"), "the game's teams show next to the score by hand");
        // The same score on both sides: no mismatch.
        g.apply(&MatchOp::Set(MatchSet { home: Some(0), away: Some(1), ..MatchSet::default() })).unwrap();
        assert_eq!(g.json()["mismatch"], json!(false));
        // No match data any more: nothing is read, and there is no other score.
        g.apply(&MatchOp::Set(MatchSet { home: Some(4), ..MatchSet::default() })).unwrap();
        g.feed((None, None)).unwrap();
        assert!(!g.on() && !g.polling() && g.page(Source::Ovr, "1", live(2)).is_empty());
        assert_eq!(
            (g.json()["matchdata"].clone(), g.json()["mismatch"].clone()),
            (json!({"adapter": null, "state": null, "score": null}), json!(false))
        );

        // The other way round: OVR's score and clock, and none of its events or names.
        let mut g = Game { poller: true, gametime: Some(TimeAdapter::Ovr), ..Game::default() };
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        assert_eq!(names(&g.page(Source::Ovr, "1", live(1))), ["OVR", "MATCHINFO"]);
        let m = g.json();
        assert_eq!((m["score"]["away"].clone(), m["clock"].clone(), m["left"].clone()), (json!(1), json!("09:30"), json!("10:30")));
        assert_eq!(m["timeouts"], json!({"home": 1, "away": 0}));
        assert_eq!((m["events"].clone(), m["matchdata"]["score"].clone(), m["mismatch"].clone()), (json!([]), Value::Null, json!(false)));
        assert!(!g.lineup_wanted());
        // Its match data switched on: the page read last is there at once.
        let ev = g.feed((g.gametime, Some(DataAdapter::Ovr))).unwrap();
        assert_eq!((ev.len(), ev[0].name, ev[6].name), (7, "MATCH", "MATCHINFO"));
    }

    /// Requirements: RP-43, RP-115.
    #[test]
    fn a_change_by_hand_holds_until_the_adapters_next_report() {
        let set = |g: &mut Game, away| g.apply(&MatchOp::Set(MatchSet { away: Some(away), ..MatchSet::default() })).unwrap().1;
        let mut g = from_ovr();
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        g.page(Source::Ovr, "1", live(1));
        assert_eq!(names(&set(&mut g, 5)), ["MATCHINFO"]);
        assert_eq!((g.time.score, g.time_set, g.json()["mismatch"].clone()), ((0, 5), true, json!(true)));
        // Neither a failed read nor switching the match data is a report of the game time.
        g.failed(Source::Ovr, "1");
        g.feed((g.gametime, None)).unwrap();
        g.feed(OVR).unwrap();
        assert_eq!(g.time.score, (0, 5));
        // The report is OVR's next page, also when it is the same as the last.
        assert_eq!(names(&g.page(Source::Ovr, "1", live(1))), ["MATCHINFO"]);
        assert_eq!((g.time.score, g.time_set), ((0, 1), false));
    }

    /// Requirements: RP-115.
    #[test]
    fn a_failed_adapter_leaves_its_last_state_stale_and_the_operator_goes_on_by_hand() {
        let set = |g: &mut Game, away| g.apply(&MatchOp::Set(MatchSet { away: Some(away), ..MatchSet::default() })).unwrap();
        let state = |g: &Game| (g.json()["gametime"]["state"].clone(), g.json()["matchdata"]["state"].clone());
        let mut g = from_ovr();
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        assert_eq!(state(&g), (json!("waiting"), json!("waiting")));
        g.page(Source::Ovr, "1", live(1));
        assert_eq!(state(&g), (json!("ok"), json!("ok")));
        g.failed(Source::Ovr, "1");
        assert!(g.failed(Source::Ovr, "1").is_empty());
        assert_eq!(names(&g.failed(Source::Ovr, "1")), ["OVR", "MATCHINFO"]);
        assert_eq!((state(&g), g.time.score), ((json!("stale"), json!("stale")), (0, 1)));
        // By hand from what was there, right away.
        set(&mut g, 2);
        assert_eq!((g.time.score, g.time.clock.as_deref()), ((0, 2), Some("09:30")));
        // For good, whatever OVR says later: no adapter for the game time. The match data stays OVR's.
        assert_eq!(names(&g.feed((None, g.matchdata)).unwrap()), ["MATCHINFO"]);
        g.page(Source::Ovr, "1", live(1));
        assert_eq!((state(&g), g.time.score, g.json()["mismatch"].clone()), ((Value::Null, json!("ok")), (0, 2), json!(true)));
        // Back to OVR while it is connected: its score at once, not at the next page.
        let ev = g.feed((Some(TimeAdapter::Ovr), g.matchdata)).unwrap();
        assert_eq!((names(&ev), g.time.score), (vec!["MATCHINFO"], (0, 1)));
    }

    /// Requirements: RP-114.
    #[test]
    fn a_game_said_to_be_over_goes_on_by_hand() {
        let mut g = from_ovr();
        g.apply(&MatchOp::Game(Some("1".into()))).unwrap();
        g.page(Source::Ovr, "1", ovr::parse_events(include_str!("../tests/ovr/events-final.html")).unwrap());
        g.apply(&MatchOp::Set(MatchSet { home: Some(4), ..MatchSet::default() })).unwrap();
        assert!(g.time.final_, "a score put right after the game");
        g.apply(&MatchOp::Set(MatchSet { period: Some(3), ..MatchSet::default() })).unwrap();
        assert!(!g.time.final_);
    }
}
