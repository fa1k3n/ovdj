//! Spotify (requirements/03-sp-spotify.md): logging in, looking up links, and playing tracks through the
//! engine's own mix, so that fades, volume and pausing work as for local files.
//!
//! Two players:
//! - **The web player** (the default, SP-11): Spotify's Web Playback SDK in a browser the engine starts
//!   ([browser]), logged in with the owner's own developer app ([webapi]), its sound taken into the engine
//!   through the [tap]. This is what plays: Spotify refuses librespot its audio keys on many accounts.
//! - **librespot** (`--spotify-player librespot`, the `librespot` feature): plays inside the engine. Kept for when
//!   Spotify lets it play again.
//!
//! With `--spotify-sim` a simulation stands in for Spotify (SP-10): any login works, links give made-up
//! tracks, and a track whose ID starts with 0000 is not available. The demo's Spotify tracks
//! (`spotify:track:demo-…`) are stand-ins: they play silently, logged in or not.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use oauth2::basic::BasicClient;
use oauth2::{AuthUrl, AuthorizationCode, ClientId, CsrfToken, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope, TokenResponse, TokenUrl};
use serde::Serialize;
use tokio::sync::{mpsc, watch};

use crate::model::{Played, Source, Track};

#[cfg(feature = "spotify")]
pub mod browser;
#[cfg(feature = "spotify")]
pub mod tap;
#[cfg(feature = "spotify")]
pub mod webapi;

/// Which player plays Spotify tracks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerKind {
    /// Spotify's web player in a browser, tapped into the engine's mix (SP-11).
    Browser,
    /// librespot inside the engine.
    Librespot,
}

/// How the engine plays Spotify.
#[derive(Clone, Debug)]
#[cfg_attr(not(feature = "spotify"), allow(dead_code))]
pub struct Options {
    /// `--spotify-sim`: a simulation stands in for Spotify (SP-10).
    pub sim: bool,
    pub player: PlayerKind,
    /// The owner's Spotify app, for the web player.
    pub client_id: Option<String>,
    /// Where the browser finds the engine, such as http://127.0.0.1:7878.
    pub page: Option<String>,
    /// Show the player's browser window (`--spotify-window`), for looking into problems.
    pub window: bool,
}

impl Options {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new(sim: bool) -> Options {
        Options { sim, player: PlayerKind::Browser, client_id: None, page: None, window: false }
    }
}

/// The client ID kept from `--spotify-client-id` (DATA/spotify/app.json).
pub fn saved_client_id(dir: &std::path::Path) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("app.json")).ok()?).ok()?;
    v["client_id"].as_str().map(String::from)
}

pub fn save_client_id(dir: &std::path::Path, id: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("app.json"), serde_json::json!({ "client_id": id }).to_string())
}

/// librespot's client ID, for the librespot player.
const LIBRESPOT_CLIENT_ID: &str = "65b708073fc0480ea92a077233ca87bd";
/// Where Spotify sends the browser after the sign in; the engine (or the desktop client) listens there.
pub const REDIRECT: &str = "http://127.0.0.1:8898/login";
const AUTH: &str = "https://accounts.spotify.com/authorize";
const TOKEN: &str = "https://accounts.spotify.com/api/token";
const LIBRESPOT_SCOPES: &[&str] = &["streaming"];
/// Tracks one playlist or album adds at most.
#[cfg(feature = "spotify")]
const MAX_TRACKS: usize = 200;
const RATE: usize = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Track,
    Album,
    Playlist,
}

/// A Spotify link: `https://open.spotify.com/track/ID?si=…`, `spotify:track:ID`, and so on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub kind: Kind,
    pub id: String,
}

impl Link {
    #[cfg_attr(not(feature = "librespot"), allow(dead_code))]
    pub fn uri(&self) -> String {
        let k = match self.kind {
            Kind::Track => "track",
            Kind::Album => "album",
            Kind::Playlist => "playlist",
        };
        format!("spotify:{k}:{}", self.id)
    }
}

/// Read a pasted Spotify link (SP-06, SP-07).
pub fn parse_link(s: &str) -> Option<Link> {
    let s = s.trim();
    let parts: Vec<&str> = if let Some(rest) = s.strip_prefix("spotify:") {
        rest.split(':').collect()
    } else {
        let rest = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")).unwrap_or(s);
        let path = rest.strip_prefix("open.spotify.com/")?.split(['?', '#']).next()?;
        path.split('/').filter(|p| !p.is_empty() && !p.starts_with("intl-")).collect()
    };
    let [.., kind, id] = parts.as_slice() else { return None };
    let kind = match *kind {
        "track" => Kind::Track,
        "album" => Kind::Album,
        "playlist" => Kind::Playlist,
        _ => return None,
    };
    (id.len() == 22 && id.chars().all(|c| c.is_ascii_alphanumeric())).then(|| Link { kind, id: id.to_string() })
}

