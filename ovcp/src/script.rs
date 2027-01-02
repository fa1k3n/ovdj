//! The test runner (handover step 3): plays a session file against the hub with a fake clock and fake audio,
//! so a whole match takes milliseconds. The spec's example sessions are such files.
//!
//! A session file, one instruction per line:
//! - `> line` sends a line; the lines it gets back follow as `< line`, in order, and must all be listed.
//! - `>> line` sends a line and ignores what comes back (to set things up).
//! - `< line` is the next line expected. JSON is compared as JSON, and `seq` and `rev` count only where the
//!   expected line has them (an array is compared as JSON too). `<` alone is an empty line, and `< ...` any one line. `<~ {json}` is a JSON object
//!   that has at least these keys, with these values (and so on in the objects within). `< (closed)` means the server closed the connection.
//! - `@ +ms` moves the clock forward.
//! - `[name]` talks as another screen from here on (a new connection the first time, from the server's own
//!   machine); `[name] remote` connects it from another computer, so it must pair first.
//! - `pin 123456` sets the pairing PIN.
//! - `<$ key`: the next line is a JSON object; its `key` is kept, and `$key` in a later `>` or `<` line is replaced
//!   by it (a token from `PAIR`). `<= name`: the next line is kept whole as `$name` (a game type from `GAMETYPE GET`).
//! - `disconnect` drops the current screen's connection.
//! - `media clip length [isrc]` puts a clip in the fake media index; its mark is its first name.
//! - `beats clip first step [bar]`: a beat every `step` ms from `first` on is known of the clip, each `bar` beats a bar.
//! - `rename old new` and `missing clip`: the media scanner saw a file renamed or removed.
//! - `ovr page FILE` and `ovr lineup FILE`: the OVR fetcher read this page (a file next to the session files)
//!   for the game followed; `ovr fail`: a fetch failed; `ovr games DATE FILE HH:MM`: the day's list for DATE
//!   was read, DATE being today and HH:MM the local time (the edge's clock); `ovr poller`: the fetcher runs.
//! - `scoreboard wired|runs|stands|lost`: the scoreboard's input (#533) is there, says so, or cannot be read.
//! - `restart`: the server stops and starts again from the state it saved (in memory here); every screen's
//!   connection is closed and the current one connects again, not subscribed.
//! - `spotify fail URI`: Spotify could not play this track after it started.
//! - `fail ch-layer`: the audio engine could not play the lane's song (no file, cannot be decoded).
//! - `sound ch n ok|missing|lost|off [error words]`: the audio engine says how output n of the channel is.
//! - `script FILE`: this automation script (a `.lua` next to the session files) is in the venue's folder from now on.
//! - `#` starts a comment; empty lines are skipped.
//!
//! Beside the screens of the file one more watches (see [`crate::watch`]): after every line of the file, what it knows from
//! the events and what the audio instructions make sound must be what the server says; and a `restart` must keep every lane's
//! settings and songs.
//!
//! Nothing is built in (#47): without setup the server has no channels and no lanes, as one started without a
//! `default.toml`. The setup lines come first, before anything else:
//! - `channel N`: the venue has channel N, as a `[[channel]]` in `default.toml`.
//! - `output N "name" [MUTED]`: channel N's next output, as in its `outputs` (#58).
//! - `lane ch-layer "Name" [RESUME ON|OFF] [AUTO ON|OFF] [MIX ms] [LOOP ON|OFF]`: the lane is there when the server
//!   starts (as `LANE ADD` takes it), as when a saved state or a game type had it; no event, nothing saved yet.
//! - `setup standard`: channels 1 and 2 and the lanes of a normal match ([`STANDARD`]), the lanes the server had
//!   built in before #47.
//!
//! Spotify is simulated, as `--spotify-sim` does it: any login works (the sign-in page's state is `sim`), a link
//! gives made-up tracks (a track is 181 000 ms long, an album or a playlist has three), and a track whose ID starts
//! with 0000 is not found.

use std::collections::{HashMap, VecDeque};

use serde_json::Value;

use std::path::Path;

use crate::automation::Automation;
use crate::core::{ClipInfo, Core, MediaChange};
use crate::hub::{Done, Hub, Id, Job, JobOp, Out, spotify_json};
use crate::state::{MemStore, State};
use crate::watch::{Watch, kept};
use crate::words::Source;
use crate::{genius, ovr, profixio};

