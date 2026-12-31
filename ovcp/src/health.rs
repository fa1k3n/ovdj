//! How the computer, the sound, the network and the game are, now and for a while back (`SUBSCRIBE HEALTH`, #737). In memory only:
//! the last hour by [`STEP`], and the game that is on by the minute. Nothing of it is written down or sent anywhere but to the devices
//! that ask. What the computer says comes from an edge ([`Vitals`]), once a step; the rest the hub has seen by itself.

use std::collections::VecDeque;

use ovdj_names::{Message, msg};
use serde_json::{Map, Value, json};

use crate::core::Core;
use crate::line::PFL;
use crate::words::Vitals;

/// Between two points of the last hour, ms.
pub const STEP: u64 = 10_000;
const HOUR: usize = 360;
/// Steps in a point of the game's.
const MINUTE: usize = 6;
/// 4 hours of them.
const GAME: usize = 240;
/// Live data older than this is late, s.
const LATE: f32 = 60.0;
/// The most marks kept.
const MARKS: usize = 200;

/// What is measured, in the order of a [`Point`].
const KEYS: [&str; 11] = ["temp", "fan", "cpu", "cpu_engine", "cpu_spotify", "cpu_sound", "memory", "dropouts", "press", "signal", "site"];
const DROPOUTS: usize = 7;
/// The worst of a minute is its highest; of all others it is the mean that is drawn.
const HIGHEST: [usize; 3] = [0, 8, 10];

type Point = [Option<f32>; KEYS.len()];

/// Something that was wrong for a while.
struct Mark {
    at: u64,
    /// None: it still is.
    end: Option<u64>,
    what: &'static str,
    name: Option<String>,
    /// The devices have it as it is now.
    told: bool,
}

impl Mark {
    fn json(&self) -> Value {
        let mut v = json!({"at": self.at, "for": self.end.map(|e| e - self.at), "what": self.what});
        if let Some(n) = &self.name {
            v["name"] = n.clone().into();
        }
        v
    }
}

/// How bad it is, the worst last.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Is {
    Ok,
    Warn,
    Bad,
}

/// What the hub sees besides, at a step.
pub struct Seen<'a> {
    pub core: &'a Core,
    /// A kit's network, as `NETWORK` has it; null elsewhere.
    pub network: &'a Value,
    /// The site that the game is followed on, while it is.
    pub site: Option<&'static str>,
    /// The devices, as `now` lists them.
    pub devices: Vec<Value>,
}

#[derive(Default)]
pub struct Health {
    hour: VecDeque<Point>,
    game: VecDeque<Point>,
    /// The steps of the game's minute that is not over.
    part: Vec<Point>,
    marks: VecDeque<Mark>,
    /// Since the last step.
    dropouts: u32,
    press: Option<f32>,
    /// When the site last answered, or was first asked.
    answered: Option<u64>,
    /// The time of the last step; None: there has been none.
    at: Option<u64>,
    now: Value,
    limits: Map<String, Value>,
}

impl Health {
    /// The sound had gaps.
    pub fn dropouts(&mut self, more: u32) {
        self.dropouts = self.dropouts.saturating_add(more);
    }

    /// From a command to the first samples of its song, ms.
    pub fn pressed(&mut self, ms: u64) {
        self.press = Some(self.press.unwrap_or(0.0).max(ms as f32));
    }

    pub fn answered(&mut self, now: u64) {
        self.answered = Some(now);
    }

    /// Another game: "this game" begins here.
    pub fn new_game(&mut self) {
        self.game.clear();
        self.part.clear();
        self.answered = None;
    }

    /// `what` is wrong from now on, or no longer.
    pub fn mark(&mut self, what: &'static str, name: Option<&str>, on: bool, now: u64) {
        let open = self.marks.iter_mut().find(|m| m.end.is_none() && m.what == what && m.name.as_deref() == name);
        match (open, on) {
            (Some(m), false) => (m.end, m.told) = (Some(now.max(m.at)), false),
            (None, true) => {
                if self.marks.len() == MARKS {
                    self.marks.pop_front();
                }
                self.marks.push_back(Mark { at: now, end: None, what, name: name.map(String::from), told: false });
            }
            _ => {}
        }
    }