/// The code and state from where Spotify sent the browser: the whole address, or only its query.
pub fn code_from_redirect(pasted: &str) -> Result<(String, String), String> {
    let q = pasted.trim().split_once('?').map(|x| x.1).unwrap_or(pasted.trim());
    let q = q.split('#').next().unwrap_or(q);
    let (mut code, mut state, mut error) = (None, None, None);
    for kv in q.split('&') {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        let v = percent_decode(v);
        match k {
            "code" => code = Some(v),
            "state" => state = Some(v),
            "error" => error = Some(v),
            _ => {}
        }
    }
    if let Some(e) = error {
        return Err(if e == "access_denied" { "The Spotify login was cancelled".into() } else { format!("Spotify said: {e}") });
    }
    match (code, state) {
        (Some(c), Some(s)) if !c.is_empty() => Ok((c, s)),
        _ => Err("That is not the address Spotify sent the browser to. It starts with http://127.0.0.1:8898/login?code=".into()),
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                Ok(x) => {
                    out.push(x);
                    i += 3;
                    continue;
                }
                Err(_) => out.push(b'%'),
            },
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What every controller shows about Spotify (SP-05).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Status {
    /// off: built without Spotify · out: not logged in · login: waiting for the sign in · connecting · ready · error
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// Why it is off or failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The sign-in page, while the state is login.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Where the browser ends up, for the controllers that catch it themselves.
    pub redirect: &'static str,
    pub sim: bool,
}

/// Shown when Spotify will not stream a track, for example when it refuses the audio key.
pub const UNPLAYABLE: &str = "could not be played: Spotify refused to stream it";

/// Log what Spotify says about the account: the plan decides whether it may stream.
#[cfg(feature = "librespot")]
fn log_account(s: &librespot_core::session::Session) {
    let a = |k: &str| s.get_user_attribute(k).unwrap_or_else(|| "?".into());
    tracing::info!("spotify: account plan {} (catalogue {}, streaming {}), country {}", a("type"), a("catalogue"), a("streaming"), s.country());
}

/// A track that could not play: `path` is its URI.
#[derive(Debug, Clone)]
pub struct Failure {
    pub path: String,
    pub text: String,
}

/// Samples from librespot on their way to the engine's output. librespot waits while it holds half a second.
pub struct Pcm {
    q: Mutex<VecDeque<f32>>,
    cv: Condvar,
    epoch: AtomicU64,
}

impl Pcm {
    fn new() -> Arc<Pcm> {
        Arc::new(Pcm { q: Mutex::new(VecDeque::new()), cv: Condvar::new(), epoch: AtomicU64::new(0) })
    }
    /// Add samples; wait while it is full. Dropped if `clear` comes meanwhile.
    #[cfg_attr(not(feature = "librespot"), allow(dead_code))]
    pub fn push(&self, s: &[f64]) {
        let epoch = self.epoch.load(Ordering::SeqCst);
        let mut q = self.q.lock().unwrap();
        while q.len() > RATE {
            q = self.cv.wait_timeout(q, Duration::from_millis(50)).unwrap().0;
            if self.epoch.load(Ordering::SeqCst) != epoch {
                return;
            }
        }
        q.extend(s.iter().map(|&x| x as f32));
    }
    /// Add live samples without waiting: the oldest go when more than `keep` wait (the tap, SP-11).
    #[cfg_attr(not(feature = "spotify"), allow(dead_code))]
    pub fn push_live(&self, s: &[f32], keep: usize) {
        let mut q = self.q.lock().unwrap();
        q.extend(s);
        let over = q.len().saturating_sub(keep);
        let n = (over + over % 2).min(q.len());
        q.drain(..n);
    }
    /// Take up to `n` samples.
    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    pub fn take(&self, n: usize, into: &mut VecDeque<f32>) {
        let mut q = self.q.lock().unwrap();
        let n = n.min(q.len());
        into.extend(q.drain(..n));
        self.cv.notify_all();
    }
    pub fn clear(&self) {
        self.epoch.fetch_add(1, Ordering::SeqCst);
        self.q.lock().unwrap().clear();
        self.cv.notify_all();
    }
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.q.lock().unwrap().len()
    }
}

/// The engine's output reads Spotify's samples from this; silence while none have come.
#[cfg(feature = "audio")]
pub struct PcmSource {
    pcm: Arc<Pcm>,
    local: VecDeque<f32>,
}

#[cfg(feature = "audio")]
impl Iterator for PcmSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.local.is_empty() {
            self.pcm.take(2048, &mut self.local);
        }
        Some(self.local.pop_front().unwrap_or(0.0))
    }
}

#[cfg(feature = "audio")]
impl rodio::Source for PcmSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        std::num::NonZero::new(2).unwrap()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        std::num::NonZero::new(RATE as u32).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

struct Pending {
    csrf: String,
    verifier: String,
    client_id: String,
}

/// The web player's browser and tap, while they run.
#[cfg(feature = "spotify")]
struct Running {
    child: std::process::Child,
    tap: Box<dyn tap::Tap>,
}

#[cfg(feature = "spotify")]
impl Running {
    fn end(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.tap.close();
    }
}

#[cfg(feature = "librespot")]
struct Live {
    session: librespot_core::session::Session,
    player: Arc<librespot_playback::player::Player>,
}

pub struct Spotify {
    sim: bool,
    opts: Options,
    dir: PathBuf,
    /// Who is logged in, for the status.
    who: Mutex<Option<String>>,
    status: watch::Sender<Status>,
    fails: mpsc::UnboundedSender<Failure>,
    pending: Mutex<Option<Pending>>,
    /// The engine listens on 127.0.0.1:8898 for the browser.
    catching: std::sync::atomic::AtomicBool,
    pcm: Arc<Pcm>,
    /// The URI that plays.
    playing: Mutex<Option<String>>,
    /// The last load: URI, start in ms, and whether it has been retried after the stream failed.
    #[cfg(feature = "librespot")]
    loaded: Mutex<Option<(String, u32, bool)>>,
    rt: tokio::runtime::Handle,
    #[cfg(feature = "librespot")]
    live: Mutex<Option<Live>>,
    /// The web player's login (SP-11).
    #[cfg(feature = "spotify")]
    web: tokio::sync::Mutex<Option<(webapi::Saved, Option<webapi::Token>)>>,
    #[cfg(feature = "spotify")]
    http: reqwest::Client,
    /// The player page's connection, its key, and its device once Spotify knows it.
    #[cfg(feature = "spotify")]
    page: Mutex<Option<mpsc::UnboundedSender<String>>>,
    #[cfg(feature = "spotify")]
    page_key: String,
    #[cfg(feature = "spotify")]
    device: Mutex<Option<String>>,
    #[cfg(feature = "spotify")]
    running: Mutex<Option<Running>>,
}

