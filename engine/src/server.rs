//! The API: a WebSocket at /ws for every controller, and the web client's files at /.
//! See docs/protocol.md.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::IntoResponse;
use axum::routing::get;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::{broadcast, mpsc};
use tower_http::services::ServeDir;

use crate::audio::Audio;
use crate::game::{Command, Effect, Game};
use crate::sessions::{self, Store};

pub const PROTOCOL: u32 = 1;

pub struct App {
    game: Mutex<Game>,
    tx: broadcast::Sender<String>,
    audio: Audio,
    save: PathBuf,
    store: Store,
}

/// Commands about saved sessions (requirements/01-se-sessions.md).
#[derive(Deserialize, Debug)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum SessionCmd {
    /// Save as `name`, or under the current session's name. Another session of that name is replaced only with `overwrite` (SE-13).
    SessionSave {
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        overwrite: bool,
    },
    /// Load a session, to continue it (SE-04) or as a new game (SE-05).
    SessionLoad {
        name: String,
        #[serde(default)]
        fresh: bool,
    },
    SessionDelete { name: String },
}

#[derive(Serialize)]
struct StateMsg<'a> {
    #[serde(rename = "type")]
    ty: &'static str,
    #[serde(flatten)]
    game: &'a Game,
}

impl App {
    pub fn new(game: Game, audio: Audio, save: PathBuf, store: Store) -> Arc<App> {
        let (tx, _) = broadcast::channel(64);
        Arc::new(App { game: Mutex::new(game), tx, audio, save, store })
    }

    fn sessions_msg(&self) -> String {
        json!({"type": "sessions", "list": self.store.list()}).to_string()
    }

    /// Save, load or delete a session; tell everyone. Returns a message for the client that asked.
    fn session(&self, cmd: SessionCmd) -> Option<String> {
        let err = |text: String| Some(json!({"type": "error", "text": text}).to_string());
        let toast = match cmd {
            SessionCmd::SessionSave { name, overwrite } => {
                let mut g = self.game.lock().unwrap();
                let Some(name) = name.or_else(|| g.session.clone()) else { return err("Give the session a name".into()) };
                let name = match sessions::check_name(&name) { Ok(n) => n, Err(e) => return err(e) };
                if !overwrite && self.store.taken(&name, g.session.as_deref()) {
                    return Some(json!({"type": "error", "code": "exists", "name": name, "text": format!("A session called {name} exists. Save again to replace it.")}).to_string());
                }
                g.session = Some(name.clone());
                g.dirty = false;
                if let Err(e) = self.store.save(&name, &g) {
                    return err(format!("Cannot save {name}: {e}"));
                }
                format!("Saved {name}")
            }
            SessionCmd::SessionLoad { name, fresh } => {
                let mut loaded = match self.store.load(&name) { Ok(g) => g, Err(e) => return err(e) };
                self.audio.send(Effect::Stop);
                if fresh {
                    loaded.new_game();
                    loaded.out.clear();
                    loaded.toast = None;
                }
                loaded.session = Some(name.clone());
                loaded.dirty = false;
                *self.game.lock().unwrap() = loaded;
                if !fresh {
                    self.resume_playback();
                }
                if fresh { format!("{name}: new game") } else { format!("Loaded {name}") }
            }
            SessionCmd::SessionDelete { name } => {
                if let Err(e) = self.store.delete(&name) {
                    return err(e);
                }
                let mut g = self.game.lock().unwrap();
                if g.session.as_deref() == Some(name.as_str()) {
                    g.session = None;
                    g.dirty = true;
                }
                format!("Deleted {name}")
            }
        };
        self.publish();
        let _ = self.tx.send(self.sessions_msg());
        Some(json!({"type": "toast", "text": toast}).to_string())
    }

    /// Tell everyone the state, and keep it on disk.
    fn publish(&self) {
        let (msg, json) = {
            let g = self.game.lock().unwrap();
            (Self::state_msg(&g), serde_json::to_string_pretty(&*g).ok())
        };
        let _ = self.tx.send(msg);
        if let Some(j) = json {
            self.write(j);
        }
    }

    fn state_msg(g: &Game) -> String {
        serde_json::to_string(&StateMsg { ty: "state", game: g }).expect("state")
    }

    /// Send the game's queued effects to the audio thread.
    fn drain(&self, g: &mut Game) {
        for e in g.out.drain(..) {
            self.audio.send(e);
        }
    }

    /// Start whatever the loaded game says is playing.
    pub fn resume_playback(&self) {
        let mut g = self.game.lock().unwrap();
        if let Some(n) = g.now.clone() {
            let t = g.track(&n).clone();
            self.audio.send(crate::game::Effect::Play { src: t.src, path: t.path, title: t.t, start: n.pos });
            if n.paused {
                self.audio.send(crate::game::Effect::Pause);
            }
        }
        g.out.clear();
    }

