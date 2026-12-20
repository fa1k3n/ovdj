//! `rinkdj-rcp`: the RCP core behind a TCP port (5270), for trying the protocol by hand with `nc` or `telnet`.
//! The audio is fake: what the core asks of it is printed, and songs "play" by the clock. The clips come from
//! the media folder (`--media` or `rinkdj.toml`), watched for changes; without one, a few demo clips.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use rcp::config::Config;
use rcp::core::{ClipInfo, Core, MediaChange};
use rcp::media::{self, MediaIndex};
use rcp::hub::{Hub, Id, Out};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::{Mutex, mpsc};

type Senders = Arc<Mutex<HashMap<Id, mpsc::UnboundedSender<Option<String>>>>>;

const HELP: &str = "rinkdj-rcp [--config FILE] [--media DIR] [--data DIR] [--listen ADDR:PORT]
  --config FILE      settings (see rinkdj.example.toml); the options below override it
  --media DIR        the media folder; without one, a few demo clips
  --data DIR         where the media index is cached (default ~/.local/share/rinkdj)
  --listen ADDR:PORT the RCP TCP port (default 127.0.0.1:5270)";

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let (mut config_file, mut media_dir, mut data_dir, mut listen) = (None, None, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| exit_help());
        match a.as_str() {
            "--config" => config_file = Some(PathBuf::from(value())),
            "--media" => media_dir = Some(PathBuf::from(value())),
            "--data" => data_dir = Some(PathBuf::from(value())),
            "--listen" => listen = Some(value()),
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

    let mut core = Core::new();
    let (media_tx, mut media_rx) = mpsc::unbounded_channel::<MediaChange>();
    // Kept alive for as long as the server runs; the sound edge will ask it for files.
    let mut _watch = None;
    if let Some(root) = &config.paths.media {
        if !root.is_dir() {
            eprintln!("the media folder {} is not a folder", root.display());
            std::process::exit(2);
        }
        let mut index = MediaIndex::open(root, config.data().as_deref());
        index.scan();
        core.media = index.clips();
        core.missing = index.missing().map(String::from).collect();
        eprintln!("media: {} clips in {} ({} files read, the rest from the cache)", core.media.len(), root.display(), index.reads);
        let index = Arc::new(std::sync::Mutex::new(index));
        let watcher = media::watch(index.clone(), move |change| {
            let _ = media_tx.send(change);
        });
        match watcher {
            Ok(w) => _watch = Some((w, index)),
            Err(e) => eprintln!("media: not watching {}: {e}; restart to see new files", root.display()),
        }
    } else {
        demo(&mut core);
    }
    let hub = Arc::new(Mutex::new(Hub::new(core)));
    let senders: Senders = Arc::default();
    let t0 = Instant::now();
    let now = move || t0.elapsed().as_millis() as u64;

    {
        let (hub, senders) = (hub.clone(), senders.clone());
        tokio::spawn(async move {
            while let Some(change) = media_rx.recv().await {
                eprintln!("media: {} added, {} removed, {} renamed", change.added.len(), change.removed.len(), change.renamed.len());
                let out = hub.lock().await.media(&change, now());
                send(out, &senders).await;
            }
        });
    }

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

/// A few clips to try RCP with when there is no media folder.
fn demo(core: &mut Core) {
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

fn exit_help() -> ! {
    eprintln!("{HELP}");
    std::process::exit(2)
}
