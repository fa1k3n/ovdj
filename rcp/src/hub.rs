//! The hub: between the screens' lines and the core. It reads lines, answers in RCP's framing, remembers the
//! replies to each screen's `REQ` IDs for 60 seconds (a resent command runs once), keeps who is subscribed to
//! what with each one's `seq`, and counts `rev` over all changes. No I/O: an edge hands it lines and the time
//! and sends back what it returns.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{Map, Value, json};

use crate::core::{Audio, Core, Event, Fx, MediaChange, Reply};
use crate::game::Game;
use crate::line::{self, Addr, Command, Refusal, Topic};
use crate::ovr;

pub type Id = u64;

/// How long a reply to a `REQ` ID is remembered.
pub const REMEMBER_MS: u64 = 60_000;

/// What to send, and to whom. Lines go out in this order; a client's lines never interleave a `101` and its JSON.
#[derive(Debug, Default)]
pub struct Out {
    pub lines: Vec<(Id, String)>,
    pub audio: Vec<Audio>,
    /// Connections to close: after BYE, or taken over by a screen with the same name.
    pub close: Vec<Id>,
}

struct Client {
    name: Option<String>,
    topics: HashSet<Topic>,
    seq: u64,
}

pub struct Hub {
    pub core: Core,
    pub game: Game,
    clients: BTreeMap<Id, Client>,
    next: Id,
    rev: u64,
    /// Per screen (its HELLO name, else its connection): REQ ID → the reply's lines and when.
    replies: HashMap<String, HashMap<String, (Vec<String>, u64)>>,
    last_time: u64,
}

impl Hub {
    pub fn new(core: Core) -> Hub {
        Hub { core, game: Game::default(), clients: BTreeMap::new(), next: 1, rev: 0, replies: HashMap::new(), last_time: 0 }
    }

    pub fn connect(&mut self) -> Id {
        let id = self.next;
        self.next += 1;
        self.clients.insert(id, Client { name: None, topics: HashSet::new(), seq: 0 });
        id
    }

    pub fn disconnect(&mut self, id: Id) {
        self.clients.remove(&id);
        self.replies.remove(&format!("#{id}"));
    }

    fn key(&self, id: Id) -> String {
        match self.clients.get(&id).and_then(|c| c.name.clone()) {
            Some(n) => format!("@{n}"),
            None => format!("#{id}"),
        }
    }

    /// One line from a screen.
    pub fn line(&mut self, id: Id, text: &str, now: u64) -> Out {
        let mut out = self.tick(now);
        if !self.clients.contains_key(&id) {
            return out;
        }
        let r = line::parse(text);
        if let Some(req) = &r.req {
            let key = self.key(id);
            if let Some((lines, _)) = self.replies.get(&key).and_then(|m| m.get(req)) {
                // A resend: the same reply, and the command does not run again.
                out.lines.extend(lines.iter().map(|l| (id, l.clone())));
                return out;
            }
        }
        let mut fx = Fx::default();
        let mut reply: Vec<String> = match r.cmd {
            Err(Refusal::Unknown) => vec!["400 ERROR".into(), r.text.clone()],
            Err(e) => vec![format!("{} {} ERROR", e.code(), r.name)],
            Ok(cmd) => self.run(id, &r.name, cmd, now, &mut fx, &mut out),
        };
        if let Some(req) = &r.req {
            reply[0] = format!("RES {req} {}", reply[0]);
            let key = self.key(id);
            self.replies.entry(key).or_default().insert(req.clone(), (reply.clone(), now));
        }
        out.lines.extend(reply.into_iter().map(|l| (id, l)));
        self.send(fx, &mut out);
        out
    }

