//! What the screens show and what is heard, against what the server says (#160): for the session files and the long tests.
//!
//! A [`Watch`] is one more screen, connected from the start. It never asks again after `SUBSCRIBE`: it goes by the events
//! alone, as `ovcp/README.md` says they are to be read. Three things an event only hints at, and it reads them again where a
//! screen would send `INFO`: whether a `PLAY` took the lane's cue, the start point that a
//! `SEEK` left, and how long the playing song is once its end point moved. Beside it an ear follows the audio instructions, as the sound edge
//! would. [`Watch::check`] says where either differs from the hub's own state: a change that was told to nobody, a song
//! that a screen shows playing and nobody hears.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use crate::core::{Audio, Run};
use crate::hub::{Hub, Id, Out};
use crate::line::{Addr, MixerProp};

/// A lane's voice.
#[derive(Clone, Debug, PartialEq)]
struct Voice {
    clip: String,
    from: u64,
    since: u64,
    /// When it holds, once its fade-out is over.
    holds: Option<u64>,
}

impl Voice {
    fn at(&self, now: u64) -> u64 {
        self.from + self.holds.map_or(now, |h| h.min(now)).saturating_sub(self.since)
    }
}

pub struct Watch {
    id: Id,
    /// The state as the screen has it: `SUBSCRIBE`'s, and what came after.
    state: Value,
    /// What it reads again: (channel, layer, key).
    again: Vec<(String, String, &'static str)>,
    /// When it heard where each song is: lane → (position, when).
    at: BTreeMap<String, (u64, u64)>,
    voices: BTreeMap<Addr, Voice>,
    volumes: BTreeMap<Addr, f64>,
    /// The channels whose last output went away.
    down: BTreeSet<u32>,
    /// The lanes that are in the headphones as well.
    pfl: BTreeSet<Addr>,
    /// What went wrong as it was followed.
    wrong: Option<String>,
}

impl Watch {
    /// Connect to `hub` and read the state; `told` is what the sound edge was told at the start ([`Hub::restore`]).
    pub fn new(hub: &mut Hub, told: &[Audio], now: u64) -> Watch {
        let id = hub.connect();
        let mut w = Watch {
            id,
            state: Value::Null,
            again: Vec::new(),
            at: BTreeMap::new(),
            voices: BTreeMap::new(),
            volumes: BTreeMap::new(),
            down: BTreeSet::new(),
            pfl: BTreeSet::new(),
            wrong: None,
        };
        let out = hub.line(id, "SUBSCRIBE STATE", now);
        w.state = out.lines.iter().rfind(|(i, _)| *i == id).and_then(|(_, l)| serde_json::from_str(l).ok()).map(whole).expect("the state");
        w.positions(now);
        let chs = w.state["channels"].as_object().into_iter().flatten();
        w.down = chs.filter(|(_, ch)| silent(&ch["outputs"])).filter_map(|(c, _)| number(c)).collect();
        told.iter().for_each(|a| w.hear(a, now));
        w
    }

    /// What the hub sends and tells the sound edge.
    pub fn take(&mut self, out: &Out, now: u64) {
        let mine: Vec<&String> = out.lines.iter().filter(|(i, _)| *i == self.id).map(|(_, l)| l).collect();
        for pair in mine.chunks(2) {
            let [head, body] = pair else { break };
            let (Some(name), Ok(body)) = (head.strip_prefix("101 "), serde_json::from_str::<Value>(body)) else {
                self.wrong = Some(format!("not an event: {head} {body}"));
                return;
            };
            self.event(name, &body, now);
        }
        out.audio.iter().for_each(|a| self.hear(a, now)); // after OUTPUT, which says whether there is one
    }