/// A normal match: the lanes the server had built in before #47. Background music low and back to back, round
/// and round (AUTO and LOOP); interruptions high; crowd sound effects on channel 2.
pub const STANDARD: &str = r#"channel 1
channel 2
lane 1-10 "Intermission" RESUME ON AUTO ON LOOP ON
lane 1-20 "Break music" RESUME ON AUTO ON LOOP ON
lane 1-30 "Power play"
lane 1-40 "Penalty"
lane 1-50 "Away goal"
lane 1-60 "Home goal"
lane 2-10 "Crowd SFX"
"#;

/// The core of [`STANDARD`], for tests.
pub fn standard() -> Core {
    let mut core = Core::new();
    for l in STANDARD.lines() {
        setup_line(&mut core, l).expect("the standard setup").expect("a setup line");
    }
    core
}

/// A setup line into the core: `None` when it is not one.
fn setup_line(core: &mut Core, l: &str) -> Option<Result<(), String>> {
    if l.trim() == "setup standard" {
        for s in STANDARD.lines() {
            if let Some(Err(e)) = setup_line(core, s) {
                return Some(Err(e));
            }
        }
        return Some(Ok(()));
    }
    if let Some(n) = l.strip_prefix("channel ") {
        let Ok(n) = n.trim().parse::<u32>() else { return Some(Err("channel takes a number".into())) };
        core.channels.extend(Core::with_channels([n]).channels);
        return Some(Ok(()));
    }
    if l.trim() == "pfl" {
        core.add_pfl(0.0);
        return Some(Ok(()));
    }
    if let Some(rest) = l.strip_prefix("output ") {
        let w = crate::line::split(rest).unwrap_or_default();
        let (Some(n), Some(name)) = (w.first().and_then(|n| channel(n)), w.get(1)) else {
            return Some(Err("output takes a channel and a name".into()));
        };
        let muted = w.get(2).is_some_and(|m| m.eq_ignore_ascii_case("MUTED"));
        let Some(ch) = core.channels.get_mut(&n) else { return Some(Err(format!("channel {n} is not set up"))) };
        ch.outputs.push(crate::core::OutputState::new(name, muted));
        return Some(Ok(()));
    }
    let rest = l.strip_prefix("lane ")?;
    let cmd = match crate::line::parse(&format!("LANE ADD {rest}")).cmd {
        Ok(c) => c,
        Err(_) => return Some(Err("lane takes what LANE ADD takes".into())),
    };
    Some(core.apply(&cmd, 0).map(|_| ()).map_err(|code| format!("LANE ADD {rest}: {code}")))
}

/// A channel by its number, or the headphones by their name.
fn channel(s: &str) -> Option<u32> {
    crate::line::parse_addr(s).filter(|a| a.layer.is_none()).map(|a| a.channel)
}

/// The screens of a session file, and the one that watches ([`Watch`]).
struct Room {
    screens: HashMap<String, Screen>,
    watch: Watch,
    now: u64,
}

struct Screen {
    id: Id,
    got: VecDeque<String>,
    /// Connected from another computer.
    remote: bool,
}

/// Run a session file; the error names the line that failed and why.
pub fn run(text: &str) -> Result<(), String> {
    run_in(text, None)
}

