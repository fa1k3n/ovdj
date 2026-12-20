//! The API: a WebSocket at /ws for every controller, and the web client's files at /.
//! See docs/protocol.md.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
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
use tokio::sync::{broadcast, mpsc, watch};
use tower_http::services::ServeDir;

use crate::audio::{Audio, Health, Output};
use crate::deck::{Deck, DeckCmd, Press};
use crate::game::{Command, Effect, Game};
use crate::sessions::{self, Store};
use crate::spotify::{self, Failure, Spotify};

pub const PROTOCOL: u32 = 1;

pub struct App {
    game: Mutex<Game>,
    tx: broadcast::Sender<String>,
    audio: Audio,
    /// How the sound output is (#1).
    health: watch::Receiver<Health>,
    /// The one writer of game.json (#2).
    saver: crate::save::Saver,
    /// Something every screen must hear about when it connects, such as a damaged game.json (#2).
    warning: Mutex<Option<String>>,
    /// When the ticker last ran, in ms since `born`: /health fails when it stops (#3).
    beat: AtomicU64,
    born: Instant,
    store: Store,
    spotify: Arc<Spotify>,
    /// The Stream Deck's keys and settings (requirements/04-sd-stream-deck.md).
    deck: Deck,
}

/// Commands about Spotify, and adding tracks from a link (requirements/03-sp-spotify.md).
#[derive(Deserialize, Debug)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum SpotifyCmd {
    /// Begin a login: everyone gets the sign-in page in the spotify message (SP-03).
    SpotifyLogin,
    /// Finish it with the address the browser ended up at.
    SpotifyCode {
        url: String,
    },
    SpotifyLogout,
    /// Add a Spotify track, album or playlist to a slot, or to the queue without a slot (SP-06, SP-07).
    AddLink {
        #[serde(default)]
        slot: Option<String>,
        link: String,
    },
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
    SessionDelete {
        name: String,
    },
}

#[derive(Serialize)]
struct StateMsg<'a> {
    #[serde(rename = "type")]
    ty: &'static str,
    #[serde(flatten)]
    game: &'a Game,
}

impl App {
    pub fn new(
        game: Game,
        audio: Audio,
        health: watch::Receiver<Health>,
        save: PathBuf,
        store: Store,
        spotify: Arc<Spotify>,
        fails: mpsc::UnboundedReceiver<Failure>,
    ) -> Arc<App> {
        let (tx, _) = broadcast::channel(64);
        let deck = Deck::new(&game, Some(save.with_file_name("deck.json")));
        let saver = crate::save::Saver::new(save, |e| tracing::warn!("{e}"));
        let app = Arc::new(App {
            game: Mutex::new(game),
            tx,
            audio,
            health: health.clone(),
            saver,
            warning: Mutex::new(None),
            beat: AtomicU64::new(0),
            born: Instant::now(),
            store,
            spotify,
            deck,
        });
        tokio::spawn(app.clone().spotify_news(fails));
        tokio::spawn(app.clone().audio_news(health));
        app
    }

    /// Tell every screen now and on connect, for as long as the engine runs.
    pub fn warn(&self, text: String) {
        tracing::error!("{text}");
        let msg = json!({"type": "error", "code": "warning", "text": text}).to_string();
        let _ = self.tx.send(msg.clone());
        *self.warning.lock().unwrap() = Some(msg);
    }

    /// Write the last snapshot of the game before the engine stops.
    pub fn flush(&self) {
        self.saver.flush();
    }

    fn audio_msg(h: &Health) -> String {
        let mut v = serde_json::to_value(h).expect("health");
        v["type"] = "audio".into();
        v.to_string()
    }

    /// Tell everyone how the sound output is (#1), and when a device comes back, start what should be playing.
    async fn audio_news(self: Arc<App>, mut health: watch::Receiver<Health>) {
        let mut before = health.borrow().clone();
        while health.changed().await.is_ok() {
            let now = health.borrow_and_update().clone();
            let _ = self.tx.send(Self::audio_msg(&now));
            // Back after a failed try (not the first opening at start, which plays what is queued already).
            if now.output == Output::Ok && before.output != Output::Ok && before.error.is_some() {
                tracing::info!("audio: the output is back; restarting what should be playing");
                self.resume_playback();
            }
            before = now;
        }
    }

