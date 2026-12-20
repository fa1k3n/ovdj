//! `rinkdj-rcp`: the RCP core behind TCP (5270, try it with `nc` or `telnet`) and WebSocket (5271, `/rcp`).
//! Without `--sound` the audio is fake: what the core asks of it is printed, and songs "play" by the clock.
//! Without `--media` a few demo clips stand in for the media folder until the scanner is built (#6).
//!
//! With the `spotify` feature, `spotify:track:…` clips play through Spotify's web player in a browser the server
//! starts (with `--sound`), and the SPOTIFY commands log in and look up links. The login is kept in DATA/spotify,
//! as the engine keeps it, so a login made with the engine works here too.
//!
//! With `--ovr` (feature `ovr`) it follows a game on stats.swehockey.se: the one given with `--game ID`, or the
//! one a screen picks with `MATCH GAME ID`.

use std::path::PathBuf;
use std::sync::Arc;

use rcp::core::{ClipInfo, Core};
use rcp::hub::Hub;
use rcp::line::{Command, MatchOp};
use rcp::server::{AudioOut, Shared, serve_with};
use tokio::net::TcpListener;

const HELP: &str = "rinkdj-rcp [--listen ADDR:PORT] [--ws ADDR:PORT] [--sound] [--media DIR] [--ovr] [--game ID]
           [--data DIR] [--spotify-sim] [--spotify-client-id ID] [--spotify-window]
  --listen  RCP over TCP (default 127.0.0.1:5270)
  --ws      RCP over WebSocket, path /rcp (default 127.0.0.1:5271)
  --sound   play through the default sound output (needs the `sound` feature)
  --media   clips are the files in DIR: \"goals/a\" is DIR/goals/a.mp3 (or .flac .ogg .wav .m4a .opus)
  --ovr     follow a game on stats.swehockey.se (needs the `ovr` feature)
  --game    the game to follow, its id on the site (or a screen sends MATCH GAME ID)
  --data    where the Spotify login is kept, in DATA/spotify (default ~/.local/share/rinkdj, as the engine)
  --spotify-sim        simulate Spotify: any login works and links give made-up tracks (needs the `spotify` feature)
  --spotify-client-id  your Spotify app's Client ID (kept in DATA/spotify/app.json for later starts)
  --spotify-window     show the Spotify player's browser window";

/// The Spotify options.
#[derive(Default)]
struct Sp {
    sim: bool,
    client_id: Option<String>,
    window: bool,
    data: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let (mut listen, mut ws, mut sound, mut media) = ("127.0.0.1:5270".to_string(), "127.0.0.1:5271".to_string(), false, None::<PathBuf>);
    let (mut ovr, mut game) = (false, None);
    let mut sp = Sp::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--listen" => listen = args.next().unwrap_or_else(|| exit_help()),
            "--ws" => ws = args.next().unwrap_or_else(|| exit_help()),
            "--sound" => sound = true,
            "--media" => media = Some(args.next().unwrap_or_else(|| exit_help()).into()),
            "--ovr" => ovr = true,
            "--game" => game = Some(args.next().unwrap_or_else(|| exit_help())),
            "--data" => sp.data = Some(args.next().unwrap_or_else(|| exit_help()).into()),
            "--spotify-sim" => sp.sim = true,
            "--spotify-client-id" => sp.client_id = Some(args.next().unwrap_or_else(|| exit_help())),
            "--spotify-window" => sp.window = true,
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
    let mut hub = Hub::new(core);
    let state = if sound { "missing" } else { "off" };
    for c in &channels {
        hub.output(*c, state, None, 0);
    }
    if let Some(g) = game {
        let Ok(Command::Match(op @ MatchOp::Game(_))) = rcp::line::parse(&format!("MATCH GAME {g}")).cmd else { exit_help() };
        hub.game.apply(&op).expect("a game id");
    }