    /// Apply a client's command; tell everyone the new state and keep it on disk. Returns a message for that client.
    fn apply(&self, cmd: Command) -> Option<String> {
        let (msg, toast, json) = {
            let mut g = self.game.lock().unwrap();
            let res = g.apply(cmd);
            if res.is_ok() {
                g.dirty = true;
            }
            self.drain(&mut g);
            let toast = match res {
                Err(e) => Some(json!({"type": "error", "text": e}).to_string()),
                Ok(()) => g.toast.take().map(|t| json!({"type": "toast", "text": t}).to_string()),
            };
            (Self::state_msg(&g), toast, serde_json::to_string_pretty(&*g).ok())
        };
        let _ = self.tx.send(msg);
        if let Some(j) = json {
            self.write(j);
        }
        toast
    }

    fn write(&self, json: String) {
        let tmp = self.save.with_extension("json.tmp");
        if let Err(e) = std::fs::write(&tmp, json).and_then(|_| std::fs::rename(&tmp, &self.save)) {
            tracing::warn!("cannot save {}: {e}", self.save.display());
        }
    }

    /// Move time on: the playhead, fades and the clock. Ticks go out five times a second.
    pub async fn ticker(self: Arc<App>) {
        let mut iv = tokio::time::interval(Duration::from_millis(100));
        let mut last = Instant::now();
        let mut n = 0u64;
        loop {
            iv.tick().await;
            let dt = last.elapsed().as_secs_f64();
            last = Instant::now();
            n += 1;
            let (state, tick, toast, json) = {
                let mut g = self.game.lock().unwrap();
                let changed = g.tick(dt);
                self.drain(&mut g);
                let toast = g.toast.take();
                let tick = json!({"type": "tick", "pos": g.now.as_ref().map(|x| x.pos), "fade": g.now.as_ref().map(|x| x.fade), "clock": g.clock}).to_string();
                (changed.then(|| Self::state_msg(&g)), tick, toast, changed.then(|| serde_json::to_string_pretty(&*g).ok()).flatten())
            };
            if let Some(s) = state {
                let _ = self.tx.send(s);
            } else if n % 2 == 0 {
                let _ = self.tx.send(tick);
            }
            if let Some(t) = toast {
                let _ = self.tx.send(json!({"type": "toast", "text": t}).to_string());
            }
            if let Some(j) = json {
                self.write(j);
            }
        }
    }
}

pub fn router(app: Arc<App>, web: PathBuf) -> Router {
    Router::new()
        .route("/ws", get(ws))
        .route("/health", get(|| async { "ok" }))
        .fallback_service(ServeDir::new(web))
        .with_state(app)
}

async fn ws(ws: WebSocketUpgrade, State(app): State<Arc<App>>) -> impl IntoResponse {
    ws.on_upgrade(move |sock| client(sock, app))
}

async fn client(sock: WebSocket, app: Arc<App>) {
    let (mut sink, mut stream) = sock.split();
    let mut all = app.tx.subscribe();
    let (own_tx, mut own) = mpsc::unbounded_channel::<String>();
    let hello = json!({"type": "hello", "protocol": PROTOCOL, "engine": env!("CARGO_PKG_VERSION")}).to_string();
    let state = App::state_msg(&app.game.lock().unwrap());
    let list = app.sessions_msg();
    if sink.send(Message::Text(hello.into())).await.is_err()
        || sink.send(Message::Text(state.into())).await.is_err()
        || sink.send(Message::Text(list.into())).await.is_err()
    {
        return;
    }
    tracing::info!("controller connected");
    let out = tokio::spawn(async move {
        loop {
            let m = tokio::select! {
                m = all.recv() => match m {
                    Ok(m) => m,
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                },
                m = own.recv() => match m { Some(m) => m, None => break },
            };
            if sink.send(Message::Text(m.into())).await.is_err() {
                break;
            }
        }
    });
    while let Some(Ok(msg)) = stream.next().await {
        let Message::Text(text) = msg else { continue };
        let is_session = serde_json::from_str::<serde_json::Value>(text.as_str())
            .ok()
            .and_then(|v| v.get("cmd").and_then(|c| c.as_str()).map(|c| c.starts_with("session_")))
            .unwrap_or(false);
        let reply = if is_session {
            match serde_json::from_str::<SessionCmd>(text.as_str()) {
                Ok(cmd) => app.session(cmd),
                Err(e) => Some(json!({"type": "error", "text": format!("bad command: {e}")}).to_string()),
            }
        } else {
            match serde_json::from_str::<Command>(text.as_str()) {
                Ok(cmd) => app.apply(cmd),
                Err(e) => Some(json!({"type": "error", "text": format!("bad command: {e}")}).to_string()),
            }
        };
        if let Some(r) = reply {
            let _ = own_tx.send(r);
        }
    }
    out.abort();
    tracing::info!("controller disconnected");
}
