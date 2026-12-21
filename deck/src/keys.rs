//! rinkdj-deck's keys (SD-03, SD-04, SD-13 to SD-15): what each of the 32 keys shows and sends, worked out from the
//! RCP state alone. The lane pads follow the web screen's rules (clients/rcp-web/app.js: padCommand,
//! presetCommand, stopCommands, stopNowCommands, announceCommands, newGameCommand).
//!
//! ```text
//!  0  1  2  3  4  5  6  7    lane pads (every lane but the presets), by channel, the highest layer first
//!  8  9 10 11 12 13 14 15    Stop music, Pause/Resume, Announce | now playing: lane, title, time left | · | Stop now
//! 16 17 18 19 20 21 22 23    Home +1, Home −1, score, Away +1, Away −1, clock, period, New game (hold)
//! 24 25 26 27 28 29 30 31    more lane pads, then the presets (the sound-effect pads, lanes set PAD ON)
//! ```

use std::time::Instant;

use crate::face::{COLS, KEYS, KeyFace, mmss};
use crate::rcp::{Lane, LaneState, State, quote, title};

pub const STOP_MUSIC: usize = 8;
pub const PAUSE: usize = 9;
pub const ANNOUNCE: usize = 10;
pub const NOW_LANE: usize = 11;
pub const NOW_TITLE: usize = 12;
pub const NOW_LEFT: usize = 13;
pub const STOP_NOW: usize = 15;
pub const HOME_UP: usize = 16;
pub const HOME_DOWN: usize = 17;
pub const SCORE: usize = 18;
pub const AWAY_UP: usize = 19;
pub const AWAY_DOWN: usize = 20;
pub const CLOCK: usize = 21;
pub const PERIOD: usize = 22;
pub const NEW_GAME: usize = 23;
/// The first key of the bottom row: more lane pads, then the presets.
pub const MORE: usize = 24;

/// What pressing a key sends: RCP lines, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// At once, on press.
    Now(Vec<String>),
    /// Only after the key has been held for two seconds (the score and New game).
    Hold(Vec<String>),
}

/// What the keys are worked out from.
pub struct View<'a> {
    pub state: &'a State,
    /// Connected to the RCP server and subscribed.
    pub connected: bool,
    /// Announce lowers the music to this many per cent.
    pub announce: u8,
    pub now: Instant,
}

/// The lane on each key, by address.
pub fn pads(st: &State) -> Vec<Option<String>> {
    let mut k = vec![None; KEYS];
    let all = st.sorted();
    let mut keys = (0..COLS).chain(MORE..KEYS).peekable();
    for l in all.iter().filter(|l| !l.is_preset()) {
        match keys.next() {
            Some(key) => k[key] = Some(l.addr()),
            None => return k,
        }
    }
    // The presets go on the bottom row, after the lane pads that did not fit the top row.
    let mut presets: Vec<&&Lane> = all.iter().filter(|l| l.is_preset()).collect();
    presets.sort_by_key(|l| (l.ch, l.layer));
    let first = keys.peek().copied().unwrap_or(KEYS).max(MORE);
    for (key, l) in (first..KEYS).zip(presets) {
        k[key] = Some(l.addr());
    }
    k
}

fn alongside(l: &Lane) -> &'static str {
    if l.pad { " ALONGSIDE" } else { "" }
}

/// What a tap on a lane pad sends: a playing pad stops (fading as Stop music does); any other starts or resumes.
pub fn pad_command(l: &Lane) -> Option<String> {
    if l.is_preset() {
        return preset_command(l);
    }
    match l.state() {
        LaneState::Playing => Some(format!("STOP {} MIX 800", l.addr())),
        LaneState::Empty => None,
        _ => Some(format!("PLAY {}{}", l.addr(), alongside(l))),
    }
}

/// A preset: stop it while it plays, else play its one sound by name, so the cue stays.
pub fn preset_command(l: &Lane) -> Option<String> {
    if l.foreground.as_ref().is_some_and(|f| !f.paused) {
        return Some(format!("STOP {} MIX 800", l.addr()));
    }
    l.preset_clip().map(|c| format!("PLAY {} {} ALONGSIDE", l.addr(), quote(c)))
}

/// The lanes that sound or are covered, the lowest layer first on each channel: Stop music and Stop now stop them
/// one by one in this order, so a covered lane is gone before the lane above it stops.
pub fn stoppable(st: &State) -> Vec<String> {
    let mut v: Vec<&Lane> = st.lanes.iter().filter(|l| l.foreground.is_some() || l.suspended.is_some()).collect();
    v.sort_by_key(|l| (l.ch, l.layer));
    v.iter().map(|l| l.addr()).collect()
}