    fn hear(&mut self, a: &Audio, now: u64) {
        // The lane that goes is over also when the other has no output to come in on.
        if let Audio::Match { after, .. } = a {
            self.voices.remove(after);
        }
        let away = |a: &Addr| self.down.contains(&a.channel);
        match a {
            // Nothing sounds without an output; what plays is started when one is back.
            Audio::Start { lane, .. } | Audio::Resume { lane, .. } | Audio::Match { lane, .. } if away(lane) => {}
            Audio::Start { lane, clip, from, .. } => {
                self.voices.insert(*lane, Voice { clip: clip.clone(), from: *from, since: now, holds: None });
            }
            Audio::Match { lane, clip, wait, meet, .. } => {
                self.voices.insert(*lane, Voice { clip: clip.clone(), from: meet.from, since: now + wait, holds: None });
            }
            Audio::Stop { lane, .. } => {
                self.voices.remove(lane);
            }
            // One that waits for its beat is of no use after this: it would wait on when it is resumed (#558).
            Audio::Pause { lane, .. } if self.voices.get(lane).is_some_and(|v| v.since > now) => {
                self.voices.remove(lane);
            }
            Audio::Pause { lane, fade } | Audio::FadeOut { lane, fade } => {
                if let Some(v) = self.voices.get_mut(lane) {
                    // it plays on while it fades; one that is silent stays where it is
                    let silent = v.holds.is_some_and(|h| h <= now);
                    (v.from, v.since) = (v.at(now), now);
                    v.holds = Some(if silent { now } else { now + fade });
                }
            }
            Audio::Resume { lane, .. } => match self.voices.get_mut(lane) {
                Some(v) => (v.from, v.since, v.holds) = (v.at(now), now, None),
                None => self.wrong = Some(format!("{lane} is resumed, and has no voice")),
            },
            Audio::Level { target, prop: MixerProp::Volume, level, .. } => {
                self.volumes.insert(*target, *level);
            }
            Audio::Pfl { lane, on } => {
                if *on {
                    self.pfl.insert(*lane)
                } else {
                    self.pfl.remove(lane)
                };
            }
            Audio::Rename { clip, to } => {
                for v in self.voices.values_mut().filter(|v| v.clip == *clip) {
                    v.clip.clone_from(to);
                }
            }
            _ => {}
        }
    }

    /// Where every song is, from the whole state.
    fn positions(&mut self, now: u64) {
        self.at.clear();
        let Some(chs) = self.state["channels"].as_object() else { return };
        for (c, ch) in chs {
            for (n, l) in ch["layers"].as_object().into_iter().flatten() {
                for k in ["foreground", "suspended"] {
                    if let Some(p) = l[k]["position"].as_u64() {
                        self.at.insert(format!("{c}-{n}"), (p, now + l[k]["in"].as_u64().unwrap_or(0)));
                    }
                }
            }
        }
    }

