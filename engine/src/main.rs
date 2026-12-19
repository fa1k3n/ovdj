//! rinkdj-engine: plays the music for a hockey game and serves every controller (Qt, web, phone, Stream Deck).

mod audio;
mod deck;
mod demo;
mod game;
mod model;
mod server;
mod sessions;
mod spotify;

use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::Context;

const HELP: &str = "rinkdj-engine: plays the music for a hockey game and serves its controllers

Usage: rinkdj-engine [options]
  --listen ADDR   where controllers connect (default 0.0.0.0:7878)
  --data DIR      where the game is kept (default ~/.local/share/rinkdj)
  --web DIR       the web client to serve (default: clients/web next to the source, or share/rinkdj/web)
  --demo          start over from the demo library (its audio is generated once into DATA/demo)
  --no-audio      simulate playback instead of using the sound card
  --no-demo-audio with --demo: skip writing the demo's audio files (for tests)
  --spotify-sim   simulate Spotify: any login works and links give made-up tracks (for tests)
  --no-deck       don't look for a Stream Deck
  -h, --help      this text";

struct Args {
    listen: SocketAddr,
    data: PathBuf,
    web: Option<PathBuf>,
    demo: bool,
    demo_audio: bool,
    audio: bool,
    spotify_sim: bool,
    deck: bool,
}

fn args() -> anyhow::Result<Args> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| ".".into());
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share")).join("rinkdj");
    let mut a = Args { listen: "0.0.0.0:7878".parse()?, data, web: None, demo: false, demo_audio: true, audio: true, spotify_sim: false, deck: true };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        match x.as_str() {
            "--listen" => a.listen = it.next().context("--listen needs an address")?.parse().context("--listen")?,
            "--data" => a.data = it.next().context("--data needs a folder")?.into(),
            "--web" => a.web = Some(it.next().context("--web needs a folder")?.into()),
            "--demo" => a.demo = true,
            "--no-audio" => a.audio = false,
            "--no-demo-audio" => a.demo_audio = false,
            "--spotify-sim" => a.spotify_sim = true,
            "--no-deck" => a.deck = false,
            "-h" | "--help" => {
                println!("{HELP}");
                std::process::exit(0);
            }
            other => anyhow::bail!("unknown option {other}\n\n{HELP}"),
        }
    }
    Ok(a)
}

/// The web client: --web, else clients/web in the source tree, else share/rinkdj/web beside the binary.
fn web_dir(a: &Args) -> PathBuf {
    if let Some(w) = &a.web {
        return w.clone();
    }
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../clients/web");
    if src.join("index.html").exists() {
        return src;
    }
    std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("../share/rinkdj/web"))).unwrap_or(src)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_target(false).init();
    let a = args()?;
    std::fs::create_dir_all(&a.data).with_context(|| format!("cannot create {}", a.data.display()))?;
    let save = a.data.join("game.json");
    let game = match (a.demo, std::fs::read_to_string(&save)) {
        (false, Ok(s)) => {
            let mut g: game::Game = serde_json::from_str(&s).with_context(|| format!("cannot read {}", save.display()))?;
            g.out.clear();
            tracing::info!("loaded {}", save.display());
            g
        }
        _ => {
            let dir = a.data.join("demo");
            let g = demo::game(Some(&dir));
            if a.demo_audio {
                tracing::info!("generating demo audio in {} …", dir.display());
                let n = demo::generate(&g, &dir)?;
                tracing::info!("demo library ready ({n} files written)");
            }
            std::fs::write(&save, serde_json::to_string_pretty(&g)?)?;
            g
        }
    };
    let (fails_tx, fails) = tokio::sync::mpsc::unbounded_channel();
    let spotify = spotify::Spotify::new(a.data.join("spotify"), a.spotify_sim, fails_tx);
    spotify.start();
    let audio = audio::Audio::start(a.audio, spotify.clone());
    let store = sessions::Store::new(&a.data).with_context(|| format!("cannot create {}/sessions", a.data.display()))?;
    let app = server::App::new(game, audio, save, store, spotify, fails);
    app.resume_playback();
    tokio::spawn(app.clone().ticker());
    if a.deck {
        app.start_deck();
    }
    let web = web_dir(&a);
    let listener = tokio::net::TcpListener::bind(a.listen).await.with_context(|| format!("cannot listen on {}", a.listen))?;
    tracing::info!("controllers: ws://{}/ws · web client http://{}/ (from {})", a.listen, a.listen, web.display());
    axum::serve(listener, server::router(app, web)).await?;
    Ok(())
}
