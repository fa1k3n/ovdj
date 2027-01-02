//! The kit's network (#147): a portable box makes its own Wi-Fi, or joins the venue's. The server is an ordinary user's
//! program and may not change that: `ovdj-kit answer`, started by systemd as root on a socket that only the server's user
//! may open, does it. One question a connection: a word, a network's name and its password, a line each. It answers
//! `ok` and what it has to say, or `no` and why.

use std::future::poll_fn;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::{Body, HttpBody};
use ovdj_names::{Message, msg};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::UnixStream;
use tokio::net::unix::OwnedReadHalf;

use crate::door::{Done, Job, JobOp, Out};
use crate::handle::Shared;
use crate::line::{NetworkOp, OutputLevel, UpdateOp};

/// Where the kit answers; `OVDJ_KIT_SOCKET` is another place (the tests).
pub const SOCKET: &str = "/run/ovdj-kit.sock";
/// What `ovdj-update` says of the kit's update (#490), a line of JSON, written anew each time; `OVDJ_UPDATE_STATE` is another place.
const UPDATE: &str = "/run/ovdj-update.json";
/// What the kit says of its network when that changes by itself (#657), written anew each time; `OVDJ_NETWORK_STATE` is another place.
const NETWORK: &str = "/run/ovdj-network";
/// How loud the box's sound card is (#736): one word, kept there by `ovdj-kit`, and not there until somebody chose; `OVDJ_LEVEL_STATE` is
/// another place.
const LEVEL: &str = "/etc/ovdj-kit/level";
const LOOK: Duration = Duration::from_secs(2);
/// The longest the kit may look for networks.
const SCAN: Duration = Duration::from_secs(20);
/// The longest a change of network may take: a minute to join, half a minute to come back.
const CHANGE: Duration = Duration::from_secs(120);

pub fn socket() -> PathBuf {
    std::env::var_os("OVDJ_KIT_SOCKET").map_or_else(|| SOCKET.into(), PathBuf::from)
}

/// On a kit: tell the hub which network it is on, and carry out `NETWORK`. Elsewhere there is no socket, and nothing is done.
pub async fn attach(s: &Shared, at: PathBuf) {
    let update = std::env::var_os("OVDJ_UPDATE_STATE").map_or_else(|| UPDATE.into(), PathBuf::from);
    let network = std::env::var_os("OVDJ_NETWORK_STATE").map_or_else(|| NETWORK.into(), PathBuf::from);
    let level = std::env::var_os("OVDJ_LEVEL_STATE").map_or_else(|| LEVEL.into(), PathBuf::from);
    attach_with(s, at, update, network, level).await;
}

/// The same, with the places where the kit tells of its update, of its network and of its output level.
pub async fn attach_with(s: &Shared, at: PathBuf, update: PathBuf, network: PathBuf, level: PathBuf) {
    if !at.exists() {
        return;
    }
    // A kit from the start, before the first screen; which network it is on comes in a moment.
    s.act(|hub, now| hub.network(unknown(), now)).await;
    let at: Arc<Path> = at.into();
    let _ = s.kit.set(at.clone());
    let way = Arc::new(Way::default());
    {
        let (s, at, way) = (s.clone(), at.clone(), way.clone());
        tokio::spawn(async move { moves(&s, &at, &network, &way).await });
    }
    tokio::spawn(updates(s.clone(), update));
    let on = level_at(&level).await;
    s.act(|hub, now| hub.output_level(on, now)).await;
    tokio::spawn(levels(s.clone(), level));
    let shared = s.clone();
    s.set_network(Arc::new(move |job| {
        let (s, at, way) = (shared.clone(), at.clone(), way.clone());
        tokio::spawn(async move { run(&s, &at, &way, job).await });
    }));
}

/// A change of network that a screen asked for, while it is under way (#964). What the kit says of its network meanwhile, or said just
/// before, is what it is leaving: it is not told as where it is.
#[derive(Default)]
struct Way(Mutex<Going>);

#[derive(Default)]
struct Going {
    /// One more each time a change begins or ends.
    turn: u64,
    /// How many are under way, and where the last one goes: a venue's network, or its own.
    under: u32,
    to: Option<String>,
}