    fn event(&mut self, name: &str, b: &Value, now: u64) {
        if name == "STATE" {
            for (k, v) in b.as_object().into_iter().flatten() {
                self.state[k] = v.clone();
            }
            self.state = whole(self.state.take());
            self.positions(now);
            return;
        }
        if name == "MEDIA" {
            for r in b["renamed"].as_array().into_iter().flatten() {
                if let (Some(from), Some(to)) = (r["from"].as_str(), r["to"].as_str()) {
                    rename(&mut self.state["channels"], from, to);
                    rename(&mut self.state["points"], from, to);
                    rename(&mut self.state["gains"], from, to);
                    rename(&mut self.state["sponsors"], from, to);
                    rename(&mut self.state["levels"], from, to);
                }
            }
            return;
        }
        if let Some(clip) = b["clip"].as_str().filter(|_| matches!(name, "POINTS" | "GAIN" | "LEVELS" | "SPONSOR")) {
            let (of, v) = match name {
                "GAIN" => ("gains", b["db"].clone()),
                "SPONSOR" => ("sponsors", b["sponsor"].clone()),
                "LEVELS" => ("levels", b["levels"].clone()),
                _ => ("points", json!({"in": b["in"], "out": b["out"]})),
            };
            let none = v.is_null() || v == json!(0.0) || v == json!([]) || v == json!({"in": null, "out": null});
            put(&mut self.state[of], clip, (!none).then_some(v));
            return;
        }
        // the rest is about a channel or a lane
        let layer = b["layer"].as_str().unwrap_or("").replace("PFL", "PFL-1");
        if b["property"] == "PFL" {
            let (of, what) = if layer.is_empty() { ("channels", b["channel"].clone()) } else { ("lanes", layer.into()) };
            let list = self.state["channels"]["PFL"][of].as_array_mut().expect("what is in the headphones");
            list.retain(|a| *a != what);
            if b["on"] == true {
                list.push(what);
                list.sort_by_key(|a| (a.as_u64(), a.as_str().and_then(crate::line::parse_addr))); // as the state has them
            }
            return;
        }
        let channel = b["channel"]
            .as_u64()
            .map(|c| c.to_string())
            .or(b["channel"].as_str().map(String::from))
            .or(layer.split_once('-').map(|(c, _)| c.to_string()));
        let Some(channel) = channel else { return };
        if channel == "MASTER" {
            self.state["master"]["volume"] = b["level"].clone();
            return;
        }
        let ch = &mut self.state["channels"][&channel];
        if name == "OUTPUT" {
            let c = number(&channel).expect("a channel's number");
            if silent(&b["outputs"]) {
                self.down.insert(c)
            } else {
                self.down.remove(&c)
            };
            if self.down.contains(&c) {
                self.voices.retain(|a, _| a.channel != c);
            }
            ch["output"] = crate::core::output_brief(b);
            ch["outputs"] = b["outputs"].clone();
            return;
        }
        let Some((_, n)) = layer.split_once('-') else {
            match b["property"].as_str() {
                Some("LOUDNESS") => ch["loudness"] = b["target"].clone(),
                Some("CURVE") => ch["curve"] = b["curve"].clone(),
                Some("MUTE") => ch["muted"] = b["on"].clone(),
                Some(p) => ch[p.to_lowercase()] = b["level"].clone(),
                None => {}
            }
            return;
        };
        if name == "LANE" && b["removed"] == true {
            put(&mut ch["layers"], n, None);
            return;
        }
        let l = &mut ch["layers"][n];
        if name == "LANE" {
            if l.is_null() {
                *l = json!({"foreground": null, "suspended": null, "background": null, "waiting": [], "played": [], "starts": {}, "ends": {}});
            }
            // what is off is left out: it goes
            for k in LOOK {
                put(l, k, None);
            }
            for (k, v) in b.as_object().into_iter().flatten().filter(|(k, _)| !["seq", "rev", "layer"].contains(&k.as_str())) {
                l[k] = v.clone();
            }
            return;
        }
        if l.is_null() {
            self.wrong = Some(format!("{name} for {layer}, a lane nobody heard of"));
            return;
        }
        if let Some(p) = b["position"].as_u64() {
            self.at.insert(layer.clone(), (p, now + b["in"].as_u64().unwrap_or(0)));
        } else if name == "PAUSE" {
            self.wrong = Some("a PAUSE without a position".into());
        }
        if matches!(name, "PLAY" | "LOADBG" | "WAITING") {
            self.again.push((channel.clone(), n.to_string(), "starts"));
        }
        if name == "ENDPOINT" {
            self.again.push((channel.clone(), n.to_string(), "length"));
        }
        match name {
            "PLAY" => {
                self.again.push((channel.clone(), n.to_string(), "background"));
                let mut f = json!({"clip": b["clip"], "length": b["length"], "paused": false});
                for k in ["alongside", "preview", "once"] {
                    if b[k] == true {
                        f[k] = true.into();
                    }
                }
                l["foreground"] = f;
                put(l, "delay", None);
            }
            "END" => (l["foreground"], l["suspended"]) = (Value::Null, Value::Null),
            "SUSPEND" => {
                l["suspended"] = l["foreground"].take();
                l["suspended"]["paused"] = true.into();
            }
            "RESUME" => {
                if l["foreground"].is_null() {
                    l["foreground"] = l["suspended"].take();
                }
                l["foreground"]["paused"] = (b["paused"] == true).into();
                if b["alongside"] == true {
                    l["foreground"]["alongside"] = true.into();
                }
            }
            "PAUSE" if !l["foreground"].is_null() => l["foreground"]["paused"] = true.into(),
            "SEEK" => l["foreground"]["length"] = b["length"].clone(),
            "BEATS" => {
                put(l, "match", (!b["match"].is_null()).then(|| b["match"].clone()));
                put(l, "joins", b["joins"].as_array().filter(|j| !j.is_empty()).map(|j| j.clone().into()));
            }
            "COMING" => put(l, "coming", (!b["clip"].is_null()).then(|| b["clip"].clone())),
            "DELAY" => put(l, "delay", (!b["delay"].is_null()).then(|| true.into())),
            "LOADBG" => l["background"] = if b["clip"].is_null() { Value::Null } else { b.clone() },
            "WAITING" => (l["waiting"], l["played"]) = (b["waiting"].clone(), b["played"].clone()),
            "MIXER" => l["volume"] = b["level"].clone(),
            "START" => put(&mut l["starts"], b["clip"].as_str().unwrap_or(""), (b["seek"] != 0).then(|| b["seek"].clone())),
            "ENDPOINT" => put(&mut l["ends"], b["clip"].as_str().unwrap_or(""), (!b["end"].is_null()).then(|| b["end"].clone())),
            _ => {}
        }
    }

