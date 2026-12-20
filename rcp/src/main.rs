//! `rinkdj-rcp`: the RCP core behind TCP (5270, try it with `nc` or `telnet`) and WebSocket (5271, `/rcp`).
//! Without `--sound` the audio is fake: what the core asks of it is printed, and songs "play" by the clock.
//! Without `--media` a few demo clips stand in for the media folder until the scanner is built (#6).
//!
//! With `--ovr` (feature `ovr`) it follows a game on stats.swehockey.se: the one given with `--game ID`, or the
//! one a screen picks with `MATCH GAME ID`.
//!
//! The state (lanes, queues, Played, start points, mixer, the match's own values) is saved in DATA/rcp-state.json
//! after every change and comes back at the next start, nothing playing; sessions are kept in DATA/sessions.

use std::path::PathBuf;
use std::sync::Arc;

use rcp::core::{ClipInfo, Core};
use rcp::hub::{Hub, Out};
use rcp::line::{Command, MatchOp};
use rcp::server::{AudioOut, Shared, serve};
use tokio::net::TcpListener;

const HELP: &str = "rinkdj-rcp [--listen ADDR:PORT] [--ws ADDR:PORT] [--data DIR] [--sound] [--media DIR] [--ovr] [--game ID]
  --listen  RCP over TCP (default 127.0.0.1:5270)
  --ws      RCP over WebSocket, path /rcp (default 127.0.0.1:5271)
  --data    where the state and the sessions are kept (default ~/.local/share/rinkdj)
  --sound   play through the default sound output (needs the `sound` feature)
  --media   clips are the files in DIR: \"goals/a\" is DIR/goals/a.mp3 (or .flac .ogg .wav .m4a .opus)
  --ovr     follow a game on stats.swehockey.se (needs the `ovr` feature)
  --game    the game to follow, its id on the site (or a screen sends MATCH GAME ID)";

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let (mut listen, mut ws, mut sound, mut media) = ("127.0.0.1:5270".to_string(), "127.0.0.1:5271".to_string(), false, None::<PathBuf>);
    let (mut ovr, mut game) = (false, None);
    let mut data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("rinkdj");
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--listen" => listen = args.next().unwrap_or_else(|| exit_help()),
            "--ws" => ws = args.next().unwrap_or_else(|| exit_help()),
            "--data" => data = args.next().unwrap_or_else(|| exit_help()).into(),
            "--sound" => sound = true,
            "--media" => media = Some(args.next().unwrap_or_else(|| exit_help()).into()),
            "--ovr" => ovr = true,
            "--game" => game = Some(args.next().unwrap_or_else(|| exit_help())),
            _ => exit_help(),
        }
    }
    if sound && !cfg!(feature = "sound") {
        eprintln!("--sound: this rinkdj-rcp is built without the `sound` feature");
        std::process::exit(2);
    }
    let mut core = Core::new();
    match &media {
        Some(dir) => core.media = lengths(dir),
        None => {
            for (clip, ms, title) in [
                ("goals/rock-the-rink", 95_000, "Rock the Rink"),
                ("goals/away-horn", 8_000, "Away horn"),
                ("pause/warmup-mix", 240_000, "Warm-up mix"),
                ("pause/organ-loop", 60_000, "Organ loop"),
                ("sfx/make-some-noise", 4_000, "Make some noise"),
            ] {
                core.media.insert(clip.into(), ClipInfo { length: ms, title: Some(title.into()), artist: None });
            }
        }
    }
    eprintln!("{} clips", core.media.len());
    let channels: Vec<u32> = core.channels.keys().copied().collect();
    let (store, loaded) = rcp::state::DiskStore::open(&data).unwrap_or_else(|e| {
        eprintln!("--data {}: {e}", data.display());
        std::process::exit(2)
    });
    let mut hub = Hub::new(core).with_store(Box::new(store));
    // A damaged state does not stop the server: it starts from the backup, or from the default lanes, and says so.
    let mut restored = Vec::new();
    match loaded {
        rinkdj_store::Loaded::Ok(st) => {
            eprintln!("state from {}", data.join(rcp::state::STATE_FILE).display());
            restored = hub.restore(st);
        }
        rinkdj_store::Loaded::Recovered(st, why) => {
            restored = hub.restore(st);
            hub.warn(why);
        }
        rinkdj_store::Loaded::Broken(why) => {
            hub.warn(format!("{why}. Started with the default lanes: load a saved session."));
        }
        rinkdj_store::Loaded::Missing => {}
    }
    let state = if sound { "missing" } else { "off" };
    for c in &channels {
        hub.output(*c, state, None, 0);
    }
    if let Some(g) = game {
        let Ok(Command::Match(op @ MatchOp::Game(_))) = rcp::line::parse(&format!("MATCH GAME {g}")).cmd else { exit_help() };
        hub.game.apply(&op).expect("a game id");
    }

    let (audio, reports) =
        if sound { start_sound(media.clone()) } else { (Arc::new(|a: &rcp::core::Audio| eprintln!("audio: {a:?}")) as AudioOut, None) };
    for a in &restored {
        audio(a);
    }
    let shared = Shared::new(hub, audio);
    if ovr {
        follow(shared.clone());
    }
    if let Some(mut rx) = reports {
        let s = shared.clone();
        tokio::spawn(async move {
            while let Some(r) = rx.recv().await {
                on_report(&s, r, &channels).await;
            }
        });
    }
    let tcp = TcpListener::bind(&listen).await?;
    let wsl = TcpListener::bind(&ws).await?;
    eprintln!("RCP on {listen} (TCP) and ws://{ws}/rcp; {}", if sound { "sound on the default output" } else { "the audio is fake" });
    let r = tokio::select! {
        r = serve(shared.clone(), tcp, wsl) => r,
        _ = tokio::signal::ctrl_c() => Ok(()),
    };
    shared
        .act(|hub, _| {
            hub.flush();
            Out::default()
        })
        .await;
    r
}

