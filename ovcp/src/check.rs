//! The check before a game (#401): `CHECK` says for each thing the game needs whether it is in order, so that a screen can answer
//! "am I ready?". It only looks: nothing is changed, and nothing is asked of a device or a service that is not known already. What
//! belongs to a desk (its Stream Deck, controllers and microphone) is checked there.

use ovdj_names::{Message, msg};
use serde_json::{Map, Value, json};

use crate::core::{Channel, Core, Lane, OutputState};
use crate::game::Game;
use crate::line::PFL;
use crate::words::streams;

/// How a thing is, the worst last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Is {
    /// Not used in this game, and not counted.
    Off,
    /// Not known yet: ask again.
    Wait,
    Ok,
    /// The game works without it.
    Warn,
    /// Something in the game will be silent.
    Bad,
}

impl Is {
    fn name(self) -> &'static str {
        match self {
            Is::Off => "off",
            Is::Wait => "wait",
            Is::Ok => "ok",
            Is::Warn => "warn",
            Is::Bad => "bad",
        }
    }
}

/// One line of the check: what, how it is, and why in one or more sentences.
struct Line {
    what: &'static str,
    is: Is,
    says: Vec<Message>,
    more: Map<String, Value>,
}

impl Line {
    fn new(what: &'static str, is: Is, says: Message) -> Line {
        Line { what, is, says: vec![says], more: Map::new() }
    }

    fn json(&self) -> Value {
        let mut v = self.more.clone();
        v.insert("check".into(), self.what.into());
        v.insert("is".into(), self.is.name().into());
        let says = self.says.iter().map(|m| {
            let mut t = Map::new();
            m.put("text", &mut t);
            Value::Object(t)
        });
        v.insert("says".into(), says.collect());
        v.into()
    }
}

/// The reply to `CHECK`: the lines, and how it is as a whole.
pub fn check(core: &Core, spotify: &Value, game: &Game, automations: &Value) -> Value {
    let mut lines = vec![sound(core), songs(core), service(core, spotify)];
    // what nobody sees is not looked at (#920); the site's time is seen where the clock is
    if core.show.score || core.show.clock && game.by_site() {
        lines.push(ovr(game));
    }
    if core.show.score || core.show.clock {
        lines.extend(scoreboard(game));
    }
    lines.push(scripts(automations));
    lines.push(Line::new("engine", Is::Ok, msg!("check.engine", version = env!("CARGO_PKG_VERSION"))));
    let is = lines.iter().map(|l| l.is).max().unwrap_or(Is::Ok);
    json!({"is": is.name(), "checks": lines.iter().map(Line::json).collect::<Vec<_>>()})
}

/// What people see of a bus.
fn bus(n: u32, ch: &Channel) -> String {
    ch.name.clone().unwrap_or_else(|| n.to_string())
}

/// Every output, for a test sound on each (`MIXER ch OUTPUT n TEST`): the arena's first, then the headphones'.
fn outputs(core: &Core) -> Value {
    let mut all = Vec::new();
    for (c, ch) in core.arena().chain(core.channels.get_key_value(&PFL)) {
        for (i, o) in ch.outputs.iter().enumerate() {
            let channel = if *c == PFL { Value::from("PFL") } else { (*c).into() };
            let mut v = json!({"channel": channel, "output": i + 1, "bus": ch.name, "name": o.name, "state": o.state, "muted": o.muted});
            if o.network {
                v["network"] = true.into();
            }
            all.push(v);
        }
    }
    all.into()
}

fn sound(core: &Core) -> Line {
    let mut l = heard(core);
    l.more.insert("outputs".into(), outputs(core));
    l
}

