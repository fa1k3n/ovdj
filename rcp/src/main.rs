//! `rinkdj-rcp`: the RCP core behind TCP (5270, try it with `nc` or `telnet`) and WebSocket (5271, `/rcp`).
//! Without `--sound` the audio is fake: what the core asks of it is printed, and songs "play" by the clock.
//! The clips come from the media folder (`--media` or `rinkdj.toml`), scanned and watched; without one, a few
//! demo clips.
//!
//! With `--ovr` (feature `ovr`) it follows a game on stats.swehockey.se: the one given with `--game ID`, or the
//! one a screen picks with `MATCH GAME ID`.
//!
//! The state (lanes, queues, Played, start points, mixer, the match's own values) is saved in DATA/rcp-state.json
//! after every change and comes back at the next start, nothing playing; sessions are kept in DATA/sessions.

use std::path::PathBuf;
use std::sync::Arc;

use rcp::config::Config;
use rcp::core::{ClipInfo, Core};
use rcp::hub::{Hub, Out};
use rcp::line::{Command, MatchOp};
use rcp::media::{self, MediaIndex};
use rcp::server::{AudioOut, Shared, serve};
use rcp::sound::Locate;
use tokio::net::TcpListener;

const HELP: &str =
    "rinkdj-rcp [--config FILE] [--media DIR] [--data DIR] [--listen ADDR:PORT] [--ws ADDR:PORT] [--web DIR] [--sound] [--ovr] [--game ID]
  --config  settings (see rinkdj.example.toml); the options below override it
  --media   the media folder, scanned and watched: \"goals/a\" is DIR/goals/a.mp3; without one, a few demo clips
  --data    where the state, the sessions and the media index are kept (default ~/.local/share/rinkdj)
  --listen  RCP over TCP (default 127.0.0.1:5270; 0.0.0.0:5270 for other computers, which must pair)
  --ws      RCP over WebSocket, path /rcp (default 127.0.0.1:5271; 0.0.0.0:5271 for other computers)
  --web     serve DIR's files on the WebSocket port: http://ADDR:PORT/ is DIR/index.html
  --sound   play through the default sound output (needs the `sound` feature)
  --ovr     follow a game on stats.swehockey.se (needs the `ovr` feature)
  --game    the game to follow, its id on the site (or a screen sends MATCH GAME ID)";

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let (mut config_file, mut media_dir, mut data_dir, mut listen, mut ws, mut sound) = (None, None, None, None, None, false);
    let (mut ovr, mut game, mut web) = (false, None, None::<PathBuf>);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| exit_help());
        match a.as_str() {
            "--config" => config_file = Some(PathBuf::from(value())),
            "--media" => media_dir = Some(PathBuf::from(value())),
            "--data" => data_dir = Some(PathBuf::from(value())),
            "--listen" => listen = Some(value()),
            "--ws" => ws = Some(value()),
            "--sound" => sound = true,
            "--ovr" => ovr = true,
            "--web" => web = Some(PathBuf::from(value())),
            "--game" => game = Some(value()),
            _ => exit_help(),
        }
    }
    let mut config = match &config_file {
        Some(f) => Config::load(f).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(2)
        }),
        None => Config::default(),
    };
    config.paths.media = media_dir.or(config.paths.media);
    config.paths.data = data_dir.or(config.paths.data);
    let listen = listen.unwrap_or_else(|| format!("{}:{}", config.rcp.address, config.rcp.tcp_port));
    let ws = ws.unwrap_or_else(|| format!("{}:{}", config.rcp.address, config.rcp.ws_port));
    let ovr = ovr || config.ovr.follow;
    let game = game.or(config.ovr.game.clone());
    if sound && !cfg!(feature = "sound") {
        eprintln!("--sound: this rinkdj-rcp is built without the `sound` feature");
        std::process::exit(2);
    }
    let mut core = Core::new();
    let index = match &config.paths.media {
        Some(root) => {
            if !root.is_dir() {
                eprintln!("the media folder {} is not a folder", root.display());
                std::process::exit(2);
            }
            let mut index = MediaIndex::open(root, config.data().as_deref());
            index.scan();
            core.media = index.clips();
            core.missing = index.missing().map(String::from).collect();
            eprintln!("media: {} clips in {} ({} files read, the rest from the cache)", core.media.len(), root.display(), index.reads);
            Some(Arc::new(std::sync::Mutex::new(index)))
        }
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
            eprintln!("{} demo clips", core.media.len());
            None
        }
    };
    let channels: Vec<u32> = core.channels.keys().copied().collect();
    if let Some(dir) = web.as_ref().filter(|d| !d.join("index.html").is_file()) {
        eprintln!("--web: no index.html in {}", dir.display());
        std::process::exit(2);
    }
    let data = config.data().unwrap_or_else(|| PathBuf::from("."));
    let (store, loaded) = rcp::state::DiskStore::open(&data).unwrap_or_else(|e| {
        eprintln!("--data {}: {e}", data.display());
        std::process::exit(2)
    });
    let mut hub =
        Hub::new(core).with_pairing(rcp::pair::Pairing::new(Box::new(|b: &mut [u8]| getrandom::fill(b).expect("random bytes from the system"))));
    hub = hub.with_store(Box::new(store));
    hub.epoch = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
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
    hub.game.poller = ovr;
    hub.game.lists = cfg!(feature = "ovr");
    let state = if sound { "missing" } else { "off" };
    for c in &channels {
        hub.output(*c, state, None, 0);
    }
    if let Some(g) = game {
        let Ok(Command::Match(op @ MatchOp::Game(_))) = rcp::line::parse(&format!("MATCH GAME {g}")).cmd else { exit_help() };
        hub.game.apply(&op).expect("a game id");
    }

    let locate: Box<dyn Locate> = match &index {
        Some(ix) => Box::new(ix.clone()),
        None => Box::new(rcp::sound::Folder(".".into())),
    };
    let (audio, reports) = if sound { start_sound(locate) } else { (Arc::new(|a: &rcp::core::Audio| eprintln!("audio: {a:?}")) as AudioOut, None) };
    for a in &restored {
        audio(a);
    }
    let shared = Shared::new(hub, audio).with_origins(config.rcp.origins.clone());
    // The watcher lasts as long as the server; what it sees goes to the hub.
    let _watch = index.map(|ix| {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let s = shared.clone();
        tokio::spawn(async move {
            while let Some(change) = rx.recv().await {
                let change: rcp::core::MediaChange = change;
                eprintln!("media: {} added, {} removed, {} renamed", change.added.len(), change.removed.len(), change.renamed.len());
                s.act(|hub, now| hub.media(&change, now)).await;
            }
        });
        media::watch(ix, move |change| {
            let _ = tx.send(change);
        })
        .map_err(|e| eprintln!("media: not watching the folder: {e}; restart to see new files"))
    });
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
    if [&tcp, &wsl].iter().any(|l| l.local_addr().is_ok_and(|a| !a.ip().is_loopback())) {
        eprintln!(
            "screens on other computers must pair: they ask for the PIN shown below (paired screens are in {})",
            data.join(rcp::state::SCREENS_FILE).display()
        );
    }
    if let Some(dir) = &web {
        eprintln!("the files in {} on http://{ws}/", dir.display());
    }
    let r = tokio::select! {
        r = serve(shared.clone(), tcp, wsl, web) => r,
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
type Reports = Option<tokio::sync::mpsc::UnboundedReceiver<rcp::sound::Report>>;
#[cfg(not(feature = "sound"))]
type Reports = Option<tokio::sync::mpsc::UnboundedReceiver<()>>;

/// The sound thread; what it reports comes back on the channel.
#[cfg(feature = "sound")]
fn start_sound(locate: Box<dyn Locate>) -> (AudioOut, Reports) {
    use rcp::sound::{Speakers, spawn};
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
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
fn start_sound(_locate: Box<dyn Locate>) -> (AudioOut, Reports) {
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