/// Run a session file whose `ovr` pages are read from `dir`.
pub fn run_in(text: &str, dir: Option<&Path>) -> Result<(), String> {
    let disk = MemStore::default();
    // The setup lines at the top.
    let mut core = Core::new();
    let mut first = 0;
    for (n, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        match setup_line(&mut core, l) {
            None => break,
            Some(r) => r.map_err(|e| format!("line {}: {}\n    {}", n + 1, raw, e))?,
        }
        first = n + 1;
    }
    // The venue: its channels stay over a restart; their lanes come from the saved state.
    let venue: Vec<u32> = core.channels.keys().copied().collect();
    let pfl = core.player().is_some();
    let venue_outputs: Vec<(u32, Vec<crate::core::OutputState>)> = core.channels.iter().map(|(c, ch)| (*c, ch.outputs.clone())).collect();
    let mut hub = Hub::new(core, Automation::boxed()).with_store(Box::new(disk.clone()));
    hub.spotify_status(spotify_json(&sim_status("out", None, None)), 0);
    let mut cur = String::from("screen");
    let mut now = 0u64;
    let mut scripts: Vec<(String, String)> = Vec::new();
    let mut vars: Vec<(String, String)> = Vec::new();
    let first_screen = Screen { id: hub.connect(), got: VecDeque::new(), remote: false };
    let watch = Watch::new(&mut hub, &[], now);
    let mut room = Room { screens: HashMap::from([(cur.clone(), first_screen)]), watch, now };

    for (n, raw) in text.lines().enumerate().skip(first) {
        let at = |msg: String| format!("line {}: {}\n    {}", n + 1, raw, msg);
        let l = raw.trim_end();
        if l.trim().is_empty() || l.trim_start().starts_with('#') {
            continue;
        }
        if setup_line(&mut Core::new(), l).is_some() {
            return Err(at("setup lines (channel, pfl, lane, setup) go at the top, before anything else".into()));
        }
        let ensure_read = |s: &Screen| match s.got.front() {
            Some(x) => Err(at(format!("{} line(s) not expected, first: {x}", s.got.len()))),
            None => Ok(()),
        };
        let sub = |line: &str| vars.iter().fold(line.to_string(), |l, (k, v)| l.replace(&format!("${k}"), v));
        // `[name]`, `[name] remote` or `[name] remote 10.0.0.9`
        if let Some((name, from)) = l.strip_prefix('[').and_then(|x| x.split_once(']')) {
            let remote = match from.split_once("remote") {
                None if from.is_empty() => false,
                Some((" ", _)) => true,
                _ => return Err(at("a screen is [name], or [name] remote".into())),
            };
            if let Some(s) = room.screens.get(&cur) {
                ensure_read(s)?;
            }
            cur = name.to_string();
            if !room.screens.contains_key(&cur) {
                room.screens.insert(
                    cur.clone(),
                    Screen { id: hub.connect_by(!remote, false, false, from.trim_start_matches(" remote").trim()), got: VecDeque::new(), remote },
                );
            }
        } else if let Some(pin) = l.strip_prefix("pin ") {
            hub.pairing.set_pin(pin.trim(), now);
        } else if let Some(key) = l.strip_prefix("<$ ") {
            let s = room.screens.get_mut(&cur).ok_or_else(|| at(format!("{cur} is disconnected")))?;
            let got = s.got.pop_front().ok_or_else(|| at("nothing came".into()))?;
            let v = serde_json::from_str::<Value>(&got).ok().and_then(|j| j.get(key.trim()).and_then(Value::as_str).map(String::from));
            let v = v.ok_or_else(|| at(format!("got: {got}")))?;
            vars.retain(|(k, _)| k != key.trim());
            vars.push((key.trim().to_string(), v));
        } else if let Some(key) = l.strip_prefix("<= ") {
            let s = room.screens.get_mut(&cur).ok_or_else(|| at(format!("{cur} is disconnected")))?;
            let got = s.got.pop_front().ok_or_else(|| at("nothing came".into()))?;
            vars.retain(|(k, _)| k != key.trim());
            vars.push((key.trim().to_string(), got));
        } else if l == "restart" {
            for s in room.screens.values() {
                ensure_read(s)?;
            }
            let (mut told, before) = (Vec::new(), kept(&hub));
            let mut core = Core::with_channels(venue.iter().copied());
            if pfl {
                core.add_pfl(0.0);
            }
            for (c, outs) in &venue_outputs {
                core.set_outputs(*c, outs.clone());
            }
            core.media = std::mem::take(&mut hub.core.media);
            // The same server again: built with what it had (the OVR fetcher, the game lists).
            let (poller, lists, board) = (hub.game.poller, hub.game.lists, hub.game.board.map(|_| Default::default()));
            hub = Hub::new(core, Automation::boxed()).with_store(Box::new(disk.clone()));
            (hub.game.poller, hub.game.lists, hub.game.board) = (poller, lists, board);
            hub.scripts(&scripts, now);
            if let Some(json) = disk.state() {
                let st: State = serde_json::from_str(&json).map_err(|e| at(format!("the saved state: {e}")))?;
                told = hub.restore(st);
            }
            let remote = room.screens.get(&cur).is_some_and(|s| s.remote);
            hub.spotify_status(spotify_json(&sim_status("out", None, None)), now);
            room.screens.clear();
            room.screens.insert(cur.clone(), Screen { id: hub.connect_from(!remote), got: VecDeque::new(), remote });
            room.watch = Watch::new(&mut hub, &told, now);
            let after = kept(&hub);
            if before != after {
                return Err(at(format!("the restart lost something\n    before: {before}\n    after:  {after}")));
            }
        } else if l == "disconnect" {
            let s = room.screens.remove(&cur).ok_or_else(|| at("no such screen".into()))?;
            ensure_read(&s)?;
            hub.disconnect(s.id);
        } else if let Some(file) = l.strip_prefix("script ") {
            ensure_read(&room.screens[&cur])?;
            let dir = dir.ok_or_else(|| at("script needs a folder".into()))?;
            let text = std::fs::read_to_string(dir.join(file)).map_err(|e| at(format!("{file}: {e}")))?;
            let id = file.trim_end_matches(".lua").to_string();
            scripts.retain(|(i, _)| *i != id);
            scripts.push((id, text));
            let out = hub.scripts(&scripts, now);
            deliver(out, &mut hub, now, &mut room);
        } else if let Some(rest) = l.strip_prefix("media ") {
            let mut w = rest.split_whitespace();
            let (Some(clip), Some(len)) = (w.next(), w.next().and_then(|x| x.parse().ok())) else {
                return Err(at("media takes a clip and a length".into()));
            };
            hub.core
                .media
                .insert(clip.into(), ClipInfo { length: len, isrc: w.next().map(String::from), mark: Some(clip.into()), ..Default::default() });
        } else if let Some(rest) = l.strip_prefix("beats ") {
            let w: Vec<&str> = rest.split_whitespace().collect();
            let n = |i: usize| w.get(i).and_then(|x| x.parse::<u32>().ok());
            let length = w.first().and_then(|c| hub.core.media.get(*c)).map(|i| i.length as u32);
            let (Some(length), Some(first), Some(step)) = (length, n(1), n(2).filter(|s| *s > 0)) else {
                return Err(at("beats takes a clip of the index, the first beat and the step, ms".into()));
            };
            let beats = (first..length).step_by(step as usize).collect();
            hub.beats(w[0], std::sync::Arc::new(crate::grid::Grid { beats, every: n(3).unwrap_or(1) as u8, first: 0 }));
        } else if let Some(rest) = l.strip_prefix("rename ").or(l.strip_prefix("missing ")) {
            ensure_read(&room.screens[&cur])?;
            let w: Vec<&str> = rest.split_whitespace().collect();
            let change = match (l.starts_with("rename"), w.as_slice()) {
                (true, [old, new]) => {
                    let info = hub.core.media.get(*old).cloned().ok_or_else(|| at(format!("{old} is not in the index")))?;
                    MediaChange { added: vec![(new.to_string(), info)], renamed: vec![(old.to_string(), new.to_string())], ..Default::default() }
                }
                (false, [clip]) => MediaChange { removed: vec![clip.to_string()], ..Default::default() },
                _ => return Err(at("rename takes two clips, missing one".into())),
            };
            let out = hub.media(&change, now);
            deliver(out, &mut hub, now, &mut room);
        } else if let Some(rest) = l.strip_prefix("ovr ") {
            ensure_read(&room.screens[&cur])?;
            let game = hub.game.game.clone().unwrap_or_default();
            let mut w = rest.split_whitespace();
            let what = w.next().unwrap_or("");
            let site = hub.game.source;
            let read = |f: Option<&str>| -> Result<String, String> {
                let (Some(dir), Some(f)) = (dir, f) else { return Err(at("ovr page and lineup take a file, and need a folder".into())) };
                std::fs::read_to_string(dir.join(f)).map_err(|e| at(format!("{f}: {e}")))
            };
            let out = match what {
                "fail" => hub.feed_failed(site, &game),
                "page" => {
                    let page = read(w.next())?;
                    let read = match site {
                        Source::Ovr => ovr::parse_events(&page).map(|p| (p, None)),
                        Source::Genius => genius::parse_game(&page).map(|(p, r)| (p, Some(r))),
                        Source::Profixio => {
                            let of = profixio::parse_match(&read(w.next())?).ok_or_else(|| at("not a match page".into()))?;
                            profixio::parse_game(&page, &of, 0).map(|(p, r)| (p, Some(r)))
                        }
                    };
                    let (page, roster) = read.ok_or_else(|| at("not a page of the game".into()))?;
                    if let Some(r) = roster {
                        hub.feed_roster(site, &game, r);
                    }
                    hub.feed_page(site, &game, page)
                }
                "games" => {
                    let (Some(date), file, Some(time)) = (w.next(), w.next(), w.next()) else {
                        return Err(at("ovr games takes a date, a file and hh:mm".into()));
                    };
                    let page = read(file)?;
                    let games = match site {
                        Source::Ovr => ovr::parse_games(&page),
                        Source::Profixio => profixio::parse_games(&page),
                        Source::Genius => {
                            genius::parse_schedule(&page).map(|all| all.into_iter().filter(|(d, _)| d == date).map(|(_, g)| g).collect())
                        }
                    };
                    let games = games.ok_or_else(|| at("not a games page".into()))?;
                    hub.game.today = Some(date.into());
                    hub.game.listed(site, date, &games, date, time, now);
                    Out::default()
                }
                "poller" => {
                    hub.game.poller = true;
                    Out::default()
                }
                "lineup" => {
                    hub.feed_roster(site, &game, ovr::parse_lineup(&read(w.next())?).ok_or_else(|| at("not a line-up page".into()))?);
                    Out::default()
                }
                _ => return Err(at("ovr takes page, lineup, fail, games or poller".into())),
            };
            deliver(out, &mut hub, now, &mut room);
        } else if let Some(is) = l.strip_prefix("scoreboard ") {
            ensure_read(&room.screens[&cur])?;
            let out = match is {
                "wired" => {
                    hub.game.board = Some(Default::default());
                    Out::default()
                }
                "runs" => hub.scoreboard(Some(true), now),
                "stands" => hub.scoreboard(Some(false), now),
                "lost" => hub.scoreboard(None, now),
                _ => return Err(at("scoreboard takes wired, runs, stands or lost".into())),
            };
            deliver(out, &mut hub, now, &mut room);
        } else if let Some(lane) = l.strip_prefix("fail ") {
            ensure_read(&room.screens[&cur])?;
            let a = crate::line::parse_addr(lane.trim()).filter(|a| a.layer.is_some()).ok_or_else(|| at("fail takes a lane".into()))?;
            let out = hub.failed(a, now);
            deliver(out, &mut hub, now, &mut room);
        } else if let Some(rest) = l.strip_prefix("sound ") {
            ensure_read(&room.screens[&cur])?;
            let mut w = rest.splitn(4, ' ');
            let (Some(c), Some(n), Some(state)) = (w.next().and_then(channel), w.next().and_then(|n| n.parse().ok()), w.next()) else {
                return Err(at("sound takes a channel, an output and a state".into()));
            };
            let out = hub.output_of(c, n, state, w.next().map(ovdj_names::Message::from), None, now);
            deliver(out, &mut hub, now, &mut room);
        } else if let Some(uri) = l.strip_prefix("spotify fail ") {
            ensure_read(&room.screens[&cur])?;
            let out = hub.spotify_failed(uri.trim(), now);
            deliver(out, &mut hub, now, &mut room);
        } else if let Some(line) = l.strip_prefix(">> ") {
            let s = room.screens.get(&cur).ok_or_else(|| at(format!("{cur} is disconnected")))?;
            ensure_read(s)?;
            let out = hub.line(s.id, &sub(line), now);
            deliver(out, &mut hub, now, &mut room);
            room.screens.get_mut(&cur).expect("screen").got.clear();
        } else if let Some(line) = l.strip_prefix("> ") {
            let s = room.screens.get(&cur).ok_or_else(|| at(format!("{cur} is disconnected")))?;
            ensure_read(s)?;
            let out = hub.line(s.id, &sub(line), now);
            deliver(out, &mut hub, now, &mut room);
        } else if let Some(want) = l.strip_prefix("<~ ") {
            let s = room.screens.get_mut(&cur).ok_or_else(|| at(format!("{cur} is disconnected")))?;
            let got = s.got.pop_front().ok_or_else(|| at("nothing came".into()))?;
            if !has(want, &got) {
                return Err(at(format!("got: {got}")));
            }
        } else if l == "<" || l.starts_with("< ") {
            let want = sub(l.get(2..).unwrap_or(""));
            let want = want.as_str();
            let s = room.screens.get_mut(&cur).ok_or_else(|| at(format!("{cur} is disconnected")))?;
            let got = s.got.pop_front().ok_or_else(|| at("nothing came".into()))?;
            if !same(want, &got) {
                return Err(at(format!("got: {got}")));
            }
        } else if let Some(ms) = l.strip_prefix("@ +") {
            ensure_read(&room.screens[&cur])?;
            now += ms.trim().parse::<u64>().map_err(|_| at("@ takes +milliseconds".into()))?;
            let out = hub.tick(now);
            deliver(out, &mut hub, now, &mut room);
        } else {
            return Err(at("not an instruction".into()));
        }
        room.watch.check(&hub, now).map_err(at)?;
    }
    for (name, s) in &room.screens {
        if let Some(x) = s.got.front() {
            return Err(format!("at the end, {name} has {} line(s) not expected, first: {x}", s.got.len()));
        }
    }
    Ok(())
}