    fn run(&mut self, id: Id, name: &str, cmd: Command, now: u64, fx: &mut Fx, out: &mut Out) -> Vec<String> {
        let ok = |code: u16| format!("{code} {name} OK");
        match cmd {
            Command::Hello { version, name: who } => {
                if version != crate::PROTOCOL {
                    return vec![format!("403 {name} ERROR")];
                }
                // The same screen again: the older connection is closed, its remembered replies carry over.
                let older: Vec<Id> = self.clients.iter().filter(|(i, c)| **i != id && c.name.as_deref() == Some(&who)).map(|(i, _)| *i).collect();
                for o in older {
                    self.clients.remove(&o);
                    out.close.push(o);
                }
                let mine = self.replies.remove(&format!("#{id}")).unwrap_or_default();
                self.replies.entry(format!("@{who}")).or_default().extend(mine);
                self.clients.get_mut(&id).expect("client").name = Some(who);
                vec![ok(201), json!({"server": crate::SERVER, "protocol": crate::PROTOCOL}).to_string()]
            }
            Command::Subscribe(topics) => {
                let c = self.clients.get_mut(&id).expect("client");
                c.topics.extend(topics);
                let seq = c.seq;
                let mut state = Map::new();
                state.insert("seq".into(), seq.into());
                state.insert("rev".into(), self.rev.into());
                if let Ok(Value::Object(m)) = self.core.info(None, now) {
                    state.extend(m);
                }
                self.game.state(&mut state);
                vec![ok(201), Value::Object(state).to_string()]
            }
            Command::Info(None) => {
                let mut state = match self.core.info(None, now) {
                    Ok(Value::Object(m)) => m,
                    _ => Map::new(),
                };
                self.game.state(&mut state);
                vec![ok(201), Value::Object(state).to_string()]
            }
            Command::Match(op) => match self.game.apply(&op) {
                Ok((reply, events)) => {
                    fx.events = events;
                    reply_lines(name, reply)
                }
                // 5xx: the server could not (not built, the site not read).
                Err(code) if code >= 500 => vec![format!("{code} {name} FAILED")],
                Err(code) => vec![format!("{code} {name} ERROR")],
            },
            Command::Unsubscribe => {
                self.clients.get_mut(&id).expect("client").topics.clear();
                vec![ok(202)]
            }
            Command::Ping(tok) => vec![
                ok(201),
                match tok {
                    Some(t) => format!("PONG {}", line::quote(&t)),
                    None => "PONG".into(),
                },
            ],
            Command::Version => vec![ok(201), crate::SERVER.into()],
            Command::Bye => {
                out.close.push(id);
                vec![ok(202)]
            }
            Command::NotBuilt => vec![format!("501 {name} FAILED")],
            cmd => match self.core.apply(&cmd, now) {
                Ok((reply, f)) => {
                    *fx = f;
                    reply_lines(name, reply)
                }
                Err(code) => vec![format!("{code} {name} ERROR")],
            },
        }
    }

    /// A page read from OVR for `game`: its changes go to the screens subscribed to MATCH.
    pub fn ovr_page(&mut self, game: &str, page: ovr::Page) -> Out {
        let events = self.game.page(game, page);
        self.events(events)
    }

    /// A fetch from OVR failed.
    pub fn ovr_failed(&mut self, game: &str) -> Out {
        let events = self.game.failed(game);
        self.events(events)
    }

    pub fn ovr_roster(&mut self, game: &str, roster: ovr::Roster) {
        self.game.roster(game, roster);
    }

    fn events(&mut self, events: Vec<Event>) -> Out {
        let mut out = Out::default();
        self.send(Fx { events, audio: Vec::new() }, &mut out);
        out
    }

    /// Send events to the screens subscribed to their topics, with their `seq` and the server's `rev`.
    fn send(&mut self, fx: Fx, out: &mut Out) {
        out.audio.extend(fx.audio);
        for e in fx.events {
            self.rev += 1;
            self.broadcast(&e, true, out);
        }
    }

    fn broadcast(&mut self, e: &Event, change: bool, out: &mut Out) {
        let rev = self.rev;
        for (id, c) in self.clients.iter_mut().filter(|(_, c)| c.topics.contains(&e.topic)) {
            c.seq += 1;
            let mut body = Map::new();
            body.insert("seq".into(), c.seq.into());
            if change {
                body.insert("rev".into(), rev.into());
            }
            body.extend(e.body.clone());
            out.lines.push((*id, format!("101 {}", e.name)));
            out.lines.push((*id, Value::Object(body).to_string()));
        }
    }

    /// The audio engine could not play the song in `lane` (a missing file, one it cannot decode): it ends
    /// `FAILED` and the next song is cued.
    pub fn failed(&mut self, lane: Addr, now: u64) -> Out {
        let mut out = self.tick(now);
        let fx = self.core.failed(lane, now);
        self.send(fx, &mut out);
        out
    }

    /// The media scanner saw the folder change (see [`Core::media_changed`]).
    pub fn media(&mut self, change: &MediaChange, now: u64) -> Out {
        let mut out = self.tick(now);
        let fx = self.core.media_changed(change);
        self.send(fx, &mut out);
        out
    }

