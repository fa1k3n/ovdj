//! The RCP side of rinkdj-deck: lines in (replies and events, framed as rcp/README.md says), and what the deck
//! needs of the server's state (the lanes, the mixer's duck, the match, the session), kept up to date from
//! `SUBSCRIBE`, `INFO` and the events. Like the web screen it draws only from the server's state, never from its own
//! presses.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::Value;

/// A parameter as it goes on a line: quoted when it has whitespace, quotes or backslashes, or is empty.
pub fn quote(p: &str) -> String {
    if !p.is_empty() && !p.chars().any(|c| c.is_whitespace() || c == '"' || c == '\\') {
        return p.to_string();
    }
    let mut s = String::from("\"");
    for c in p.chars() {
        match c {
            '\\' | '"' => {
                s.push('\\');
                s.push(c);
            }
            '\n' => s.push_str("\\n"),
            _ => s.push(c),
        }
    }
    s.push('"');
    s
}

/// A reply or an event from the server.
#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    /// `[RES id] code NAME …`, with its one line (201, 400) or its lines (200).
    Reply { req: Option<String>, code: u16, text: String, line: Option<String>, list: Vec<String> },
    /// `101 NAME` and its JSON.
    Event { name: String, body: Value },
}

impl Msg {
    pub fn ok(&self) -> bool {
        matches!(self, Msg::Reply { code, .. } if *code < 300)
    }
}

enum Want {
    Event(String),
    One(Msg),
    List(Msg),
}

/// Reply and event framing: 101 is followed by one JSON line, 201 (and 400) by one line, 200 by lines up to an
/// empty one.
#[derive(Default)]
pub struct Framer {
    want: Option<Want>,
}

impl Framer {
    /// One line (without its line end). Gives a message when one is complete.
    pub fn line(&mut self, line: &str) -> Option<Msg> {
        let line = line.trim_end_matches(['\r', '\n']);
        match self.want.take() {
            Some(Want::Event(name)) => match serde_json::from_str(line) {
                Ok(body) => return Some(Msg::Event { name, body }),
                Err(_) => {
                    tracing::warn!("RCP: bad JSON for {name}: {line}");
                    return None;
                }
            },
            Some(Want::One(Msg::Reply { req, code, text, list, .. })) => {
                return Some(Msg::Reply { req, code, text, line: Some(line.to_string()), list });
            }
            Some(Want::List(Msg::Reply { req, code, text, line: l, mut list })) => {
                if line.is_empty() {
                    return Some(Msg::Reply { req, code, text, line: l, list });
                }
                list.push(line.to_string());
                self.want = Some(Want::List(Msg::Reply { req, code, text, line: l, list }));
                return None;
            }
            _ => {}
        }
        let (req, rest) = match line.strip_prefix("RES ") {
            Some(r) => match r.split_once(' ') {
                Some((id, rest)) => (Some(id.to_string()), rest),
                None => return None,
            },
            None => (None, line),
        };
        let (code, text) = rest.split_once(' ').unwrap_or((rest, ""));
        let code: u16 = match code.parse() {
            Ok(c) if code.len() == 3 => c,
            _ => {
                tracing::debug!("RCP: unexpected line {line:?}");
                return None;
            }
        };
        if code == 101 && req.is_none() {
            self.want = Some(Want::Event(text.trim().to_string()));
            return None;
        }
        let r = Msg::Reply { req, code, text: text.to_string(), line: None, list: Vec::new() };
        match code {
            201 | 400 => self.want = Some(Want::One(r)),
            200 => self.want = Some(Want::List(r)),
            _ => return Some(r),
        }
        None
    }
}

/// A song a lane plays, has paused, or holds under a lane above it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Song {
    pub clip: String,
    /// Milliseconds.
    pub position: u64,
    pub length: u64,
    pub paused: bool,
}

/// A lane (`ch-layer`) as the deck needs it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lane {
    pub ch: u32,
    pub layer: u32,
    pub name: String,
    pub foreground: Option<Song>,
    pub suspended: Option<Song>,
    /// The cue (entry 1): the clip and its length when known.
    pub cue: Option<(String, u64)>,
    /// The songs waiting behind the cue.
    pub waiting: Vec<String>,
    /// Played, newest first.
    pub played: Vec<String>,
    /// The lane's own colour (`COLOR`, `#rrggbb`), when it has one the deck can use.
    pub color: Option<String>,
    /// The lane's own icon (`ICON`): a built-in name or SVG path data, when it has one the deck can use.
    pub icon: Option<String>,
    /// `PAD ON`: a sound-effect pad.
    pub pad: bool,
}

