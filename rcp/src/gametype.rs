//! Game types (#49): the lanes of a game and what is prepared in them, as a plain JSON file a club can keep, copy
//! and share. The venue (the channels) is the server's `default.toml`; a game type is loaded by a screen.
//!
//! ```json
//! {"format": "rinkdj-game-type", "version": 1, "name": "Standard", "description": "…",
//!  "lanes": [{"lane": "1-20", "name": "Break music", "color": "#7a6fa8", "icon": "pause", "resume": true,
//!             "auto": true, "mix": 2000, "loop": true, "shuffle": false, "pad": false,
//!             "clips": ["pause/organ-loop", {"clip": "pause/breathe", "seek": 12000}]}]}
//! ```
//!
//! - `GAMETYPE LOAD {json}` puts the file's lanes in place of every lane, all or nothing: a bad file is refused
//!   whole (naming the lane and the field), a channel the venue lacks loads nothing (naming the channel), and
//!   nothing loads while a song plays, is paused or covered. A clip the media folder lacks goes in its lane
//!   anyway, shown missing, and the reply lists it.
//! - `GAMETYPE CHECK {json}` says what loading would do (lanes added, replaced and removed, clips missing, lanes
//!   playing) and changes nothing.
//! - `GAMETYPE GET ["name"]` gives the lanes as they are as a game type, to save.
//!
//! The file is untrusted: colours are `#rrggbb`, icons a built-in name or SVG path data (letters of path commands,
//! digits, `.,+-` and spaces), never markup or script.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::core::{AUTO_MIX, Audio, Core, Cue, Lane, is_spotify};
use crate::line::{Addr, parse_addr};
use crate::state::{SavedCue, SavedLane, Show};

/// What the file says it is.
pub const FORMAT: &str = "rinkdj-game-type";
/// The format's version this server reads and writes.
pub const VERSION: u64 = 1;
/// The most a file may be, and hold.
pub const MAX_BYTES: usize = 1 << 20;
const MAX_LANES: usize = 200;
const MAX_CLIPS: usize = 1000;
const MAX_MIX: u64 = 60_000;

/// The built-in icons every screen draws (the web screen's pictograms).
pub const ICONS: &[&str] = &[
    "music", "crowd", "mic", "puck", "net", "pause", "whistle", "bolt", "burst", "horn", "drum", "bell", "loop", "trophy", "swap", "flag", "star",
    "clock",
];

/// A colour: `#rrggbb`, kept in lower case.
pub fn color(s: &str) -> Option<String> {
    let h = s.trim().strip_prefix('#')?;
    (h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit())).then(|| format!("#{}", h.to_ascii_lowercase()))
}

/// An icon: a built-in name, or SVG path data for a 24×24 box (`M4 4h16v16H4z`). Path data can hold nothing but
/// path commands, numbers and spaces, so it can never be markup or script.
pub fn icon(s: &str) -> Option<String> {
    let t = s.trim();
    if ICONS.contains(&t) {
        return Some(t.to_string());
    }
    let path = (2..=2000).contains(&t.len()) && t.starts_with(['M', 'm']) && t.chars().all(|c| "MmLlHhVvCcSsQqTtAaZz0123456789.,+-eE ".contains(c));
    path.then(|| t.to_string())
}

#[derive(Clone, Debug, PartialEq)]
pub struct GameType {
    pub name: String,
    pub description: Option<String>,
    pub lanes: Vec<GtLane>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GtLane {
    pub addr: Addr,
    pub name: String,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub resume: bool,
    pub auto: bool,
    pub mix: u64,
    pub looping: bool,
    pub shuffle: bool,
    /// STOP pauses its song.
    pub hold: bool,
    pub pad: bool,
    /// The prepared playlist in order (the first is the cue), each with its start point in ms and its end point
    /// (#77), if any.
    /// Each with its end point on the lane.
    pub clips: Vec<(SavedCue, Option<u64>)>,
}

/// Untrusted text in a message: one line, at most 40 characters, quoted.
fn shown(s: &str) -> String {
    let mut t: String = s.chars().take(40).map(|c| if c.is_control() { ' ' } else { c }).collect();
    if s.chars().count() > 40 {
        t.push('…');
    }
    serde_json::to_string(&t).unwrap_or_default()
}

fn shown_value(v: &Value) -> String {
    match v {
        Value::String(s) => shown(s),
        v => shown(&v.to_string()),
    }
}

/// A name: 1 to 60 characters, not only spaces.
fn name_ok(s: &str) -> Option<String> {
    let n = s.trim();
    (!n.is_empty() && n.chars().count() <= 60).then(|| n.to_string())
}

/// Read a game type file. The error names what is wrong: the lane (its address, else its place in the file and
/// its name) and the field.
pub fn parse(text: &str) -> Result<GameType, String> {
    if text.len() > MAX_BYTES {
        return Err("the file is too big (over 1 MB)".into());
    }
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not a game type file: {e}"))?;
    let o = v.as_object().ok_or("not a game type file: not a JSON object")?;
    if o.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(format!("not a game type file: \"format\" must be \"{FORMAT}\""));
    }
    for k in o.keys() {
        if !["format", "version", "name", "description", "lanes"].contains(&k.as_str()) {
            return Err(format!("unknown field {}", shown(k)));
        }
    }
    match o.get("version").and_then(Value::as_u64) {
        Some(VERSION) => {}
        Some(n) if n > VERSION => return Err(format!("made by a newer OV DJ (version {n}); this server reads version {VERSION}")),
        _ => return Err(format!("\"version\" must be {VERSION}")),
    }
    let name = o.get("name").and_then(Value::as_str).and_then(name_ok).ok_or("\"name\" must be 1 to 60 characters")?;
    let description = match o.get("description") {
        None | Some(Value::Null) => None,
        Some(Value::String(d)) if d.chars().count() <= 500 => Some(d.trim().to_string()).filter(|d| !d.is_empty()),
        Some(_) => return Err("\"description\" must be text of at most 500 characters".into()),
    };
    let lanes = o.get("lanes").and_then(Value::as_array).ok_or("\"lanes\" must be a list")?;
    if lanes.len() > MAX_LANES {
        return Err(format!("\"lanes\" has more than {MAX_LANES} lanes"));
    }
    let mut out: Vec<GtLane> = Vec::new();
    for (i, l) in lanes.iter().enumerate() {
        out.push(lane(i, l, &out)?);
    }
    Ok(GameType { name, description, lanes: out })
}