pub fn stop_commands(st: &State, mix: u32) -> Vec<String> {
    stoppable(st).into_iter().map(|a| format!("STOP {a} MIX {mix}")).collect()
}

/// Announce: duck every channel to `pct` %, or bring every channel back.
pub fn announce_commands(st: &State, pct: u8) -> Vec<String> {
    if st.ducked() {
        st.duck.keys().map(|c| format!("MIXER {c} DUCK 1.0 800")).collect()
    } else {
        st.duck.keys().map(|c| format!("MIXER {c} DUCK {:.2} 300", pct.min(100) as f64 / 100.0)).collect()
    }
}

/// New game: the session loaded, fresh; else a new one (lanes kept, emptied).
pub fn new_game_command(st: &State) -> String {
    match &st.session {
        Some(name) => format!("SESSION LOAD {} FRESH", quote(name)),
        None => "SESSION NEW".into(),
    }
}

/// The lane that sounds on top: the first playing one, else the first paused one.
pub fn top(st: &State) -> Option<&Lane> {
    let all = st.sorted();
    all.iter().find(|l| l.foreground.as_ref().is_some_and(|f| !f.paused)).or(all.iter().find(|l| l.foreground.is_some())).copied()
}

/// What pressing `key` does now, or None for a key that only shows something.
pub fn action(v: &View, key: usize) -> Option<Action> {
    if !v.connected {
        return None;
    }
    let st = v.state;
    let now = |c: Vec<String>| (!c.is_empty()).then_some(Action::Now(c));
    if let Some(addr) = pads(st)[key].as_ref() {
        return pad_command(st.lane(addr)?).map(|c| Action::Now(vec![c]));
    }
    let g = &st.game;
    let score = |side: &str, n: i64| (!g.ovr && n >= 0).then(|| Action::Hold(vec![format!("MATCH SET {side} {n}")]));
    match key {
        STOP_MUSIC => now(stop_commands(st, 800)),
        STOP_NOW => now(stop_commands(st, 0)),
        PAUSE => top(st).map(|l| {
            let paused = l.foreground.as_ref().is_some_and(|f| f.paused);
            Action::Now(vec![format!("{} {}", if paused { "RESUME" } else { "PAUSE" }, l.addr())])
        }),
        ANNOUNCE => now(announce_commands(st, v.announce)),
        HOME_UP => score("HOME", g.home + 1),
        HOME_DOWN => score("HOME", g.home - 1),
        AWAY_UP => score("AWAY", g.away + 1),
        AWAY_DOWN => score("AWAY", g.away - 1),
        PERIOD => (!g.ovr && g.period < 4).then(|| Action::Now(vec![format!("MATCH SET PERIOD {}", g.period + 1)])),
        NEW_GAME => Some(Action::Hold(vec![new_game_command(st)])),
        _ => None,
    }
}

/// A lane pad's pictogram and colour, by the lane's name (slotIcon of the web screen, in the deck's icon set).
pub fn lane_look(name: &str) -> (&'static str, &'static str) {
    let n = name.to_lowercase();
    let has = |ws: &[&str]| ws.iter().any(|w| n.contains(w));
    if has(&["away"]) {
        ("goal", "away")
    } else if has(&["goal", "mål"]) {
        ("goal", "home")
    } else if has(&["pause", "break", "paus"]) {
        ("pause", "pause")
    } else if has(&["penalt", "utvisning"]) {
        ("whistle", "pen")
    } else if has(&["power"]) {
        ("pp", "warn")
    } else if has(&["crowd", "sfx", "publik"]) {
        ("puck", "warm")
    } else if has(&["interm", "warm", "period"]) {
        ("zamboni", "ok")
    } else {
        ("play", "acc")
    }
}

/// A preset's pictogram and colour, by its name (presetIcon of the web screen).
pub fn preset_look(name: &str) -> (&'static str, &'static str) {
    let n = name.to_lowercase();
    let has = |ws: &[&str]| ws.iter().any(|w| n.contains(w));
    if has(&["air"]) {
        ("play", "warn")
    } else if has(&["horn"]) {
        ("play", "home")
    } else if has(&["drum", "clap", "trum"]) {
        ("play", "acc")
    } else if has(&["cheer", "chant", "crowd", "fans"]) {
        ("puck", "warm")
    } else if has(&["whistle", "vissl", "buzz", "bell", "klock"]) {
        ("whistle", "pen")
    } else if has(&["siren"]) {
        ("auto", "ok")
    } else {
        ("play", "pause")
    }
}