impl Way {
    fn lock(&self) -> std::sync::MutexGuard<'_, Going> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn begins(&self, to: Option<&str>) {
        let mut g = self.lock();
        *g = Going { turn: g.turn + 1, under: g.under + 1, to: to.map(String::from) };
    }

    /// No other is under way any more.
    fn ends(&self) -> bool {
        let mut g = self.lock();
        g.turn += 1;
        g.under = g.under.saturating_sub(1);
        g.under == 0
    }

    fn turn(&self) -> u64 {
        self.lock().turn
    }

    fn under(&self) -> bool {
        self.lock().under > 0
    }

    /// An answer to what was asked at `turn` still holds.
    fn holds(&self, turn: u64) -> bool {
        let g = self.lock();
        g.under == 0 && g.turn == turn
    }

    /// The kit's answer, for the one who asked: on its way, as every screen has been told.
    fn seen(&self, mut v: Value) -> Value {
        let g = self.lock();
        if g.under > 0 {
            v["wifi"] = if g.to.is_some() { "venue" } else { "own" }.into();
            v["venue"] = json!(g.to);
            v["address"] = Value::Null;
            v["error"] = Value::Null;
        }
        v
    }
}

fn unknown() -> Value {
    json!({"wifi": "own", "own": null, "venue": null, "address": null, "country": null, "new": false, "error": null})
}

/// With the QR code by which a phone joins the box's own Wi-Fi (#764), while it makes one. It has the password in it, so it goes only to whoever
/// gets that too: never into the state.
fn with_code(mut v: Value) -> Value {
    let own = (v["wifi"] == "own").then(|| v["own"].as_str().zip(v["password"].as_str())).flatten();
    let code = own.and_then(|(name, password)| crate::qr::rows(&crate::qr::wifi(name, password)));
    v["qr"] = json!(code);
    v
}

/// Without the password: every screen gets it.
fn open(mut v: Value) -> Value {
    v.as_object_mut().expect("an object").remove("password");
    v
}

/// The state for every screen. On its own network with a venue's to go to, the venue's is gone, and that is what is wrong (#657); on the
/// venue's nothing is. Otherwise what went wrong last stays: the hub keeps it when there is no word of it.
fn told(v: Value) -> Value {
    let mut v = open(v);
    let lost = (v["wifi"] == "own").then(|| v["venue"].as_str().map(|n| msg!("network.lost", name = n))).flatten();
    let there = v["wifi"] == "venue" && !v["address"].is_null();
    if let Some(o) = v.as_object_mut() {
        if let Some(e) = lost {
            e.put("error", o);
        } else if there {
            o.insert("error".into(), Value::Null);
        }
    }
    v
}

/// Now, and each time the kit's network changes without a screen having asked.
async fn moves(s: &Shared, at: &Path, from: &Path, way: &Way) {
    let mut last = None;
    loop {
        let text = tokio::fs::read_to_string(from).await.unwrap_or_default();
        // looked at again after a change that is under way
        if last.as_ref() != Some(&text) && !way.under() {
            let (turn, mut holds) = (way.turn(), true);
            match state(at).await {
                Ok(v) => {
                    s.act(|hub, now| {
                        holds = way.holds(turn);
                        if holds { hub.network(told(v), now) } else { Out::default() }
                    })
                    .await
                }
                Err(e) => eprintln!("the kit's network: {e}"),
            }
            if holds {
                last = Some(text);
            }
        }
        tokio::time::sleep(LOOK).await;
    }
}

/// A change has ended: the state to the hub, with what went wrong. Not when another is under way, which tells at its own end.
async fn tell(s: &Shared, at: &Path, way: &Way, error: Option<Message>) {
    match state(at).await {
        Ok(v) => {
            let mut v = open(v);
            v["error"] = Value::Null;
            if let (Some(e), Some(v)) = (error, v.as_object_mut()) {
                e.put("error", v);
            }
            s.act(|hub, now| if way.ends() { hub.network(v, now) } else { Out::default() }).await;
        }
        Err(e) => {
            way.ends();
            eprintln!("the kit's network: {e}");
        }
    }
}