    /// Whether there is anything to tell yet.
    pub fn begun(&self) -> bool {
        self.at.is_some()
    }

    /// A step: what the computer says now, with what the hub has seen since the last one.
    pub fn step(&mut self, v: &Vitals, seen: Seen, now: u64) {
        let site = seen.site.map(|_| (now - *self.answered.get_or_insert(now)) as f32 / 1000.0);
        let dropouts = std::mem::take(&mut self.dropouts) as f32;
        let point: Point =
            [v.temp, v.fan, v.cpu, v.cpu_engine, v.cpu_spotify, v.cpu_sound, v.memory, Some(dropouts), self.press.take(), v.signal, site];
        if self.hour.len() == HOUR {
            self.hour.pop_front();
        }
        self.hour.push_back(point);
        self.part.push(point);
        if self.part.len() == MINUTE {
            if self.game.len() == GAME {
                self.game.pop_front();
            }
            self.game.push_back(together(&self.part));
            self.part.clear();
        }
        if let Some(weak) = v.weak {
            self.mark("power", None, weak, now);
        }
        let slow = v.limits.is_some_and(|[_, slow]| v.temp.is_some_and(|t| t >= slow));
        self.mark("slow", None, slow, now);
        let oldest = now.saturating_sub(STEP * (MINUTE * GAME) as u64);
        self.marks.retain(|m| m.end.is_none_or(|e| e >= oldest));

        self.limits = Map::new();
        if let Some([hot, slow]) = v.limits.filter(|_| v.temp.is_some()) {
            self.limits.insert("temp".into(), json!([hot, slow]));
        }
        if seen.site.is_some() {
            self.limits.insert("site".into(), json!([LATE]));
        }
        self.at = Some(now);
        self.now = self.line_on_top(v, &seen, site);
        self.now["outputs"] = outputs(seen.core);
        self.now["devices"] = seen.devices.into();
        if let Some(mb) = v.memory_mb {
            self.now["memory_mb"] = mb.into();
        }
        if let Some((free, all)) = v.disk_mb {
            self.now["disk_mb"] = json!([free, all]);
        }
        if v.weak.is_some() {
            self.now["power"] = v.weak.map(|w| if w { "weak" } else { "ok" }).into();
        }
        if let Some(site) = seen.site {
            self.now["site"] = site.into();
        }
        if let Some(is) = seen.network["wifi"].as_str() {
            self.now["wifi"] = json!({"is": is, "name": seen.network[is]});
        }
    }