/// A lane key's pictogram and colour: the lane's own (`ICON`, `COLOR`) when it has them, else picked by its name
/// as before (SD-17).
pub fn look(l: &Lane) -> (String, String) {
    let (icon, color) = if l.is_preset() { preset_look(&l.name) } else { lane_look(&l.name) };
    (l.icon.clone().unwrap_or_else(|| icon.into()), l.color.clone().unwrap_or_else(|| color.into()))
}

fn face(label: &str, icon: &str, color: &str) -> KeyFace {
    KeyFace { label: label.into(), icon: icon.into(), color: color.into(), press: true, ..KeyFace::default() }
}

fn secs(d: std::time::Duration) -> f64 {
    d.as_millis() as f64 / 1000.0
}

fn pad_face(v: &View, l: &Lane) -> KeyFace {
    let st = v.state;
    let left = || st.left(&l.addr(), v.now).map(|d| mmss(secs(d)));
    let (icon, color) = look(l);
    if l.is_preset() {
        let mut f = face(if l.name.is_empty() { "Sound" } else { &l.name }, &icon, &color);
        let on = l.foreground.as_ref().is_some_and(|f| !f.paused);
        f.lit = on;
        f.sub = match (on, l.preset_clip()) {
            (true, _) => left().map(|t| format!("{t} left")).unwrap_or_else(|| "Playing".into()),
            (false, Some(_)) => l.cue.as_ref().filter(|c| c.1 > 0).map(|c| mmss(c.1 as f64 / 1000.0)).unwrap_or_default(),
            (false, None) => "No sound set".into(),
        };
        f.gray = !on && l.preset_clip().is_none();
        return f;
    }
    let mut f = face(if l.name.is_empty() { "Pad" } else { &l.name }, &icon, &color);
    f.sub = match l.state() {
        LaneState::Playing => left().map(|t| format!("{t} left")).unwrap_or_else(|| "Playing".into()),
        LaneState::Paused => "Paused".into(),
        LaneState::Covered => "Covered".into(),
        LaneState::Cued => format!("Cued · {}", title(l.clip().unwrap_or(""))),
        LaneState::Empty => "Nothing cued".into(),
    };
    f.lit = l.state() == LaneState::Playing;
    f.gray = l.state() == LaneState::Empty;
    f
}

/// The game clock within its period, as the web screen shows it.
fn period_clock(total: &str, period: u32) -> Option<String> {
    let (m, s) = total.split_once(':')?;
    let c = m.trim().parse::<u64>().ok()? * 60 + s.trim().parse::<u64>().ok()?;
    let start = if period >= 4 { 3600 } else { period.saturating_sub(1) as u64 * 1200 };
    Some(mmss((if c >= start { c - start } else { c }) as f64))
}

