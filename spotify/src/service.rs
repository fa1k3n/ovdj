//! The service: the login, the status, and the players (see the crate's documentation).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use oauth2::basic::BasicClient;
use oauth2::{AuthUrl, AuthorizationCode, ClientId, CsrfToken, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope, TokenResponse, TokenUrl};
use tokio::sync::{mpsc, watch};

#[cfg(feature = "audio")]
use crate::PcmSource;
use crate::{AUTH, Link, Pcm, REDIRECT, Status, TOKEN, Track, UNPLAYABLE, code_from_redirect, is_demo, sim_tracks, sim_unavailable};
#[cfg(feature = "browser")]
use crate::{browser, tap, webapi};

/// Log what Spotify says about the account: the plan decides whether it may stream.
#[cfg(feature = "librespot")]
fn log_account(s: &librespot_core::session::Session) {
    let a = |k: &str| s.get_user_attribute(k).unwrap_or_else(|| "?".into());
    tracing::info!("spotify: account plan {} (catalogue {}, streaming {}), country {}", a("type"), a("catalogue"), a("streaming"), s.country());
}

/// Which player plays Spotify tracks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerKind {
    /// Spotify's web player in a browser, tapped into the server's mix (SP-11).
    Browser,
    /// librespot inside the server.
    Librespot,
}

/// How the server plays Spotify.
#[derive(Clone, Debug)]
pub struct Options {
    /// `--spotify-sim`: a simulation stands in for Spotify (SP-10).
    pub sim: bool,
    pub player: PlayerKind,
    /// The owner's Spotify app, for the web player.
    pub client_id: Option<String>,
    /// Where the browser finds the server, such as http://127.0.0.1:5271.
    pub page: Option<String>,
    /// Show the player's browser window (`--spotify-window`), for looking into problems.
    pub window: bool,
}

impl Options {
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
const LIBRESPOT_SCOPES: &[&str] = &["streaming"];
/// A track that could not play: `path` is its URI.
#[derive(Debug, Clone)]
pub struct Failure {
    pub path: String,
    pub text: String,
}

struct Pending {
    csrf: String,
    verifier: String,
    client_id: String,
}

/// How long the browser may run without the player page before it is started again. The page itself tries again
/// every 2 s; a slow computer needs a while to start the browser.
#[cfg(feature = "browser")]
const PAGE_AWAY: Duration = Duration::from_secs(30);

/// The web player's browser and tap, while they run.
#[cfg(feature = "browser")]
struct Running {
    child: std::process::Child,
    tap: Box<dyn tap::Tap>,
}

#[cfg(feature = "browser")]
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
    /// The server listens on 127.0.0.1:8898 for the browser.
    catching: std::sync::atomic::AtomicBool,
    pcm: Arc<Pcm>,
    /// The URI that plays.
    playing: Mutex<Option<String>>,
    /// The track held paused, ready to start (RCP's hot cue): URI and ms.
    cued: Mutex<Option<(String, u64)>>,
    /// Who has the player: the number of the last [`take`](Spotify::take) (0: nobody), and the last number given.
    owner: AtomicU64,
    takes: AtomicU64,
    /// The last load: URI, start in ms, and whether it has been retried after the stream failed.
    #[cfg(feature = "librespot")]
    loaded: Mutex<Option<(String, u32, bool)>>,
    rt: tokio::runtime::Handle,
    #[cfg(feature = "librespot")]
    live: Mutex<Option<Live>>,
    /// The web player's login (SP-11).
    #[cfg(feature = "browser")]
    web: tokio::sync::Mutex<Option<(webapi::Saved, Option<webapi::Token>)>>,
    #[cfg(feature = "browser")]
    http: reqwest::Client,
    /// The player pages connected, the newest last: that one has the player. Then their key, and the device once
    /// Spotify knows it. One page is the rule, but the browser can load it again while the first still runs.
    #[cfg(feature = "browser")]
    pages: Mutex<Vec<mpsc::UnboundedSender<String>>>,
    #[cfg(feature = "browser")]
    page_key: String,
    #[cfg(feature = "browser")]
    device: Mutex<Option<String>>,
    #[cfg(feature = "browser")]
    running: Mutex<Option<Running>>,
}