    /// The sound output of a channel changed. When it is back, the audio engine is told again what should sound.
    pub fn output(&mut self, channel: u32, state: &str, error: Option<String>, now: u64) -> Out {
        let mut out = self.tick(now);
        let was = self.core.channels.get(&channel).and_then(|c| c.output.as_ref()).map(|o| o.state.clone());
        let fx = self.core.set_output(channel, state, error);
        self.send(fx, &mut out);
        if state == "ok" && was.as_deref() != Some("ok") {
            out.audio.extend(self.core.replay(channel, now));
        }
        out
    }

    /// Time passes: songs that end, `TIME` once a second, and replies too old to keep.
    pub fn tick(&mut self, now: u64) -> Out {
        let mut out = Out::default();
        let fx = self.core.tick(now);
        self.send(fx, &mut out);
        if now / 1000 > self.last_time / 1000 {
            for (a, pos) in self.core.running(now) {
                let e = Event {
                    name: "TIME",
                    topic: Topic::Time,
                    body: json!({"layer": a.to_string(), "position": pos}).as_object().expect("object").clone(),
                };
                self.broadcast(&e, false, &mut out);
            }
        }
        self.last_time = now;
        for m in self.replies.values_mut() {
            m.retain(|_, (_, at)| now.saturating_sub(*at) < REMEMBER_MS);
        }
        out
    }
}

fn reply_lines(name: &str, reply: Reply) -> Vec<String> {
    match reply {
        Reply::Ok => vec![format!("202 {name} OK")],
        Reply::One(l) => vec![format!("201 {name} OK"), l],
        Reply::List(items) => {
            let mut v = vec![format!("200 {name} OK")];
            v.extend(items);
            v.push(String::new());
            v
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::ClipInfo;

    fn hub() -> (Hub, Id) {
        let mut core = Core::new();
        core.media.insert("goals/a".into(), ClipInfo { length: 100_000, title: None, artist: None });
        let mut h = Hub::new(core);
        let id = h.connect();
        h.line(id, "SUBSCRIBE STATE", 0);
        (h, id)
    }
    fn lines(out: &Out) -> Vec<&str> {
        out.lines.iter().map(|(_, l)| l.as_str()).collect()
    }

    #[test]
    fn a_failure_from_the_audio_engine_ends_the_lane() {
        let (mut h, _) = hub();
        h.line(1, "PLAY 1-60 goals/a", 0);
        let out = h.failed(Addr { channel: 1, layer: Some(60) }, 500);
        assert_eq!(lines(&out)[0], "101 END");
        assert!(lines(&out)[1].contains(r#""reason":"FAILED""#), "{:?}", lines(&out));
    }

    #[test]
    fn the_output_is_an_event_and_its_return_replays_the_lanes() {
        let (mut h, id) = hub();
        h.line(id, "PLAY 1-60 goals/a", 0);
        let out = h.output(1, "lost", Some("unplugged".into()), 1_000);
        assert_eq!(lines(&out), ["101 OUTPUT", r#"{"seq":2,"rev":2,"channel":1,"output":"lost","error":"unplugged"}"#]);
        assert!(out.audio.is_empty());
        let out = h.output(1, "ok", None, 4_000);
        assert_eq!(
            out.audio,
            [Audio::Start { lane: Addr { channel: 1, layer: Some(60) }, clip: "goals/a".into(), from: 4_000, fade_in: crate::core::FADE }]
        );
        let out = h.line(id, "SUBSCRIBE", 4_000);
        assert!(lines(&out)[1].contains(r#""output":{"state":"ok","error":null}"#), "{:?}", lines(&out));
    }

    #[test]
    fn the_state_has_the_match() {
        let mut hub = Hub::new(Core::new());
        let id = hub.connect();
        for cmd in ["SUBSCRIBE", "INFO"] {
            let out = hub.line(id, cmd, 0);
            let state: Value = serde_json::from_str(&out.lines[1].1).unwrap();
            assert!(state["channels"].is_object(), "{cmd}");
            assert_eq!(state["match"]["score"], json!({"home": 0, "away": 0}), "{cmd}");
            assert_eq!(state["match"]["penalties"], json!([]), "{cmd}");
            assert_eq!(state["match"]["polling"], false, "{cmd}");
            assert_eq!(state["match"]["ovr"], false, "{cmd}");
        }
    }
}