impl Spotify {
    /// `dir` keeps the login (SP-04). Must be called inside the engine's runtime.
    pub fn new(dir: PathBuf, opts: Options, fails: mpsc::UnboundedSender<Failure>) -> Arc<Spotify> {
        let sim = opts.sim;
        let st = if sim || cfg!(feature = "spotify") {
            Status { state: "out", user: None, text: None, url: None, redirect: REDIRECT, sim }
        } else {
            Status { state: "off", user: None, text: Some("This engine is built without Spotify".into()), url: None, redirect: REDIRECT, sim }
        };
        Arc::new(Spotify {
            sim,
            opts,
            dir,
            who: Mutex::new(None),
            status: watch::channel(st).0,
            fails,
            pending: Mutex::new(None),
            catching: std::sync::atomic::AtomicBool::new(false),
            pcm: Pcm::new(),
            playing: Mutex::new(None),
            #[cfg(feature = "librespot")]
            loaded: Mutex::new(None),
            rt: tokio::runtime::Handle::current(),
            #[cfg(feature = "librespot")]
            live: Mutex::new(None),
            #[cfg(feature = "spotify")]
            web: tokio::sync::Mutex::new(None),
            #[cfg(feature = "spotify")]
            http: webapi::http(),
            #[cfg(feature = "spotify")]
            page: Mutex::new(None),
            #[cfg(feature = "spotify")]
            page_key: CsrfToken::new_random().secret().clone(),
            #[cfg(feature = "spotify")]
            device: Mutex::new(None),
            #[cfg(feature = "spotify")]
            running: Mutex::new(None),
        })
    }

    pub fn status(&self) -> Status {
        self.status.borrow().clone()
    }
    pub fn watch(&self) -> watch::Receiver<Status> {
        self.status.subscribe()
    }
    fn set(&self, state: &'static str, user: Option<String>, text: Option<String>, url: Option<String>) {
        let s = Status { state, user, text, url, redirect: REDIRECT, sim: self.sim };
        self.status.send_if_modified(|old| {
            let changed = *old != s;
            *old = s;
            changed
        });
    }

    /// Log in with the login kept from last time, if there is one.
    // the early return is needed when the librespot block below is built
    #[cfg_attr(not(feature = "librespot"), allow(clippy::needless_return))]
    pub fn start(self: &Arc<Self>) {
        #[cfg(feature = "spotify")]
        if !self.sim && self.opts.player == PlayerKind::Browser {
            if let Some(saved) = webapi::load(&self.dir) {
                if self.opts.client_id.as_deref().is_some_and(|c| c != saved.client_id) {
                    tracing::info!("spotify: the kept login is for another Spotify app; log in again");
                    return;
                }
                let me = self.clone();
                self.set("connecting", saved.user.clone(), None, None);
                self.rt.spawn(async move { me.web_login(saved, None).await });
            }
            return;
        }
        #[cfg(feature = "librespot")]
        if !self.sim {
            if let Some(c) = self.cache().and_then(|c| c.credentials()) {
                let me = self.clone();
                self.rt.spawn(async move { me.connect(c).await });
            }
        }
    }

    /// Begin a login: returns Spotify's sign-in page, and catches the browser on 127.0.0.1:8898 if it is on this machine (SP-03).
    pub fn login(self: &Arc<Self>) -> Result<String, String> {
        if self.status().state == "off" {
            return Err("This engine is built without Spotify".into());
        }
        let (client_id, scopes) = self.app()?;
        let client = BasicClient::new(ClientId::new(client_id.clone()))
            .set_auth_uri(AuthUrl::new(AUTH.into()).map_err(|e| e.to_string())?)
            .set_token_uri(TokenUrl::new(TOKEN.into()).map_err(|e| e.to_string())?)
            .set_redirect_uri(RedirectUrl::new(REDIRECT.into()).map_err(|e| e.to_string())?);
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let (url, csrf) = client
            .authorize_url(CsrfToken::new_random)
            .add_scopes(scopes.iter().map(|s| Scope::new(s.to_string())))
            .set_pkce_challenge(challenge)
            .url();
        *self.pending.lock().unwrap() = Some(Pending { csrf: csrf.secret().clone(), verifier: verifier.secret().clone(), client_id });
        self.set("login", None, None, Some(url.to_string()));
        if !self.catching.swap(true, Ordering::SeqCst) {
            let me = self.clone();
            self.rt.spawn(async move {
                me.clone().catch_redirect().await;
                me.catching.store(false, Ordering::SeqCst);
            });
        }
        Ok(url.to_string())
    }

    /// Finish a login with where the browser ended up.
    pub fn code(self: &Arc<Self>, pasted: &str) -> Result<(), String> {
        let (code, state) = code_from_redirect(pasted)?;
        let p = {
            let mut pending = self.pending.lock().unwrap();
            match pending.as_ref() {
                None => return Err("Press Log in first".into()),
                Some(p) if p.csrf != state => return Err("That address is from an older login. Press Log in again.".into()),
                _ => pending.take().expect("pending"),
            }
        };
        if self.sim {
            self.set("ready", Some("Test User".into()), None, None);
            return Ok(());
        }
        self.set("connecting", None, None, None);
        let me = self.clone();
        self.rt.spawn(async move {
            let client = BasicClient::new(ClientId::new(p.client_id.clone()))
                .set_auth_uri(AuthUrl::new(AUTH.into()).expect("auth url"))
                .set_token_uri(TokenUrl::new(TOKEN.into()).expect("token url"))
                .set_redirect_uri(RedirectUrl::new(REDIRECT.into()).expect("redirect url"));
            let http = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().expect("http client");
            let token =
                client.exchange_code(AuthorizationCode::new(code)).set_pkce_verifier(PkceCodeVerifier::new(p.verifier)).request_async(&http).await;
            match token {
                Ok(t) => me.logged_in(p.client_id, t).await,
                Err(e) => {
                    tracing::warn!("spotify: the login failed: {e}");
                    me.set("error", None, Some("Spotify did not accept the login. Try again.".into()), None);
                }
            }
        });
        Ok(())
    }