impl Spotify {
    /// `dir` keeps the login (SP-04). Must be called inside the server's runtime.
    pub fn new(dir: PathBuf, opts: Options, fails: mpsc::UnboundedSender<Failure>) -> Arc<Spotify> {
        let sim = opts.sim;
        let st = if sim || cfg!(feature = "browser") {
            Status { state: "out", user: None, text: None, url: None, redirect: REDIRECT, sim }
        } else {
            Status { state: "off", user: None, text: Some("This server is built without Spotify".into()), url: None, redirect: REDIRECT, sim }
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
            cued: Mutex::new(None),
            owner: AtomicU64::new(0),
            takes: AtomicU64::new(0),
            #[cfg(feature = "librespot")]
            loaded: Mutex::new(None),
            rt: tokio::runtime::Handle::current(),
            #[cfg(feature = "librespot")]
            live: Mutex::new(None),
            #[cfg(feature = "browser")]
            web: tokio::sync::Mutex::new(None),
            #[cfg(feature = "browser")]
            http: webapi::http(),
            #[cfg(feature = "browser")]
            pages: Mutex::new(Vec::new()),
            #[cfg(feature = "browser")]
            page_key: CsrfToken::new_random().secret().clone(),
            #[cfg(feature = "browser")]
            device: Mutex::new(None),
            #[cfg(feature = "browser")]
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
        #[cfg(feature = "browser")]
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
            return Err("This server is built without Spotify".into());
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
        #[cfg(feature = "browser")]
        if let Some(id) = &self.opts.client_id {
            return Ok((id.clone(), webapi::SCOPES));
        }
        Err("RinkDJ needs your own Spotify app to play Spotify. Create one at developer.spotify.com, add the redirect URI http://127.0.0.1:8898/login, and start rinkdj-rcp once with --spotify-client-id <its Client ID>.".into())
    }

    async fn logged_in(self: Arc<Self>, client_id: String, t: oauth2::basic::BasicTokenResponse) {
        let access = t.access_token().secret().clone();
        #[cfg(feature = "browser")]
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
        #[cfg(feature = "browser")]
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
        #[cfg(feature = "browser")]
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
        Err("This server is built without Spotify".into())
    }

    /// Start a track at `start` seconds (SP-01). Gives the samples to play; nothing when simulated or failed.
    #[cfg(feature = "audio")]
    pub fn play(&self, uri: &str, start: f64) -> Option<PcmSource> {
        *self.playing.lock().unwrap() = Some(uri.to_string());
        self.owner.store(0, Ordering::SeqCst);
        *self.cued.lock().unwrap() = None;
        self.pcm.clear();
        if is_demo(uri) {
            return None;
        }
        if self.sim {
            if sim_unavailable(uri) {
                self.fail(uri, UNPLAYABLE);
            }
            return None;
        }
        #[cfg(feature = "browser")]
        if self.opts.player == PlayerKind::Browser {
            let ms = (start.max(0.0) * 1000.0) as u32;
            if !self.to_page(&browser::ToPage::Load { uri: uri.to_string(), ms, play: true }) {
                let why =
                    if self.who().is_none() { "cannot play: Spotify is not logged in" } else { "cannot play: the Spotify player is not running yet" };
                self.fail(uri, why);
                return None;
            }
            return Some(PcmSource::new(self.pcm.clone()));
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
            return Some(PcmSource::new(self.pcm.clone()));
        }
        #[allow(unreachable_code)]
        {
            let _ = start;
            self.fail(uri, "cannot play: this server is built without Spotify");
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
            self.fail(uri, "cannot play: this server is built without Spotify");
        } else if sim_unavailable(uri) {
            self.fail(uri, UNPLAYABLE);
        }
        None
    }

    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    pub fn pause(&self) {
        #[cfg(feature = "browser")]
        self.to_page(&browser::ToPage::Pause);
        #[cfg(feature = "librespot")]
        if let Some(l) = self.live.lock().unwrap().as_ref() {
            l.player.pause();
        }
    }
    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    pub fn resume(&self) {
        #[cfg(feature = "browser")]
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
        #[cfg(feature = "browser")]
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

    /// The samples the player sends, for the output to read ([`PcmSource`](crate::PcmSource) with `audio`).
    pub fn pcm(&self) -> Arc<Pcm> {
        self.pcm.clone()
    }

    /// RCP's hot cue: hold `uri` paused at `ms` in the player, so that [`take`](Spotify::take) of the same starts
    /// it in a few ms (a load takes 150–550 ms). Whoever had the player loses it. False when nothing can play.
    pub fn cue(&self, uri: &str, ms: u64) -> bool {
        if is_demo(uri) || self.sim {
            *self.cued.lock().unwrap() = Some((uri.to_string(), ms));
            self.owner.store(0, Ordering::SeqCst);
            return true;
        }
        #[cfg(feature = "browser")]
        if self.opts.player == PlayerKind::Browser {
            let ok = self.to_page(&browser::ToPage::Load { uri: uri.to_string(), ms: ms.min(u32::MAX as u64) as u32, play: false });
            if ok {
                *self.cued.lock().unwrap() = Some((uri.to_string(), ms));
                *self.playing.lock().unwrap() = None;
                self.owner.store(0, Ordering::SeqCst);
            }
            return ok;
        }
        false
    }

    /// The cue held ready, if any.
    pub fn cued(&self) -> Option<(String, u64)> {
        self.cued.lock().unwrap().clone()
    }

    /// Take the player for `uri` from `ms` (RCP: one lane at a time): the cue starts when it is the same track at
    /// the same point, else the track loads. Gives the number that [`pause_take`](Spotify::pause_take),
    /// [`resume_take`](Spotify::resume_take) and [`stop_take`](Spotify::stop_take) want; a later take wins.
    /// The error is words for the operator, after the track's name. A track that fails later comes as a [`Failure`].
    pub fn take(&self, uri: &str, ms: u64) -> Result<u64, String> {
        let n = self.takes.fetch_add(1, Ordering::SeqCst) + 1;
        let cued = self.cued.lock().unwrap().take();
        self.pcm.clear();
        if !is_demo(uri) {
            if self.sim {
                if sim_unavailable(uri) {
                    return Err(UNPLAYABLE.into());
                }
            } else {
                self.load(uri, ms, cued.as_ref().is_some_and(|(u, m)| u == uri && *m == ms))?;
            }
        }
        *self.playing.lock().unwrap() = Some(uri.to_string());
        self.owner.store(n, Ordering::SeqCst);
        Ok(n)
    }

    #[cfg(feature = "browser")]
    fn load(&self, uri: &str, ms: u64, cued: bool) -> Result<(), String> {
        if self.opts.player != PlayerKind::Browser {
            return Err("cannot play: RCP plays Spotify through the web player only".into());
        }
        let m = if cued {
            browser::ToPage::Resume
        } else {
            browser::ToPage::Load { uri: uri.to_string(), ms: ms.min(u32::MAX as u64) as u32, play: true }
        };
        if !self.to_page(&m) {
            return Err(if self.who().is_none() {
                "cannot play: Spotify is not logged in".into()
            } else {
                "cannot play: the Spotify player is not running yet".into()
            });
        }
        Ok(())
    }

    #[cfg(not(feature = "browser"))]
    fn load(&self, _uri: &str, _ms: u64, _cued: bool) -> Result<(), String> {
        Err("cannot play: built without Spotify's player".into())
    }

    /// Does take `n` still have the player?
    pub fn has(&self, n: u64) -> bool {
        n != 0 && self.owner.load(Ordering::SeqCst) == n
    }

    /// Pause the player, if take `n` still has it.
    pub fn pause_take(&self, n: u64) {
        if self.has(n) {
            #[cfg(feature = "browser")]
            self.to_page(&browser::ToPage::Pause);
        }
    }

    /// Go on with take `n` (paused at `ms`): resumed when it still has the player, else loaded again at `ms`,
    /// which gives a new take.
    pub fn resume_take(&self, n: u64, uri: &str, ms: u64) -> Result<u64, String> {
        if !self.has(n) {
            return self.take(uri, ms);
        }
        self.pcm.clear();
        #[cfg(feature = "browser")]
        if !self.sim && !is_demo(uri) {
            self.to_page(&browser::ToPage::Resume);
        }
        Ok(n)
    }

    /// Stop take `n`: the player pauses, if it still has it.
    pub fn stop_take(&self, n: u64) {
        if self.has(n) {
            self.owner.store(0, Ordering::SeqCst);
            *self.playing.lock().unwrap() = None;
            #[cfg(feature = "browser")]
            self.to_page(&browser::ToPage::Pause);
            self.pcm.clear();
        }
    }
}

/// The web player (SP-11): its login, its browser, and talking to its page.
#[cfg(feature = "browser")]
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

    /// Start the browser again when it stops while logged in, a few times at most, or when it runs on but its
    /// page has been away for [`PAGE_AWAY`] (the tab can crash alone).
    async fn watch_player(self: Arc<Self>) {
        let mut restarts = 0;
        let mut there = tokio::time::Instant::now();
        loop {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let exited = {
                let mut run = self.running.lock().unwrap();
                match run.as_mut() {
                    None => return, // logged out or shut down
                    Some(r) => matches!(r.child.try_wait(), Ok(Some(_))),
                }
            };
            if !self.pages.lock().unwrap().is_empty() {
                there = tokio::time::Instant::now();
            }
            if !exited && there.elapsed() < PAGE_AWAY {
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
            let why = if exited { "stopped" } else { "runs, but its page is gone" };
            tracing::warn!("spotify: the player's browser {why}; starting it again");
            self.set("connecting", self.who(), Some("Starting the Spotify player again".into()), None);
            self.start_player();
            return; // start_player watches the new one
        }
    }

    fn stop_player(&self) {
        if let Some(r) = self.running.lock().unwrap().take() {
            r.end();
        }
        self.pages.lock().unwrap().clear();
        *self.device.lock().unwrap() = None;
    }

    /// Send to the player page; false when it is not connected.
    fn to_page(&self, m: &browser::ToPage) -> bool {
        let pages = self.pages.lock().unwrap();
        pages.last().is_some_and(|tx| tx.send(serde_json::to_string(m).expect("json")).is_ok())
    }

    /// Is this the key the server gave its own player page?
    pub fn page_key_ok(&self, key: &str) -> bool {
        !key.is_empty() && key == self.page_key
    }

    /// The player page connected: messages for it come out of the receiver, one JSON object each. Hand what it
    /// says to [`page_said`](Spotify::page_said), and [`page_gone`](Spotify::page_gone) when it goes.
    pub fn page_attach(&self) -> (mpsc::UnboundedSender<String>, mpsc::UnboundedReceiver<String>) {
        let (tx, rx) = mpsc::unbounded_channel::<String>();
        let n = {
            let mut pages = self.pages.lock().unwrap();
            pages.push(tx.clone());
            pages.len()
        };
        tracing::info!("spotify: the player page connected ({n} now)");
        (tx, rx)
    }

    /// A message from the player page.
    pub async fn page_said(self: &Arc<Self>, text: &str) {
        match serde_json::from_str::<browser::FromPage>(text) {
            Ok(ev) => self.clone().from_page(ev).await,
            Err(e) => tracing::warn!("spotify: the player page sent something odd: {e}"),
        }
    }

    /// The page attached with `tx` went away. An older page that is still there has the player again.
    pub fn page_gone(&self, tx: &mpsc::UnboundedSender<String>) {
        let (newest, left) = {
            let mut pages = self.pages.lock().unwrap();
            let newest = pages.last().is_some_and(|p| p.same_channel(tx));
            pages.retain(|p| !p.same_channel(tx));
            (newest, pages.len())
        };
        tracing::info!("spotify: the player page went away ({left} left)");
        if newest {
            // What it held ready went with it: the next take loads the track.
            *self.cued.lock().unwrap() = None;
            if left == 0 {
                *self.device.lock().unwrap() = None;
                if self.running.lock().unwrap().is_some() {
                    self.set("connecting", self.who(), Some("Waiting for the Spotify player".into()), None);
                }
            }
        }
    }

    /// The player page connected at /spotify/player/ws (axum's WebSocket).
    pub async fn page_connected(self: Arc<Self>, sock: axum::extract::ws::WebSocket) {
        use axum::extract::ws::Message;
        use futures_util::{SinkExt, StreamExt};
        let (mut sink, mut stream) = sock.split();
        let (tx, mut rx) = self.page_attach();
        let out = tokio::spawn(async move {
            while let Some(m) = rx.recv().await {
                if sink.send(Message::Text(m.into())).await.is_err() {
                    break;
                }
            }
        });
        while let Some(Ok(msg)) = stream.next().await {
            if let Message::Text(text) = msg {
                self.page_said(text.as_str()).await;
            }
        }
        out.abort();
        self.page_gone(&tx);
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
                        // A cue that cannot load is no cue: the next take loads it again, and fails then.
                        let mut cued = self.cued.lock().unwrap();
                        if cued.as_ref().is_some_and(|(u, _)| uri.as_deref().is_none_or(|x| x == u)) {
                            *cued = None;
                        }
                        drop(cued);
                        let playing = self.playing.lock().unwrap().clone();
                        if let Some(path) = uri.or(playing) {
                            self.fail(&path, UNPLAYABLE);
                        }
                    }
                }
            }
        }
    }

    /// Stop the player's browser and remove the tap (when the server stops).
    pub fn shutdown(&self) {
        self.stop_player();
    }
}

