//! rinkdj-engine: plays the music for a hockey game and serves every controller (Qt, web, phone, Stream Deck).

mod audio;
mod deck;
mod demo;
mod game;
mod model;
use rinkdj_store as save;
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
  --spotify-client-id ID
                  your Spotify app's Client ID (kept in DATA/spotify/app.json for later starts)
  --spotify-player browser|librespot
                  how Spotify plays (default browser: Spotify's web player, tapped into the mix)
  --spotify-window show the Spotify player's browser window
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
    spotify_client_id: Option<String>,
    spotify_player: spotify::PlayerKind,
    spotify_window: bool,
    deck: bool,
}

fn args() -> anyhow::Result<Args> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| ".".into());
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share")).join("rinkdj");
    let mut a = Args {
        listen: "0.0.0.0:7878".parse()?,
        data,
        web: None,
        demo: false,
        demo_audio: true,
        audio: true,
        spotify_sim: false,
        spotify_client_id: None,
        spotify_player: spotify::PlayerKind::Browser,
        spotify_window: false,
        deck: true,
    };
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
            "--spotify-client-id" => a.spotify_client_id = Some(it.next().context("--spotify-client-id needs your app's Client ID")?),
            "--spotify-window" => a.spotify_window = true,
            "--spotify-player" => {
                a.spotify_player = match it.next().as_deref() {
                    Some("browser") => spotify::PlayerKind::Browser,
                    Some("librespot") if cfg!(feature = "librespot") => spotify::PlayerKind::Librespot,
                    Some("librespot") => anyhow::bail!("this engine is built without librespot"),
                    _ => anyhow::bail!("--spotify-player takes browser or librespot"),
                }
            }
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
    // A damaged game.json does not stop the engine: it starts from the backup, or empty, and says so (#2).
    let mut warning = None;
    let loaded = if a.demo { save::Loaded::Missing } else { save::load::<game::Game>(&save) };
    let mut game = match loaded {
        save::Loaded::Ok(g) => {
            tracing::info!("loaded {}", save.display());
            g
        }
        save::Loaded::Recovered(g, why) => {
            warning = Some(why);
            g
        }
        save::Loaded::Broken(why) => {
            warning = Some(format!("{why}. Started with an empty game: load a saved session."));
            game::Game::new(Vec::new(), Vec::new())
        }
        save::Loaded::Missing => {
            let dir = a.data.join("demo");
            let g = demo::game(Some(&dir));
            if a.demo_audio {
                tracing::info!("generating demo audio in {} …", dir.display());
                let n = demo::generate(&g, &dir)?;
                tracing::info!("demo library ready ({n} files written)");
            }
            save::write_atomic(&save, serde_json::to_string_pretty(&g)?.as_bytes(), true)?;
            g
        }
    };
    game.out.clear();
    let dropped = game.check();
    if !dropped.is_empty() {
        tracing::warn!("{}: dropped {}, as it pointed at nothing", save.display(), dropped.join(", "));
    }
    let (fails_tx, fails) = tokio::sync::mpsc::unbounded_channel();
    let sp_dir = a.data.join("spotify");
    if let Some(id) = &a.spotify_client_id {
        spotify::save_client_id(&sp_dir, id).with_context(|| format!("cannot write {}", sp_dir.display()))?;
    }
    // The player's browser runs on this computer: it reaches the engine on the loopback address.
    let host = if a.listen.ip().is_unspecified() { std::net::IpAddr::from([127, 0, 0, 1]) } else { a.listen.ip() };
    let opts = spotify::Options {
        sim: a.spotify_sim,
        player: a.spotify_player,
        client_id: a.spotify_client_id.clone().or_else(|| spotify::saved_client_id(&sp_dir)),
        page: Some(format!("http://{}", SocketAddr::new(host, a.listen.port()))),
        window: a.spotify_window,
    };
    let spotify = spotify::Spotify::new(sp_dir, opts, fails_tx.clone());
    spotify.start();
    let (audio, health) = audio::Audio::start(a.audio, spotify.clone(), fails_tx);
    let store = sessions::Store::new(&a.data).with_context(|| format!("cannot create {}/sessions", a.data.display()))?;
    let app = server::App::new(game, audio, health, save, store, spotify.clone(), fails);
    if let Some(w) = warning {
        app.warn(w);
    }
    // Nothing plays by itself after a start: what was playing waits, cued (#9).
    app.cue_saved();
    tokio::spawn(app.clone().ticker());
    if a.deck {
        app.start_deck();
    }
    let web = web_dir(&a);
    let listener = tokio::net::TcpListener::bind(a.listen).await.with_context(|| format!("cannot listen on {}", a.listen))?;
    tracing::info!("controllers: ws://{}/ws · web client http://{}/ (from {})", a.listen, a.listen, web.display());
    // Stop on a signal without waiting for the controllers' WebSockets to close.
    tokio::select! {
        r = axum::serve(listener, server::router(app.clone(), web)) => r?,
        _ = stopped() => tracing::info!("stopping"),
    }
    app.flush();
    // The Spotify player's browser and its tap go with the engine.
    spotify.shutdown();
    tracing::info!("stopped");
    Ok(())
}

/// Ctrl-C, or SIGTERM from systemd.
async fn stopped() {
    let int = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("SIGTERM handler");
        tokio::select! {
            _ = int => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = int.await;
}