/// Hand the lines to the screens, and do the Spotify jobs as the simulation does (their replies follow).
fn deliver(out: Out, hub: &mut Hub, now: u64, room: &mut Room) {
    room.now = now;
    let jobs = out.jobs.clone();
    hand(out, room);
    for job in jobs {
        let done = sim_job(hub, &job, now, room);
        let out = hub.spotify_done(job, done, now);
        hand(out, room);
    }
}

fn sim_status(state: &'static str, user: Option<&str>, url: Option<String>) -> spotify::Status {
    spotify::Status {
        state,
        user: user.map(String::from),
        text: None,
        url,
        redirect: spotify::REDIRECT,
        sim: true,
        app: None,
        device: None,
        keep: None,
    }
}

/// A Spotify job, simulated.
fn sim_job(hub: &mut Hub, job: &Job, now: u64, room: &mut Room) -> Done {
    let mut status = |hub: &mut Hub, s: spotify::Status| {
        let out = hub.spotify_status(spotify_json(&s), now);
        hand(out, room);
    };
    let tracks = |link: &str| match spotify::parse_link(link) {
        None => Done::Refused(403),
        Some(l) if l.id.starts_with("0000") => Done::Refused(404),
        Some(l) => Done::Tracks(spotify::sim_tracks(&l)),
    };
    match &job.op {
        JobOp::Login(_) => {
            let url = format!("{}?client_id=sim&state=sim", spotify::AUTH);
            status(hub, sim_status("login", None, Some(url.clone())));
            Done::Url(url)
        }
        JobOp::Code(u, _) => match spotify::code_from_redirect(u) {
            Ok((_, state)) if state == "sim" => {
                status(hub, sim_status("ready", Some("Test User"), None));
                Done::Ok
            }
            _ => Done::Refused(403),
        },
        JobOp::Logout => {
            status(hub, sim_status("out", None, None));
            Done::Ok
        }
        // the session files know no box
        JobOp::App(_) | JobOp::Keep(..) | JobOp::Here(..) | JobOp::Gone(..) | JobOp::Over(_) => Done::Ok,
        JobOp::Link(l) => tracks(l),
        JobOp::Find(want) => Done::Found(spotify::sim_find(want)),
        // a made-up one: the scripts have no files
        JobOp::Waveform(..) => Done::Peaks(vec![20, 100, 60]),
        JobOp::Network(_) | JobOp::Update(_) | JobOp::OutputLevel(_) | JobOp::Module | JobOp::Password(_) | JobOp::NewPassword(_) => {
            Done::Refused(501)
        }
        JobOp::PlayLog(op, log) => crate::hub::read_log(op, log),
        JobOp::Thumbnail(_) => Done::Picture("iVBORw0KGgo=".into()),
        JobOp::Length { clip, .. } | JobOp::Learn(clip) => tracks(clip),
    }
}

