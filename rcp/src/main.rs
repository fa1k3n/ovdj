//! `rinkdj-rcp`: the RCP core behind a TCP port (5270), for trying the protocol by hand with `nc` or `telnet`.
//! The audio is fake: what the core asks of it is printed, and songs "play" by the clock. A few demo clips
//! stand in for the media folder until the scanner is built (#6).
//!
//! With `--ovr` (feature `ovr`) it follows a game on stats.swehockey.se: the one given with `--game ID`, or the
//! one a screen picks with `MATCH GAME ID`.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use rcp::core::{ClipInfo, Core};
use rcp::hub::{Hub, Id, Out};
use rcp::line::{Command, MatchOp};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::{Mutex, mpsc};

type Senders = Arc<Mutex<HashMap<Id, mpsc::UnboundedSender<Option<String>>>>>;

const HELP: &str = "rinkdj-rcp [--listen ADDR:PORT] [--ovr] [--game ID]  (default 127.0.0.1:5270)";

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mut listen = "127.0.0.1:5270".to_string();
    let mut ovr = false;
    let mut game = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--listen" => listen = args.next().unwrap_or_else(|| exit_help()),
            "--ovr" => ovr = true,
            "--game" => game = Some(args.next().unwrap_or_else(|| exit_help())),
            _ => exit_help(),
        }
    }
    let mut core = Core::new();
    for (clip, ms, title) in [
        ("goals/rock-the-rink", 95_000, "Rock the Rink"),
        ("goals/away-horn", 8_000, "Away horn"),
        ("pause/warmup-mix", 240_000, "Warm-up mix"),
        ("pause/organ-loop", 60_000, "Organ loop"),
        ("sfx/make-some-noise", 4_000, "Make some noise"),
    ] {
        core.media.insert(clip.into(), ClipInfo { length: ms, title: Some(title.into()), artist: None });
    }
    let mut hub = Hub::new(core);
    if let Some(g) = game {
        let Ok(Command::Match(op @ MatchOp::Game(_))) = rcp::line::parse(&format!("MATCH GAME {g}")).cmd else { exit_help() };
        hub.game.apply(&op).expect("a game id");
    }
    let hub = Arc::new(Mutex::new(hub));
    let senders: Senders = Arc::default();
    if ovr {
        follow(hub.clone(), senders.clone());
    }
    let t0 = Instant::now();
    let now = move || t0.elapsed().as_millis() as u64;

    {
        let (hub, senders) = (hub.clone(), senders.clone());
        tokio::spawn(async move {
            let mut every = tokio::time::interval(std::time::Duration::from_millis(50));
            loop {
                every.tick().await;
                let out = hub.lock().await.tick(now());
                send(out, &senders).await;
            }
        });
    }

    let listener = TcpListener::bind(&listen).await?;
    eprintln!("RCP on {listen}; the audio is fake");
    loop {
        tokio::select! {
            r = listener.accept() => {
                let (sock, peer) = r?;
                let (hub, senders) = (hub.clone(), senders.clone());
                tokio::spawn(async move {
                    let (rd, mut wr) = sock.into_split();
                    let (tx, mut rx) = mpsc::unbounded_channel::<Option<String>>();
                    let id = hub.lock().await.connect();
                    senders.lock().await.insert(id, tx);
                    eprintln!("#{id} {peer} connected");
                    let writer = tokio::spawn(async move {
                        while let Some(Some(line)) = rx.recv().await {
                            if wr.write_all(format!("{line}\r\n").as_bytes()).await.is_err() {
                                break;
                            }
                        }
                    });
                    let mut lines = BufReader::new(rd).lines();
                    while let Ok(Some(l)) = lines.next_line().await {
                        if l.trim().is_empty() {
                            continue;
                        }
                        let out = hub.lock().await.line(id, &l, now());
                        send(out, &senders).await;
                    }
                    hub.lock().await.disconnect(id);
                    senders.lock().await.remove(&id);
                    writer.abort();
                    eprintln!("#{id} disconnected");
                });
            }
            _ = tokio::signal::ctrl_c() => return Ok(()),
        }
    }
}

async fn send(out: Out, senders: &Senders) {
    for a in &out.audio {
        eprintln!("audio: {a:?}");
    }
    let s = senders.lock().await;
    for (id, line) in out.lines {
        if let Some(tx) = s.get(&id) {
            let _ = tx.send(Some(line));
        }
    }
    for id in out.close {
        if let Some(tx) = s.get(&id) {
            let _ = tx.send(None);
        }
    }
}

#[cfg(feature = "ovr")]
fn follow(hub: Arc<Mutex<Hub>>, senders: Senders) {
    let (tx, mut rx) = mpsc::unbounded_channel();
    tokio::spawn(rcp::ovr_fetch::run(hub, tx));
    tokio::spawn(async move {
        while let Some(out) = rx.recv().await {
            send(out, &senders).await;
        }
    });
    eprintln!("following OVR on {} every {} s", rcp::ovr_fetch::BASE, rcp::ovr_fetch::POLL.as_secs());
}

#[cfg(not(feature = "ovr"))]
fn follow(_: Arc<Mutex<Hub>>, _: Senders) {
    eprintln!("--ovr: built without OVR (cargo feature ovr)");
    std::process::exit(2)
}

fn exit_help() -> ! {
    eprintln!("{HELP}");
    std::process::exit(2)
}