#[cfg(not(feature = "browser"))]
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
    use crate::{Kind, MAX_TRACKS};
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
                uri: u.to_uri().unwrap_or_default(),
                title: t.name,
                artist: t.artists.first().map(|a| a.name.clone()).unwrap_or_default(),
                ms: t.duration.max(0) as u64,
                art: t.album.covers.iter().max_by_key(|c| c.width).map(|c| format!("https://i.scdn.co/image/{}", c.id)),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_link;

    const ID: &str = "4uLU6hMCjMI75M1A2tKUQC";

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("rinkdj-test-{name}-{}", std::process::id()))
    }

    #[test]
    fn the_web_player_needs_the_owners_app() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let _g = rt.enter();
        let dir = temp("spotify-app");
        let s = Spotify::new(dir.clone(), Options::new(false), tx.clone());
        if cfg!(feature = "browser") {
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

    #[tokio::test]
    async fn sim_login_needs_the_state_from_its_own_login() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let s = Spotify::new(temp("spotify-sim"), Options::new(true), tx);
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
        let s = Spotify::new(temp("spotify-sim2"), Options::new(true), tx);
        let t = s.lookup(&parse_link(&format!("spotify:track:{ID}")).unwrap()).await.unwrap();
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].uri, format!("spotify:track:{ID}"));
        assert_eq!(s.lookup(&parse_link(&format!("spotify:album:{ID}")).unwrap()).await.unwrap().len(), 3);
        s.play(&format!("spotify:track:{ID}"), 0.0);
        assert!(rx.try_recv().is_err());
        s.play("spotify:track:0000U6hMCjMI75M1A2tKUQ", 0.0);
        assert_eq!(rx.try_recv().unwrap().path, "spotify:track:0000U6hMCjMI75M1A2tKUQ");
        // RCP's takes: a track that is not available is refused at once.
        assert!(s.take(&format!("spotify:track:{ID}"), 0).is_ok());
        assert_eq!(s.take("spotify:track:0000U6hMCjMI75M1A2tKUQ", 0).unwrap_err(), UNPLAYABLE);
    }

    #[tokio::test]
    async fn the_demos_spotify_tracks_play_silently_without_a_login() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let s = Spotify::new(temp("spotify3"), Options::new(false), tx);
        s.play("spotify:track:demo-blue-line-blues", 0.0);
        assert!(rx.try_recv().is_err(), "no failure for a demo track");
        s.play(&format!("spotify:track:{ID}"), 0.0);
        let f = rx.try_recv().expect("a real track fails without a login");
        assert!(f.text.contains("not logged in") || f.text.contains("built without"), "{}", f.text);
        assert!(s.take("spotify:track:demo-x", 0).is_ok());
        let e = s.take(&format!("spotify:track:{ID}"), 0).unwrap_err();
        assert!(e.contains("not logged in") || e.contains("built without"), "{e}");
    }

    /// The web player with a fake page: what the page is told, and what it says back.
    #[cfg(feature = "browser")]
    mod page {
        use super::*;

        const A: &str = "spotify:track:4uLU6hMCjMI75M1A2tKUQC";
        const B: &str = "spotify:track:7ouMYWpwJ422jRcDASZB7P";

        /// Everything the page was told since last asked.
        fn told(rx: &mut mpsc::UnboundedReceiver<String>) -> Vec<String> {
            let mut v = Vec::new();
            while let Ok(m) = rx.try_recv() {
                v.push(m);
            }
            v
        }
        fn load(uri: &str, ms: u64, play: bool) -> String {
            format!(r#"{{"op":"load","uri":"{uri}","ms":{ms},"play":{play}}}"#)
        }
        const PAUSE: &str = r#"{"op":"pause"}"#;
        const RESUME: &str = r#"{"op":"resume"}"#;

        fn spotify() -> (Arc<Spotify>, mpsc::UnboundedReceiver<Failure>) {
            let (tx, rx) = mpsc::unbounded_channel();
            (Spotify::new(temp("spotify-page"), Options { client_id: Some("abc".into()), ..Options::new(false) }, tx), rx)
        }

        #[tokio::test]
        async fn without_the_page_nothing_plays() {
            let (s, _) = spotify();
            assert!(s.take(A, 0).unwrap_err().contains("not logged in"));
            assert!(!s.cue(A, 0));
        }

        /// A second player page that comes and goes (Firefox can load the page again) leaves the first one working.
        #[tokio::test]
        async fn a_second_page_that_leaves_gives_the_player_back_to_the_first() {
            let (s, _) = spotify();
            let (first, mut rx) = s.page_attach();
            s.page_said(r#"{"ev":"ready","device":"d1"}"#).await;
            let (second, mut rx2) = s.page_attach();
            assert!(s.cue(A, 0));
            assert_eq!(told(&mut rx2), [load(A, 0, false)], "the newest page has the player");
            s.page_gone(&second);
            assert_eq!(s.cued(), None, "its cue went with it");
            assert_eq!(s.status().state, "ready");
            s.take(A, 0).unwrap();
            assert_eq!(told(&mut rx), [load(A, 0, true)]);
            // An old page that leaves changes nothing for the newest.
            let (_third, mut rx3) = s.page_attach();
            assert!(s.cue(B, 0));
            s.page_gone(&first);
            assert_eq!(s.cued(), Some((B.to_string(), 0)));
            s.take(B, 0).unwrap();
            assert_eq!(told(&mut rx3), [load(B, 0, false), RESUME.to_string()]);
        }

        #[tokio::test]
        async fn load_pause_resume_and_stop() {
            let (s, _) = spotify();
            let (tx, mut rx) = s.page_attach();
            s.page_said(r#"{"ev":"ready","device":"d1"}"#).await;
            assert_eq!(s.status().state, "ready");
            let n = s.take(A, 30_000).unwrap();
            assert_eq!(told(&mut rx), [load(A, 30_000, true)]);
            s.pause_take(n);
            assert_eq!(s.resume_take(n, A, 31_000).unwrap(), n, "still the player's");
            assert_eq!(told(&mut rx), [PAUSE, RESUME]);
            s.stop_take(n);
            assert_eq!(told(&mut rx), [PAUSE]);
            s.stop_take(n);
            s.pause_take(n);
            assert!(told(&mut rx).is_empty(), "a stopped take is no longer the player's");
            s.page_gone(&tx);
            assert_eq!(s.take(A, 0).unwrap_err(), "cannot play: Spotify is not logged in");
        }

        #[tokio::test]
        async fn a_later_take_wins_and_the_first_loads_again_to_resume() {
            let (s, _) = spotify();
            let (_tx, mut rx) = s.page_attach();
            let a = s.take(A, 0).unwrap();
            s.pause_take(a);
            let b = s.take(B, 5_000).unwrap();
            told(&mut rx);
            s.pause_take(a);
            s.stop_take(a);
            assert!(told(&mut rx).is_empty(), "A no longer has the player: B is left alone");
            let a2 = s.resume_take(a, A, 12_000).unwrap();
            assert_ne!(a2, a);
            assert_eq!(told(&mut rx), [load(A, 12_000, true)], "loaded again where A was");
            assert!(!s.has(b) && s.has(a2));
        }

        #[tokio::test]
        async fn the_hot_cue_starts_with_a_resume() {
            let (s, _) = spotify();
            let (_tx, mut rx) = s.page_attach();
            assert!(s.cue(A, 24_000));
            assert_eq!(told(&mut rx), [load(A, 24_000, false)]);
            assert_eq!(s.cued(), Some((A.to_string(), 24_000)));
            s.take(A, 24_000).unwrap();
            assert_eq!(told(&mut rx), [RESUME], "the cue is held paused at the point: only a resume");
            assert_eq!(s.cued(), None, "a cue starts once");
            // Another point, or another track, is loaded.
            s.cue(A, 24_000);
            told(&mut rx);
            s.take(A, 0).unwrap();
            assert_eq!(told(&mut rx), [load(A, 0, true)]);
        }

        #[tokio::test]
        async fn a_failure_from_the_page_is_reported_for_the_playing_track_only() {
            let (s, mut fails) = spotify();
            let (_tx, _rx) = s.page_attach();
            s.cue(B, 0);
            s.page_said(&format!(r#"{{"ev":"error","kind":"load","message":"no","uri":"{B}"}}"#)).await;
            assert!(fails.try_recv().is_err(), "a cue that fails is no failure yet");
            assert_eq!(s.cued(), None, "but no longer a cue");
            s.take(A, 0).unwrap();
            s.page_said(&format!(r#"{{"ev":"error","kind":"playback","message":"no","uri":"{A}"}}"#)).await;
            let f = fails.try_recv().unwrap();
            assert_eq!((f.path.as_str(), f.text.as_str()), (A, UNPLAYABLE));
            s.page_said(r#"{"ev":"error","kind":"account","message":"Premium"}"#).await;
            assert_eq!(s.status().state, "error");
            s.page_said("nonsense").await;
        }
    }
}