    /// The app to log in with, and what to ask for.
    fn app(&self) -> Result<(String, &'static [&'static str]), String> {
        if self.sim || self.opts.player == PlayerKind::Librespot {
            return Ok((LIBRESPOT_CLIENT_ID.into(), LIBRESPOT_SCOPES));
        }
        #[cfg(feature = "spotify")]
        if let Some(id) = &self.opts.client_id {
            return Ok((id.clone(), webapi::SCOPES));
        }
        Err("RinkDJ needs your own Spotify app to play Spotify. Create one at developer.spotify.com, add the redirect URI http://127.0.0.1:8898/login, and start the engine once with --spotify-client-id <its Client ID>.".into())
    }

    async fn logged_in(self: Arc<Self>, client_id: String, t: oauth2::basic::BasicTokenResponse) {
        let access = t.access_token().secret().clone();
        #[cfg(feature = "spotify")]
        if self.opts.player == PlayerKind::Browser {
            let Some(refresh) = t.refresh_token().map(|r| r.secret().clone()) else {
                self.set("error", None, Some("Spotify sent no lasting login. Try again.".into()), None);
                return;
            };
            let until = std::time::Instant::now() + t.expires_in().unwrap_or(Duration::from_secs(3600));
            let saved = webapi::Saved { client_id, refresh, user: None };
            self.web_login(saved, Some(webapi::Token { access, until })).await;
            return;
        }
        let _ = client_id;
        #[cfg(feature = "librespot")]
        self.connect(librespot_core::authentication::Credentials::with_access_token(access)).await;
        #[cfg(not(feature = "librespot"))]
        let _ = access;
    }

    /// Wait on 127.0.0.1:8898 for the browser that comes back from the sign in, while a login is pending.
    async fn catch_redirect(self: Arc<Self>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let Ok(l) = tokio::net::TcpListener::bind("127.0.0.1:8898").await else {
            tracing::info!("spotify: 127.0.0.1:8898 is taken; a controller passes on the login");
            return;
        };
        let until = tokio::time::Instant::now() + Duration::from_secs(600);
        while self.pending.lock().unwrap().is_some() {
            let Ok(Ok((mut s, _))) = tokio::time::timeout_at(until, l.accept()).await else { break };
            let mut buf = vec![0u8; 4096];
            let n = tokio::time::timeout(Duration::from_secs(5), s.read(&mut buf)).await.ok().and_then(|r| r.ok()).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
            if !path.starts_with("/login") {
                let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                continue;
            }
            let text = match self.code(&path) {
                Ok(()) => "You are logged in to Spotify. You can close this page and go back to RinkDJ.".to_string(),
                Err(e) => e,
            };
            let body = format!(
                "<!doctype html><meta charset=utf-8><title>RinkDJ</title><body style=\"font:18px sans-serif;margin:3em\"><p>{}</p>",
                text.replace('<', "&lt;")
            );
            let _ = s
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await;
        }
    }

    pub fn logout(&self) {
        *self.pending.lock().unwrap() = None;
        self.stop();
        *self.who.lock().unwrap() = None;
        #[cfg(feature = "spotify")]
        {
            self.stop_player();
            if let Ok(mut w) = self.web.try_lock() {
                *w = None;
            }
            webapi::forget(&self.dir);
        }
        #[cfg(feature = "librespot")]
        if let Some(l) = self.live.lock().unwrap().take() {
            l.player.stop();
            l.session.shutdown();
        }
        let _ = std::fs::remove_file(self.dir.join("credentials.json"));
        self.set("out", None, None, None);
    }

    #[cfg(feature = "librespot")]
    fn cache(&self) -> Option<librespot_core::cache::Cache> {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(&self.dir).ok()?;
        let _ = std::fs::set_permissions(&self.dir, std::fs::Permissions::from_mode(0o700));
        librespot_core::cache::Cache::new(Some(&self.dir), None, None, None).ok()
    }

    #[cfg(feature = "librespot")]
    async fn connect(self: Arc<Self>, creds: librespot_core::authentication::Credentials) {
        use librespot_core::config::SessionConfig;
        use librespot_core::session::Session;
        use librespot_playback::config::PlayerConfig;
        use librespot_playback::mixer::NoOpVolume;
        use librespot_playback::player::{Player, PlayerEvent};
        use std::os::unix::fs::PermissionsExt;

        self.set("connecting", None, None, None);
        let session = Session::new(SessionConfig::default(), self.cache());
        if let Err(e) = session.connect(creds, true).await {
            tracing::warn!("spotify: cannot connect: {e}");
            self.set("error", None, Some(format!("Cannot connect to Spotify: {e}")), None);
            return;
        }
        let _ = std::fs::set_permissions(self.dir.join("credentials.json"), std::fs::Permissions::from_mode(0o600));
        let pcm = self.pcm.clone();
        let player = Player::new(PlayerConfig::default(), session.clone(), Box::new(NoOpVolume), move || Box::new(PcmSink(pcm)));
        let mut events = player.get_player_event_channel();
        let me = self.clone();
        tokio::spawn(async move {
            while let Some(e) = events.recv().await {
                if let PlayerEvent::Unavailable { track_id, .. } = e {
                    let path = track_id.to_uri().unwrap_or_default();
                    if me.retry(&path) {
                        continue;
                    }
                    me.fail(&path, UNPLAYABLE);
                }
            }
        });
        let user = session.username();
        tracing::info!("spotify: logged in");
        // Spotify sends the account attributes shortly after the login.
        let s2 = session.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            log_account(&s2);
        });
        *self.live.lock().unwrap() = Some(Live { session, player });
        self.set("ready", Some(user), None, None);
    }

    /// Load the failed track once more, as the stream can fail once and work the second time.
    #[cfg(feature = "librespot")]
    fn retry(&self, path: &str) -> bool {
        let mut loaded = self.loaded.lock().unwrap();
        let Some((uri, start, retried)) = loaded.as_mut() else { return false };
        if uri != path || *retried || self.playing.lock().unwrap().as_deref() != Some(path) {
            return false;
        }
        *retried = true;
        let live = self.live.lock().unwrap();
        let (Some(l), Ok(u)) = (live.as_ref(), librespot_core::SpotifyUri::from_uri(path)) else { return false };
        tracing::warn!("spotify: {path} failed to stream, trying once more");
        log_account(&l.session);
        l.player.load(u, true, *start);
        true
    }

    fn fail(&self, path: &str, why: &str) {
        let mut p = self.playing.lock().unwrap();
        if p.as_deref() == Some(path) {
            *p = None;
            let _ = self.fails.send(Failure { path: path.to_string(), text: why.to_string() });
        }
    }

    /// Look up a link's tracks (SP-06, SP-07).
    pub async fn lookup(&self, link: &Link) -> Result<Vec<Track>, String> {
        if self.sim {
            return Ok(sim_tracks(link));
        }
        #[cfg(feature = "spotify")]
        if self.opts.player == PlayerKind::Browser {
            let token = self.access().await?;
            return webapi::lookup(&self.http, &token, link).await;
        }
        #[cfg(feature = "librespot")]
        {
            let session = match self.live.lock().unwrap().as_ref() {
                Some(l) => l.session.clone(),
                None => return Err("Log in to Spotify first".into()),
            };
            return lookup_real(&session, link).await;
        }
        #[allow(unreachable_code)]
        Err("This engine is built without Spotify".into())
    }

    /// Start a track at `start` seconds (SP-01). Gives the samples to play; nothing when simulated or failed.
    #[cfg(feature = "audio")]
    pub fn play(&self, uri: &str, start: f64) -> Option<PcmSource> {
        *self.playing.lock().unwrap() = Some(uri.to_string());
        self.pcm.clear();
        if is_demo(uri) {
            return None;
        }
        if self.sim {
            if uri.rsplit(':').next().is_some_and(|id| id.starts_with("0000")) {
                self.fail(uri, UNPLAYABLE);
            }
            return None;
        }
        #[cfg(feature = "spotify")]
        if self.opts.player == PlayerKind::Browser {
            let ms = (start.max(0.0) * 1000.0) as u32;
            if !self.to_page(&browser::ToPage::Load { uri: uri.to_string(), ms, play: true }) {
                let why =
                    if self.who().is_none() { "cannot play: Spotify is not logged in" } else { "cannot play: the Spotify player is not running yet" };
                self.fail(uri, why);
                return None;
            }
            return Some(PcmSource { pcm: self.pcm.clone(), local: VecDeque::new() });
        }
        #[cfg(feature = "librespot")]
        {
            let live = self.live.lock().unwrap();
            let Some(l) = live.as_ref() else {
                drop(live);
                self.fail(uri, "cannot play: Spotify is not logged in");
                return None;
            };
            match librespot_core::SpotifyUri::from_uri(uri) {
                Ok(u) => {
                    let ms = (start.max(0.0) * 1000.0) as u32;
                    *self.loaded.lock().unwrap() = Some((uri.to_string(), ms, false));
                    l.player.load(u, true, ms)
                }
                Err(_) => {
                    drop(live);
                    self.fail(uri, "is not a Spotify track");
                    return None;
                }
            }
            return Some(PcmSource { pcm: self.pcm.clone(), local: VecDeque::new() });
        }
        #[allow(unreachable_code)]
        {
            let _ = start;
            self.fail(uri, "cannot play: this engine is built without Spotify");
            None
        }
    }
    /// Without real audio: only check, as the simulation does.
    #[cfg(not(feature = "audio"))]
    pub fn play(&self, uri: &str, _start: f64) -> Option<()> {
        *self.playing.lock().unwrap() = Some(uri.to_string());
        if is_demo(uri) {
            return None;
        }
        if !self.sim {
            self.fail(uri, "cannot play: this engine is built without Spotify");
        } else if uri.rsplit(':').next().is_some_and(|id| id.starts_with("0000")) {
            self.fail(uri, UNPLAYABLE);
        }
        None
    }

    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    pub fn pause(&self) {
        #[cfg(feature = "spotify")]
        self.to_page(&browser::ToPage::Pause);
        #[cfg(feature = "librespot")]
        if let Some(l) = self.live.lock().unwrap().as_ref() {
            l.player.pause();
        }
    }
    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    pub fn resume(&self) {
        #[cfg(feature = "spotify")]
        if self.opts.player == PlayerKind::Browser {
            self.pcm.clear();
            self.to_page(&browser::ToPage::Resume);
        }
        #[cfg(feature = "librespot")]
        if let Some(l) = self.live.lock().unwrap().as_ref() {
            l.player.play();
        }
    }
    pub fn stop(&self) {
        let was = self.playing.lock().unwrap().take();
        #[cfg(feature = "spotify")]
        if was.is_some() {
            self.to_page(&browser::ToPage::Pause);
        }
        let _ = was;
        #[cfg(feature = "librespot")]
        if let Some(l) = self.live.lock().unwrap().as_ref() {
            l.player.stop();
        }
        self.pcm.clear();
    }
}