    /// For /health: fails when the game can no longer be locked or the ticker has stopped (#3).
    pub fn health(&self) -> (axum::http::StatusCode, String) {
        use axum::http::StatusCode;
        if self.game.is_poisoned() {
            return (StatusCode::SERVICE_UNAVAILABLE, "the game state is poisoned by a panic".into());
        }
        let age = (self.born.elapsed().as_millis() as u64).saturating_sub(self.beat.load(Ordering::Relaxed));
        if age > 5_000 {
            return (StatusCode::SERVICE_UNAVAILABLE, format!("the ticker has not run for {} s", age / 1000));
        }
        match self.health.borrow().output {
            Output::Ok | Output::Off => (StatusCode::OK, "ok".into()),
            o => (StatusCode::OK, format!("ok, but the sound output is {}", serde_json::to_value(o).unwrap_or_default().as_str().unwrap_or("?"))),
        }
    }

    fn spotify_msg(&self) -> String {
        let mut v = serde_json::to_value(self.spotify.status()).expect("status");
        v["type"] = "spotify".into();
        v.to_string()
    }

    /// Tell everyone when Spotify's status changes (SP-05), and go on past tracks that cannot play (SP-08).
    async fn spotify_news(self: Arc<App>, mut fails: mpsc::UnboundedReceiver<Failure>) {
        let mut status = self.spotify.watch();
        loop {
            tokio::select! {
                c = status.changed() => {
                    if c.is_err() { break }
                    let _ = self.tx.send(self.spotify_msg());
                }
                f = fails.recv() => {
                    let Some(f) = f else { break };
                    tracing::warn!("{} {}", f.path, f.text);
                    let (failed, toast) = {
                        let mut g = self.game.lock().unwrap();
                        let failed = g.track_failed(&f.path, &f.text);
                        self.drain(&mut g);
                        (failed, g.toast.take())
                    };
                    if failed {
                        self.publish();
                        if let Some(t) = toast {
                            let _ = self.tx.send(json!({"type": "error", "code": "unplayable", "text": t}).to_string());
                        }
                    }
                }
            }
        }
    }