/// The state of the kit's update to the hub, each time it is written.
async fn updates(s: Shared, from: PathBuf) {
    let mut last = String::new();
    loop {
        if let Ok(text) = tokio::fs::read_to_string(&from).await
            && text != last
        {
            match serde_json::from_str::<Value>(&text) {
                Ok(v) if v.is_object() => _ = s.act(|hub, now| hub.update(v, now)).await,
                _ => eprintln!("the kit's update: {} is not to be read", from.display()),
            }
            last = text;
        }
        tokio::time::sleep(LOOK).await;
    }
}

/// What the box's output level is; Line (-10) until somebody chose.
async fn level_at(from: &Path) -> OutputLevel {
    let text = tokio::fs::read_to_string(from).await.unwrap_or_default();
    OutputLevel::of(text.trim()).unwrap_or(OutputLevel::Line10)
}

/// It may be changed on the box itself too (`ovdj-kit level`).
async fn levels(s: Shared, from: PathBuf) {
    loop {
        tokio::time::sleep(LOOK).await;
        let on = level_at(&from).await;
        s.act(|hub, now| hub.output_level(on, now)).await;
    }
}

async fn run(s: &Shared, at: &Path, way: &Way, job: Job) {
    if let JobOp::OutputLevel(level) = job.op {
        let done = match ask(at, &format!("level {}", level.word()), "", "").await {
            Ok(_) => Done::Ok,
            Err(e) => {
                eprintln!("the kit's output level: {e}");
                Done::Refused(500)
            }
        };
        let news = done == Done::Ok;
        s.act(|hub, now| hub.spotify_done(job, done, now)).await;
        if news {
            s.act(|hub, now| hub.output_level(level, now)).await;
        }
        return;
    }
    if let JobOp::Update(op) = job.op {
        let done = ask(at, if op == UpdateOp::Later { "update-later" } else { "update-install" }, "", "").await.map_or_else(
            |e| {
                eprintln!("the kit's update: {e}");
                Done::Refused(503)
            },
            |_| Done::Ok,
        );
        return s.act(|hub, now| hub.spotify_done(job, done, now)).await;
    }
    let JobOp::Network(op) = &job.op else { return };
    let failed = |e: String| {
        eprintln!("the kit's network: {e}");
        Done::Refused(503)
    };
    match op {
        NetworkOp::Info => {
            // The box may have started before its Wi-Fi: every screen hears what it is now.
            let mut turn = way.turn();
            let mut now_on = state(at).await;
            // a change ended while it was asked: what it was before is not what it is
            while now_on.is_ok() && !way.under() && way.turn() != turn {
                turn = way.turn();
                now_on = state(at).await;
            }
            if let Ok(v) = &now_on {
                let v = told(v.clone());
                s.act(|hub, now| if way.holds(turn) { hub.network(v, now) } else { Out::default() }).await;
            }
            return s
                .act(|hub, now| {
                    let done = now_on.map_or_else(failed, |v| Done::Json(with_code(way.seen(v))));
                    hub.spotify_done(job, done, now)
                })
                .await;
        }
        NetworkOp::Scan => {
            let done = tokio::time::timeout(SCAN, scan(at)).await.unwrap_or_else(|_| Err("no answer to a scan".into()));
            let done = done.map_or_else(failed, Done::Json);
            return s.act(|hub, now| hub.spotify_done(job, done, now)).await;
        }
        // who, for whoever wonders afterwards; never the password
        _ => (),
    }
    eprintln!("the kit's network: a device asks for {}", if let NetworkOp::Join(n, ..) = op { n.as_str() } else { "the kit's own" });
    let (word, name, password, country) = match op {
        NetworkOp::Info | NetworkOp::Scan => return,
        NetworkOp::Own(None, c) => ("own", "", "", c),
        NetworkOp::Own(Some((n, p)), c) => ("own", n.as_str(), p.as_str(), c),
        NetworkOp::Join(n, p, c) => ("join", n.as_str(), p.as_deref().unwrap_or(""), c),
    };
    let word = country.as_ref().map_or_else(|| word.to_string(), |c| format!("{word} {c}"));
    // It is answered before the network changes, as the screen may be gone after.
    match ask(at, &word, name, password).await {
        Err(e) => {
            // no fault of the kit's: whoever chose it is told why
            let done = if e == "common" { Done::Because(403, msg!("network.common")) } else { failed(e) };
            s.act(|hub, now| hub.spotify_done(job, done, now)).await;
        }
        Ok(mut rest) => {
            let (to, locked) = if let JobOp::Network(NetworkOp::Join(n, p, _)) = &job.op { (Some(n.clone()), p.is_some()) } else { (None, false) };
            s.act(|hub, now| hub.spotify_done(job, Done::Ok, now)).await;
            s.act(|hub, now| {
                way.begins(to.as_deref());
                hub.network_to(to.as_deref(), now)
            })
            .await;
            let end = tokio::time::timeout(CHANGE, rest.next_line()).await;
            drop(rest);
            let error = match end {
                Ok(Ok(Some(l))) if l == "done" => None,
                Ok(Ok(Some(l))) => Some(why(&l, to.as_deref(), locked)),
                _ => Some(msg!("network.unchanged")),
            };
            tell(s, at, way, error).await;
        }
    }
}