/// The web player (SP-11): its login, its browser, and talking to its page.
#[cfg(feature = "spotify")]
impl Spotify {
    /// Use a login (new, or kept from last time), then start the player.
    async fn web_login(self: Arc<Self>, mut saved: webapi::Saved, token: Option<webapi::Token>) {
        let token = match token {
            Some(t) => t,
            None => match webapi::refresh(&self.http, &mut saved).await {
                Ok(t) => t,
                Err(e) => {
                    tracing::warn!("spotify: {e}");
                    self.set("error", saved.user.clone(), Some(e), None);
                    return;
                }
            },
        };
        if let Some(u) = webapi::user(&self.http, &token.access).await {
            saved.user = Some(u);
        }
        if let Err(e) = webapi::save(&self.dir, &saved) {
            tracing::warn!("spotify: cannot keep the login: {e}");
        }
        tracing::info!("spotify: logged in as {}", saved.user.as_deref().unwrap_or("?"));
        *self.who.lock().unwrap() = saved.user.clone();
        *self.web.lock().await = Some((saved, Some(token)));
        self.set("connecting", self.who(), Some("Starting the Spotify player".into()), None);
        self.start_player();
    }

    fn who(&self) -> Option<String> {
        self.who.lock().unwrap().clone()
    }

    /// A fresh access token, renewed when it is about to run out.
    async fn access(&self) -> Result<String, String> {
        let mut w = self.web.lock().await;
        let Some((saved, token)) = w.as_mut() else { return Err("Log in to Spotify first".into()) };
        if let Some(t) = token.as_ref().filter(|t| t.fresh()) {
            return Ok(t.access.clone());
        }
        let t = webapi::refresh(&self.http, saved).await?;
        let _ = webapi::save(&self.dir, saved);
        let access = t.access.clone();
        *token = Some(t);
        Ok(access)
    }