fn hand(out: Out, room: &mut Room) {
    room.watch.take(&out, room.now);
    for (id, line) in out.lines {
        if let Some(s) = room.screens.values_mut().find(|s| s.id == id) {
            s.got.push_back(line);
        }
    }
    for (id, _) in out.close {
        if let Some(s) = room.screens.values_mut().find(|s| s.id == id) {
            s.got.push_back("(closed)".into());
        }
    }
}

/// `got` is a JSON object with at least `want`'s keys, with the same values (an object in it: at least its keys).
fn has(want: &str, got: &str) -> bool {
    fn within(w: &Value, g: &Value) -> bool {
        match (w, g) {
            (Value::Object(w), Value::Object(g)) => w.iter().all(|(k, v)| g.get(k).is_some_and(|x| within(v, x))),
            _ => w == g,
        }
    }
    match (serde_json::from_str::<Value>(want), serde_json::from_str::<Value>(got)) {
        (Ok(w @ Value::Object(_)), Ok(g)) => within(&w, &g),
        _ => false,
    }
}

/// Lines match; JSON matches as JSON, with `seq` and `rev` checked only where the expected line has them. So is a
/// refusal's reason (#372): `403 LANE ERROR` stands for that refusal whatever it says.
fn same(want: &str, got: &str) -> bool {
    if want == got || want == "..." {
        return true;
    }
    if (want.ends_with(" ERROR") || want.ends_with(" FAILED")) && got.strip_prefix(want).is_some_and(|why| why.starts_with(' ')) {
        return true;
    }
    match (serde_json::from_str::<Value>(want), serde_json::from_str::<Value>(got)) {
        (Ok(Value::Object(w)), Ok(Value::Object(mut g))) => {
            for k in ["seq", "rev"] {
                if !w.contains_key(k) {
                    g.remove(k);
                }
            }
            w == g
        }
        (Ok(w @ Value::Array(_)), Ok(g @ Value::Array(_))) => w == g,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_runner_reports_what_differs() {
        assert!(run("> PING x\n< 201 PING OK\n< PONG x\n").is_ok());
        let e = run("> PING x\n< 201 PING OK\n").unwrap_err();
        assert!(e.contains("not expected") && e.contains("PONG x"), "{e}");
        let e = run("> PING x\n< 202 PING OK\n").unwrap_err();
        assert!(e.contains("line 2") && e.contains("got: 201 PING OK"), "{e}");
        assert!(same(r#"{"a":1}"#, r#"{"seq":4,"rev":9,"a":1}"#));
        assert!(!same(r#"{"seq":3,"a":1}"#, r#"{"seq":4,"a":1}"#));
        assert!(same("403 LANE ERROR", "403 LANE ERROR a name has 1 to 60 characters"));
        assert!(!same("403 LANE ERROR the lane plays", "403 LANE ERROR a name has 1 to 60 characters"));
        assert!(!same("403 LANE ERROR", "404 LANE ERROR"));
        assert!(has(r#"{"a":1}"#, r#"{"a":1,"b":2}"#));
        assert!(!has(r#"{"a":1,"c":3}"#, r#"{"a":1,"b":2}"#));
        assert!(has(r#"{"m":{"a":1}}"#, r#"{"m":{"a":1,"b":2}}"#));
    }

    /// #379: a song that comes in on the beat is told a moment before it begins, and something else happens in that moment.
    /// The runner checks after every line that a screen, the sound, the state and the play log have it in one place.
    /// Requirements: RP-17, RP-108.
    #[test]
    fn a_song_that_waits_for_its_beat_is_in_one_place_whatever_happens_meanwhile() {
        let games = [
            // the whole state is read
            "setup standard\n\
             media break/a 9000\n\
             media break/b 14000\n\
             media break/c 31000\n\
             beats break/c 0 1010 2\n\
             media goals/a 12000\n\
             beats goals/a 300 470 4\n\
             >> LANE MOVE 1-20 1-35\n\
             >> LANE SET 2-10 THEN 1-50 BEAT\n\
             >> LOADBG 2-10 goals/a SEEK 6037 FADE 1107\n\
             >> LOADBG 1-50 break/c\n\
             >> LANE REMOVE 1-10\n\
             >> PLAY 2-10 goals/a MIX 3000\n\
             @ +2500\n\
             >> LANE MOVE 1-35 1-10\n\
             @ +250\n",
            // a lane that starts it too is pressed
            "setup standard\n\
             media break/a 9000\n\
             beats break/a 90 500\n\
             media break/b 14000\n\
             beats break/b 20 480 4\n\
             media goals/b 45000\n\
             media sfx/horn 1500\n\
             >> LANE SET 1-50 WITH 2-10 1-40\n\
             >> LOADBG 1-50 goals/b FADE 570\n\
             >> PLAY 1-40 goals/b\n\
             >> LANE SET 1-30 THEN 1-40 BEAT\n\
             >> START 1-30 break/a 5000\n\
             >> PLAY 1-20 sfx/horn MIX 3000\n\
             >> LOADBG 1-40 break/b PLAN 2\n\
             >> PLAY 1-30 break/a MIX 800\n\
             @ +194\n\
             >> PLAY 1-50\n\
             @ +209\n",
            // its end point is set
            "setup standard\n\
             media break/b 14000\n\
             beats break/b 20 480 4\n\
             media break/c 31000\n\
             beats break/c 0 1010 2\n\
             media goals/b 45000\n\
             >> LANE SET 1-60 SHUFFLE ON\n\
             >> LANE SET 1-40 THEN 1-60 BEAT\n\
             >> LANE MOVE 1-60 1-35\n\
             >> LOADBG 1-40 break/b SEEK 7240\n\
             >> LOADBG 1-35 goals/b SEEK 7400 LENGTH 7144 AUTO DELAY 700\n\
             >> LOADBG 1-35 break/c PLAN 1\n\
             >> PLAY 1-35 MIX 3000\n\
             >> PLAY 1-40 MIX 800\n\
             @ +2149\n\
             >> ENDPOINT 1-35 break/c 20966\n\
             @ +102\n",
            // the output comes back
            "setup standard\n\
             media break/a 9000\n\
             beats break/a 90 500\n\
             media goals/a 12000\n\
             beats goals/a 300 470 4\n\
             >> LANE SET 1-10 THEN 1-50 BEAT\n\
             >> LOADBG 1-50 break/a SEEK 3089 LENGTH 8313\n\
             >> LOADBG 1-10 goals/a SEEK 5611\n\
             >> PLAY 1-10 goals/a MIX 800\n\
             @ +1228\n\
             @ +161\n\
             @ +923\n\
             sound 1 1 ok\n\
             @ +2959\n",
        ];
        for g in games {
            run(g).unwrap_or_else(|e| panic!("{e}\nin\n{g}"));
        }
        // a fade out that begins, by the clock, before the song does
        let on = |n: usize| "@ +250\n".repeat(n);
        run(&format!(
            "setup standard\n\
             media break/a 9000\n\
             beats break/a 90 500\n\
             media goals/a 12000\n\
             beats goals/a 300 470 4\n\
             >> PLAY 1-10 spotify:track:2uLU6hMCjMI75M1A2tKUQC MIX 3000\n\
             >> LANE SET 1-30 THEN 1-10 BEAT\n\
             >> LOADBG 1-10 break/a PLAN 1\n\
             >> LANE SET 1-10 THEN 1-50 BEAT\n\
             >> LOADBG 1-10 spotify:track:1uLU6hMCjMI75M1A2tKUQC LENGTH 604 AUTO FADE 1775\n\
             restart\n\
             >> CLEAR 1-10\n\
             >> LOADBG 1-30 goals/a FADE 2006\n\
             >> PLAY 1-10 PREVIEW PLAN 1\n\
             @ +58\n\
             @ +721\n\
             @ +85\n{}@ +141\n>> PLAY 1-30 MIX 800\n{}",
            on(32),
            on(34)
        ))
        .unwrap();
    }

    /// Requirements: RP-59.
    #[test]
    fn the_setup_lines_come_first_and_make_the_venue_and_its_lanes() {
        let c = standard();
        assert_eq!(c.channels.keys().copied().collect::<Vec<_>>(), [1, 2]);
        assert_eq!(c.channels[&1].lanes.len(), 6);
        assert!(c.channels[&1].lanes[&20].auto && c.channels[&1].lanes[&20].looping && c.channels[&1].lanes[&20].resume);
        assert_eq!(c.channels[&2].lanes[&10].name, "Crowd SFX");
        assert!(run("# a venue\nchannel 3\nlane 3-10 \"Bells\" AUTO ON\n> LANE LIST\n< 200 LANE OK\n< 3-10 Bells RESUME OFF AUTO ON MIX 2000 LOOP OFF\n<\n").is_ok());
        let e = run("> PING\n< 201 PING OK\n< PONG\nchannel 3\n").unwrap_err();
        assert!(e.contains("line 4") && e.contains("at the top"), "{e}");
        let e = run("lane 3-10 \"Bells\"\n").unwrap_err();
        assert!(e.contains("line 1") && e.contains("401"), "no channel 3: {e}");
    }
}