    /// A Spotify command; returns a message for the client that asked.
    async fn spotify(&self, cmd: SpotifyCmd) -> Option<String> {
        let err = |text: String| Some(json!({"type": "error", "text": text}).to_string());
        match cmd {
            SpotifyCmd::SpotifyLogin => match self.spotify.login() {
                Ok(_) => None,
                Err(e) => err(e),
            },
            SpotifyCmd::SpotifyCode { url } => match self.spotify.code(&url) {
                Ok(()) => None,
                Err(e) => err(e),
            },
            SpotifyCmd::SpotifyLogout => {
                self.spotify.logout();
                Some(json!({"type": "toast", "text": "Logged out of Spotify"}).to_string())
            }
            SpotifyCmd::AddLink { slot, link } => {
                let Some(l) = spotify::parse_link(&link) else {
                    return err("That is not a Spotify track, album or playlist link".into());
                };
                let tracks = match self.spotify.lookup(&l).await {
                    Ok(t) => t.into_iter().map(spotify::track).collect(),
                    Err(e) => return err(e),
                };
                let toast = {
                    let mut g = self.game.lock().unwrap();
                    if let Err(e) = g.add_tracks(slot.as_deref(), tracks) {
                        return err(e);
                    }
                    g.dirty = true;
                    g.toast.take()
                };
                self.publish();
                toast.map(|t| json!({"type": "toast", "text": t}).to_string())
            }
        }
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
                let name = match sessions::check_name(&name) {
                    Ok(n) => n,
                    Err(e) => return err(e),
                };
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
                let mut loaded = match self.store.load(&name) {
                    Ok(g) => g,
                    Err(e) => return err(e),
                };
                let dropped = loaded.check();
                if !dropped.is_empty() {
                    tracing::warn!("{name}: dropped {}, as it pointed at nothing", dropped.join(", "));
                }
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
                    self.cue_saved();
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
        let (msg, json, deck) = {
            let g = self.game.lock().unwrap();
            (Self::state_msg(&g), serde_json::to_string_pretty(&*g).ok(), self.deck.sync(&g))
        };
        let _ = self.tx.send(msg);
        if let Some(d) = deck {
            let _ = self.tx.send(d);
        }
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

    /// After a restart or a loaded session: what was playing waits, paused at its position; nothing
    /// plays until the operator presses Play (#9, SE-17). Tells everyone and keeps it on disk.
    pub fn cue_saved(&self) {
        {
            let mut g = self.game.lock().unwrap();
            g.check();
            g.cue();
            g.out.clear();
        }
        self.publish();
    }

    /// The sound output is back: start again what was playing. A paused track is only cued, so
    /// Play starts it at its position, and nothing is sent now (no Play then Pause blip).
    pub fn resume_playback(&self) {
        let mut g = self.game.lock().unwrap();
        g.check();
        g.out.clear();
        if let Some((n, t)) = g.now.clone().and_then(|n| g.track(&n).cloned().map(|t| (n, t))) {
            if n.paused {
                g.cue();
            } else {
                self.audio.send(crate::game::Effect::Play { src: t.src, path: t.path, title: t.t, start: n.pos });
            }
        }
    }

    /// Apply a client's command; tell everyone the new state and keep it on disk. Returns a message for that client.
    fn apply(&self, cmd: Command) -> Option<String> {
        let (msg, toast, json, deck) = {
            let mut g = self.game.lock().unwrap();
            let res = g.apply(cmd);
            if res.is_ok() {
                g.dirty = true;
            }
            let dropped = g.check();
            if !dropped.is_empty() {
                tracing::warn!("dropped {} after a command, as it pointed at nothing", dropped.join(", "));
            }
            self.drain(&mut g);
            let toast = match res {
                Err(e) => Some(json!({"type": "error", "text": e}).to_string()),
                Ok(()) => g.toast.take().map(|t| json!({"type": "toast", "text": t}).to_string()),
            };
            (Self::state_msg(&g), toast, serde_json::to_string_pretty(&*g).ok(), self.deck.sync(&g))
        };
        let _ = self.tx.send(msg);
        if let Some(d) = deck {
            let _ = self.tx.send(d);
        }
        if let Some(j) = json {
            self.write(j);
        }
        toast
    }

    fn write(&self, json: String) {
        self.saver.save(json);
    }

    // ---------- Stream Deck (requirements/04-sd-stream-deck.md) ----------

    /// A key of the deck or of a Deck view goes down or up. Returns a message for whoever pressed it.
    fn deck_press(&self, key: usize, down: bool) -> Option<String> {
        let p = self.deck.press(&self.game.lock().unwrap(), key, down);
        match p {
            Press::Do(cmd) => self.apply(cmd),
            Press::Toast(t) => Some(json!({"type": "toast", "text": t}).to_string()),
            Press::Nothing => None,
        }
    }

    /// Press a key, set the deck's brightness or skin. Returns a message for the client that asked.
    fn deck_cmd(&self, cmd: DeckCmd) -> Option<String> {
        let msg = match cmd {
            DeckCmd::DeckPress { key, down } => return self.deck_press(key, down),
            DeckCmd::DeckBrightness { value } => self.deck.set_brightness(value),
            DeckCmd::DeckSkin { skin } => match self.deck.set_skin(&skin) {
                Ok(m) => m,
                Err(e) => return Some(json!({"type": "error", "text": e}).to_string()),
            },
        };
        let _ = self.tx.send(msg);
        None
    }

    /// Start looking for a Stream Deck, and act on its keys (SD-01). Without the `deck` feature there is no device.
    pub fn start_deck(self: &Arc<App>) {
        #[cfg(feature = "deck")]
        {
            let (tx, mut rx) = mpsc::unbounded_channel();
            crate::deck::device::start(self.deck.frames(), tx);
            let app = self.clone();
            tokio::spawn(async move {
                while let Some(e) = rx.recv().await {
                    let msg = match e {
                        crate::deck::Event::Connected(on) => app.deck.set_connected(on),
                        crate::deck::Event::Key { key, down } => app.deck_press(key, down),
                    };
                    if let Some(m) = msg {
                        let _ = app.tx.send(m);
                    }
                }
            });
        }
        #[cfg(not(feature = "deck"))]
        tracing::info!("built without Stream Deck support");
    }

    /// Move time on: the playhead, fades and the clock. Ticks go out five times a second.
    pub async fn ticker(self: Arc<App>) {
        let mut iv = tokio::time::interval(Duration::from_millis(100));
        let mut last = Instant::now();
        let mut n = 0u64;
        loop {
            iv.tick().await;
            self.beat.store(self.born.elapsed().as_millis() as u64, Ordering::Relaxed);
            let dt = last.elapsed().as_secs_f64();
            last = Instant::now();
            n += 1;
            let (state, tick, toast, json, deck, hold) = {
                let mut g = self.game.lock().unwrap();
                let changed = g.tick(dt);
                self.drain(&mut g);
                let toast = g.toast.take();
                let tick = json!({"type": "tick", "pos": g.now.as_ref().map(|x| x.pos), "fade": g.now.as_ref().map(|x| x.fade), "clock": g.clock})
                    .to_string();
                let (deck, hold) = (self.deck.sync(&g), self.deck.hold_due(&g));
                let save = changed || save_due(&g, n);
                (changed.then(|| Self::state_msg(&g)), tick, toast, save.then(|| serde_json::to_string_pretty(&*g).ok()).flatten(), deck, hold)
            };
            if let Some(d) = deck {
                let _ = self.tx.send(d);
            }
            if let Some(cmd) = hold {
                if let Some(t) = self.apply(cmd) {
                    let _ = self.tx.send(t);
                }
            }
            if let Some(s) = state {
                let _ = self.tx.send(s);
            } else if n.is_multiple_of(2) {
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

/// Ticks (of 100 ms) between saves of the playhead while a track plays, so a restart cues it close to where it was (#9).
const SAVE_POS_EVERY: u64 = 30;

/// Whether the ticker's `n`th tick saves the game although nothing but the playhead and the clock changed.
fn save_due(g: &Game, n: u64) -> bool {
    g.playing() && n.is_multiple_of(SAVE_POS_EVERY)
}

pub fn router(app: Arc<App>, web: PathBuf) -> Router {
    Router::new()
        .route("/ws", get(ws))
        .route("/health", get(|State(app): State<Arc<App>>| async move { app.health() }))
        .route("/spotify/player", get(spotify_page))
        .route("/spotify/player/ws", get(spotify_page_ws))
        .fallback_service(ServeDir::new(web))
        .with_state(app)
}

/// Spotify's web player page, which the engine's own browser opens (SP-11).
async fn spotify_page() -> impl IntoResponse {
    #[cfg(feature = "spotify")]
    return axum::response::Html(spotify::browser::PAGE).into_response();
    #[cfg(not(feature = "spotify"))]
    return axum::http::StatusCode::NOT_FOUND.into_response();
}

#[derive(Deserialize)]
#[cfg_attr(not(feature = "spotify"), allow(dead_code))]
struct PageKey {
    #[serde(default)]
    key: String,
}

/// The player page's connection; only with the key the engine gave its own browser.
async fn spotify_page_ws(
    ws: WebSocketUpgrade,
    axum::extract::Query(k): axum::extract::Query<PageKey>,
    State(app): State<Arc<App>>,
) -> axum::response::Response {
    #[cfg(feature = "spotify")]
    if app.spotify.page_key_ok(&k.key) {
        let sp = app.spotify.clone();
        return ws.on_upgrade(move |sock| sp.page_connected(sock)).into_response();
    }
    let _ = (ws, k, app);
    axum::http::StatusCode::FORBIDDEN.into_response()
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
    let sp = app.spotify_msg();
    let deck = app.deck.msg();
    let audio = App::audio_msg(&app.health.borrow());
    let warning = app.warning.lock().unwrap().clone();
    if sink.send(Message::Text(hello.into())).await.is_err()
        || sink.send(Message::Text(state.into())).await.is_err()
        || sink.send(Message::Text(list.into())).await.is_err()
        || sink.send(Message::Text(sp.into())).await.is_err()
        || sink.send(Message::Text(deck.into())).await.is_err()
        || sink.send(Message::Text(audio.into())).await.is_err()
    {
        return;
    }
    if let Some(w) = warning {
        if sink.send(Message::Text(w.into())).await.is_err() {
            return;
        }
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
        let cmd = serde_json::from_str::<serde_json::Value>(text.as_str())
            .ok()
            .and_then(|v| v.get("cmd").and_then(|c| c.as_str()).map(String::from))
            .unwrap_or_default();
        let is_session = cmd.starts_with("session_");
        let reply = if cmd.starts_with("spotify_") || cmd == "add_link" {
            match serde_json::from_str::<SpotifyCmd>(text.as_str()) {
                Ok(c) => app.spotify(c).await,
                Err(e) => Some(json!({"type": "error", "text": format!("bad command: {e}")}).to_string()),
            }
        } else if is_session {
            match serde_json::from_str::<SessionCmd>(text.as_str()) {
                Ok(cmd) => app.session(cmd),
                Err(e) => Some(json!({"type": "error", "text": format!("bad command: {e}")}).to_string()),
            }
        } else if cmd.starts_with("deck_") {
            match serde_json::from_str::<DeckCmd>(text.as_str()) {
                Ok(cmd) => app.deck_cmd(cmd),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_playhead_is_saved_every_few_seconds_while_a_track_plays() {
        // #9, SE-17: a restart cues the track close to where it was.
        let mut g = crate::demo::game(None);
        let due = |g: &Game| (1..=10 * SAVE_POS_EVERY).filter(|&n| save_due(g, n)).count();
        assert_eq!(due(&g), 10);
        assert!((1..=50).any(|n| save_due(&g, n)), "at least every 5 s");
        g.pause();
        assert_eq!(due(&g), 0, "a paused track does not move");
        g.panic();
        assert_eq!(due(&g), 0, "nothing plays");
    }
}