    /// Start the browser with the player page, its sound going into the tap; start it again if it stops.
    fn start_player(self: &Arc<Self>) {
        let mut run = self.running.lock().unwrap();
        if run.is_some() {
            return;
        }
        let Some(base) = self.opts.page.clone() else {
            tracing::warn!("spotify: no address for the player page");
            return;
        };
        let Some(bin) = browser::find() else {
            self.set("error", self.who(), Some("Firefox is needed to play Spotify. Install it and restart RinkDJ.".into()), None);
            return;
        };
        let tap = match tap::open(self.pcm.clone()) {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!("spotify: {e}");
                self.set("error", self.who(), Some(format!("Cannot take in Spotify's sound: {e}")), None);
                return;
            }
        };
        let profile = self.dir.join("player-profile");
        if let Err(e) = browser::prepare(&profile) {
            tap.close();
            self.set("error", self.who(), Some(format!("Cannot prepare the player's browser profile: {e}")), None);
            return;
        }
        let url = format!("{base}/spotify/player?key={}", self.page_key);
        match browser::spawn(&bin, &profile, &url, self.opts.window, &tap.browser_env()) {
            Ok(child) => {
                tap.watch_pid(child.id());
                tracing::info!(
                    "spotify: started the player in {} (pid {}{})",
                    bin.display(),
                    child.id(),
                    if self.opts.window { "" } else { ", no window" }
                );
                *run = Some(Running { child, tap });
            }
            Err(e) => {
                tap.close();
                self.set("error", self.who(), Some(format!("Cannot start {}: {e}", bin.display())), None);
                return;
            }
        }
        drop(run);
        let me = self.clone();
        self.rt.spawn(async move { me.watch_player().await });
    }

    /// Start the browser again when it stops while logged in, a few times at most.
    async fn watch_player(self: Arc<Self>) {
        let mut restarts = 0;
        loop {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let exited = {
                let mut run = self.running.lock().unwrap();
                match run.as_mut() {
                    None => return, // logged out or shut down
                    Some(r) => matches!(r.child.try_wait(), Ok(Some(_))),
                }
            };
            if !exited {
                continue;
            }
            if let Some(r) = self.running.lock().unwrap().take() {
                r.end();
            }
            *self.device.lock().unwrap() = None;
            restarts += 1;
            if restarts > 5 {
                self.set("error", self.who(), Some("The Spotify player keeps stopping. Log in again to retry.".into()), None);
                return;
            }
            tracing::warn!("spotify: the player's browser stopped; starting it again");
            self.set("connecting", self.who(), Some("Starting the Spotify player again".into()), None);
            self.start_player();
            return; // start_player watches the new one
        }
    }

    fn stop_player(&self) {
        if let Some(r) = self.running.lock().unwrap().take() {
            r.end();
        }
        *self.page.lock().unwrap() = None;
        *self.device.lock().unwrap() = None;
    }

    /// Send to the player page; false when it is not connected.
    fn to_page(&self, m: &browser::ToPage) -> bool {
        let page = self.page.lock().unwrap();
        page.as_ref().is_some_and(|tx| tx.send(serde_json::to_string(m).expect("json")).is_ok())
    }

    /// Is this the key the engine gave its own player page?
    pub fn page_key_ok(&self, key: &str) -> bool {
        !key.is_empty() && key == self.page_key
    }

    /// The player page connected at /spotify/player/ws.
    pub async fn page_connected(self: Arc<Self>, sock: axum::extract::ws::WebSocket) {
        use axum::extract::ws::Message;
        use futures_util::{SinkExt, StreamExt};
        let (mut sink, mut stream) = sock.split();
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        *self.page.lock().unwrap() = Some(tx.clone());
        tracing::info!("spotify: the player page connected");
        let out = tokio::spawn(async move {
            while let Some(m) = rx.recv().await {
                if sink.send(Message::Text(m.into())).await.is_err() {
                    break;
                }
            }
        });
        while let Some(Ok(msg)) = stream.next().await {
            let Message::Text(text) = msg else { continue };
            match serde_json::from_str::<browser::FromPage>(text.as_str()) {
                Ok(ev) => self.clone().from_page(ev).await,
                Err(e) => tracing::warn!("spotify: the player page sent something odd: {e}"),
            }
        }
        out.abort();
        let mine = self.page.lock().unwrap().as_ref().is_some_and(|p| p.same_channel(&tx));
        if mine {
            *self.page.lock().unwrap() = None;
            *self.device.lock().unwrap() = None;
            if self.running.lock().unwrap().is_some() {
                self.set("connecting", self.who(), Some("Waiting for the Spotify player".into()), None);
            }
        }
        tracing::info!("spotify: the player page went away");
    }

    async fn from_page(self: Arc<Self>, ev: browser::FromPage) {
        use browser::FromPage as P;
        match ev {
            P::Ready { device } => {
                tracing::info!("spotify: the player is ready (device {device})");
                *self.device.lock().unwrap() = Some(device);
                self.set("ready", self.who(), None, None);
            }
            P::NotReady => self.set("connecting", self.who(), Some("The Spotify player lost its connection to Spotify".into()), None),
            P::Token => match self.access().await {
                Ok(token) => {
                    self.to_page(&browser::ToPage::Token { token });
                }
                Err(e) => {
                    tracing::warn!("spotify: {e}");
                    self.set("error", self.who(), Some(e), None);
                }
            },
            P::Loaded { uri, took } => tracing::info!("spotify: {uri} plays after {took} ms"),
            P::Log { text } => tracing::info!("spotify player: {text}"),
            P::Error { kind, message, uri } => {
                tracing::warn!("spotify player: {kind}: {message}");
                match kind.as_str() {
                    "init" => self.set("error", self.who(), Some(format!("The player's browser cannot play Spotify: {message}")), None),
                    "account" => self.set("error", self.who(), Some("Spotify Premium is needed to play tracks".into()), None),
                    "auth" => {} // the player asks for a new token by itself
                    _ => {
                        let playing = self.playing.lock().unwrap().clone();
                        if let Some(path) = uri.or(playing) {
                            self.fail(&path, UNPLAYABLE);
                        }
                    }
                }
            }
        }
    }

    /// Stop the player's browser and remove the tap (when the engine stops).
    pub fn shutdown(&self) {
        self.stop_player();
    }
}