impl Lane {
    pub fn addr(&self) -> String {
        format!("{}-{}", self.ch, self.layer)
    }
}

/// What a lane is doing, as the pads show it (laneView of clients/rcp-web/app.js).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneState {
    Playing,
    Paused,
    Covered,
    Cued,
    Empty,
}

impl Lane {
    pub fn state(&self) -> LaneState {
        match (&self.foreground, &self.suspended) {
            (Some(f), _) if !f.paused => LaneState::Playing,
            (Some(_), _) => LaneState::Paused,
            (None, Some(_)) => LaneState::Covered,
            _ if self.cue.is_some() || !self.waiting.is_empty() => LaneState::Cued,
            _ => LaneState::Empty,
        }
    }
    /// The song the pad shows: the one sounding, paused or covered, else the cue (or the first waiting).
    pub fn clip(&self) -> Option<&str> {
        self.foreground
            .as_ref()
            .or(self.suspended.as_ref())
            .map(|s| s.clip.as_str())
            .or(self.cue.as_ref().map(|c| c.0.as_str()))
            .or(self.waiting.first().map(String::as_str))
    }
    /// A sound-effect pad (a preset): a lane set `PAD ON` (#49), as the web screen has it. It shows on the bottom
    /// row, plays one sound, and plays ALONGSIDE, so it mixes with what sounds.
    pub fn is_preset(&self) -> bool {
        self.pad
    }
    /// A preset's one sound: what its lane has cued, else the last it played, else what it plays.
    pub fn preset_clip(&self) -> Option<&str> {
        self.cue.as_ref().map(|c| c.0.as_str()).or(self.played.first().map(String::as_str)).or(self.foreground.as_ref().map(|f| f.clip.as_str()))
    }
}

/// The match, as the score keys need it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Match {
    pub home: i64,
    pub away: i64,
    /// 0 before the game, 1–3, 4 for overtime.
    pub period: u32,
    /// The total game time, `mm:ss`.
    pub clock: Option<String>,
    pub home_code: String,
    pub away_code: String,
    /// OVR is connected: the score is OVR's and `MATCH SET` is refused.
    pub ovr: bool,
}

/// Where a lane's song was when last told, and whether it runs on from there.
#[derive(Debug, Clone, Copy)]
struct Pos {
    pos: u64,
    at: Instant,
    running: bool,
}

/// The server's state, as far as the deck shows it.
#[derive(Debug, Clone, Default)]
pub struct State {
    pub lanes: Vec<Lane>,
    /// Channel → duck level (1.0 is not ducked).
    pub duck: BTreeMap<u32, f64>,
    /// The DUCK level last given in a MIXER event: INFO gives the level mid-fade.
    duck_told: BTreeMap<u32, f64>,
    pub game: Match,
    /// The session loaded or saved last, if any.
    pub session: Option<String>,
    pos: BTreeMap<String, Pos>,
}

fn song(v: &Value) -> Option<Song> {
    let o = v.as_object()?;
    Some(Song {
        clip: o.get("clip")?.as_str()?.to_string(),
        position: o.get("position").and_then(Value::as_u64).unwrap_or(0),
        length: o.get("length").and_then(Value::as_u64).unwrap_or(0),
        paused: o.get("paused").and_then(Value::as_bool).unwrap_or(false),
    })
}

fn clips(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|e| e.get("clip").and_then(Value::as_str).map(String::from)).collect())
        .unwrap_or_default()
}