    /// `is` and `says`: everything that is wrong, the worst first, each with what to do about it.
    fn line_on_top(&self, v: &Vitals, seen: &Seen, site: Option<f32>) -> Value {
        let mut all: Vec<(Is, Message, Option<Message>)> = Vec::new();
        for (is, output) in lost(seen.core) {
            let says = if is == Is::Bad { msg!("health.no_sound", output = output) } else { msg!("health.output", output = output) };
            all.push((is, says, Some(msg!("health.output.do"))));
        }
        if let (Some(t), Some([hot, slow])) = (v.temp, v.limits) {
            let temp = t.round() as i64;
            if t >= slow {
                all.push((Is::Bad, msg!("health.slow", temp = temp), Some(msg!("health.slow.do"))));
            } else if t >= hot {
                all.push((Is::Warn, msg!("health.hot", temp = temp), Some(msg!("health.hot.do", limit = slow.round() as i64))));
            }
        }
        let minute = |m: &&Mark| m.what == "power" && m.end.is_none_or(|e| self.at.unwrap_or(0).saturating_sub(e) < 60_000);
        if self.marks.iter().any(|m| minute(&m)) {
            all.push((Is::Warn, msg!("health.power"), Some(msg!("health.power.do"))));
        }
        match self.hour.iter().rev().take(MINUTE).filter_map(|p| p[DROPOUTS]).sum::<f32>() as u64 {
            0 => {}
            1 => all.push((Is::Warn, msg!("health.dropout"), Some(msg!("health.dropouts.do")))),
            n => all.push((Is::Warn, msg!("health.dropouts", n = n), Some(msg!("health.dropouts.do")))),
        }
        if v.disk_silent {
            all.push((Is::Warn, msg!("health.disk.silent"), Some(msg!("health.disk.silent.do"))));
        }
        if v.silent {
            all.push((Is::Warn, msg!("health.silent"), Some(msg!("health.silent.do"))));
        }
        let full = |free: f32| if free < 2.0 { Some(Is::Bad) } else { (free < 10.0).then_some(Is::Warn) };
        if let Some(is) = v.memory.and_then(|m| full(100.0 - m)) {
            all.push((is, msg!("health.memory"), Some(msg!("health.memory.do"))));
        }
        if let Some((free, of)) = v.disk_mb.filter(|(_, of)| *of > 0) {
            if let Some(is) = full(free as f32 / of as f32 * 100.0) {
                all.push((is, msg!("health.disk", mb = free), Some(msg!("health.disk.do"))));
            }
        }
        if let Some(s) = site.filter(|s| *s > LATE) {
            all.push((Is::Warn, msg!("health.site", seconds = s.round() as i64), Some(msg!("health.site.do"))));
        }
        let is = all.iter().map(|(is, ..)| *is).max().unwrap_or(Is::Ok);
        if all.is_empty() {
            all.push((Is::Ok, msg!("health.ok"), None));
        }
        all.sort_by_key(|(is, ..)| std::cmp::Reverse(*is));
        let says = all.iter().map(|(_, says, act)| {
            let mut t = Map::new();
            says.put("text", &mut t);
            if let Some(a) = act {
                a.put("do", &mut t);
            }
            Value::Object(t)
        });
        let word = match is {
            Is::Ok => "ok",
            Is::Warn => "warn",
            Is::Bad => "bad",
        };
        json!({"is": word, "says": says.collect::<Vec<_>>()})
    }

    /// What a device gets first: all there is.
    pub fn whole(&self) -> Map<String, Value> {
        let mut game: Vec<Point> = self.game.iter().copied().collect();
        if !self.part.is_empty() {
            game.push(together(&self.part));
        }
        let mut v = Map::new();
        v.insert("at".into(), self.at.into());
        v.insert("now".into(), self.now.clone());
        v.insert("limits".into(), self.limits.clone().into());
        v.insert("hour".into(), lists(STEP, self.hour.iter()));
        v.insert("game".into(), lists(STEP * MINUTE as u64, game.iter()));
        v.insert("marks".into(), self.marks.iter().map(Mark::json).collect());
        v
    }

    /// What is new with the last step.
    pub fn news(&mut self) -> Map<String, Value> {
        let marks: Vec<Value> = self.marks.iter_mut().filter_map(|m| (!std::mem::replace(&mut m.told, true)).then(|| m.json())).collect();
        let last = self.hour.back().copied().unwrap_or_default();
        let point: Map<String, Value> = KEYS.iter().zip(last).filter(|(_, x)| x.is_some()).map(|(k, x)| (k.to_string(), number(x))).collect();
        let mut v = Map::new();
        v.insert("at".into(), self.at.into());
        v.insert("now".into(), self.now.clone());
        v.insert("limits".into(), self.limits.clone().into());
        v.insert("point".into(), point.into());
        v.insert("marks".into(), marks.into());
        v
    }
}

/// To a tenth.
fn number(x: Option<f32>) -> Value {
    x.map(|x| (x as f64 * 10.0).round() / 10.0).into()
}

/// A list for each key that was ever known.
fn lists<'a>(every: u64, points: impl Iterator<Item = &'a Point> + Clone) -> Value {
    let mut v = json!({"every": every});
    for (i, k) in KEYS.iter().enumerate() {
        if points.clone().any(|p| p[i].is_some()) {
            v[k] = points.clone().map(|p| number(p[i])).collect();
        }
    }
    v
}

/// Some steps as one point.
fn together(steps: &[Point]) -> Point {
    std::array::from_fn(|i| {
        let known: Vec<f32> = steps.iter().filter_map(|p| p[i]).collect();
        let sum: f32 = known.iter().sum();
        match known.len() {
            0 => None,
            _ if i == DROPOUTS => Some(sum),
            _ if HIGHEST.contains(&i) => known.iter().copied().reduce(f32::max),
            n => Some(sum / n as f32),
        }
    })
}