/// Why a change came to nothing. A network that could not be joined is told in the screen's language, and what to look at (#910): the kit's own
/// line of it is for the journal. Any other is the kit's.
fn why(line: &str, to: Option<&str>, locked: bool) -> Message {
    let said = line.strip_prefix("no ").unwrap_or(line);
    match to {
        Some(n) if said.starts_with("the kit could not join ") && locked => msg!("network.join", name = n),
        Some(n) if said.starts_with("the kit could not join ") => msg!("network.join_open", name = n),
        _ => said.into(),
    }
}

/// Ask, and give the lines after `ok`; the error is what the kit said after `no`.
async fn ask(at: &Path, word: &str, name: &str, password: &str) -> Result<Lines<BufReader<OwnedReadHalf>>, String> {
    let sock = UnixStream::connect(at).await.map_err(|e| format!("{}: {e}", at.display()))?;
    let (rd, mut wr) = sock.into_split();
    wr.write_all(format!("{word}\n{name}\n{password}\n").as_bytes()).await.map_err(|e| e.to_string())?;
    // Kept open: closing one half would end what systemd started.
    wr.forget();
    let mut lines = BufReader::new(rd).lines();
    match tokio::time::timeout(SCAN, lines.next_line()).await {
        Ok(Ok(Some(l))) if l == "ok" => Ok(lines),
        Ok(Ok(Some(l))) => Err(l.strip_prefix("no ").unwrap_or(&l).to_string()),
        _ => Err("no answer".into()),
    }
}

/// The longest a screen may send nothing of an update, and the kit take nothing of it.
const STALL: Duration = Duration::from_secs(30);
/// Checking the last of an update, and writing it to a slow SD card.
const CHECK: Duration = Duration::from_secs(120);

/// An update from a screen (#490), passed on to the kit a piece at a time as it comes, and installed: it waits there until nothing
/// plays. The error is a word for why not, as `ovdj-update` has them, or `stopped`: the screen is gone, or did not go on.
pub async fn take(at: &Path, body: &mut Body) -> Result<(), String> {
    let gone = |e: std::io::Error| {
        eprintln!("the kit's update: {e}");
        "busy".to_string()
    };
    let (rd, mut wr) = UnixStream::connect(at).await.map_err(gone)?.into_split();
    wr.write_all(b"update-take\n\n\n").await.map_err(gone)?;
    let mut lines = BufReader::new(rd).lines();
    match tokio::time::timeout(SCAN, lines.next_line()).await {
        Ok(Ok(Some(l))) if l == "ok" => {}
        _ => return Err("busy".into()),
    }
    loop {
        // the kit may refuse it before all of it is there
        let part = tokio::select! {
            l = lines.next_line() => return said(l),
            p = tokio::time::timeout(STALL, poll_fn(|cx| Pin::new(&mut *body).poll_frame(cx))) => p,
        };
        match part {
            Ok(Some(Ok(f))) => {
                if let Ok(data) = f.into_data() {
                    match tokio::time::timeout(STALL, wr.write_all(&data)).await {
                        Ok(Ok(())) => {}
                        Ok(Err(_)) => break,
                        Err(_) => return Err("busy".into()),
                    }
                }
            }
            Ok(None) => break,
            // closed here, the kit sees the end of a file that is not whole, and forgets it
            Ok(Some(Err(_))) | Err(_) => return Err("stopped".into()),
        }
    }
    let _ = wr.shutdown().await;
    said(tokio::time::timeout(CHECK, lines.next_line()).await.map_err(|_| "busy")?)?;
    ask(at, "update-install", "", "").await.map(|_| ())
}