fn heard(core: &Core) -> Line {
    if core.no_sound {
        return Line::new("sound", Is::Bad, msg!("check.sound.without"));
    }
    // the tests and a rehearsal have no device to find
    let works = |o: &OutputState| o.state == "ok" || !core.audio_timing && o.state == "missing";
    let (mut bad, mut warn, mut why, mut n) = (Vec::new(), Vec::new(), Vec::new(), 0);
    if core.arena().next().is_none() {
        bad.push(msg!("check.sound.no_bus"));
    }
    if core.main == 0.0 {
        bad.push(msg!("check.sound.master"));
    }
    for (c, ch) in core.arena() {
        let name = bus(*c, ch);
        let open: Vec<&OutputState> = ch.outputs.iter().filter(|o| !o.muted).collect();
        let up = open.iter().filter(|o| works(o)).count();
        n += up;
        if ch.muted {
            bad.push(msg!("check.sound.bus_muted", bus = name));
        } else if ch.master == 0.0 {
            bad.push(msg!("check.sound.bus_zero", bus = name));
        } else if ch.duck == 0.0 {
            bad.push(msg!("check.sound.bus_ducked", bus = name));
        } else if open.is_empty() && !ch.outputs.is_empty() {
            bad.push(msg!("check.sound.all_muted", bus = name));
        } else if up == 0 && (core.audio_timing || !ch.outputs.is_empty()) {
            bad.push(msg!("check.sound.none", bus = name));
            // a card that is there and cannot be opened needs something else than its cable (#915)
            for e in open.iter().filter_map(|o| o.error.as_ref()) {
                let e = msg!("check.sound.why", why = e.clone()); // a sentence, as the others that it stands among (#1006)
                if !why.contains(&e) {
                    why.push(e);
                }
            }
        } else {
            for o in open.iter().filter(|o| !works(o)) {
                warn.push(msg!("check.sound.one_gone", output = o.name.clone(), bus = name.clone()));
            }
        }
    }
    // a lane's own level counts when it has something to play
    let down: Vec<&str> =
        core.arena().flat_map(|(_, ch)| ch.lanes.values()).filter(|l| l.volume == 0.0 && plan(l).next().is_some()).map(|l| l.name.as_str()).collect();
    if !down.is_empty() {
        bad.push(msg!("check.sound.lanes_zero", lanes = down.join(", ")));
    }
    let is = if !bad.is_empty() {
        Is::Bad
    } else if !warn.is_empty() {
        Is::Warn
    } else {
        Is::Ok
    };
    let mut says = bad;
    says.append(&mut why);
    says.append(&mut warn);
    if says.is_empty() {
        says.push(if n == 1 { msg!("check.sound.ok_one") } else { msg!("check.sound.ok", n = n) });
    }
    Line { what: "sound", is, says, more: Map::new() }
}

/// The songs of a lane that are its own: not one that is only listened to, nor one that plays once.
fn plan(l: &Lane) -> impl Iterator<Item = &str> {
    let now = l.fg.iter().filter(|f| !f.preview && !f.once).map(|f| f.clip.as_str());
    l.played.iter().rev().map(|c| c.clip.as_str()).chain(now).chain(l.bg.iter().chain(&l.waiting).map(|c| c.clip.as_str()))
}

fn songs(core: &Core) -> Line {
    if core.reading.is_some() {
        return Line::new("songs", Is::Wait, msg!("check.songs.reading"));
    }
    let (mut all, mut lanes, mut missing, mut silent, mut empty) = (0, 0, Vec::new(), Vec::new(), Vec::new());
    for (c, ch) in core.arena() {
        for (n, l) in &ch.lanes {
            let songs: Vec<&str> = plan(l).collect();
            let gone: Vec<(&str, &str)> = songs.iter().filter_map(|s| core.why_silent(s).map(|why| (*s, why))).collect();
            all += songs.len();
            lanes += usize::from(!songs.is_empty());
            if songs.is_empty() {
                empty.push((format!("{c}-{n}"), l.name.as_str()));
            }
            let none = !songs.is_empty() && gone.len() == songs.len();
            if none {
                silent.push(l.name.clone());
            }
            for (clip, why) in gone {
                missing.push(json!({"lane": format!("{c}-{n}"), "name": l.name, "clip": clip, "of": songs.len(), "silent": none, "why": why}));
            }
        }
    }
    let (is, first) = match missing.len() {
        _ if all == 0 => (Is::Warn, msg!("check.songs.none")),
        0 if all == 1 => (Is::Ok, msg!("check.songs.ok_one")),
        0 if lanes == 1 => (Is::Ok, msg!("check.songs.ok_lane", n = all)),
        0 => (Is::Ok, msg!("check.songs.ok", n = all, lanes = lanes)),
        1 if all == 1 => (Is::Warn, msg!("check.songs.missing_only")),
        1 => (Is::Warn, msg!("check.songs.missing_one", of = all)),
        n => (Is::Warn, msg!("check.songs.missing", n = n, of = all)),
    };
    let mut says = vec![first];
    let is = if silent.is_empty() { is } else { Is::Bad };
    if !silent.is_empty() {
        says.push(msg!("check.songs.silent", lanes = silent.join(", ")));
    }
    // one that is left empty, maybe on purpose: to look at (#906). With no songs at all that is said already
    let is = if all > 0 && !empty.is_empty() {
        let names = empty.iter().map(|(_, name)| *name).collect::<Vec<_>>().join(", ");
        // that the others are found is not what to look at
        if is == Is::Ok {
            says.clear();
        }
        says.push(if empty.len() == 1 {
            msg!("check.songs.empty_one", lanes = names)
        } else {
            msg!("check.songs.empty", n = empty.len(), lanes = names)
        });
        is.max(Is::Warn)
    } else {
        is
    };
    let empty: Vec<Value> = empty.iter().map(|(lane, name)| json!({"lane": lane, "name": name})).collect();
    let more = Map::from_iter([
        ("songs".into(), all.into()),
        ("lanes".into(), lanes.into()),
        ("missing".into(), missing.into()),
        ("empty".into(), empty.into()),
    ]);
    Line { what: "songs", is, says, more }
}