    if (sp.sim || sp.client_id.is_some() || sp.window) && !cfg!(feature = "spotify") {
        eprintln!("--spotify-…: this rinkdj-rcp is built without the `spotify` feature");
        std::process::exit(2);
    }
    let player = start_spotify(&sp, &ws);
    let (audio, reports) = if sound {
        start_sound(media.clone(), sp_ref(&player))
    } else {
        (Arc::new(|a: &rcp::core::Audio| eprintln!("audio: {a:?}")) as AudioOut, None)
    };
    let shared = Shared::new(hub, audio);
    let spotify = sp_ref(&player);
    let more = spotify_edge(&shared, player);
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
        r = serve_with(shared, tcp, wsl, more) => r,
        _ = tokio::signal::ctrl_c() => Ok(()),
    };
    // The Spotify player's browser and its tap go with the server.
    shutdown(spotify);
    r
}

#[cfg(feature = "spotify")]
type SpRef = Option<Arc<spotify::Spotify>>;
#[cfg(not(feature = "spotify"))]
type SpRef = Option<()>;

#[cfg(feature = "spotify")]
fn sp_ref(p: &Player) -> SpRef {
    p.as_ref().map(|(sp, _)| sp.clone())
}
#[cfg(not(feature = "spotify"))]
fn sp_ref(_p: &Player) -> SpRef {
    None
}

#[cfg(feature = "spotify")]
fn shutdown(sp: SpRef) {
    if let Some(sp) = sp {
        sp.shutdown();
    }
}
#[cfg(not(feature = "spotify"))]
fn shutdown(_sp: SpRef) {}

#[cfg(feature = "spotify")]
type Player = Option<(Arc<spotify::Spotify>, tokio::sync::mpsc::UnboundedReceiver<spotify::Failure>)>;
#[cfg(not(feature = "spotify"))]
type Player = Option<()>;

/// Spotify, logged in with the login kept from last time. Its player page is served on the WebSocket's port.
#[cfg(feature = "spotify")]
fn start_spotify(o: &Sp, ws: &str) -> Player {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| ".".into());
    let data = o
        .data
        .clone()
        .unwrap_or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share")).join("rinkdj"));
    let dir = data.join("spotify");
    if let Some(id) = &o.client_id {
        if let Err(e) = spotify::save_client_id(&dir, id) {
            eprintln!("cannot write {}: {e}", dir.display());
            std::process::exit(2);
        }
    }
    // The player's browser runs on this computer: it reaches the server on the loopback address.
    let addr: std::net::SocketAddr = ws.parse().unwrap_or_else(|_| exit_help());
    let host = if addr.ip().is_unspecified() { std::net::IpAddr::from([127, 0, 0, 1]) } else { addr.ip() };
    let opts = spotify::Options {
        sim: o.sim,
        player: spotify::PlayerKind::Browser,
        client_id: o.client_id.clone().or_else(|| spotify::saved_client_id(&dir)),
        page: Some(format!("http://{}", std::net::SocketAddr::new(host, addr.port()))),
        window: o.window,
    };
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let sp = spotify::Spotify::new(dir, opts, tx);
    sp.start();
    eprintln!("spotify: {}{}", sp.status().state, if o.sim { " (simulated)" } else { "" });
    Some((sp, rx))
}

#[cfg(not(feature = "spotify"))]
fn start_spotify(_o: &Sp, _ws: &str) -> Player {
    None
}

#[cfg(feature = "spotify")]
fn spotify_edge(s: &Shared, p: Player) -> axum::Router {
    let Some((sp, fails)) = p else { return axum::Router::new() };
    rcp::spotify_edge::start(s, sp.clone(), fails);
    rcp::spotify_edge::routes(sp)
}

#[cfg(not(feature = "spotify"))]
fn spotify_edge(_s: &Shared, _p: Player) -> axum::Router {
    axum::Router::new()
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
fn start_sound(media: Option<PathBuf>, player: SpRef) -> (AudioOut, Reports) {
    use rcp::sound::{Folder, Speakers, spawn};
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let locate = Box::new(Folder(media.unwrap_or_else(|| ".".into())));
    #[cfg(feature = "spotify")]
    let speakers = { move || player.map(Speakers::with_spotify).unwrap_or_default() };
    #[cfg(not(feature = "spotify"))]
    let speakers = {
        let _ = player;
        Speakers::default
    };
    let h = spawn(speakers, locate, move |r| {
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
fn start_sound(_media: Option<PathBuf>, _player: SpRef) -> (AudioOut, Reports) {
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
