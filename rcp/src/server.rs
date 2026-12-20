//! The network edges (feature `server`): RCP over TCP (5270, a line per line) and over WebSocket (5271, path
//! `/rcp`, a text message holds one or more complete lines). Both share one hub, so a screen on one sees the
//! events of a screen on the other. With a web folder, the WebSocket port also serves its files (`/` is its
//! `index.html`), so a browser screen loads from the server it talks to.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use axum::routing::get;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::{Mutex, mpsc};

use crate::core::Audio;
use crate::hub::{Hub, Id, Job, Out};

/// A connection's lines for one turn; `None` closes it.
type Tx = mpsc::UnboundedSender<Option<Vec<String>>>;

/// Where the audio instructions go: the sound edge, or a print.
pub type AudioOut = Arc<dyn Fn(&Audio) + Send + Sync>;

/// Where the hub's Spotify jobs go: the Spotify edge, which answers through [`Hub::spotify_done`].
pub type JobOut = Arc<dyn Fn(Job) + Send + Sync>;

/// The hub and the connections, shared by every edge.
#[derive(Clone)]
pub struct Shared {
    hub: Arc<Mutex<Hub>>,
    senders: Arc<std::sync::Mutex<HashMap<Id, Tx>>>,
    audio: AudioOut,
    jobs: Arc<std::sync::OnceLock<JobOut>>,
    t0: Instant,
}

impl Shared {
    pub fn new(hub: Hub, audio: AudioOut) -> Shared {
        Shared { hub: Arc::new(Mutex::new(hub)), senders: Arc::default(), audio, jobs: Arc::default(), t0: Instant::now() }
    }

    /// Where the Spotify jobs go, once (the Spotify edge). Without it the hub makes none: Spotify is `off`.
    pub fn set_jobs(&self, f: JobOut) {
        let _ = self.jobs.set(f);
    }

    /// The hub's clock, in ms.
    pub fn now(&self) -> u64 {
        self.t0.elapsed().as_millis() as u64
    }

    /// Run something on the hub and send what comes out. The hub stays locked until it is sent, so the audio
    /// instructions and every screen's lines go out in the order the hub made them.
    pub async fn act(&self, f: impl FnOnce(&mut Hub, u64) -> Out) {
        let mut hub = self.hub.lock().await;
        let out = f(&mut hub, self.now());
        for a in &out.audio {
            (self.audio)(a);
        }
        for j in out.jobs {
            match self.jobs.get() {
                Some(f) => f(j),
                None => eprintln!("spotify: no Spotify edge for {:?}", j.op),
            }
        }
        let senders = self.senders.lock().unwrap_or_else(|p| p.into_inner());
        let mut each: Vec<(Id, Vec<String>)> = Vec::new();
        for (id, line) in out.lines {
            match each.iter_mut().find(|(i, _)| *i == id) {
                Some((_, v)) => v.push(line),
                None => each.push((id, vec![line])),
            }
        }
        for (id, lines) in each {
            if let Some(tx) = senders.get(&id) {
                let _ = tx.send(Some(lines));
            }
        }
        for id in out.close {
            if let Some(tx) = senders.get(&id) {
                let _ = tx.send(None);
            }
        }
    }

    async fn connect(&self) -> (Id, mpsc::UnboundedReceiver<Option<Vec<String>>>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let id = self.hub.lock().await.connect();
        self.senders.lock().unwrap_or_else(|p| p.into_inner()).insert(id, tx);
        (id, rx)
    }

    async fn disconnect(&self, id: Id) {
        self.hub.lock().await.disconnect(id);
        self.senders.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    }

    /// Lines from a screen, one at a time; empty lines are skipped.
    async fn lines(&self, id: Id, text: &str) {
        for l in text.split('\n').map(|l| l.trim_end_matches('\r')).filter(|l| !l.trim().is_empty()) {
            // `MATCH GAMES` reads the site first, outside the hub, unless the list is fresh.
            #[cfg(feature = "ovr")]
            crate::ovr_fetch::before_line(self, l).await;
            self.act(|hub, now| hub.line(id, l, now)).await;
        }
    }
}

/// Serve RCP on both listeners until the process ends: TCP, WebSocket, and the clock (every 50 ms). With `web`,
/// the WebSocket port serves that folder's files on every path but `/rcp`.
pub async fn serve(s: Shared, tcp: TcpListener, ws: TcpListener, web: Option<PathBuf>) -> std::io::Result<()> {
    serve_with(s, tcp, ws, web, Router::new()).await
}

/// As [`serve`], with more routes on the WebSocket's port (Spotify's player page).
pub async fn serve_with(s: Shared, tcp: TcpListener, ws: TcpListener, web: Option<PathBuf>, more: Router) -> std::io::Result<()> {
    {
        let s = s.clone();
        tokio::spawn(async move {
            let mut every = tokio::time::interval(Duration::from_millis(50));
            loop {
                every.tick().await;
                s.act(|hub, now| hub.tick(now)).await;
            }
        });
    }
    let mut app = Router::new().route("/rcp", get(upgrade));
    if let Some(dir) = web {
        app = app.fallback_service(tower_http::services::ServeDir::new(dir));
    }
    let app = app.with_state(s.clone()).merge(more);
    tokio::spawn(async move {
        if let Err(e) = axum::serve(ws, app).await {
            eprintln!("websocket: {e}");
        }
    });
    loop {
        let (sock, peer) = tcp.accept().await?;
        let s = s.clone();
        tokio::spawn(async move {
            let (rd, mut wr) = sock.into_split();
            let (id, mut rx) = s.connect().await;
            eprintln!("#{id} {peer} connected (TCP)");
            let writer = tokio::spawn(async move {
                while let Some(Some(lines)) = rx.recv().await {
                    let text: String = lines.iter().map(|l| format!("{l}\r\n")).collect();
                    if wr.write_all(text.as_bytes()).await.is_err() {
                        break;
                    }
                }
                // Closed by the hub (BYE, takeover): the reader ends when the socket does.
                let _ = wr.shutdown().await;
            });
            let mut lines = BufReader::new(rd).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                s.lines(id, &l).await;
            }
            s.disconnect(id).await;
            writer.abort();
            eprintln!("#{id} disconnected");
        });
    }
}

async fn upgrade(ws: WebSocketUpgrade, State(s): State<Shared>) -> Response {
    ws.on_upgrade(move |sock| websocket(s, sock))
}

/// One screen over WebSocket: what the hub has for it goes out as one text message per turn.
async fn websocket(s: Shared, mut sock: WebSocket) {
    let (id, mut rx) = s.connect().await;
    eprintln!("#{id} connected (WebSocket)");
    loop {
        tokio::select! {
            m = sock.recv() => match m {
                Some(Ok(Message::Text(t))) => s.lines(id, t.as_str()).await,
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                Some(Ok(_)) => {} // ping, pong and binary: nothing for RCP
            },
            l = rx.recv() => match l {
                Some(Some(lines)) => {
                    let text: String = lines.iter().map(|l| format!("{l}\r\n")).collect();
                    if sock.send(Message::Text(text.into())).await.is_err() {
                        break;
                    }
                }
                _ => {
                    let _ = sock.send(Message::Close(None)).await;
                    break;
                }
            },
        }
    }
    s.disconnect(id).await;
    eprintln!("#{id} disconnected");
}