#[cfg(not(feature = "spotify"))]
impl Spotify {
    pub fn shutdown(&self) {}
}

#[cfg(feature = "librespot")]
struct PcmSink(Arc<Pcm>);

#[cfg(feature = "librespot")]
impl librespot_playback::audio_backend::Sink for PcmSink {
    fn write(
        &mut self,
        packet: librespot_playback::decoder::AudioPacket,
        _: &mut librespot_playback::convert::Converter,
    ) -> librespot_playback::audio_backend::SinkResult<()> {
        if let librespot_playback::decoder::AudioPacket::Samples(s) = packet {
            self.0.push(&s);
        }
        Ok(())
    }
}

#[cfg(feature = "librespot")]
async fn lookup_real(session: &librespot_core::session::Session, link: &Link) -> Result<Vec<Track>, String> {
    use librespot_core::SpotifyUri;
    use librespot_metadata::{Album, Metadata, Playlist, Track as SpTrack};

    let uri = SpotifyUri::from_uri(&link.uri()).map_err(|_| "Not a Spotify link".to_string())?;
    let uris: Vec<SpotifyUri> = match link.kind {
        Kind::Track => vec![uri],
        Kind::Album => Album::get(session, &uri).await.map_err(|e| format!("Cannot get the album: {e}"))?.tracks().cloned().collect(),
        Kind::Playlist => Playlist::get(session, &uri).await.map_err(|e| format!("Cannot get the playlist: {e}"))?.tracks().cloned().collect(),
    };
    let mut out = Vec::new();
    for u in uris.into_iter().filter(|u| matches!(u, SpotifyUri::Track { .. })).take(MAX_TRACKS) {
        match SpTrack::get(session, &u).await {
            Ok(t) => out.push(Track {
                t: t.name,
                a: t.artists.first().map(|a| a.name.clone()).unwrap_or_default(),
                src: Source::Spotify,
                path: u.to_uri().ok(),
                dur: t.duration as f64 / 1000.0,
                start: 0.0,
                len: 0.0,
                st: Played::W,
            }),
            Err(e) if link.kind == Kind::Track => return Err(format!("Cannot get the track: {e}")),
            Err(e) => tracing::warn!("spotify: skipping a track: {e}"),
        }
    }
    if out.is_empty() {
        return Err("No tracks found".into());
    }
    Ok(out)
}

/// Made-up tracks for the simulation: a track gives one, an album or a playlist three.
/// One of the demo game's made-up Spotify tracks.
fn is_demo(uri: &str) -> bool {
    uri.starts_with("spotify:track:demo-")
}