/// Spotify: only when a lane has a song of it.
fn service(core: &Core, spotify: &Value) -> Line {
    let (mut n, mut only) = (0, Vec::new());
    for l in core.arena().flat_map(|(_, ch)| ch.lanes.values()) {
        let (from, rest): (Vec<&str>, Vec<&str>) = plan(l).filter(|s| core.why_silent(s).is_none()).partition(|s| streams(s));
        n += from.len();
        if !from.is_empty() && rest.is_empty() {
            only.push(l.name.clone());
        }
    }
    let state = spotify["state"].as_str().unwrap_or("off");
    if n == 0 {
        return Line::new("spotify", Is::Off, msg!("check.spotify.unused"));
    }
    if state == "ready" {
        return Line { what: "spotify", is: Is::Ok, says: vec![msg!("check.spotify.ok"), msg!("check.spotify.rules")], more: Map::new() };
    }
    let why = match state {
        "out" | "login" => msg!("check.spotify.out"),
        "off" => msg!("check.spotify.off"),
        "connecting" | "fetching" => msg!("check.spotify.soon"),
        _ => msg!("check.spotify.error"),
    };
    let (is, then) =
        if only.is_empty() { (Is::Warn, msg!("check.spotify.songs", n = n)) } else { (Is::Bad, msg!("check.songs.silent", lanes = only.join(", "))) };
    Line { what: "spotify", is, says: vec![why, then], more: Map::new() }
}

fn ovr(game: &Game) -> Line {
    let info = game.json();
    if !game.on() {
        return Line::new("ovr", Is::Off, msg!("check.ovr.off"));
    }
    let team = |side: &str| info[side]["name"].as_str().or(info[side]["code"].as_str()).map(String::from);
    if game.game.is_none() {
        Line::new("ovr", Is::Warn, msg!("check.ovr.no_game"))
    } else if !game.connected {
        Line::new("ovr", Is::Warn, msg!("check.ovr.no_answer"))
    } else if let (Some(home), Some(away)) = (team("home"), team("away")) {
        Line::new("ovr", Is::Ok, msg!("check.ovr.ok", home = home, away = away))
    } else {
        Line::new("ovr", Is::Ok, msg!("check.ovr.found"))
    }
}

/// The arena's scoreboard on an input (#533), where it feeds the game time.
fn scoreboard(game: &Game) -> Option<Line> {
    let time = &game.json()["gametime"];
    (time["adapter"] == "gpio").then(|| {
        if time["state"] == "ok" {
            Line::new("scoreboard", Is::Ok, msg!("check.scoreboard.ok"))
        } else {
            Line::new("scoreboard", Is::Warn, msg!("check.scoreboard.silent"))
        }
    })
}