#[cfg(feature = "sound")]
fn lengths(dir: &std::path::Path) -> std::collections::BTreeMap<String, ClipInfo> {
    rcp::sound::lengths(dir)
}

#[cfg(not(feature = "sound"))]
fn lengths(_dir: &std::path::Path) -> std::collections::BTreeMap<String, ClipInfo> {
    eprintln!("--media: the lengths need the `sound` feature");
    std::process::exit(2)
}

#[cfg(feature = "sound")]
type Reports = Option<tokio::sync::mpsc::UnboundedReceiver<rcp::sound::Report>>;
#[cfg(not(feature = "sound"))]
type Reports = Option<tokio::sync::mpsc::UnboundedReceiver<()>>;

/// The sound thread; what it reports comes back on the channel.
#[cfg(feature = "sound")]
fn start_sound(media: Option<PathBuf>) -> (AudioOut, Reports) {
    use rcp::sound::{Folder, Speakers, spawn};
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let locate = Box::new(Folder(media.unwrap_or_else(|| ".".into())));
    let h = spawn(Speakers::default, locate, move |r| {
        let _ = tx.send(r);
    });
    (
        Arc::new(move |a: &rcp::core::Audio| {
            eprintln!("audio: {a:?}");
            h.send(a.clone())
        }),
        Some(rx),
    )
}

#[cfg(not(feature = "sound"))]
fn start_sound(_media: Option<PathBuf>) -> (AudioOut, Reports) {
    unreachable!("checked in main")
}

#[cfg(feature = "sound")]
async fn on_report(s: &Shared, r: rcp::sound::Report, channels: &[u32]) {
    use rcp::sound::Report;
    match r {
        Report::Failed { lane, error } => {
            eprintln!("sound: {lane}: {error}");
            s.act(|hub, now| hub.failed(lane, now)).await;
        }
        // One output for every channel for now.
        Report::Output(h) => {
            eprintln!("sound: output {}{}", h.output.as_str(), h.error.as_deref().map(|e| format!(" ({e})")).unwrap_or_default());
            for c in channels {
                s.act(|hub, now| hub.output(*c, h.output.as_str(), h.error.clone(), now)).await;
            }
        }
    }
}

#[cfg(not(feature = "sound"))]
async fn on_report(_s: &Shared, _r: (), _channels: &[u32]) {}

#[cfg(feature = "ovr")]
fn follow(s: Shared) {
    tokio::spawn(rcp::ovr_fetch::run(s));
    eprintln!("following OVR on {} every {} s", rcp::ovr_fetch::BASE, rcp::ovr_fetch::POLL.as_secs());
}

#[cfg(not(feature = "ovr"))]
fn follow(_: Shared) {
    eprintln!("--ovr: this rinkdj-rcp is built without the `ovr` feature");
    std::process::exit(2)
}

fn exit_help() -> ! {
    eprintln!("{HELP}");
    std::process::exit(2)
}