/// The outputs, as `CHECK` has them: the arena's first, then the headphones'.
fn outputs(core: &Core) -> Value {
    let all = core.arena().chain(core.channels.get_key_value(&PFL)).flat_map(|(c, ch)| {
        let channel = if *c == PFL { Value::from("PFL") } else { (*c).into() };
        ch.outputs.iter().filter(|o| !o.network).map(move |o| json!({"channel": channel, "name": o.name, "state": o.state}))
    });
    all.collect()
}

/// The outputs that do not answer: bad when a channel of the arena has no other. Each once, though more than one channel plays on it (#744).
fn lost(core: &Core) -> Vec<(Is, String)> {
    let mut out: Vec<(Is, String)> = Vec::new();
    // the tests and a rehearsal have no device to find
    if !core.audio_timing {
        return out;
    }
    for (c, ch) in core.arena().chain(core.channels.get_key_value(&PFL)) {
        let own = || ch.outputs.iter().filter(|o| !o.network);
        let silent = *c != PFL && !own().any(|o| matches!(o.state.as_str(), "ok" | "off"));
        for o in own().filter(|o| matches!(o.state.as_str(), "lost" | "missing")) {
            let is = if silent { Is::Bad } else { Is::Warn };
            match out.iter_mut().find(|(_, name)| *name == o.name) {
                Some(had) => had.0 = had.0.max(is),
                None => out.push((is, o.name.clone())),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(core: &Core) -> Seen<'_> {
        Seen { core, network: &Value::Null, site: None, devices: Vec::new() }
    }
    fn pi(temp: f32) -> Vitals {
        Vitals { temp: Some(temp), limits: Some([70.0, 80.0]), weak: Some(false), cpu: Some(12.0), ..Vitals::default() }
    }
    fn says(h: &Health) -> Vec<String> {
        h.now["says"].as_array().unwrap().iter().map(|s| s["text"].as_str().unwrap().to_string()).collect()
    }

    /// Requirements: RP-229.
    #[test]
    fn the_hour_the_game_and_the_minutes_of_it() {
        let (core, mut h) = (Core::new(), Health::default());
        for i in 0..400u64 {
            if i == 399 {
                h.dropouts(2);
            }
            h.step(&pi(50.0 + (i % 6) as f32), seen(&core), i * STEP);
        }
        let v = h.whole();
        assert_eq!(v["hour"]["temp"].as_array().unwrap().len(), HOUR);
        assert!(v["hour"].get("fan").is_none(), "what is not known is not there");
        let game = v["game"]["temp"].as_array().unwrap();
        // 66 whole minutes and a part of one
        assert_eq!((game.len(), &game[0]), (67, &json!(55.0)), "the highest of the minute");
        assert_eq!(v["game"]["dropouts"].as_array().unwrap().last(), Some(&json!(2.0)), "all of the minute");
        assert_eq!(v["at"], 399 * STEP);
        h.new_game();
        h.step(&pi(50.0), seen(&core), 400 * STEP);
        let v = h.whole();
        assert_eq!((v["game"]["temp"].as_array().unwrap().len(), v["hour"]["temp"].as_array().unwrap().len()), (1, HOUR));
        assert_eq!(h.news()["point"], json!({"temp": 50.0, "cpu": 12.0, "dropouts": 0.0}));
    }

    /// Requirements: RP-229.
    #[test]
    fn the_line_on_top_has_the_worst_first_and_what_to_do() {
        let (core, mut h) = (Core::new(), Health::default());
        h.step(&pi(55.0), seen(&core), 0);
        assert_eq!((h.now["is"].as_str(), says(&h)), (Some("ok"), vec!["Everything is fine".to_string()]));
        h.dropouts(2);
        h.step(&pi(72.4), seen(&core), STEP);
        assert_eq!(h.now["is"], "warn");
        assert_eq!(says(&h), ["Hot: 72 °C", "2 dropouts in the last minute"]);
        assert_eq!(h.now["says"][0]["do_id"], "health.hot.do");
        h.step(&pi(81.0), seen(&core), 2 * STEP);
        assert_eq!((h.now["is"].as_str(), h.now["says"][0]["text_id"].as_str()), (Some("bad"), Some("health.slow")));
        // a minute later the dropouts are over
        for i in 3..9 {
            h.step(&pi(55.0), seen(&core), i * STEP);
        }
        assert_eq!(h.now["is"], "ok");
        // another computer's own limits are unknown: its heat is drawn, and not judged
        h.step(&Vitals { limits: None, ..pi(95.0) }, seen(&core), 9 * STEP);
        assert_eq!((h.now["is"].as_str(), h.limits.len()), (Some("ok"), 0));
        // nearly nothing left of the card and the memory
        h.step(&Vitals { memory: Some(91.0), disk_mb: Some((100, 29_000)), ..pi(55.0) }, seen(&core), 10 * STEP);
        assert_eq!(h.now["is"], "bad");
        assert_eq!(says(&h)[0], "Almost no space left on the disk: 100 MB");
    }

    /// Requirements: RP-229.
    #[test]
    fn a_computer_that_does_not_answer_is_not_fine() {
        let (core, mut h) = (Core::new(), Health::default());
        h.step(&Vitals { disk_silent: true, ..pi(55.0) }, seen(&core), 0);
        assert_eq!((h.now["is"].as_str(), says(&h)), (Some("warn"), vec!["The disk does not answer".to_string()]));
        h.step(&Vitals { silent: true, ..Vitals::default() }, seen(&core), STEP);
        assert_eq!((h.now["is"].as_str(), says(&h)), (Some("warn"), vec!["The computer does not say how it is".to_string()]));
        h.step(&pi(55.0), seen(&core), 2 * STEP);
        assert_eq!(h.now["is"], "ok");
    }

    /// Requirements: RP-229.
    #[test]
    fn what_was_wrong_for_a_while_is_marked() {
        let (core, mut h) = (Core::new(), Health::default());
        h.step(&Vitals { weak: Some(true), ..pi(55.0) }, seen(&core), 0);
        assert_eq!(h.news()["marks"], json!([{"at": 0, "for": null, "what": "power"}]));
        h.mark("output", Some("Play! 3"), true, 4_000);
        h.mark("output", Some("Play! 3"), true, 5_000);
        h.mark("output", Some("Play! 3"), false, 44_000);
        h.step(&pi(55.0), seen(&core), 50_000);
        assert_eq!(h.now["is"], "warn", "the power was too weak in the last minute");
        let both = json!([{"at": 0, "for": 50_000, "what": "power"}, {"at": 4_000, "for": 40_000, "what": "output", "name": "Play! 3"}]);
        assert_eq!((h.news()["marks"].clone(), h.whole()["marks"].clone()), (both.clone(), both));
        assert_eq!(h.news()["marks"], json!([]), "told once");
        h.step(&pi(55.0), seen(&core), 120_000);
        assert_eq!(h.now["is"], "ok");
        h.step(&pi(55.0), seen(&core), 5 * 3_600_000);
        assert_eq!(h.whole()["marks"], json!([]), "long ago");
    }

    /// Requirements: RP-229.
    #[test]
    fn live_data_that_does_not_come_is_late() {
        let (core, mut h) = (Core::new(), Health::default());
        let follows = |core| Seen { site: Some("profixio"), ..seen(core) };
        h.step(&pi(55.0), follows(&core), 0);
        h.answered(5_000);
        h.step(&pi(55.0), follows(&core), 16_000);
        assert_eq!((h.news()["point"]["site"].clone(), h.now["is"].as_str()), (json!(11.0), Some("ok")));
        h.step(&pi(55.0), follows(&core), 70_000);
        assert_eq!((h.now["is"].as_str(), says(&h)), (Some("warn"), vec!["The live data is 65 s old".to_string()]));
        assert_eq!(h.limits["site"], json!([60.0]));
        // nothing is followed any more
        h.step(&pi(55.0), seen(&core), 80_000);
        assert_eq!((h.now["is"].as_str(), h.limits.get("site")), (Some("ok"), None));
    }
}