/// The 32 keys, row by row, left to right.
pub fn faces(v: &View) -> Vec<KeyFace> {
    let st = v.state;
    let mut k = vec![KeyFace::default(); KEYS];
    for (key, addr) in pads(st).iter().enumerate() {
        if let Some(l) = addr.as_ref().and_then(|a| st.lane(a)) {
            k[key] = pad_face(v, l);
        }
    }

    let idle = stoppable(st).is_empty();
    k[STOP_MUSIC] = KeyFace { sub: "Fade out".into(), gray: idle, ..face("Stop music", "fade", "warn") };
    k[STOP_NOW] = KeyFace { sub: "No fade".into(), gray: idle, ..face("Stop now", "", "danger") };
    let top = top(st);
    let paused = top.and_then(|l| l.foreground.as_ref()).is_some_and(|f| f.paused);
    k[PAUSE] = if paused { KeyFace { lit: true, ..face("Resume", "play", "ok") } } else { face("Pause", "pause", "acc") };
    k[PAUSE].gray = top.is_none();
    k[ANNOUNCE] = if st.ducked() {
        let level = st.duck.values().copied().fold(1.0, f64::min);
        KeyFace { lit: true, sub: format!("Music at {}%", (level * 100.0).round()), ..face("Announcing", "", "blue") }
    } else {
        KeyFace { sub: format!("Music to {}%", v.announce), ..face("Announce", "", "blue") }
    };

    // Now playing, over three keys.
    match top.and_then(|l| l.foreground.as_ref().map(|f| (l, f))) {
        Some((l, f)) => {
            let (icon, color) = look(l);
            let info = |label: &str| KeyFace { label: label.into(), color: color.clone(), ..KeyFace::default() };
            k[NOW_LANE] = KeyFace { icon: icon.clone(), sub: if f.paused { "Paused".into() } else { "Now playing".into() }, ..info(&l.name) };
            k[NOW_TITLE] = KeyFace { sub: "Title".into(), ..info(&title(&f.clip)) };
            let left = st.left(&l.addr(), v.now).map(|d| mmss(secs(d))).unwrap_or_else(|| "–:––".into());
            k[NOW_LEFT] = KeyFace { big: left, sub: "Left".into(), ..info("") };
        }
        None => {
            let info = |label: &str| KeyFace { label: label.into(), color: "mute".into(), gray: true, ..KeyFace::default() };
            k[NOW_LANE] = KeyFace { icon: "play".into(), sub: "Nothing plays".into(), ..info("Now") };
            k[NOW_LEFT] = KeyFace { big: "–:––".into(), sub: "Left".into(), ..info("") };
        }
    }

    // Score, clock, period, New game.
    let g = &st.game;
    let home = if g.home_code.is_empty() { "Home" } else { &g.home_code };
    let away = if g.away_code.is_empty() { "Away" } else { &g.away_code };
    let team = |short: &str, big: &str, color: &str, gray: bool| KeyFace {
        big: big.into(),
        sub: if g.ovr { "From OVR".into() } else { "Hold 2 s".into() },
        hold: !g.ovr && !gray,
        press: !g.ovr && !gray,
        gray: g.ovr || gray,
        ..face(short, "", color)
    };
    k[HOME_UP] = team(home, "+1", "home", false);
    k[HOME_DOWN] = team(home, "−1", "home", g.home <= 0);
    k[AWAY_UP] = team(away, "+1", "away", false);
    k[AWAY_DOWN] = team(away, "−1", "away", g.away <= 0);
    k[SCORE] = KeyFace { label: format!("{home} · {away}"), big: format!("{}–{}", g.home, g.away), color: "led".into(), ..KeyFace::default() };
    k[CLOCK] = KeyFace {
        label: "Clock".into(),
        big: g.clock.as_deref().and_then(|c| period_clock(c, g.period)).unwrap_or_else(|| "–:––".into()),
        sub: if g.ovr { "From OVR".into() } else { String::new() },
        color: "blue".into(),
        ..KeyFace::default()
    };
    let per = match g.period {
        0 => "–".to_string(),
        p if p >= 4 => "OT".into(),
        p => format!("P{p}"),
    };
    let next = !g.ovr && g.period < 4;
    k[PERIOD] = KeyFace { big: per, sub: if next { "Next ›".into() } else { String::new() }, press: next, ..face("Period", "", "blue") };
    k[PERIOD].press = next;
    k[NEW_GAME] = KeyFace { sub: "Hold 2 s".into(), hold: true, ..face("New game", "whistle", "danger") };

    if !v.connected {
        // Nothing acts without the server: every key gray, and the now-playing key says why.
        for f in k.iter_mut() {
            f.press = false;
            f.hold = false;
            f.lit = false;
            if !f.is_blank() {
                f.gray = true;
            }
        }
        k[NOW_LANE] = KeyFace { label: "RinkDJ".into(), sub: "Not connected".into(), color: "warn".into(), ..KeyFace::default() };
    }
    k
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::time::Duration;

    fn lane(name: &str) -> Value {
        json!({"name": name, "resume": false, "auto": false, "mix": 0, "volume": 1.0, "foreground": null, "suspended": null,
               "background": null, "waiting": [], "played": [], "starts": {}})
    }

    /// The lanes of `setup standard` (no PAD, COLOR or ICON), as SUBSCRIBE gives them, with a cue on Home goal and
    /// two sound-effect pads (PAD ON), one with its horn.
    pub fn state_json() -> Value {
        let mut home = lane("Home goal");
        home["background"] = json!({"clip": "goals/rock-the-rink", "seek": 0, "length": 95000, "hot": true});
        let mut horn = lane("Air horn");
        horn["played"] = json!([{"clip": "sfx/air-horn"}]);
        horn["pad"] = json!(true);
        let mut siren = lane("Siren");
        siren["pad"] = json!(true);
        json!({"channels": {
            "1": {"mastervolume": 1.0, "duck": 1.0, "layers": {
                "10": lane("Intermission"), "20": lane("Break music"), "30": lane("Power play"),
                "40": lane("Penalty"), "50": lane("Away goal"), "60": home}},
            "2": {"mastervolume": 1.0, "duck": 1.0, "layers": {"10": lane("Crowd SFX"), "20": horn, "30": siren}}},
            "match": {"ovr": false, "connected": false, "score": {"home": 2, "away": 1}, "period": 2, "clock": "27:00",
                      "home": {"name": "Testby HC", "code": "TBY"}, "away": null},
            "session": {"name": "Final 3", "modified": false}})
    }

    pub fn state(t: Instant) -> State {
        let mut s = State::default();
        s.apply(&state_json(), true, t);
        s
    }

    fn view(s: &State, t: Instant) -> View<'_> {
        View { state: s, connected: true, announce: 20, now: t }
    }

    fn now(c: &[&str]) -> Option<Action> {
        Some(Action::Now(c.iter().map(|s| s.to_string()).collect()))
    }

    /// SD-03, SD-13, SD-18: the lanes go on the pads by role: slots in the top row (channel by channel, the highest
    /// layer first), the sound-effect pads (PAD ON) in the bottom row.
    #[test]
    fn lanes_go_on_the_pads_by_role() {
        let t = Instant::now();
        let s = state(t);
        let p = pads(&s);
        let at = |k: usize| p[k].as_deref();
        assert_eq!(
            (0..8).map(at).collect::<Vec<_>>(),
            [Some("1-60"), Some("1-50"), Some("1-40"), Some("1-30"), Some("1-20"), Some("1-10"), Some("2-10"), None]
        );
        assert_eq!((at(MORE), at(MORE + 1), at(MORE + 2)), (Some("2-20"), Some("2-30"), None));
        let k = faces(&view(&s, t));
        assert_eq!(k[0].label, "Home goal");
        assert_eq!(k[0].sub, "Cued · Rock The Rink");
        assert_eq!((k[0].icon.as_str(), k[0].color.as_str()), ("goal", "home"));
        assert!(k[1].gray && k[1].sub == "Nothing cued", "an empty lane is gray");
        assert_eq!((k[6].label.as_str(), k[6].icon.as_str()), ("Crowd SFX", "puck"));
        assert_eq!(k[MORE].label, "Air horn");
        assert!(!k[MORE].gray, "a preset with a sound");
        assert!(k[MORE + 1].gray && k[MORE + 1].sub == "No sound set");
        assert!(k[7].is_blank() && k[MORE + 2].is_blank());
    }

    /// SD-13, SD-18: a tap on a pad plays its lane; on a playing one it stops it with a fade; a sound-effect pad
    /// (PAD ON) plays its one sound by name, ALONGSIDE.
    #[test]
    fn pads_send_what_the_web_screen_sends() {
        let t = Instant::now();
        let mut s = state(t);
        let v = view(&s, t);
        assert_eq!(action(&v, 0), now(&["PLAY 1-60"]));
        assert_eq!(action(&v, 1), None, "nothing cued");
        assert_eq!(action(&v, MORE), now(&["PLAY 2-20 sfx/air-horn ALONGSIDE"]));
        assert_eq!(action(&v, MORE + 1), None);

        let mut j = state_json();
        j["channels"]["1"]["layers"]["60"]["foreground"] = json!({"clip": "goals/rock-the-rink", "position": 5000, "length": 95000, "paused": false});
        j["channels"]["1"]["layers"]["20"]["suspended"] = json!({"clip": "pause/organ", "position": 1000, "length": 60000, "paused": false});
        j["channels"]["2"]["layers"]["10"]["background"] = json!({"clip": "sfx/make-some-noise", "seek": 0, "length": 4000});
        j["channels"]["2"]["layers"]["20"]["foreground"] = json!({"clip": "sfx/air-horn", "position": 0, "length": 3000, "paused": false});
        s.apply(&j, true, t);
        let v = view(&s, t);
        assert_eq!(action(&v, 0), now(&["STOP 1-60 MIX 800"]));
        assert_eq!(action(&v, 4), now(&["PLAY 1-20"]), "a covered lane plays again");
        assert_eq!(action(&v, 6), now(&["PLAY 2-10"]), "a lane without PAD is a slot, whatever its channel");
        assert_eq!(action(&v, MORE), now(&["STOP 2-20 MIX 800"]));
    }

    /// SD-13: Stop music and Stop now stop lane by lane, the lowest layer first on each channel; Announce ducks
    /// every channel and brings them back; Pause and Resume say what they want.
    #[test]
    fn stop_announce_and_pause() {
        let t = Instant::now();
        let mut s = state(t);
        let v = view(&s, t);
        assert_eq!(action(&v, STOP_MUSIC), None, "nothing sounds");
        assert_eq!(action(&v, PAUSE), None);
        assert_eq!(action(&v, ANNOUNCE), now(&["MIXER 1 DUCK 0.20 300", "MIXER 2 DUCK 0.20 300"]));
        let k = faces(&v);
        assert!(k[STOP_MUSIC].gray && k[STOP_NOW].gray && k[PAUSE].gray);
        assert_eq!(k[ANNOUNCE].sub, "Music to 20%");

        let mut j = state_json();
        j["channels"]["1"]["layers"]["60"]["foreground"] = json!({"clip": "goals/rock-the-rink", "position": 5000, "length": 95000, "paused": false});
        j["channels"]["1"]["layers"]["20"]["suspended"] = json!({"clip": "pause/organ", "position": 1000, "length": 60000, "paused": false});
        j["channels"]["2"]["layers"]["10"]["foreground"] = json!({"clip": "sfx/noise", "position": 0, "length": 4000, "paused": false});
        s.apply(&j, true, t);
        assert!(!s.event("MIXER", &json!({"channel": 1, "property": "DUCK", "level": 0.2, "duration": 300}), t));
        let v = view(&s, t);
        assert_eq!(action(&v, STOP_MUSIC), now(&["STOP 1-20 MIX 800", "STOP 1-60 MIX 800", "STOP 2-10 MIX 800"]));
        assert_eq!(action(&v, STOP_NOW), now(&["STOP 1-20 MIX 0", "STOP 1-60 MIX 0", "STOP 2-10 MIX 0"]));
        assert_eq!(action(&v, PAUSE), now(&["PAUSE 1-60"]));
        assert_eq!(action(&v, ANNOUNCE), now(&["MIXER 1 DUCK 1.0 800", "MIXER 2 DUCK 1.0 800"]));
        let k = faces(&v);
        assert!(k[ANNOUNCE].lit);
        assert_eq!((k[ANNOUNCE].label.as_str(), k[ANNOUNCE].sub.as_str()), ("Announcing", "Music at 20%"));

        j["channels"]["1"]["layers"]["60"]["foreground"]["paused"] = json!(true);
        j["channels"]["2"]["layers"]["10"]["foreground"] = Value::Null;
        s.apply(&j, false, t);
        let v = view(&s, t);
        assert_eq!(action(&v, PAUSE), now(&["RESUME 1-60"]));
        assert_eq!(faces(&v)[PAUSE].label, "Resume");
        assert!(s.ducked(), "INFO's level mid-fade does not undo the DUCK event");
    }

    /// SD-14: a pad shows its lane's state from RCP: cued, playing with the time left (and lit), covered, paused.
    #[test]
    fn pad_faces_follow_the_lanes() {
        let t = Instant::now();
        let mut s = state(t);
        let mut j = state_json();
        j["channels"]["1"]["layers"]["60"]["foreground"] = json!({"clip": "goals/rock-the-rink", "position": 5000, "length": 95000, "paused": false});
        j["channels"]["1"]["layers"]["20"]["suspended"] = json!({"clip": "pause/organ", "position": 1000, "length": 60000, "paused": false});
        s.apply(&j, true, t);
        let k = faces(&view(&s, t));
        assert!(k[0].lit);
        assert_eq!(k[0].sub, "1:30 left");
        assert_eq!(k[4].sub, "Covered");
        assert!(!k[4].lit);
        assert_eq!((k[NOW_LANE].label.as_str(), k[NOW_TITLE].label.as_str(), k[NOW_LEFT].big.as_str()), ("Home goal", "Rock The Rink", "1:30"));
        // The time runs on between TIME events, and a TIME event sets it.
        assert_eq!(faces(&view(&s, t + Duration::from_secs(10)))[0].sub, "1:20 left");
        assert!(!s.event("TIME", &json!({"layer": "1-60", "position": 60000}), t));
        assert_eq!(faces(&view(&s, t))[NOW_LEFT].big, "0:35");
        // Lane events ask for the state again.
        assert!(s.event("PLAY", &json!({"layer": "1-50"}), t));
        assert!(s.event("END", &json!({"layer": "1-60"}), t));
        assert!(!s.event("MATCH", &json!({"id": "x"}), t));
    }

    /// SD-17: a lane key takes the lane's own colour and icon (a built-in name or path data) when the server has
    /// them, and picks them by the lane's name as before when it has not, or has one the deck cannot use.
    #[test]
    fn lane_keys_take_the_lanes_colour_and_icon() {
        let t = Instant::now();
        let mut j = state_json();
        let l1 = &mut j["channels"]["1"]["layers"];
        l1["60"]["color"] = json!("#F0A050");
        l1["60"]["icon"] = json!("puck");
        l1["50"]["icon"] = json!("M4 4h16v16H4z");
        l1["40"]["color"] = json!("red");
        l1["40"]["icon"] = json!("<script>alert(1)</script>");
        l1["30"]["icon"] = json!("rocket");
        j["channels"]["2"]["layers"]["20"]["color"] = json!("#f0c94a");
        j["channels"]["2"]["layers"]["20"]["icon"] = json!("horn");
        let mut s = State::default();
        s.apply(&j, true, t);
        let k = faces(&view(&s, t));
        assert_eq!((k[0].icon.as_str(), k[0].color.as_str()), ("puck", "#f0a050"), "Home goal: its own");
        assert_eq!((k[1].icon.as_str(), k[1].color.as_str()), ("M4 4h16v16H4z", "away"), "Away goal: its own path, the colour picked");
        assert_eq!((k[2].icon.as_str(), k[2].color.as_str()), ("whistle", "pen"), "Penalty: neither is usable, so picked");
        assert_eq!(k[3].icon, "pp", "Power play: an icon name the deck does not know is picked");
        assert_eq!((k[MORE].icon.as_str(), k[MORE].color.as_str()), ("horn", "#f0c94a"), "a sound-effect pad too");
        assert_eq!((k[5].icon.as_str(), k[5].color.as_str()), ("zamboni", "ok"), "no look: today's");

        // Playing, the now-playing key has the lane's look too.
        j["channels"]["1"]["layers"]["60"]["foreground"] = json!({"clip": "goals/rock-the-rink", "position": 0, "length": 95000, "paused": false});
        s.apply(&j, false, t);
        let k = faces(&view(&s, t));
        assert_eq!((k[NOW_LANE].icon.as_str(), k[NOW_LANE].color.as_str()), ("puck", "#f0a050"));
        assert_eq!(k[NOW_LEFT].color, "#f0a050");
    }

    /// SD-17, SD-18: a LANE event asks for the state again, and the keys follow what INFO then has: a new colour
    /// and icon, a look taken off (NONE), a lane that became a sound-effect pad.
    #[test]
    fn keys_follow_lane_changes() {
        let t = Instant::now();
        let mut s = state(t);
        assert!(s.event("LANE", &json!({"layer": "1-60", "name": "Home goal", "color": "#aa3311", "icon": "trophy"}), t), "LANE reads INFO again");
        let mut j = state_json();
        j["channels"]["1"]["layers"]["60"]["color"] = json!("#aa3311");
        j["channels"]["1"]["layers"]["60"]["icon"] = json!("trophy");
        j["channels"]["2"]["layers"]["10"]["pad"] = json!(true);
        j["channels"]["2"]["layers"]["10"]["background"] = json!({"clip": "sfx/make-some-noise", "seek": 0, "length": 4000});
        s.apply(&j, false, t);
        let v = view(&s, t);
        let k = faces(&v);
        assert_eq!((k[0].icon.as_str(), k[0].color.as_str()), ("trophy", "#aa3311"));
        assert!(k[6].is_blank(), "Crowd SFX left the top row");
        assert_eq!((pads(&s)[MORE].as_deref(), k[MORE].label.as_str()), (Some("2-10"), "Crowd SFX"), "first of the sound-effect pads");
        assert_eq!(action(&v, MORE), now(&["PLAY 2-10 sfx/make-some-noise ALONGSIDE"]));
        assert_eq!(k[MORE].sub, "0:04", "a sound-effect pad shows its sound's length");

        // COLOR NONE and ICON NONE: the keys left out of INFO; the deck picks again.
        let j = state_json();
        s.apply(&j, false, t);
        let k = faces(&view(&s, t));
        assert_eq!((k[0].icon.as_str(), k[0].color.as_str()), ("goal", "home"));
        assert_eq!(k[6].label, "Crowd SFX");
    }

    /// SD-15: the score keys and New game need the hold; while OVR is connected the score is OVR's.
    #[test]
    fn score_and_new_game_need_a_hold() {
        let t = Instant::now();
        let mut s = state(t);
        let v = view(&s, t);
        let hold = |c: &str| Some(Action::Hold(vec![c.to_string()]));
        assert_eq!(action(&v, HOME_UP), hold("MATCH SET HOME 3"));
        assert_eq!(action(&v, HOME_DOWN), hold("MATCH SET HOME 1"));
        assert_eq!(action(&v, AWAY_UP), hold("MATCH SET AWAY 2"));
        assert_eq!(action(&v, AWAY_DOWN), hold("MATCH SET AWAY 0"));
        assert_eq!(action(&v, NEW_GAME), hold("SESSION LOAD \"Final 3\" FRESH"));
        assert_eq!(action(&v, PERIOD), now(&["MATCH SET PERIOD 3"]));
        assert_eq!(action(&v, SCORE), None);
        assert_eq!(action(&v, CLOCK), None);
        let k = faces(&v);
        assert_eq!((k[SCORE].label.as_str(), k[SCORE].big.as_str()), ("TBY · Away", "2–1"));
        assert_eq!((k[CLOCK].big.as_str(), k[PERIOD].big.as_str()), ("7:00", "P2"));
        assert!(k[HOME_UP].hold && k[NEW_GAME].hold);

        assert!(!s.event("MATCHINFO", &json!({"score": {"home": 0, "away": 1}, "period": "OT", "clock": "61:30"}), t));
        assert!(!s.event("SESSION", &json!({"name": null, "modified": true}), t));
        let v = view(&s, t);
        assert_eq!(action(&v, HOME_DOWN), None, "not below 0");
        assert!(faces(&v)[HOME_DOWN].gray);
        assert_eq!(action(&v, PERIOD), None, "overtime is the last");
        assert_eq!(action(&v, NEW_GAME), hold("SESSION NEW"));
        assert_eq!(faces(&v)[CLOCK].big, "1:30");

        assert!(!s.event("OVR", &json!({"connected": true}), t));
        let v = view(&s, t);
        assert_eq!(action(&v, HOME_UP), None, "MATCH SET is refused while OVR is connected");
        assert_eq!(faces(&v)[HOME_UP].sub, "From OVR");
    }

    /// SD-02, SD-10: every key that presses maps to an action and only those; without the server nothing acts.
    #[test]
    fn press_flags_match_the_actions() {
        let t = Instant::now();
        let mut s = state(t);
        let mut j = state_json();
        j["channels"]["1"]["layers"]["60"]["foreground"] = json!({"clip": "goals/rock-the-rink", "position": 5000, "length": 95000, "paused": false});
        for apply in [false, true] {
            if apply {
                s.apply(&j, true, t);
            }
            let v = view(&s, t);
            let k = faces(&v);
            for key in 0..KEYS {
                let a = action(&v, key);
                assert_eq!(a.is_some(), k[key].press && !k[key].gray, "key {key}: {:?} {:?}", k[key], a);
                assert_eq!(matches!(a, Some(Action::Hold(_))), k[key].hold, "key {key}: hold flag");
            }
        }
        let off = View { state: &s, connected: false, announce: 20, now: t };
        let k = faces(&off);
        assert!((0..KEYS).all(|key| action(&off, key).is_none() && !k[key].press));
        assert_eq!(k[NOW_LANE].sub, "Not connected");
    }

    /// With RINKDJ_DECK_PNG=DIR, writes every key in every skin to DIR, to look at.
    #[cfg(feature = "device")]
    #[test]
    fn write_pngs_when_asked() {
        let Some(dir) = std::env::var_os("RINKDJ_DECK_PNG") else { return };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let t = Instant::now();
        let mut s = state(t);
        let mut j = state_json();
        j["channels"]["1"]["layers"]["60"]["foreground"] = json!({"clip": "goals/rock-the-rink", "position": 5000, "length": 95000, "paused": false});
        j["channels"]["1"]["layers"]["20"]["suspended"] = json!({"clip": "pause/organ", "position": 1000, "length": 60000, "paused": false});
        // The look of the standard game type (clients/rcp-web/gametypes/standard.json), and a path icon.
        for (l, c, i) in
            [("10", "#4ad07a", "loop"), ("20", "#a99cf0", "pause"), ("30", "#f0c94a", "bolt"), ("40", "#e58bb7", "whistle"), ("50", "#5fe0d4", "net")]
        {
            j["channels"]["1"]["layers"][l]["color"] = json!(c);
            j["channels"]["1"]["layers"][l]["icon"] = json!(i);
        }
        j["channels"]["2"]["layers"]["10"]["icon"] = json!("crowd");
        j["channels"]["2"]["layers"]["20"]["icon"] = json!("horn");
        j["channels"]["2"]["layers"]["30"]["icon"] = json!("M12 3l8 16H4z");
        j["channels"]["2"]["layers"]["30"]["color"] = json!("#2a3a80");
        s.apply(&j, true, t);
        for name in crate::SKINS {
            for (i, f) in faces(&view(&s, t)).iter().enumerate() {
                std::fs::write(dir.join(format!("{name}-{i:02}.png")), crate::render::png(f, name)).unwrap();
            }
        }
    }
}