fn team_code(v: Option<&Value>) -> String {
    match v {
        Some(Value::Object(o)) => o.get("code").or(o.get("name")).and_then(Value::as_str).unwrap_or("").to_string(),
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

impl State {
    /// The lanes in the order the web screen lists them: by channel, the highest layer first.
    pub fn sorted(&self) -> Vec<&Lane> {
        let mut v: Vec<&Lane> = self.lanes.iter().collect();
        v.sort_by(|a, b| a.ch.cmp(&b.ch).then(b.layer.cmp(&a.layer)));
        v
    }

    pub fn lane(&self, addr: &str) -> Option<&Lane> {
        self.lanes.iter().find(|l| l.addr() == addr)
    }

    /// The whole state, from `SUBSCRIBE`, `INFO` or a `STATE` event. `full` (SUBSCRIBE, STATE) also forgets the
    /// duck levels told by events.
    pub fn apply(&mut self, st: &Value, full: bool, now: Instant) {
        if full {
            self.duck_told.clear();
        }
        if let Some(chs) = st.get("channels").and_then(Value::as_object) {
            self.lanes.clear();
            self.duck.clear();
            self.pos.clear();
            for (c, ch) in chs {
                let Ok(c) = c.parse::<u32>() else { continue };
                let duck = self.duck_told.get(&c).copied().or(ch.get("duck").and_then(Value::as_f64)).unwrap_or(1.0);
                self.duck.insert(c, duck);
                for (l, lane) in ch.get("layers").and_then(Value::as_object).into_iter().flatten() {
                    let Ok(l) = l.parse::<u32>() else { continue };
                    let cue = lane
                        .get("background")
                        .and_then(|b| Some((b.get("clip")?.as_str()?.to_string(), b.get("length").and_then(Value::as_u64).unwrap_or(0))));
                    let x = Lane {
                        ch: c,
                        layer: l,
                        name: lane.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
                        foreground: lane.get("foreground").and_then(song),
                        suspended: lane.get("suspended").and_then(song),
                        cue,
                        waiting: clips(lane.get("waiting")),
                        played: clips(lane.get("played")),
                        color: lane.get("color").and_then(Value::as_str).and_then(crate::face::color),
                        icon: lane.get("icon").and_then(Value::as_str).and_then(crate::face::icon),
                        pad: lane.get("pad").and_then(Value::as_bool).unwrap_or(false),
                    };
                    if let Some(s) = x.foreground.as_ref().or(x.suspended.as_ref()) {
                        self.pos.insert(x.addr(), Pos { pos: s.position, at: now, running: x.foreground.as_ref().is_some_and(|f| !f.paused) });
                    }
                    self.lanes.push(x);
                }
            }
        }
        if let Some(m) = st.get("match") {
            self.apply_match(m);
        }
        if let Some(s) = st.get("session") {
            self.session = s.get("name").and_then(Value::as_str).map(String::from);
        }
    }

    fn apply_match(&mut self, m: &Value) {
        let g = &mut self.game;
        match m.get("score") {
            Some(Value::Object(s)) => {
                g.home = s.get("home").and_then(Value::as_i64).unwrap_or(0);
                g.away = s.get("away").and_then(Value::as_i64).unwrap_or(0);
            }
            Some(Value::Array(a)) => {
                g.home = a.first().and_then(Value::as_i64).unwrap_or(0);
                g.away = a.get(1).and_then(Value::as_i64).unwrap_or(0);
            }
            _ => {}
        }
        match m.get("period") {
            Some(Value::Number(n)) => g.period = n.as_u64().unwrap_or(0) as u32,
            Some(Value::String(s)) if s == "OT" => g.period = 4,
            _ => {}
        }
        if let Some(c) = m.get("clock") {
            g.clock = c.as_str().map(String::from);
        }
        if m.get("home").is_some() {
            g.home_code = team_code(m.get("home"));
        }
        if m.get("away").is_some() {
            g.away_code = team_code(m.get("away"));
        }
        // OVR's link: `connected`, or the match's `ovr` flag.
        if let Some(c) = m.get("connected").and_then(Value::as_bool).or(m.get("ovr").and_then(Value::as_bool)) {
            g.ovr = c;
        }
    }

    /// An event. Returns true when the whole state should be read again (`INFO`): as the web screen does, the
    /// lane events (PLAY, LOADBG, WAITING, END, …) are not followed one by one.
    pub fn event(&mut self, name: &str, b: &Value, now: Instant) -> bool {
        match name {
            "TIME" => {
                if let (Some(l), Some(p)) = (b.get("layer").and_then(Value::as_str), b.get("position").and_then(Value::as_u64)) {
                    self.pos.insert(l.to_string(), Pos { pos: p, at: now, running: true });
                }
                false
            }
            "MIXER" if b.get("property").and_then(Value::as_str) == Some("DUCK") && b.get("layer").is_none() => {
                if let (Some(c), Some(l)) = (b.get("channel").and_then(Value::as_u64), b.get("level").and_then(Value::as_f64)) {
                    self.duck_told.insert(c as u32, l);
                    self.duck.insert(c as u32, l);
                }
                false
            }
            "STATE" => {
                self.apply(b, true, now);
                false
            }
            "MATCHINFO" | "MATCHGAME" | "OVR" => {
                self.apply_match(b);
                false
            }
            "SESSION" => {
                self.session = b.get("name").and_then(Value::as_str).map(String::from);
                false
            }
            // Read marks, the media folder, streaming (Spotify), warnings: nothing on the deck.
            "MATCH" | "MEDIA" | "STREAMING" | "WARNING" | "OUTPUT" | "START" => false,
            _ => true,
        }
    }

    /// Where the song of `addr` is now, in ms.
    pub fn position(&self, addr: &str, now: Instant) -> u64 {
        match self.pos.get(addr) {
            Some(p) if p.running => p.pos + now.saturating_duration_since(p.at).as_millis() as u64,
            Some(p) => p.pos,
            None => 0,
        }
    }

    /// Time left of the song `addr` plays (or holds), when its length is known.
    pub fn left(&self, addr: &str, now: Instant) -> Option<Duration> {
        let l = self.lane(addr)?;
        let s = l.foreground.as_ref().or(l.suspended.as_ref())?;
        (s.length > 0).then(|| Duration::from_millis(s.length.saturating_sub(self.position(addr, now))))
    }

    /// Is any channel ducked?
    pub fn ducked(&self) -> bool {
        self.duck.values().any(|d| *d < 0.999)
    }
}

/// A song's title from its clip name, as the web screen makes it: `goals/rock-the-rink` → `Rock The Rink`.
pub fn title(clip: &str) -> String {
    if clip.starts_with("spotify:") {
        return "Spotify track".into();
    }
    let base = clip.rsplit('/').next().unwrap_or(clip);
    let base = match base.rsplit_once('.') {
        Some((b, ext)) if (2..=4).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) => b,
        _ => base,
    };
    base.split(['-', '_', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) if f.is_lowercase() => f.to_uppercase().collect::<String>() + c.as_str(),
                Some(f) => f.to_string() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn quoting() {
        assert_eq!(quote("goals/a"), "goals/a");
        assert_eq!(quote("Final 3"), "\"Final 3\"");
        assert_eq!(quote(""), "\"\"");
        assert_eq!(quote("a\"b\\c"), "\"a\\\"b\\\\c\"");
    }

    #[test]
    fn framing() {
        let mut f = Framer::default();
        assert_eq!(f.line("201 HELLO OK"), None);
        assert_eq!(
            f.line("{\"server\":\"x\"}"),
            Some(Msg::Reply { req: None, code: 201, text: "HELLO OK".into(), line: Some("{\"server\":\"x\"}".into()), list: vec![] })
        );
        assert_eq!(
            f.line("RES d1 202 PLAY OK"),
            Some(Msg::Reply { req: Some("d1".into()), code: 202, text: "PLAY OK".into(), line: None, list: vec![] })
        );
        assert_eq!(f.line("101 TIME"), None);
        assert_eq!(
            f.line("{\"layer\":\"1-60\",\"position\":5}\r"),
            Some(Msg::Event { name: "TIME".into(), body: json!({"layer":"1-60","position":5}) })
        );
        assert_eq!(f.line("RES d2 200 CLS OK"), None);
        assert_eq!(f.line("goals/a 1000"), None);
        assert_eq!(
            f.line(""),
            Some(Msg::Reply { req: Some("d2".into()), code: 200, text: "CLS OK".into(), line: None, list: vec!["goals/a 1000".into()] })
        );
        assert!(f.line("RES d3 403 MATCH ERROR").is_some_and(|m| !m.ok()));
        assert_eq!(f.line("PONG"), None, "a stray line is skipped");
    }

    #[test]
    fn titles() {
        assert_eq!(title("goals/rock-the-rink"), "Rock The Rink");
        assert_eq!(title("pause/organ_loop.mp3"), "Organ Loop");
        assert_eq!(title("spotify:track:abc"), "Spotify track");
    }
}