    /// Where the screen or the ear differs from the hub.
    pub fn check(&mut self, hub: &Hub, now: u64) -> Result<(), String> {
        if let Some(w) = self.wrong.take() {
            return Err(w);
        }
        hub.plays().agrees(&hub.core, now)?;
        let is = whole(hub.core.info(None, now).expect("the state"));
        for k in ["points", "gains", "levels", "sponsors", "master"] {
            if self.state[k] != is[k] {
                return Err(format!("{k}: a screen has {}, the server {}", self.state[k], is[k]));
            }
        }
        for (c, n, k) in std::mem::take(&mut self.again) {
            if k == "length" {
                for f in ["foreground", "suspended"] {
                    let real = &is["channels"][&c]["layers"][&n][f];
                    let shown = &mut self.state["channels"][&c]["layers"][&n][f];
                    if !shown.is_null() && !real.is_null() {
                        shown["length"] = real["length"].clone();
                    }
                }
            } else if !self.state["channels"][&c]["layers"][&n].is_null() {
                self.state["channels"][&c]["layers"][&n][k] = is["channels"][&c]["layers"][&n][k].clone();
            }
        }
        let (mine, theirs) = (&self.state["channels"], &is["channels"]);
        for (c, ch) in theirs.as_object().into_iter().flatten() {
            for (k, v) in ch.as_object().into_iter().flatten().filter(|(k, _)| *k != "layers") {
                if mine[c][k] != *v {
                    return Err(format!("channel {c}, {k}: a screen has {}, the server {v}", mine[c][k]));
                }
            }
            let (a, b) = (keys(&mine[c]["layers"]), keys(&ch["layers"]));
            if a != b {
                return Err(format!("channel {c}: a screen has the lanes {a:?}, the server {b:?}"));
            }
            for (n, l) in ch["layers"].as_object().into_iter().flatten() {
                let has = &mine[c]["layers"][n];
                let (shown, real) = (plain(has), plain(l));
                for k in keys(&shown).into_iter().chain(keys(&real)) {
                    if shown[&k] != real[&k] {
                        return Err(format!("{c}-{n}, {k}: a screen has {}, the server {}", shown[&k], real[&k]));
                    }
                }
                for k in ["foreground", "suspended"] {
                    let Some(is) = l[k]["position"].as_u64() else { continue };
                    let (p, at) = self.at.get(&format!("{c}-{n}")).copied().unwrap_or_default();
                    let shown = if l[k]["paused"] == true { p } else { p + now.saturating_sub(at) };
                    let shown = shown.min(l[k]["length"].as_u64().unwrap_or(u64::MAX));
                    if shown != is {
                        return Err(format!("{c}-{n} is at {is} ms, and a screen shows {shown}"));
                    }
                }
            }
        }
        self.listen(hub, now)
    }