fn scripts(all: &Value) -> Line {
    let all = all.as_array().map(Vec::as_slice).unwrap_or_default();
    let faults: Vec<&str> = all.iter().filter(|a| !a["error"].is_null()).filter_map(|a| a["name"].as_str().or(a["script"].as_str())).collect();
    let on = all.iter().filter(|a| a["on"] == true).count();
    if !faults.is_empty() {
        Line::new("automations", Is::Warn, msg!("check.automations.fault", names = faults.join(", ")))
    } else if on == 0 {
        Line::new("automations", Is::Off, msg!("check.automations.none"))
    } else {
        Line::new("automations", Is::Ok, msg!("check.automations.ok", n = on))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{ClipInfo, OutputState};
    use crate::line::parse;

    fn does(c: &mut Core, line: &str) {
        c.apply(&parse(line).cmd.unwrap(), 0).map(|_| ()).expect(line);
    }

    /// Two buses with an output each that is heard, and a song on a lane of the first.
    fn show() -> Core {
        let mut c = Core::with_channels([1, 2]);
        c.audio_timing = true;
        for ch in c.channels.values_mut() {
            ch.outputs = vec![OutputState { state: "ok".into(), ..OutputState::new("Scarlett", false) }];
        }
        for clip in ["goals/a", "goals/b", "spotify:track:4uLU6hMCjMI75M1A2tKUQC"] {
            c.media.insert(clip.into(), ClipInfo { length: 60_000, ..Default::default() });
        }
        does(&mut c, "LANE ADD 1-60 Goal");
        does(&mut c, "LOADBG 1-60 goals/a");
        c
    }

    fn of(l: &Line) -> (&'static str, String) {
        let says: Vec<String> = l.says.iter().map(|m| m.to_string()).collect();
        (l.is.name(), says.join(" "))
    }

    /// Requirements: RP-212.
    #[test]
    fn a_bus_nobody_would_hear_is_red_and_one_output_of_several_is_yellow() {
        let mut c = show();
        assert_eq!(of(&sound(&c)), ("ok", "2 outputs answer".into()));
        // the headphones are no part of what the arena hears
        c.add_pfl(0.0);
        assert_eq!(sound(&c).is, Is::Ok);
        c.channels.get_mut(&PFL).unwrap().outputs = vec![OutputState { network: true, ..OutputState::new("Desks", true) }];
        assert_eq!(
            sound(&c).more["outputs"],
            json!([
                {"channel": 1, "output": 1, "bus": null, "name": "Scarlett", "state": "ok", "muted": false},
                {"channel": 2, "output": 1, "bus": null, "name": "Scarlett", "state": "ok", "muted": false},
                {"channel": "PFL", "output": 1, "bus": null, "name": "Desks", "state": "missing", "muted": true, "network": true},
            ])
        );
        c.channels.get_mut(&1).unwrap().outputs.push(OutputState::new("Hall", false));
        assert_eq!(of(&sound(&c)), ("warn", "Hall does not answer; 1 is heard on the others.".into()));
        c.channels.get_mut(&1).unwrap().outputs[1].muted = true;
        assert_eq!(sound(&c).is, Is::Ok, "muted on purpose, and the other is heard");
        c.channels.get_mut(&1).unwrap().outputs[0].state = "lost".into();
        assert_eq!(of(&sound(&c)), ("bad", "No output of 1 answers. Is the sound card plugged in and on?".into()));
        // with the computer's reason, once for all that hang on the same card (#915)
        for ch in [1, 2] {
            let o = &mut c.channels.get_mut(&ch).unwrap().outputs[0];
            (o.state, o.error) = ("lost".into(), Some(msg!("output.none", why = "the device is busy")));
        }
        assert_eq!(
            of(&sound(&c)).1,
            "No output of 1 answers. Is the sound card plugged in and on? No output of 2 answers. Is the sound card plugged in and on? No sound output: the device is busy."
        );
        let o = &mut c.channels.get_mut(&2).unwrap().outputs[0];
        (o.state, o.error) = ("ok".into(), None);
        c.channels.get_mut(&1).unwrap().outputs[0].muted = true;
        assert_eq!(of(&sound(&c)), ("bad", "Every output of 1 is muted.".into()));
        c.channels.get_mut(&1).unwrap().outputs.clear();
        assert_eq!(sound(&c).is, Is::Bad, "none was opened");
        let mut c = show();
        c.channels.get_mut(&2).unwrap().muted = true;
        c.channels.get_mut(&2).unwrap().name = Some("Effects".into());
        c.main = 0.0;
        assert_eq!(of(&sound(&c)), ("bad", "The master level is at zero. Effects is muted in the mixer.".into()));
        c.no_sound = true;
        assert_eq!(of(&sound(&c)), ("bad", "Engine was started without sound.".into()));
        assert_eq!(sound(&Core::new()).is, Is::Bad, "no buses");
    }

    /// Requirements: RP-212.
    #[test]
    fn what_is_turned_down_to_zero_is_red_as_what_is_muted() {
        for (zero, back, says) in [
            ("MIXER 1 MASTERVOLUME 0", "MIXER 1 MASTERVOLUME 1", "The level of 1 is at zero in the mixer."),
            ("MIXER 1 DUCK 0", "MIXER 1 DUCK 1", "1 is still lowered to zero for an announcement."),
            ("MIXER 1-60 VOLUME 0", "MIXER 1-60 VOLUME 1", "Turned down to zero in the mixer: Goal."),
        ] {
            let mut c = show();
            does(&mut c, zero);
            assert_eq!(of(&sound(&c)), ("bad", says.into()), "{zero}");
            does(&mut c, back);
            assert_eq!(sound(&c).is, Is::Ok, "{back}");
        }
        let mut c = show();
        does(&mut c, "MIXER 1 DUCK 0.2");
        does(&mut c, "LANE ADD 1-20 Break");
        does(&mut c, "MIXER 1-20 VOLUME 0");
        assert_eq!(sound(&c).is, Is::Ok, "an announcement is on, and a lane with no songs has nothing to be heard");
    }

    /// Requirements: RP-212.
    #[test]
    fn a_missing_song_is_yellow_and_a_lane_with_none_left_is_red() {
        let mut c = show();
        does(&mut c, "LOADBG 1-60 goals/b");
        c.media.remove("goals/a");
        let l = songs(&c);
        assert_eq!(of(&l), ("warn", "1 of 2 songs is not found.".into()));
        assert_eq!(l.more["missing"], json!([{"lane": "1-60", "name": "Goal", "clip": "goals/a", "of": 2, "silent": false, "why": "file"}]));
        c.media.remove("goals/b");
        assert_eq!(of(&songs(&c)), ("bad", "2 of 2 songs are not found. No song left to play in: Goal.".into()));
        c.reading = Some((3, 10));
        assert_eq!(songs(&c).is, Is::Wait, "the folder is not read yet");
        assert_eq!(songs(&Core::with_channels([1])).is, Is::Warn, "nothing is planned");
    }

    /// Requirements: RP-212.
    #[test]
    fn a_shortcut_without_a_song_is_named_and_yellow() {
        let mut c = show();
        assert_eq!(of(&songs(&c)), ("ok", "1 song in 1 shortcut, found".into()));
        does(&mut c, "LOADBG 1-60 goals/b");
        assert_eq!(of(&songs(&c)), ("ok", "2 songs in 1 shortcut, all found".into()));
        does(&mut c, "LANE ADD 2-20 Penalty");
        let l = songs(&c);
        assert_eq!(of(&l), ("warn", "1 shortcut has no song: Penalty.".into()));
        assert_eq!(l.more["empty"], json!([{"lane": "2-20", "name": "Penalty"}]));
        does(&mut c, "LANE ADD 1-50 Away");
        assert_eq!(of(&songs(&c)), ("warn", "2 shortcuts have no song: Away, Penalty.".into()));
        // what will be silent is still worse
        c.media.remove("goals/a");
        c.media.remove("goals/b");
        assert_eq!(
            of(&songs(&c)),
            ("bad", "2 of 2 songs are not found. No song left to play in: Goal. 2 shortcuts have no song: Away, Penalty.".into())
        );
        for lane in ["1-50", "2-20"] {
            does(&mut c, &format!("LOADBG {lane} spotify:track:4uLU6hMCjMI75M1A2tKUQC"));
        }
        assert_eq!(songs(&c).more["empty"], json!([]));
        let mut c = show();
        c.media.remove("goals/a");
        assert_eq!(of(&songs(&c)), ("bad", "The only song is not found. No song left to play in: Goal.".into()));
    }

    /// Requirements: RP-212.
    #[test]
    fn spotify_counts_only_when_a_lane_uses_it() {
        let (mut c, out) = (show(), json!({"state": "out"}));
        assert_eq!(service(&c, &out).is, Is::Off);
        does(&mut c, "LOADBG 1-60 spotify:track:4uLU6hMCjMI75M1A2tKUQC");
        assert_eq!(
            of(&service(&c, &json!({"state": "ready"}))),
            ("ok", "Logged in. Spotify is for private listening. Use your own files at games.".into())
        );
        assert_eq!(of(&service(&c, &out)), ("warn", "Not logged in. Songs that are skipped: 1.".into()));
        does(&mut c, "LANE ADD 1-20 Break");
        does(&mut c, "LOADBG 1-20 spotify:track:4uLU6hMCjMI75M1A2tKUQC");
        assert_eq!(of(&service(&c, &json!({"state": "off"}))), ("bad", "Not available on this Engine. No song left to play in: Break.".into()));
    }

    /// Requirements: RP-212.
    #[test]
    fn the_games_page_is_never_red() {
        let mut g = Game::default();
        g.poller = true;
        assert_eq!(ovr(&g).is, Is::Off);
        g.apply(&crate::line::MatchOp::MatchData(Some(crate::words::DataAdapter::Ovr))).unwrap();
        assert_eq!(of(&ovr(&g)), ("warn", "No game is chosen. Choose it, or keep the score by hand.".into()));
        g.game = Some("1".into());
        assert_eq!(of(&ovr(&g)), ("warn", "No answer. The score can be kept by hand.".into()));
        g.connected = true;
        assert_eq!(ovr(&g).is, Is::Ok);
        assert!(scoreboard(&g).is_none(), "not used, not shown");
    }
}