fn lane(i: usize, l: &Value, before: &[GtLane]) -> Result<GtLane, String> {
    let nth = format!("lane {} in the file", i + 1);
    let o = l.as_object().ok_or(format!("{nth}: not an object"))?;
    let raw = o.get("lane").and_then(Value::as_str).unwrap_or("");
    let addr = parse_addr(raw).filter(|a| a.layer.is_some_and(|l| l > 0) && a.channel > 0);
    let Some(addr) = addr else {
        return Err(format!("{nth}: \"lane\" must be an address like 1-20, not {}", shown_value(o.get("lane").unwrap_or(&Value::Null))));
    };
    let name = o.get("name").and_then(Value::as_str).and_then(name_ok);
    let who = match &name {
        Some(n) => format!("lane {addr} ({})", shown(n)),
        None => format!("lane {addr}"),
    };
    let Some(name) = name else { return Err(format!("{who}: \"name\" must be 1 to 60 characters")) };
    if before.iter().any(|b| b.addr == addr) {
        return Err(format!("{who}: \"lane\" {addr} is in the file twice"));
    }
    for k in o.keys() {
        if !["lane", "name", "color", "icon", "resume", "auto", "mix", "loop", "shuffle", "hold", "pad", "clips"].contains(&k.as_str()) {
            return Err(format!("{who}: unknown field {}", shown(k)));
        }
    }
    let flag = |k: &str| -> Result<bool, String> {
        match o.get(k) {
            None | Some(Value::Null) => Ok(false),
            Some(Value::Bool(b)) => Ok(*b),
            Some(_) => Err(format!("{who}: \"{k}\" must be true or false")),
        }
    };
    let (resume, auto, looping, shuffle, pad) = (flag("resume")?, flag("auto")?, flag("loop")?, flag("shuffle")?, flag("pad")?);
    let hold = flag("hold")?;
    let mix = match o.get("mix") {
        None | Some(Value::Null) => {
            if auto {
                AUTO_MIX
            } else {
                0
            }
        }
        Some(m) => m.as_u64().filter(|m| *m <= MAX_MIX).ok_or(format!("{who}: \"mix\" must be a number of ms from 0 to {MAX_MIX}"))?,
    };
    let color = match o.get("color") {
        None | Some(Value::Null) => None,
        Some(c) => Some(c.as_str().and_then(color).ok_or(format!("{who}: \"color\" must be a colour like #4a7bd0, not {}", shown_value(c)))?),
    };
    let icon = match o.get("icon") {
        None | Some(Value::Null) => None,
        Some(c) => Some(c.as_str().and_then(icon).ok_or(format!(
            "{who}: \"icon\" must be a built-in icon ({}) or SVG path data, not {}",
            ICONS.join(", "),
            shown_value(c)
        ))?),
    };
    let clips = match o.get("clips") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) if a.len() <= MAX_CLIPS => a.iter().enumerate().map(|(n, c)| clip(&who, n, c)).collect::<Result<_, _>>()?,
        Some(_) => return Err(format!("{who}: \"clips\" must be a list of at most {MAX_CLIPS} songs")),
    };
    Ok(GtLane { addr, name, color, icon, resume, auto, mix, looping, shuffle, hold, pad, clips })
}

