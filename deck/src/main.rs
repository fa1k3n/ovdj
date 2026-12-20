//! rinkdj-deck: drives a Stream Deck XL as an RCP client (requirements/04-sd-stream-deck.md, SD-11 to SD-16).
//! The desktop app starts it when its Stream Deck setting is on; it also runs on its own, beside Companion.

use std::path::PathBuf;
use std::time::Duration;

use rinkdj_deck::helper::{self, Options, Status};
use rinkdj_deck::{Frame, KEYS, KeyFace, config, device};
use tokio::io::AsyncReadExt;
use tokio::sync::{mpsc, watch};

const USAGE: &str = "rinkdj-deck: drives a Stream Deck XL over RCP

Usage: rinkdj-deck [--rcp HOST:PORT] [--name NAME] [--config FILE] [--exit-with-stdin]

  --rcp              the RCP server (default 127.0.0.1:5270)
  --name             the name it says HELLO with (default deck-<hostname>)
  --config           its settings: skin, brightness, announce level (default ~/.config/rinkdj/deck.json)
  --exit-with-stdin  stop when stdin closes (the desktop app starts it so, so it never outlives the app)

Prints `rcp connected|disconnected` and `deck connected|disconnected` on stdout when they change; logs go to
stderr (RUST_LOG=debug for every line it sends).";

struct Args {
    rcp: String,
    name: String,
    config: PathBuf,
    stdin: bool,
}

fn args() -> Result<Args, String> {
    let mut a = Args { rcp: "127.0.0.1:5270".into(), name: helper::default_name(), config: config::default_file(), stdin: false };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = |what: &str| it.next().ok_or(format!("{what} needs a value"));
        match arg.as_str() {
            "--rcp" => {
                let v = value("--rcp")?;
                a.rcp = if v.contains(':') { v } else { format!("{v}:5270") };
            }
            "--name" => a.name = value("--name")?,
            "--config" => a.config = PathBuf::from(value("--config")?),
            "--exit-with-stdin" => a.stdin = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            "-V" | "--version" => {
                println!("rinkdj-deck {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            other => return Err(format!("unknown option {other}\n\n{USAGE}")),
        }
    }
    Ok(a)
}

#[tokio::main]
async fn main() {
    helper::init_logging();
    let a = match args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let cfg = config::Config::load(&a.config);
    let blank = Frame { keys: vec![KeyFace::default(); KEYS], skin: cfg.skin, brightness: cfg.brightness };
    let (frames, frames_rx) = watch::channel(blank.clone());
    let (events_tx, events) = mpsc::unbounded_channel();
    let (status_tx, mut status) = mpsc::unbounded_channel::<Status>();
    device::start(frames_rx, events_tx);
    tokio::spawn(async move {
        while let Some(s) = status.recv().await {
            println!("{s}");
        }
    });

    // Stop on SIGTERM, Ctrl+C, or stdin closing: the keys go blank first, so the deck does not show a stale state.
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("SIGTERM");
    let stdin = async {
        if a.stdin {
            let mut buf = [0u8; 256];
            let mut input = tokio::io::stdin();
            while matches!(input.read(&mut buf).await, Ok(n) if n > 0) {}
            tracing::info!("stdin closed");
        } else {
            std::future::pending::<()>().await;
        }
    };
    let opts = Options { addr: a.rcp, name: a.name, config: a.config };
    tokio::select! {
        _ = helper::run(opts, frames.clone(), events, status_tx) => {}
        _ = term.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
        _ = stdin => {}
    }
    frames.send_replace(blank);
    tokio::time::sleep(Duration::from_millis(300)).await;
}