fn said(line: std::io::Result<Option<String>>) -> Result<(), String> {
    match line {
        Ok(Some(l)) if l == "done" => Ok(()),
        Ok(Some(l)) => Err(l.strip_prefix("no ").unwrap_or(&l).to_string()),
        _ => Err("busy".into()),
    }
}

/// `{"wifi":"own"|"venue","own","venue","password","address","country","new"}`: the kit says a word and its value on each line. `new` is true
/// while nobody has chosen its network (#641).
async fn state(at: &Path) -> Result<Value, String> {
    let mut lines = ask(at, "state", "", "").await?;
    let mut v = json!({"wifi": "own", "own": null, "venue": null, "password": null, "address": null, "country": null, "new": false});
    while let Ok(Some(l)) = lines.next_line().await {
        if let Some((k, is)) = l.split_once(' ')
            && v.get(k).is_some()
        {
            v[k] = if k == "new" { true.into() } else { is.into() };
        }
    }
    Ok(v)
}

/// The networks in reach, the strongest first, each name once.
async fn scan(at: &Path) -> Result<Value, String> {
    let mut lines = ask(at, "scan", "", "").await?;
    let mut found = Vec::new();
    while let Ok(Some(l)) = lines.next_line().await {
        found.push(l);
    }
    Ok(networks(&found))
}

/// NetworkManager's `SIGNAL:SECURITY:SSID` lines.
fn networks(lines: &[String]) -> Value {
    let mut all: Vec<(u32, &str, &str)> = lines
        .iter()
        .filter_map(|l| {
            let mut p = l.splitn(3, ':');
            Some((p.next()?.parse().ok()?, p.next()?, p.next().filter(|n| !n.is_empty())?))
        })
        .collect();
    all.sort_by_key(|(signal, ..)| std::cmp::Reverse(*signal));
    let mut seen = std::collections::HashSet::new();
    all.retain(|(_, _, name)| seen.insert(*name));
    all.into_iter()
        .map(|(signal, security, name)| {
            // A network with a user name and password of one's own cannot be joined with a password alone.
            let needs = match security {
                "" | "--" => "nothing",
                s if s.contains("802.1X") => "login",
                _ => "password",
            };
            json!({"name": name, "signal": signal, "needs": needs})
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Requirements: RP-122.
    #[test]
    fn a_network_that_could_not_be_joined_says_what_to_look_at() {
        let line = "no the kit could not join Norrvik Arena, and makes its own network again";
        let id = |m: Message| {
            let mut o = serde_json::Map::new();
            m.put("error", &mut o);
            (o["error"].as_str().unwrap().to_string(), o.get("error_id").and_then(Value::as_str).map(String::from))
        };
        let (text, join) = id(why(line, Some("Norrvik Arena"), true));
        assert_eq!((text.contains("check the password"), join.as_deref()), (true, Some("network.join")));
        let (text, open) = id(why(line, Some("Norrvik Arena"), false));
        assert_eq!((text.contains("password"), open.as_deref()), (false, Some("network.join_open")));
        // the kit's own words for anything else
        assert_eq!(id(why("no the kit could not make its own network", None, false)), ("the kit could not make its own network".into(), None));
        assert_eq!(id(why("no the network is being changed already", Some("Norrvik Arena"), true)).0, "the network is being changed already");
    }

    /// Requirements: RP-122.
    #[test]
    fn networks_are_listed_once_the_strongest_first() {
        let l =
            ["40:WPA2:Kiosk", "88:WPA1 WPA2:Norrvik: Arena", "60:WPA1 WPA2:Norrvik: Arena", "70::Guest", "65:WPA2 802.1X:Staff", "90:WPA2:", "junk"];
        assert_eq!(
            networks(&l.map(String::from)),
            json!([
                {"name": "Norrvik: Arena", "signal": 88, "needs": "password"},
                {"name": "Guest", "signal": 70, "needs": "nothing"},
                {"name": "Staff", "signal": 65, "needs": "login"},
                {"name": "Kiosk", "signal": 40, "needs": "password"},
            ])
        );
    }
}