fn clip(who: &str, n: usize, c: &Value) -> Result<(SavedCue, Option<u64>), String> {
    let bad =
        || format!("{who}: song {} in \"clips\" must be a name like \"goals/rock-the-rink\" or {{\"clip\": name, \"seek\": ms, \"end\": ms}}", n + 1);
    let ok = |s: &str| !s.trim().is_empty() && s.chars().count() <= 500 && !s.chars().any(char::is_control);
    match c {
        Value::String(s) if ok(s) => {
            Ok((SavedCue { clip: s.clone(), seek: 0, mix: None, length: None, auto: false, delay: None, fade: None, place: None }, None))
        }
        Value::Object(o) => {
            if o.keys().any(|k| !["clip", "seek", "end", "length", "auto", "mix", "delay", "fade"].contains(&k.as_str())) {
                return Err(bad());
            }
            let s = o.get("clip").and_then(Value::as_str).filter(|s| ok(s)).ok_or_else(bad)?;
            let seek = match o.get("seek") {
                None | Some(Value::Null) => 0,
                Some(v) => v.as_u64().ok_or_else(bad)?,
            };
            // The end point comes after the start point.
            let end = match o.get("end") {
                None | Some(Value::Null) => None,
                Some(v) => Some(v.as_u64().filter(|e| *e > seek).ok_or_else(bad)?),
            };
            // An entry's own part, and how it follows the one before (#98).
            let ms = |k: &str| match o.get(k) {
                None | Some(Value::Null) => Ok(None),
                Some(v) => v.as_u64().map(Some).ok_or_else(bad),
            };
            let auto = match o.get("auto") {
                None | Some(Value::Null) => false,
                Some(v) => v.as_bool().ok_or_else(bad)?,
            };
            let (length, mix, delay, fade) = (ms("length")?, ms("mix")?, ms("delay")?, ms("fade")?);
            if length == Some(0) || length.is_some() && end.is_some() || delay.is_some() && (!auto || mix.is_some()) {
                return Err(bad());
            }
            Ok((SavedCue { clip: s.to_string(), seek, mix, length, auto, delay, fade, place: None }, end))
        }
        _ => Err(bad()),
    }
}

/// The file's JSON: what [`parse`] reads back.
pub fn to_json(gt: &GameType) -> Value {
    let lanes: Vec<Value> = gt
        .lanes
        .iter()
        .map(|l| {
            let mut v = Map::new();
            v.insert("lane".into(), l.addr.to_string().into());
            v.insert("name".into(), l.name.clone().into());
            if let Some(c) = &l.color {
                v.insert("color".into(), c.clone().into());
            }
            if let Some(i) = &l.icon {
                v.insert("icon".into(), i.clone().into());
            }
            v.insert("resume".into(), l.resume.into());
            v.insert("auto".into(), l.auto.into());
            v.insert("mix".into(), l.mix.into());
            v.insert("loop".into(), l.looping.into());
            if l.shuffle {
                v.insert("shuffle".into(), true.into());
            }
            if l.hold {
                v.insert("hold".into(), true.into());
            }
            v.insert("pad".into(), l.pad.into());
            let clips: Vec<Value> = l
                .clips
                .iter()
                .map(|(c, end)| {
                    let mut v = json!({"clip": c.clip});
                    if c.seek > 0 {
                        v["seek"] = c.seek.into();
                    }
                    for (k, ms) in [("end", *end), ("length", c.length), ("mix", c.mix), ("delay", c.delay), ("fade", c.fade)] {
                        if let Some(ms) = ms {
                            v[k] = ms.into();
                        }
                    }
                    if c.auto {
                        v["auto"] = true.into();
                    }
                    if v.as_object().is_some_and(|o| o.len() == 1) { c.clip.clone().into() } else { v }
                })
                .collect();
            v.insert("clips".into(), clips.into());
            Value::Object(v)
        })
        .collect();
    let mut v = Map::new();
    v.insert("format".into(), FORMAT.into());
    v.insert("version".into(), VERSION.into());
    v.insert("name".into(), gt.name.clone().into());
    if let Some(d) = &gt.description {
        v.insert("description".into(), d.clone().into());
    }
    v.insert("lanes".into(), lanes.into());
    Value::Object(v)
}

/// A lane's whole playlist in the order it plays from the start: what it played (oldest first), the song playing (not a
/// preview), the cue and what waits. Each song once, with its start and end point on the lane; where songs follow each
/// other by themselves or have parts of their own (#98), every entry as it is.
fn playlist(l: &Lane) -> Vec<(SavedCue, Option<u64>)> {
    let mut all: Vec<Cue> = l
        .played
        .iter()
        .rev()
        .cloned()
        .chain(l.fg.iter().filter(|f| !f.preview).map(|f| f.played()))
        .chain(l.bg.iter().chain(&l.waiting).cloned())
        .collect();
    // In the order of the plan, when the lane plays in another one.
    all.sort_by_key(|c| c.place);
    for c in &mut all {
        c.place = None;
    }
    let mixes = all.iter().any(|c| c.piece != Default::default());
    let mut out: Vec<(SavedCue, Option<u64>)> = Vec::new();
    for c in &all {
        if c.piece.length.is_some() {
            out.push((crate::state::cue(c), None));
        } else if mixes || !out.iter().any(|(x, _)| x.clip == c.clip) {
            let seek = l.starts.get(&c.clip).copied().unwrap_or(0);
            let c = SavedCue { seek, mix: c.mix.filter(|_| c.piece.auto), ..crate::state::cue(c) };
            let end = l.ends.get(&c.clip).copied();
            out.push((c, end));
        }
    }
    out
}