fn sim_tracks(link: &Link) -> Vec<Track> {
    let one = |id: &str, n: usize| Track {
        t: format!("Sim {} {}", &id[..6], n),
        a: "Spotify (simulated)".into(),
        src: Source::Spotify,
        path: Some(format!("spotify:track:{id}")),
        dur: 180.0 + n as f64,
        start: 0.0,
        len: 0.0,
        st: Played::W,
    };
    match link.kind {
        Kind::Track => vec![one(&link.id, 1)],
        _ => (1..=3).map(|n| one(&format!("{n}{}", &link.id[1..]), n)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "4uLU6hMCjMI75M1A2tKUQC";

    #[test]
    fn links() {
        let t = Some(Link { kind: Kind::Track, id: ID.into() });
        assert_eq!(parse_link(&format!("https://open.spotify.com/track/{ID}?si=abc123")), t);
        assert_eq!(parse_link(&format!("  open.spotify.com/intl-sv/track/{ID}  ")), t);
        assert_eq!(parse_link(&format!("spotify:track:{ID}")), t);
        assert_eq!(parse_link(&format!("https://open.spotify.com/embed/track/{ID}")), t);
        assert_eq!(parse_link(&format!("https://open.spotify.com/album/{ID}")).unwrap().kind, Kind::Album);
        assert_eq!(parse_link(&format!("spotify:user:someone:playlist:{ID}")).unwrap().kind, Kind::Playlist);
        assert_eq!(parse_link(&format!("https://open.spotify.com/artist/{ID}")), None);
        assert_eq!(parse_link("https://example.com/track/4uLU6hMCjMI75M1A2tKUQC"), None);
        assert_eq!(parse_link("spotify:track:short"), None);
        assert_eq!(parse_link(""), None);
        assert_eq!(parse_link(&format!("spotify:track:{ID}")).unwrap().uri(), format!("spotify:track:{ID}"));
    }

    #[test]
    fn redirects() {
        assert_eq!(code_from_redirect("http://127.0.0.1:8898/login?code=AQ%2Bx_y&state=s1").unwrap(), ("AQ+x_y".to_string(), "s1".to_string()));
        assert_eq!(code_from_redirect("/login?state=s2&code=c").unwrap(), ("c".to_string(), "s2".to_string()));
        assert!(code_from_redirect("http://127.0.0.1:8898/login?error=access_denied&state=s").unwrap_err().contains("cancelled"));
        assert!(code_from_redirect("hello").is_err());
        assert!(code_from_redirect("http://127.0.0.1:8898/login?code=&state=s").is_err());
    }

    #[test]
    fn pcm_takes_what_was_pushed_and_clear_empties_it() {
        let p = Pcm::new();
        p.push(&[0.5, -0.5, 0.25]);
        let mut got = VecDeque::new();
        p.take(2, &mut got);
        assert_eq!(got, [0.5, -0.5]);
        assert_eq!(p.len(), 1);
        p.clear();
        assert_eq!(p.len(), 0);
    }

    #[test]
    fn pcm_push_live_keeps_only_the_newest_whole_frames() {
        let p = Pcm::new();
        p.push_live(&[1.0, 2.0, 3.0, 4.0], 10);
        assert_eq!(p.len(), 4);
        p.push_live(&[5.0, 6.0, 7.0, 8.0], 5);
        let mut got = VecDeque::new();
        p.take(10, &mut got);
        assert_eq!(got, [5.0, 6.0, 7.0, 8.0], "dropped in whole frames, oldest first");
    }

    #[test]
    fn the_web_player_needs_the_owners_app() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let _g = rt.enter();
        let dir = std::env::temp_dir().join("rinkdj-test-spotify-app");
        let s = Spotify::new(dir.clone(), Options::new(false), tx.clone());
        if cfg!(feature = "spotify") {
            assert!(s.login().unwrap_err().contains("--spotify-client-id"));
            let s = Spotify::new(dir.clone(), Options { client_id: Some("abc".into()), ..Options::new(false) }, tx);
            let url = s.login().unwrap();
            assert!(url.contains("client_id=abc") && url.contains("user-modify-playback-state"), "{url}");
            *s.pending.lock().unwrap() = None;
        }
        save_client_id(&dir, "xyz").unwrap();
        assert_eq!(saved_client_id(&dir).as_deref(), Some("xyz"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pcm_push_waits_while_full_and_a_clear_releases_it() {
        let p = Pcm::new();
        p.push(&vec![0.0; RATE + 1]);
        let q = p.clone();
        let t = std::thread::spawn(move || q.push(&[1.0; 10]));
        std::thread::sleep(Duration::from_millis(120));
        assert!(!t.is_finished(), "push waits while full");
        p.clear();
        t.join().unwrap();
        assert_eq!(p.len(), 0, "samples pushed before the clear are dropped");
    }

    #[tokio::test]
    async fn sim_login_needs_the_state_from_its_own_login() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let s = Spotify::new(std::env::temp_dir().join("rinkdj-test-spotify"), Options::new(true), tx);
        assert_eq!(s.status().state, "out");
        assert!(s.code("http://127.0.0.1:8898/login?code=c&state=x").unwrap_err().contains("Log in first"));
        let url = s.login().unwrap();
        assert!(url.starts_with(AUTH) && url.contains("code_challenge_method=S256") && url.contains("client_id="));
        assert_eq!(s.status().state, "login");
        assert!(s.code("http://127.0.0.1:8898/login?code=c&state=wrong").unwrap_err().contains("older login"));
        let state = url.split("state=").nth(1).unwrap().split('&').next().unwrap();
        s.code(&format!("http://127.0.0.1:8898/login?code=c&state={state}")).unwrap();
        assert_eq!(s.status().state, "ready");
        assert_eq!(s.status().user.as_deref(), Some("Test User"));
        s.logout();
        assert_eq!(s.status().state, "out");
    }

    #[tokio::test]
    async fn sim_lookup_and_unavailable_tracks() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let s = Spotify::new(std::env::temp_dir().join("rinkdj-test-spotify2"), Options::new(true), tx);
        let t = s.lookup(&parse_link(&format!("spotify:track:{ID}")).unwrap()).await.unwrap();
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].src, Source::Spotify);
        assert_eq!(t[0].path.as_deref(), Some(&*format!("spotify:track:{ID}")));
        assert_eq!(s.lookup(&parse_link(&format!("spotify:album:{ID}")).unwrap()).await.unwrap().len(), 3);
        s.play(&format!("spotify:track:{ID}"), 0.0);
        assert!(rx.try_recv().is_err());
        s.play("spotify:track:0000U6hMCjMI75M1A2tKUQ", 0.0);
        assert_eq!(rx.try_recv().unwrap().path, "spotify:track:0000U6hMCjMI75M1A2tKUQ");
    }

    #[tokio::test]
    async fn the_demos_spotify_tracks_play_silently_without_a_login() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let s = Spotify::new(std::env::temp_dir().join("rinkdj-test-spotify3"), Options::new(false), tx);
        s.play("spotify:track:demo-blue-line-blues", 0.0);
        assert!(rx.try_recv().is_err(), "no failure for a demo track");
        s.play(&format!("spotify:track:{ID}"), 0.0);
        let f = rx.try_recv().expect("a real track fails without a login");
        assert!(f.text.contains("not logged in") || f.text.contains("built without"), "{}", f.text);
    }
}