    /// The ear against the core.
    fn listen(&mut self, hub: &Hub, now: u64) -> Result<(), String> {
        let core = &hub.core;
        let lanes = core.arena().flat_map(|(c, ch)| ch.lanes.keys().map(|n| Addr { channel: *c, layer: Some(*n) }));
        let is: BTreeSet<Addr> = lanes.filter(|a| core.pfl.contains(a) || core.pfl_channels.contains(&a.channel)).collect();
        if self.pfl != is {
            return Err(format!("in the headphones: {is:?}, and heard there: {:?}", self.pfl));
        }
        for (c, ch) in &hub.core.channels {
            if self.down.contains(c) {
                continue;
            }
            for (n, l) in &ch.lanes {
                let a = Addr { channel: *c, layer: Some(*n) };
                let v = self.voices.get(&a);
                let told = self.volumes.get(&a).copied().unwrap_or(1.0);
                if told != l.volume {
                    return Err(format!("{a} is at volume {}, and sounds at {told}", l.volume));
                }
                let Some(f) = &l.fg else {
                    if let Some(v) = v {
                        return Err(format!("{a} plays nothing, and {v:?} sounds"));
                    }
                    continue;
                };
                let Some(v) = v else {
                    if f.run != Run::Running && f.lost {
                        continue;
                    }
                    return Err(format!("{a} has {} {:?}, and no voice", f.clip, f.run));
                };
                let sounds = f.run == Run::Running && !f.fading;
                if v.clip != f.clip || v.holds.is_none() != sounds {
                    return Err(format!("{a} has {} {:?} (fading: {}), and {v:?} sounds", f.clip, f.run, f.fading));
                }
                let heard = v.at(now).min(f.length);
                if heard != f.heard(now) {
                    return Err(format!("{a} is at {} ms, and is heard at {heard}", f.heard(now)));
                }
            }
            if let Some(a) = self.voices.keys().find(|a| a.channel == *c && !ch.lanes.contains_key(&a.layer.unwrap_or(0))) {
                return Err(format!("{a} is no lane, and sounds"));
            }
        }
        Ok(())
    }
}

/// None of a channel's outputs is there: its voices are gone, and come with what the hub says when one is back.
fn number(channel: &str) -> Option<u32> {
    crate::line::parse_addr(channel).map(|a| a.channel)
}

/// The state with the headphones (#215) among the channels, their player as a lane: what is told of them is followed as well.
fn whole(mut state: Value) -> Value {
    if let Some(mut h) = state.as_object_mut().and_then(|s| s.remove("pfl")) {
        let player = h["player"].take();
        put(&mut h, "player", None);
        h["layers"] = json!({"1": player});
        state["channels"]["PFL"] = h;
    }
    state
}

fn silent(outputs: &Value) -> bool {
    outputs.as_array().is_some_and(|o| !o.is_empty() && o.iter().all(|o| o["state"] == "lost" || o["state"] == "missing"))
}

/// What a restart keeps (RP-33): every lane's settings and songs, the mixer, the songs' points and levels. The songs of a
/// lane are sorted: the one that played is cued again, so their order is not the same. One only tried (`PREVIEW`), or played `ONCE`, is no song of it.
pub fn kept(hub: &Hub) -> Value {
    let mut is = hub.core.info(None, 0).expect("the state");
    for ch in is["channels"].as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
        for k in ["output", "outputs"] {
            put(ch, k, None);
        }
        for l in ch["layers"].as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
            let mut songs: Vec<String> = ["foreground", "suspended", "background"]
                .iter()
                .map(|k| &l[*k])
                .filter(|s| !s.is_null() && s["preview"] != true && s["once"] != true)
                .chain(["waiting", "played"].iter().flat_map(|k| l[*k].as_array().into_iter().flatten()))
                .map(|s| s["clip"].to_string())
                .collect();
            songs.sort();
            let mut p = plain(l);
            for k in ["foreground", "suspended", "background", "waiting", "played", "delay"] {
                put(&mut p, k, None);
            }
            p["songs"] = songs.into();
            *l = p;
        }
    }
    json!({"channels": is["channels"], "points": is["points"], "gains": is["gains"], "levels": is["levels"], "sponsors": is["sponsors"]})
}

/// The settings a lane's JSON leaves out when they are off.
const LOOK: [&str; 7] = ["color", "icon", "shuffle", "hold", "shape", "then", "with"];

fn keys(v: &Value) -> Vec<String> {
    let mut ks: Vec<String> = v.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    ks.sort();
    ks
}

fn put(of: &mut Value, key: &str, v: Option<Value>) {
    match (of.as_object_mut(), v) {
        (Some(o), Some(v)) => drop(o.insert(key.into(), v)),
        (Some(o), None) => drop(o.remove(key)),
        (None, Some(v)) => *of = json!({key: v}),
        (None, None) => {}
    }
}

/// A clip's name wherever it stands, as a value or as a key.
fn rename(v: &mut Value, from: &str, to: &str) {
    match v {
        Value::String(s) if s == from => *s = to.into(),
        Value::Array(a) => a.iter_mut().for_each(|x| rename(x, from, to)),
        Value::Object(o) => {
            if let Some(x) = o.remove(from) {
                o.insert(to.into(), x);
            }
            o.values_mut().for_each(|x| rename(x, from, to));
        }
        _ => {}
    }
}

/// A lane's JSON as far as the events tell it: not where the song is (checked apart), nor how long the lane is.
fn plain(l: &Value) -> Value {
    let only = |v: &Value, ks: &[&str]| -> Value {
        if v.is_null() { Value::Null } else { ks.iter().filter_map(|k| v.get(*k).map(|x| (k.to_string(), x.clone()))).collect::<Map<_, _>>().into() }
    };
    let mut p = only(l, &["name", "resume", "auto", "mix", "loop", "volume", "waiting", "played", "starts", "ends"]);
    for k in LOOK {
        if let Some(v) = l.get(k) {
            p[k] = v.clone();
        }
    }
    for k in ["foreground", "suspended"] {
        p[k] = only(&l[k], &["clip", "length", "paused", "alongside", "preview", "once"]);
    }
    let mut b = l["background"].clone();
    for k in ["seq", "rev", "layer", "length"] {
        put(&mut b, k, None);
    }
    p["background"] = b;
    p["delay"] = l.get("delay").is_some().into();
    p
}