/// The lanes as they are, as a game type named `name`.
pub fn from_core(core: &Core, name: &str) -> GameType {
    let lanes = core
        .channels
        .iter()
        .flat_map(|(c, ch)| {
            ch.lanes.iter().map(move |(n, l)| GtLane {
                addr: Addr { channel: *c, layer: Some(*n) },
                name: l.name.clone(),
                color: l.color.clone(),
                icon: l.icon.clone(),
                resume: l.resume,
                auto: l.auto,
                mix: l.mix,
                looping: l.looping,
                shuffle: l.shuffle,
                hold: l.hold,
                pad: l.pad,
                clips: playlist(l),
            })
        })
        .collect();
    GameType { name: name_ok(name).unwrap_or_else(|| "My game type".into()), description: None, lanes }
}

/// Why a game type cannot load here: the reply's code and its reason.
#[derive(Clone, Debug, PartialEq)]
pub struct Refused {
    pub code: u16,
    pub why: String,
}

/// The channels the file has lanes on that the venue lacks: nothing loads.
fn channels_lacking(core: &Core, gt: &GameType) -> Result<(), Refused> {
    let mut lacking: Vec<u32> = gt.lanes.iter().map(|l| l.addr.channel).filter(|c| !core.channels.contains_key(c)).collect();
    lacking.dedup();
    match lacking.as_slice() {
        [] => Ok(()),
        [c] => Err(Refused { code: 401, why: format!("channel {c} is not in this server's setup (default.toml)") }),
        cs => Err(Refused {
            code: 401,
            why: format!("channels {} are not in this server's setup (default.toml)", cs.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")),
        }),
    }
}

/// The lanes with a song playing, paused or covered; one held by a STOP does not count.
fn playing(core: &Core) -> Vec<String> {
    core.channels
        .iter()
        .flat_map(|(c, ch)| {
            ch.lanes
                .iter()
                .filter(|(n, l)| l.fg.is_some() && !core.held(Addr { channel: *c, layer: Some(**n) }))
                .map(move |(n, _)| format!("{c}-{n}"))
        })
        .collect()
}

/// Whether a clip can be played here: in the media folder, or a Spotify track while Spotify is on.
fn found(core: &Core, clip: &str, spotify_on: bool) -> bool {
    core.media.contains_key(clip) || (is_spotify(clip) && spotify_on)
}

fn missing_json(core: &Core, gt: &GameType, spotify_on: bool) -> Vec<Value> {
    gt.lanes
        .iter()
        .flat_map(|l| {
            l.clips.iter().filter(|(c, _)| !found(core, &c.clip, spotify_on)).map(|(c, _)| json!({"lane": l.addr.to_string(), "clip": c.clip}))
        })
        .collect()
}

/// What loading would do, changing nothing: `GAMETYPE CHECK`.
pub fn check(core: &Core, gt: &GameType, spotify_on: bool) -> Result<Value, Refused> {
    channels_lacking(core, gt)?;
    let now: BTreeMap<Addr, &Lane> =
        core.channels.iter().flat_map(|(c, ch)| ch.lanes.iter().map(move |(n, l)| (Addr { channel: *c, layer: Some(*n) }, l))).collect();
    let lane = |a: &Addr, name: &str| json!({"lane": a.to_string(), "name": name});
    let added: Vec<Value> = gt.lanes.iter().filter(|l| !now.contains_key(&l.addr)).map(|l| lane(&l.addr, &l.name)).collect();
    let replaced: Vec<Value> =
        gt.lanes.iter().filter_map(|l| now.get(&l.addr).map(|was| json!({"lane": l.addr.to_string(), "name": l.name, "was": was.name}))).collect();
    let removed: Vec<Value> = now.iter().filter(|(a, _)| !gt.lanes.iter().any(|l| l.addr == **a)).map(|(a, l)| lane(a, &l.name)).collect();
    Ok(json!({
        "name": gt.name,
        "description": gt.description,
        "added": added,
        "replaced": replaced,
        "removed": removed,
        "missing": missing_json(core, gt, spotify_on),
        "playing": playing(core),
    }))
}

/// What a load did.
#[derive(Debug, Default, PartialEq)]
pub struct Loaded {
    /// For the sound edge: every lane's volume.
    pub audio: Vec<Audio>,
    /// `[{"lane", "clip"}]`: songs the media folder lacks, in their lanes as missing.
    pub missing: Vec<Value>,
    /// Spotify tracks whose length the server does not know yet.
    pub learn: Vec<String>,
}

/// Put the game type's lanes in place of every lane: `GAMETYPE LOAD`. All or nothing: refused, nothing changed,
/// when a channel is lacking or a song plays, is paused or covered.
pub fn load(core: &mut Core, gt: &GameType, spotify_on: bool) -> Result<Loaded, Refused> {
    channels_lacking(core, gt)?;
    let busy = playing(core);
    if !busy.is_empty() {
        return Err(Refused { code: 403, why: format!("stop the music first: {} is playing, paused or covered", busy.join(", ")) });
    }
    let mut held = crate::core::Fx::default();
    core.end_held(&mut held);
    let missing = missing_json(core, gt, spotify_on);
    let mut learn = Vec::new();
    let mut show = Show::default();
    // Every channel of the venue: one the file has no lanes on is left with none.
    for c in core.channels.keys() {
        show.lanes.insert(*c, BTreeMap::new());
    }
    for l in &gt.lanes {
        let mut cues = Vec::new();
        let mut starts = BTreeMap::new();
        let mut ends = BTreeMap::new();
        for (entry, end) in &l.clips {
            let (clip, seek) = (&entry.clip, &entry.seek);
            // A start point past the song's end (another file of that name here) starts at 0; an end point past
            // it plays to the end.
            let length = core.media.get(clip).map(|i| i.length);
            let seek = match length {
                Some(n) if *seek >= n => 0,
                _ => *seek,
            };
            if seek > 0 && entry.length.is_none() {
                starts.insert(clip.clone(), seek);
            }
            if let Some(e) = end.filter(|e| length.is_none_or(|n| *e < n) && *e > seek) {
                ends.insert(clip.clone(), e);
            }
            if is_spotify(clip) && spotify_on && !core.media.contains_key(clip) && !learn.contains(clip) {
                learn.push(clip.clone());
            }
            cues.push(SavedCue { seek, ..entry.clone() });
        }
        let mut cues = cues.into_iter();
        let saved = SavedLane {
            name: l.name.clone(),
            resume: l.resume,
            volume: 1.0,
            auto: Some(l.auto),
            mix: Some(l.mix),
            looping: Some(l.looping),
            shuffle: l.shuffle.then_some(true),
            hold: l.hold.then_some(true),
            cued: cues.next(),
            waiting: cues.collect(),
            played: Vec::new(),
            starts,
            ends,
            color: l.color.clone(),
            icon: l.icon.clone(),
            pad: l.pad,
        };
        show.lanes.entry(l.addr.channel).or_default().insert(l.addr.layer.expect("a lane"), saved);
    }
    let mut audio = held.audio;
    audio.extend(crate::state::apply_show(core, &show));
    // Shown missing in their lanes, as a file that went away is; found again when it turns up.
    for m in &missing {
        if let Some(c) = m["clip"].as_str() {
            core.missing.insert(c.to_string());
        }
    }
    Ok(Loaded { audio, missing, learn })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::ClipInfo;
    use crate::hub::{Hub, Out};

    fn clip(len: u64) -> ClipInfo {
        ClipInfo { length: len, title: None, artist: None, art: None, ..Default::default() }
    }

    fn hub() -> Hub {
        let mut core = Core::with_channels([1, 2]);
        for c in ["goals/a", "goals/b", "pause/a", "pause/b", "sfx/horn"] {
            core.media.insert(c.into(), clip(100_000));
        }
        Hub::new(core)
    }

    fn lines(out: &Out) -> Vec<&str> {
        out.lines.iter().map(|(_, l)| l.as_str()).collect()
    }

    const SMALL: &str = r##"{"format":"rinkdj-game-type","version":1,"name":"Small","lanes":[
        {"lane":"1-20","name":"Break music","color":"#7A6FA8","icon":"pause","resume":true,"auto":true,"loop":true,"clips":["pause/a",{"clip":"pause/b","seek":5000,"end":60000}]},
        {"lane":"1-60","name":"Home goal","icon":"M4 4h16v16H4z","clips":["goals/a","goals/gone"]},
        {"lane":"2-20","name":"Horn","pad":true,"clips":["sfx/horn"]}]}"##;

    fn one_line(s: &str) -> String {
        s.lines().map(str::trim).collect()
    }

    /// Requirements: RP-62, RP-64, RP-66.
    #[test]
    fn a_game_type_replaces_every_lane_and_a_missing_clip_loads_shown_missing() {
        let mut h = hub();
        let id = h.connect();
        h.line(id, "LANE ADD 1-35 \"Big save\"", 0);
        let out = h.line(id, &format!("GAMETYPE LOAD {}", one_line(SMALL)), 0);
        let l = lines(&out);
        assert_eq!(l[0], "201 GAMETYPE OK");
        let reply: Value = serde_json::from_str(l[1]).unwrap();
        assert_eq!(reply["missing"], json!([{"lane": "1-60", "clip": "goals/gone"}]));
        assert_eq!(reply["lanes"], 3);
        let ch1 = &h.core.channels[&1].lanes;
        assert_eq!(ch1.keys().copied().collect::<Vec<_>>(), [20, 60], "1-35 is gone");
        let b = &ch1[&20];
        assert_eq!(
            (b.resume, b.auto, b.mix, b.looping, b.color.as_deref(), b.icon.as_deref()),
            (true, true, 2000, true, Some("#7a6fa8"), Some("pause"))
        );
        assert_eq!(b.bg.as_ref().unwrap().clip, "pause/a");
        assert_eq!(b.waiting[0].clip, "pause/b");
        assert_eq!(b.starts["pause/b"], 5000);
        assert_eq!(b.ends["pause/b"], 60000);
        assert!(h.core.channels[&2].lanes[&20].pad);
        let info = h.core.info(None, 0).unwrap();
        assert_eq!(info["channels"]["1"]["layers"]["60"]["waiting"][0]["missing"], true, "shown missing in its lane");
        assert_eq!(info["channels"]["2"]["layers"]["20"]["pad"], true);
        assert_eq!(info["channels"]["1"]["layers"]["20"]["color"], "#7a6fa8");
    }

    /// Requirements: RP-62.
    #[test]
    fn a_game_type_is_refused_while_a_song_plays_and_nothing_changes() {
        let mut h = hub();
        let id = h.connect();
        h.line(id, "LANE ADD 1-60 \"Home goal\"", 0);
        h.line(id, "PLAY 1-60 goals/a", 0);
        let out = h.line(id, &format!("GAMETYPE LOAD {}", one_line(SMALL)), 100);
        assert_eq!(lines(&out), ["403 GAMETYPE ERROR stop the music first: 1-60 is playing, paused or covered"]);
        assert_eq!(h.core.channels[&1].lanes.len(), 1);
        assert!(h.core.channels[&2].lanes.is_empty());
        // Checking is allowed, and says what plays.
        let out = h.line(id, &format!("GAMETYPE CHECK {}", one_line(SMALL)), 100);
        let plan: Value = serde_json::from_str(lines(&out)[1]).unwrap();
        assert_eq!(plan["playing"], json!(["1-60"]));
        assert_eq!(plan["replaced"], json!([{"lane": "1-60", "name": "Home goal", "was": "Home goal"}]));
    }

    /// Requirements: RP-63.
    #[test]
    fn a_channel_the_venue_lacks_loads_nothing_and_is_named() {
        let mut h = hub();
        let id = h.connect();
        h.line(id, "LANE ADD 1-35 \"Big save\"", 0);
        let file = one_line(SMALL).replace("\"2-20\"", "\"3-20\"");
        let out = h.line(id, &format!("GAMETYPE LOAD {file}"), 0);
        assert_eq!(lines(&out), ["401 GAMETYPE ERROR channel 3 is not in this server's setup (default.toml)"]);
        assert_eq!(h.core.channels[&1].lanes.keys().copied().collect::<Vec<_>>(), [35], "nothing loaded");
    }

    /// Requirements: RP-65.
    #[test]
    fn a_bad_file_is_refused_whole_naming_the_lane_and_the_field() {
        let bad = |from: &str, to: &str| parse(&SMALL.replace(from, to)).unwrap_err();
        assert_eq!(bad("#7A6FA8", "red"), "lane 1-20 (\"Break music\"): \"color\" must be a colour like #4a7bd0, not \"red\"");
        assert_eq!(bad("\"auto\":true", "\"auto\":\"yes\""), "lane 1-20 (\"Break music\"): \"auto\" must be true or false");
        assert_eq!(bad("\"lane\":\"1-60\"", "\"lane\":\"1-x\""), "lane 2 in the file: \"lane\" must be an address like 1-20, not \"1-x\"");
        assert_eq!(bad("\"lane\":\"1-60\"", "\"lane\":\"1-20\""), "lane 1-20 (\"Home goal\"): \"lane\" 1-20 is in the file twice");
        assert_eq!(bad("\"name\":\"Horn\"", "\"name\":\"\""), "lane 2-20: \"name\" must be 1 to 60 characters");
        assert_eq!(bad("\"pad\":true", "\"pda\":true"), "lane 2-20 (\"Horn\"): unknown field \"pda\"");
        assert!(bad("\"goals/gone\"", "7").starts_with("lane 1-60 (\"Home goal\"): song 2 in \"clips\""));
        // An end point comes after the start point (#77).
        assert!(bad("\"end\":60000", "\"end\":5000").starts_with("lane 1-20 (\"Break music\"): song 2 in \"clips\""));
        assert_eq!(bad("\"version\":1", "\"version\":2"), "made by a newer OV DJ (version 2); this server reads version 1");
        assert!(parse("{\"lanes\": []}").unwrap_err().contains("\"format\""));
        assert!(parse("not json").unwrap_err().starts_with("not a game type file"));
        // Over the network: 403, and nothing loads.
        let mut h = hub();
        let id = h.connect();
        let out = h.line(id, &format!("GAMETYPE LOAD {}", one_line(&SMALL.replace("#7A6FA8", "red"))), 0);
        assert_eq!(lines(&out), ["403 GAMETYPE ERROR lane 1-20 (\"Break music\"): \"color\" must be a colour like #4a7bd0, not \"red\""]);
        assert!(h.core.channels[&1].lanes.is_empty());
        assert_eq!(lines(&h.line(id, "GAMETYPE LOAD", 0)), ["402 GAMETYPE ERROR"]);
    }

    /// Requirements: RP-67.
    #[test]
    fn an_icon_is_a_built_in_name_or_path_data_never_markup() {
        assert_eq!(icon("puck").as_deref(), Some("puck"));
        assert_eq!(icon("M4 4h16v16H4z").as_deref(), Some("M4 4h16v16H4z"));
        assert_eq!(icon("m2.5,3 l-1e1 0Z").as_deref(), Some("m2.5,3 l-1e1 0Z"));
        for bad in [
            "<svg onload=alert(1)>",
            "M0 0\"/><script>alert(1)</script>",
            "javascript:alert(1)",
            "url(#x)",
            "M0 0 L1 1;",
            "Puck",
            "",
            "M",
            "M0 0\nL1 1",
        ] {
            assert_eq!(icon(bad), None, "{bad}");
        }
        let unsafe_file = SMALL.replace("\"icon\":\"pause\"", "\"icon\":\"<svg><script>alert(1)</script></svg>\"");
        let e = parse(&unsafe_file).unwrap_err();
        assert!(e.starts_with("lane 1-20 (\"Break music\"): \"icon\" must be a built-in icon"), "{e}");
        // LANE SET and LANE ADD refuse it too (403), and a saved file's unsafe icon is dropped.
        let mut h = hub();
        let id = h.connect();
        h.line(id, "LANE ADD 1-60 Goal", 0);
        assert_eq!(lines(&h.line(id, "LANE SET 1-60 ICON \"<svg onload=alert(1)>\"", 0)), ["403 LANE ERROR"]);
        assert_eq!(lines(&h.line(id, "LANE ADD 1-70 X ICON \"javascript:x\"", 0)), ["403 LANE ERROR"]);
        assert_eq!(lines(&h.line(id, "LANE SET 1-60 COLOR blue", 0)), ["403 LANE ERROR"]);
        let mut show = Show::default();
        let lane = SavedLane {
            name: "X".into(),
            resume: false,
            volume: 1.0,
            auto: None,
            mix: None,
            looping: None,
            shuffle: None,
            hold: None,
            cued: None,
            waiting: vec![],
            played: vec![],
            starts: BTreeMap::new(),
            ends: BTreeMap::new(),
            color: Some("red".into()),
            icon: Some("<script>".into()),
            pad: true,
        };
        show.lanes.entry(1).or_default().insert(5, lane);
        let mut core = Core::with_channels([1]);
        crate::state::apply_show(&mut core, &show);
        let l = &core.channels[&1].lanes[&5];
        assert_eq!((l.color.as_deref(), l.icon.as_deref(), l.pad), (None, None, true));
    }

    /// Requirements: RP-66.
    #[test]
    fn color_icon_and_pad_are_lane_settings_in_events_and_the_list() {
        let mut h = hub();
        let id = h.connect();
        h.line(id, "SUBSCRIBE STATE", 0);
        let out = h.line(id, "LANE ADD 2-20 Horn PAD ON COLOR #AA3311 ICON horn", 0);
        assert_eq!(lines(&out)[1], "101 LANE");
        let e: Value = serde_json::from_str(lines(&out)[2]).unwrap();
        assert_eq!((e["pad"].clone(), e["color"].clone(), e["icon"].clone()), (json!(true), json!("#aa3311"), json!("horn")));
        let out = h.line(id, "LANE LIST 2", 0);
        assert_eq!(lines(&out)[1], "2-20 Horn RESUME OFF AUTO OFF MIX 0 LOOP OFF COLOR #aa3311 ICON horn PAD ON");
        let out = h.line(id, "LANE SET 2-20 COLOR NONE ICON \"M1 1h2\" PAD OFF", 0);
        let e: Value = serde_json::from_str(lines(&out)[2]).unwrap();
        assert_eq!((e.get("pad"), e.get("color"), e["icon"].clone()), (None, None, json!("M1 1h2")));
        assert_eq!(lines(&h.line(id, "LANE LIST 2", 0))[1], "2-20 Horn RESUME OFF AUTO OFF MIX 0 LOOP OFF ICON \"M1 1h2\"");
    }

    /// Requirements: RP-68.
    #[test]
    fn get_then_load_gives_the_same_lanes_and_playlists() {
        let mut h = hub();
        let id = h.connect();
        h.line(id, &format!("GAMETYPE LOAD {}", one_line(SMALL)), 0);
        // Played songs come back in the order they play from the start.
        h.line(id, "PLAY 1-60", 0);
        h.line(id, "STOP 1-60", 1000);
        let out = h.line(id, "GAMETYPE GET \"Next week\"", 2000);
        assert_eq!(lines(&out)[0], "201 GAMETYPE OK");
        let saved = lines(&out)[1].to_string();
        let gt = parse(&saved).unwrap();
        assert_eq!(gt.name, "Next week");
        let mut first = parse(SMALL).unwrap();
        first.name = "Next week".into();
        first.lanes[0].color = Some("#7a6fa8".into());
        assert_eq!(gt, first);
        // Loaded on another server, it is the same again.
        let mut other = hub();
        let id2 = other.connect();
        assert_eq!(lines(&other.line(id2, &format!("GAMETYPE LOAD {saved}"), 0))[0], "201 GAMETYPE OK");
        assert_eq!(lines(&other.line(id2, "GAMETYPE GET \"Next week\"", 0))[1], saved);
        assert_eq!(lines(&other.line(id2, "LANE LIST", 0)), lines(&h.line(id, "LANE LIST", 2000)));
    }

    fn shipped() -> Vec<(String, String)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../clients/rcp-web/gametypes");
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&p).unwrap()))
            .collect();
        files.sort();
        files
    }

    /// Requirements: RP-70.
    #[test]
    fn the_shipped_game_types_load_on_a_venue_with_channels_1_and_2() {
        let files = shipped();
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["f10-poolspel.json", "index.json", "normal-match.json", "standard.json"]);
        let index: Value = serde_json::from_str(&files[1].1).unwrap();
        for (file, text) in files.iter().filter(|(n, _)| n != "index.json") {
            let gt = parse(text).unwrap_or_else(|e| panic!("{file}: {e}"));
            assert!(index.as_array().unwrap().iter().any(|e| e["file"] == file.as_str() && e["name"] == gt.name.as_str()), "{file} in index.json");
            let mut core = Core::with_channels([1, 2]);
            load(&mut core, &gt, false).unwrap_or_else(|e| panic!("{file}: {e:?}"));
            assert_eq!(from_core(&core, &gt.name).lanes, gt.lanes, "{file}: what loads is what the file says");
        }
    }

    /// Requirements: RP-70.
    #[test]
    fn the_standard_game_type_is_the_normal_match_of_before() {
        let (_, text) = shipped().into_iter().find(|(n, _)| n == "standard.json").unwrap();
        let gt = parse(&text).unwrap();
        let mut core = Core::with_channels([1, 2]);
        load(&mut core, &gt, false).unwrap();
        let lanes: Vec<(String, &str, bool, bool, u64, bool, bool)> = core
            .channels
            .iter()
            .flat_map(|(c, ch)| ch.lanes.iter().map(move |(n, l)| (format!("{c}-{n}"), l.name.as_str(), l.resume, l.auto, l.mix, l.looping, l.pad)))
            .collect();
        assert_eq!(
            lanes,
            [
                ("1-10".into(), "Intermission", true, true, 2000, true, false),
                ("1-20".into(), "Break music", true, true, 2000, true, false),
                ("1-30".into(), "Power play", false, false, 0, false, false),
                ("1-40".into(), "Penalty", false, false, 0, false, false),
                ("1-50".into(), "Away goal", false, false, 0, false, false),
                ("1-60".into(), "Home goal", false, false, 0, false, false),
                ("2-10".into(), "Crowd SFX", false, false, 0, false, true),
            ]
        );
        assert!(core.channels.values().flat_map(|c| c.lanes.values()).all(|l| l.color.is_some() && l.icon.is_some()));
    }

    /// Requirements: RP-93.
    #[test]
    fn a_mix_is_kept_in_a_game_type() {
        let file = r#"{"format":"FMT","version":1,"name":"G","lanes":[{"lane":"1-60","name":"Home goal","clips":[
            {"clip":"goals/a","length":10000},{"clip":"goals/b","seek":15000,"length":16000,"auto":true},
            {"clip":"goals/a","seek":41000,"length":11000,"auto":true,"mix":1000},{"clip":"goals/b","auto":true,"delay":500},"goals/a"]}]}"#
            .replace("FMT", FORMAT);
        let gt = parse(&file).unwrap();
        assert_eq!(parse(&to_json(&gt).to_string()).unwrap(), gt);
        for bad in ["\"length\":0", "\"length\":5,\"end\":9", "\"delay\":5", "\"auto\":true,\"mix\":1,\"delay\":5", "\"auto\":3"] {
            assert!(parse(&file.replace("\"length\":10000", bad)).is_err(), "{bad}");
        }
    }
}
